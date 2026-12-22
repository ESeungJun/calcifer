//! 휴대폰으로 확인하기(이슈 156): 같은 와이파이의 휴대폰 브라우저에서 확인을 기다리는 변경 계획을 보고
//! '변경 시작'·'그대로 두기'를 고른다.
//!
//! - 사용자가 켠 동안에만, 폴더 보여 주기(lan)와 다른 포트에서 듣는다. 보여 주는 폴더의 페이지(AI 가 만든 html)가
//!   같은 출처에서 이 주소를 부르지 못하게 하려는 것이다.
//! - 주소에 추측할 수 없는 열쇠(UUID v4)가 붙는다. 열쇠가 맞는 요청만 받는다.
//! - 휴대폰에서는 지우기·명령 허락을 주지 않는다. '변경 시작'은 파일 바꾸기만 허락한다(컴퓨터에서와 같은 기본값).
//! - HTTP(암호화 없음)라 같은 와이파이에서 주소를 엿본 사람도 누를 수 있다. 화면에 그대로 알린다.

use crate::lan::{Link, local_ip};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Notify;

const MAX_HEAD: usize = 8 * 1024;
const MAX_BODY: usize = 1024;
/// 휴대폰에 보여 줄 계획 글 상한(글자)
pub const PLAN_CHARS: usize = 600;

/// 확인을 기다리는 대화 하나
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Asking {
    pub id: String,
    pub title: String,
    pub folder: String,
    pub plan: String,
    pub deletes: usize,
    pub runs: usize,
    /// 연결한 도구로 할 일(이슈 452). 휴대폰에서는 보이기만 하고 허락하지 않는다
    pub outs: Vec<String>,
    /// 어느 확인인지(확인을 기다리기 시작할 때마다 새로 매기는 번호). 답은 이 번호가 지금 기다리는 확인과 같을 때만 받는다
    /// (이슈 418: 휴대폰이 옛 계획을 보이는 동안 같은 대화가 새 계획으로 바뀌면, 보지 않은 계획을 승인할 수 있었다)
    pub seq: u64,
}

/// 확인을 기다리는 것을 알려 주고 답을 받는 쪽(Calcifer)
pub trait Approver: Send + Sync {
    fn asking(&self) -> Vec<Asking>;
    /// 답. `seq` 가 지금 기다리는 확인의 번호와 같을 때만 넘긴다. 지우기·명령은 허락하지 않는다
    fn answer(&self, id: &str, seq: u64, yes: bool) -> bool;
}

#[derive(Default)]
struct State {
    port: Option<u16>,
    token: Option<String>,
    stop: Option<Arc<Notify>>,
}

/// 켜 둔 확인 주소
#[derive(Clone, Default)]
pub struct Approve {
    state: Arc<Mutex<State>>,
}

impl Approve {
    pub fn get(&self) -> Option<Link> {
        let st = self.state.lock().unwrap();
        let (port, token) = (st.port?, st.token.as_ref()?);
        let ip = local_ip()?;
        Some(Link {
            url: format!("http://{ip}:{port}/a/{token}/"),
        })
    }

    /// 켠다(이미 켰으면 그 주소)
    pub async fn start(&self, approver: Arc<dyn Approver>) -> Result<Link, String> {
        if local_ip().is_none() {
            return Err(crate::tr!("와이파이나 유선 네트워크에 연결돼 있지 않아요.").into());
        }
        if let Some(l) = self.get() {
            return Ok(l);
        }
        let listener = TcpListener::bind("0.0.0.0:0")
            .await
            .map_err(|e| crate::tr!("주소를 열지 못했어요: {e}", e = e))?;
        let port = listener.local_addr().map_err(|e| e.to_string())?.port();
        let stop = Arc::new(Notify::new());
        let token = uuid::Uuid::new_v4().simple().to_string();
        {
            let mut st = self.state.lock().unwrap();
            st.port = Some(port);
            st.token = Some(token.clone());
            st.stop = Some(Arc::clone(&stop));
        }
        tokio::spawn(serve(listener, token, approver, stop));
        self.get()
            .ok_or_else(|| crate::tr!("주소를 만들지 못했어요.").into())
    }

    pub fn stop(&self) {
        let mut st = self.state.lock().unwrap();
        if let Some(n) = st.stop.take() {
            n.notify_one();
        }
        st.port = None;
        st.token = None;
    }
}

async fn serve(
    listener: TcpListener,
    token: String,
    approver: Arc<dyn Approver>,
    stop: Arc<Notify>,
) {
    // 한 번에 받는 연결 수 한도(이슈 418, 같은 와이파이 서버와 같음)
    let gate = Arc::new(tokio::sync::Semaphore::new(crate::lan::MAX_CONN));
    loop {
        tokio::select! {
            _ = stop.notified() => break,
            got = listener.accept() => {
                if let (Ok((sock, _)), Ok(permit)) = (got, Arc::clone(&gate).try_acquire_owned()) {
                    let (t, a) = (token.clone(), Arc::clone(&approver));
                    tokio::spawn(async move {
                        let _ = tokio::time::timeout(Duration::from_secs(30), handle(sock, t, a)).await;
                        drop(permit);
                    });
                }
            }
        }
    }
}

/// 응답 하나
#[derive(Debug, PartialEq)]
pub struct Reply {
    pub status: u16,
    pub kind: &'static str,
    pub body: Vec<u8>,
}

fn text(status: u16, msg: &str) -> Reply {
    Reply {
        status,
        kind: "text/plain; charset=utf-8",
        body: msg.as_bytes().to_vec(),
    }
}

fn json(v: &impl Serialize) -> Reply {
    Reply {
        status: 200,
        kind: "application/json",
        body: serde_json::to_vec(v).unwrap_or_default(),
    }
}

#[derive(Deserialize)]
struct AnswerIn {
    id: String,
    seq: u64,
    yes: bool,
}

/// 요청 하나에 답한다
pub fn respond(
    token: &str,
    approver: &dyn Approver,
    method: &str,
    target: &str,
    body: &[u8],
) -> Reply {
    let path = target.split(['?', '#']).next().unwrap_or("");
    let Some(rest) = path.strip_prefix("/a/").and_then(|r| r.strip_prefix(token)) else {
        return text(404, crate::tr!("없는 주소예요."));
    };
    match (method, rest) {
        ("GET", "/") => Reply {
            status: 200,
            kind: "text/html; charset=utf-8",
            body: page().into_bytes(),
        },
        ("GET", "/list") => json(&approver.asking()),
        ("POST", "/answer") => {
            let Ok(a) = serde_json::from_slice::<AnswerIn>(body) else {
                return text(400, crate::tr!("답을 읽지 못했어요."));
            };
            // 지금 확인을 기다리는 대화의, 화면에 보인 그 계획에만 답한다(번호 비교는 answer 가 잠금 안에서)
            json(&serde_json::json!({ "ok": approver.answer(&a.id, a.seq, a.yes) }))
        }
        ("GET", "") => text(404, crate::tr!("없는 주소예요.")),
        ("GET", _) => text(404, crate::tr!("없는 주소예요.")),
        _ => text(405, crate::tr!("할 수 없는 요청이에요.")),
    }
}

async fn handle(mut sock: TcpStream, token: String, approver: Arc<dyn Approver>) {
    let mut buf = vec![0u8; MAX_HEAD + MAX_BODY];
    let mut n = 0;
    let mut end = None;
    loop {
        match tokio::time::timeout(Duration::from_secs(10), sock.read(&mut buf[n..])).await {
            Ok(Ok(0)) | Err(_) | Ok(Err(_)) => return,
            Ok(Ok(k)) => n += k,
        }
        if end.is_none() {
            end = buf[..n]
                .windows(4)
                .position(|w| w == b"\r\n\r\n")
                .map(|p| p + 4);
            if end.is_none() && n >= MAX_HEAD {
                return;
            }
        }
        if let Some(e) = end {
            let head = String::from_utf8_lossy(&buf[..e]).to_lowercase();
            let len: usize = head
                .lines()
                .find_map(|l| l.strip_prefix("content-length:"))
                .and_then(|v| v.trim().parse().ok())
                .unwrap_or(0);
            if len > MAX_BODY {
                let _ = write(&mut sock, &text(413, crate::tr!("너무 커요."))).await;
                return;
            }
            if n >= e + len {
                let head = String::from_utf8_lossy(&buf[..e]).to_string();
                let line = head.lines().next().unwrap_or("");
                let mut parts = line.split(' ');
                let method = parts.next().unwrap_or("");
                let target = parts.next().unwrap_or("");
                let reply = respond(&token, approver.as_ref(), method, target, &buf[e..e + len]);
                let _ = write(&mut sock, &reply).await;
                return;
            }
        }
        if n == buf.len() {
            return;
        }
    }
}

async fn write(sock: &mut TcpStream, r: &Reply) -> std::io::Result<()> {
    let reason = match r.status {
        200 => "OK",
        400 => "Bad Request",
        404 => "Not Found",
        405 => "Method Not Allowed",
        413 => "Payload Too Large",
        _ => "Error",
    };
    let head = format!(
        "HTTP/1.1 {} {reason}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nX-Frame-Options: DENY\r\nContent-Security-Policy: default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; connect-src 'self'; frame-ancestors 'none'\r\n\r\n",
        r.status,
        r.kind,
        r.body.len()
    );
    sock.write_all(head.as_bytes()).await?;
    sock.write_all(&r.body).await?;
    sock.shutdown().await
}

/// 휴대폰 화면(지금 언어로). 틀(`PAGE`)의 `@@번호@@` 자리에 보이는 글을 끼운다
/// 휴대폰 화면에 끼울 글(지금 언어). `PAGE` 의 `@@번호@@` 자리와 순서가 같다
fn page_texts() -> [&'static str; 18] {
    use crate::tr;
    [
        tr!("Calcifer 확인"),
        tr!("확인해 주세요"),
        tr!("불러오는 중이에요."),
        tr!(
            "지울 파일, 명령 실행, 연결한 도구로 할 일은 여기서 허용하지 않아요. 필요하면 컴퓨터에서 골라 주세요. 같은 와이파이에서 이 주소를 아는 사람도 누를 수 있어요."
        ),
        tr!("시작했어요. 컴퓨터에서 진행을 볼 수 있어요."),
        tr!("그대로 두었어요."),
        tr!("이미 답했거나 끝난 요청이에요."),
        tr!("보내지 못했어요. 다시 눌러 주세요."),
        tr!("지금 확인을 기다리는 일이 없어요. 이 화면을 열어 두면 새 요청이 오면 바로 보여요."),
        tr!("'${i.folder}' 폴더의 파일을 바꿀게요."),
        tr!("지울 파일 ${i.deletes}개"),
        tr!("실행할 명령 ${i.runs}개"),
        tr!("는 하지 않고 시작해요."),
        tr!("1. 변경 시작"),
        tr!("2. 그대로 두기"),
        tr!(
            "컴퓨터와 연결이 끊겼어요. 같은 와이파이인지, 컴퓨터에서 '휴대폰으로 확인하기'가 켜져 있는지 봐 주세요."
        ),
        tr!("연결한 도구로 할 일 ${i.outs.length}개"),
        tr!("1. 파일만 바꾸고 시작"),
    ]
}

fn page() -> String {
    let mut html = PAGE.to_string();
    for (i, shown) in page_texts().iter().enumerate() {
        html = html.replace(&format!("@@{i}@@"), shown);
    }
    if crate::i18n::lang() == crate::i18n::Lang::En {
        html = html.replace("lang=\"ko\"", "lang=\"en\"");
    }
    html
}

/// 휴대폰 화면. 글은 모두 textContent 로 넣는다(계획 글은 AI 가 쓴 것이라 html 로 넣지 않음)
const PAGE: &str = r#"<!doctype html>
<html lang="ko"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>@@0@@</title>
<style>
:root{color-scheme:light dark;--bg:#fafaf8;--card:#fff;--line:#e4e4e0;--text:#1f1f1d;--sub:#6b6b66;--accent:#d9572b}
@media (prefers-color-scheme:dark){:root{--bg:#1c1c1a;--card:#262624;--line:#3a3a37;--text:#ededea;--sub:#a3a39e;--accent:#f0784a}}
body{margin:0;font:16px/1.5 -apple-system,system-ui,sans-serif;background:var(--bg);color:var(--text);word-break:keep-all}
main{max-width:560px;margin:0 auto;padding:16px}
h1{font-size:18px;margin:4px 0 12px}
.card{background:var(--card);border:1px solid var(--line);border-radius:12px;padding:14px;margin-bottom:12px}
.t{font-weight:600}.f,.note,.empty{color:var(--sub);font-size:14px}
.plan{white-space:pre-wrap;margin:8px 0;max-height:240px;overflow:auto}
.acts{display:flex;flex-direction:column;gap:8px;margin-top:10px}
button{font:inherit;padding:12px;border-radius:10px;border:1px solid var(--line);background:var(--card);color:var(--text)}
button.go{background:var(--accent);border-color:var(--accent);color:#fff;font-weight:600}
button:disabled{opacity:.5}
</style></head><body><main>
<h1>@@1@@</h1>
<div id="list"><p class="empty">@@2@@</p></div>
<p class="note">@@3@@</p>
</main><script>
const list=document.getElementById("list");let seen="";
function el(tag,cls,text){const e=document.createElement(tag);if(cls)e.className=cls;if(text!=null)e.textContent=text;return e}
async function answer(id,seq,yes,card){for(const b of card.querySelectorAll("button"))b.disabled=true;
 try{const r=await fetch("answer",{method:"POST",headers:{"Content-Type":"application/json"},body:JSON.stringify({id,seq,yes})});const j=await r.json();
 card.replaceChildren(el("p","f",j.ok?(yes?"@@4@@":"@@5@@"):"@@6@@"))}catch(e){card.append(el("p","f","@@7@@"));for(const b of card.querySelectorAll("button"))b.disabled=false}}
async function load(){try{const r=await fetch("list",{cache:"no-store"});const items=await r.json();
 const key=items.map(i=>i.id+":"+i.seq).join(",");if(key===seen)return;
 if(items.length>seen.split(",").filter(Boolean).length&&navigator.vibrate)navigator.vibrate(200);seen=key;
 document.title=items.length?`(${items.length}) @@0@@`:"@@0@@";list.replaceChildren();
 if(!items.length){list.append(el("p","empty","@@8@@"));return}
 for(const i of items){const c=el("div","card");c.append(el("div","t",i.title),el("div","f",`@@9@@`),el("div","plan",i.plan));
  for(const o of i.outs)c.append(el("div","f","- "+o));
  const less=i.deletes||i.runs||i.outs.length;if(less)c.append(el("div","f",[i.deletes?`@@10@@`:"",i.runs?`@@11@@`:"",i.outs.length?`@@16@@`:""].filter(Boolean).join(", ")+"@@12@@"));
  const a=el("div","acts");const go=el("button","go",less?"@@17@@":"@@13@@");const no=el("button","","@@14@@");
  go.onclick=()=>answer(i.id,i.seq,true,c);no.onclick=()=>answer(i.id,i.seq,false,c);a.append(go,no);c.append(a);list.append(c)}}
 catch(e){list.replaceChildren(el("p","empty","@@15@@"));seen=""}}
load();setInterval(load,3000);
</script></body></html>"#;

#[cfg(test)]
mod tests {
    #[test]
    fn english_page_fills_every_slot_safely() {
        // 사전 글은 html·JS 문자열 리터럴에 그대로 끼운다. 영어판에 자리가 남거나 리터럴을 깨는 글자가 없어야 한다(이슈 246)
        let ko = page();
        let en = crate::i18n::with_lang(crate::i18n::Lang::En, page);
        for p in [&ko, &en] {
            assert!(!p.contains("@@"), "채우지 않은 자리");
        }
        assert!(en.contains("lang=\"en\""));
        let texts = crate::i18n::with_lang(crate::i18n::Lang::En, page_texts);
        for t in texts {
            assert!(!t.contains(['"', '`', '\\', '<', '>']), "{t}");
        }
    }

    use super::*;
    use std::sync::Mutex as M;

    struct Fake {
        waiting: Vec<Asking>,
        answered: M<Vec<(String, bool)>>,
    }

    impl Approver for Fake {
        fn asking(&self) -> Vec<Asking> {
            self.waiting.clone()
        }
        fn answer(&self, id: &str, seq: u64, yes: bool) -> bool {
            if !self.waiting.iter().any(|x| x.id == id && x.seq == seq) {
                return false;
            }
            self.answered.lock().unwrap().push((id.into(), yes));
            true
        }
    }

    fn fake() -> Fake {
        Fake {
            waiting: vec![Asking {
                id: "c1".into(),
                title: "메뉴판".into(),
                folder: "카페".into(),
                plan: "<b>메뉴판</b>을 고칠게요".into(),
                deletes: 1,
                runs: 0,
                outs: vec![],
                seq: 4,
            }],
            answered: M::new(vec![]),
        }
    }

    #[test]
    fn answers_only_with_the_key_and_only_waiting_chats() {
        let f = fake();
        let t = "abc123";
        assert_eq!(
            respond(t, &f, "GET", "/a/wrong/", b"").status,
            404,
            "열쇠가 틀리면 없는 주소"
        );
        assert_eq!(
            respond(t, &f, "GET", "/a/abc/", b"").status,
            404,
            "열쇠 앞부분만으로는 안 됨"
        );
        let page = respond(t, &f, "GET", "/a/abc123/", b"");
        assert_eq!(page.status, 200);
        assert!(String::from_utf8_lossy(&page.body).contains("textContent"));
        let list = respond(t, &f, "GET", "/a/abc123/list", b"");
        let got: Vec<serde_json::Value> = serde_json::from_slice(&list.body).unwrap();
        assert_eq!(got[0]["id"], "c1");
        assert_eq!(respond(t, &f, "DELETE", "/a/abc123/list", b"").status, 405);
        assert_eq!(
            respond(t, &f, "POST", "/a/abc123/answer", b"not json").status,
            400
        );
        let other = respond(
            t,
            &f,
            "POST",
            "/a/abc123/answer",
            br#"{"id":"nope","seq":4,"yes":true}"#,
        );
        assert!(
            String::from_utf8_lossy(&other.body).contains("false"),
            "기다리지 않는 대화에는 답하지 않음"
        );
        let stale = respond(
            t,
            &f,
            "POST",
            "/a/abc123/answer",
            br#"{"id":"c1","seq":2,"yes":true}"#,
        );
        assert!(
            String::from_utf8_lossy(&stale.body).contains("false"),
            "화면에 보인 계획이 지금 기다리는 계획과 다르면 답하지 않음(이슈 418)"
        );
        let ok = respond(
            t,
            &f,
            "POST",
            "/a/abc123/answer",
            br#"{"id":"c1","seq":4,"yes":false}"#,
        );
        assert!(String::from_utf8_lossy(&ok.body).contains("true"));
        assert_eq!(*f.answered.lock().unwrap(), vec![("c1".to_string(), false)]);
    }

    #[tokio::test]
    async fn listens_only_while_on() {
        if local_ip().is_none() {
            return; // 네트워크가 없는 기계(시험 서버 일부)에서는 건너뛴다
        }
        let a = Approve::default();
        let link = a.start(Arc::new(fake())).await.unwrap();
        assert!(link.url.contains("/a/"));
        assert_eq!(
            a.start(Arc::new(fake())).await.unwrap(),
            link,
            "두 번 켜도 같은 주소"
        );
        let port: u16 = link
            .url
            .rsplit(':')
            .next()
            .unwrap()
            .split('/')
            .next()
            .unwrap()
            .parse()
            .unwrap();
        let path = link
            .url
            .split_once(&format!(":{port}"))
            .unwrap()
            .1
            .to_string();
        let mut s = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        let body = r#"{"id":"c1","seq":4,"yes":true}"#;
        s.write_all(format!("POST {path}answer HTTP/1.1\r\nHost: x\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}", body.len()).as_bytes()).await.unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).await.unwrap();
        assert!(out.starts_with("HTTP/1.1 200"), "{out}");
        assert!(out.contains("Content-Security-Policy"));
        a.stop();
        assert!(a.get().is_none());
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert!(
            TcpStream::connect(("127.0.0.1", port)).await.is_err(),
            "끄면 듣지 않음"
        );
    }
}
