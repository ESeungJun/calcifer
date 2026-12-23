use super::*;
use crate::run::Status;
use std::sync::Mutex as M;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

struct Fake {
    waiting: Vec<Asking>,
    answered: M<Vec<(String, bool)>>,
}

impl Approver for Fake {
    fn chats(&self) -> Vec<Chat> {
        vec![Chat {
            id: "c1".into(),
            title: "메뉴판".into(),
            folder: "카페".into(),
            status: Status::Waiting,
            stage: None,
            step: 0,
            steps: 0,
            updated: 1,
        }]
    }
    fn thread(&self, id: &str) -> Option<Thread> {
        (id == "c1").then(|| Thread {
            chat: self.chats().remove(0),
            lines: vec![],
            more: 0,
            ask: self.waiting.first().cloned(),
        })
    }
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
        answered: M::default(),
    }
}

fn base(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("calcifer-approve-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn request(method: &str, target: &str, key: Option<&str>, body: &str) -> Request {
    let auth = key.map_or(String::new(), |k| format!("\r\nAuthorization: Bearer {k}"));
    Request {
        head: format!("{method} {target} HTTP/1.1\r\nHost: x\r\nUser-Agent: iPhone{auth}"),
        body: body.as_bytes().to_vec(),
    }
}

/// 서버를 띄우지 않고 묶은 휴대폰 하나를 만든다
fn paired(base: &std::path::Path) -> (Mutex<State>, String) {
    let mut book = Book::default();
    let mut code = Some(Code::new(now()));
    let text = code.as_ref().unwrap().text.clone();
    let key = book
        .pair(base, &mut code, &text, "iPhone", "h", now())
        .unwrap();
    let st = State {
        base: base.to_path_buf(),
        book,
        code: None,
        on: None,
    };
    (Mutex::new(st), key)
}

/// 이슈 399 완료 기준: 묶지 않은 기기는 아무것도 못 본다
#[test]
fn unpaired_devices_are_refused() {
    let dir = base("refused");
    let (state, key) = paired(&dir);
    let f = fake();
    let secret = ["메뉴판", "카페", "c1"];
    let wrong = "0".repeat(64);
    for k in [None, Some(""), Some(wrong.as_str()), Some(&key[..63])] {
        for (m, t, b) in [
            ("GET", "/chats", ""),
            ("GET", "/chat?id=c1", ""),
            ("GET", "/nope", ""),
            ("POST", "/answer", r#"{"id":"c1","seq":4,"yes":true}"#),
        ] {
            let r = respond(&state, &f, &request(m, t, k, b));
            assert_eq!(r.status, 401, "{m} {t} {k:?}");
            let body = String::from_utf8(r.bytes()).unwrap();
            assert!(secret.iter().all(|s| !body.contains(s)), "{body}");
        }
    }
    // 열쇠 없이 받는 화면에는 대화가 없다
    let page = respond(&state, &f, &request("GET", "/", None, ""));
    assert_eq!(page.status, 200);
    let body = String::from_utf8(page.bytes()).unwrap();
    assert!(!body.contains("메뉴판") && !body.contains("카페"));
    assert!(f.answered.lock().unwrap().is_empty());
    // 끊으면 같은 열쇠도 바로 거절
    let id = state.lock().unwrap().book.devices[0].id.clone();
    assert_eq!(
        respond(&state, &f, &request("GET", "/chats", Some(&key), "")).status,
        200
    );
    state.lock().unwrap().book.forget(&dir, &id).unwrap();
    assert_eq!(
        respond(&state, &f, &request("GET", "/chats", Some(&key), "")).status,
        401
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_paired_phone_reads_and_answers() {
    let dir = base("answers");
    let (state, key) = paired(&dir);
    let f = fake();
    let ask = |m: &str, t: &str, b: &str| respond(&state, &f, &request(m, t, Some(&key), b));
    let list: Vec<serde_json::Value> =
        serde_json::from_slice(&ask("GET", "/chats", "").bytes()).unwrap();
    assert_eq!(list[0]["status"], "waiting");
    let t: serde_json::Value =
        serde_json::from_slice(&ask("GET", "/chat?id=c1", "").bytes()).unwrap();
    assert_eq!(t["ask"]["seq"], 4);
    assert_eq!(ask("GET", "/chat?id=c2", "").status, 404);
    assert_eq!(ask("DELETE", "/chats", "").status, 405);
    assert_eq!(ask("POST", "/answer", "not json").status, 400);
    let said = |b: &str| String::from_utf8(ask("POST", "/answer", b).bytes()).unwrap();
    assert!(
        said(r#"{"id":"nope","seq":4,"yes":true}"#).contains("false"),
        "기다리지 않는 대화에는 답하지 않음"
    );
    assert!(
        said(r#"{"id":"c1","seq":2,"yes":true}"#).contains("false"),
        "화면에 보인 계획이 지금 기다리는 계획과 다르면 답하지 않음(이슈 418)"
    );
    assert!(said(r#"{"id":"c1","seq":4,"yes":false}"#).contains("true"));
    assert_eq!(*f.answered.lock().unwrap(), vec![("c1".to_string(), false)]);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn page_runs_only_its_own_script_in_both_languages() {
    let ko = page_html("n1");
    let en = crate::i18n::with_lang(crate::i18n::Lang::En, || page_html("n1"));
    for p in [&ko, &en] {
        assert!(!p.contains("@@"), "채우지 않은 자리");
        assert_eq!(p.matches("<script").count(), 1);
        assert_eq!(p.matches("</script").count(), 1);
    }
    assert!(en.contains("lang=\"en\"") && ko.contains("lang=\"ko\""));
    // 화면이 읽는 글 이름이 모두 있어야 한다(없으면 undefined 가 보인다)
    let texts = page_texts();
    let used: std::collections::BTreeSet<&str> = PAGE
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '.' || c == '_'))
        .filter_map(|w| w.strip_prefix("T."))
        .map(|w| w.split('.').next().unwrap())
        .collect();
    let have: std::collections::BTreeSet<&str> = texts
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(used, have);
    let (a, b) = (page(), page());
    let csp = a.field("Content-Security-Policy").unwrap().to_string();
    assert!(csp.contains("script-src 'nonce-") && !csp.contains("script-src 'unsafe"));
    assert_ne!(
        Some(csp.as_str()),
        b.field("Content-Security-Policy"),
        "응답마다 다른 번호"
    );
}

#[test]
fn qr_draws_the_address() {
    let (n, path) = qr("http://192.168.0.12:52411/#0c9e7d55a1b84f7b9a2e6d3c1f0b8a47").unwrap();
    assert!((25..60).contains(&n));
    assert!(path.starts_with("M0 0h1v1h-1z"), "왼쪽 위 자리 표시");
}

async fn http(port: u16, text: String) -> String {
    let mut s = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
    s.write_all(text.as_bytes()).await.unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).await.unwrap();
    out
}

fn port_of(v: &View) -> u16 {
    v.url
        .as_ref()
        .unwrap()
        .trim_end_matches('/')
        .rsplit(':')
        .next()
        .unwrap()
        .parse()
        .unwrap()
}

/// 실제 소켓으로: 켜기 → 묶기 → 보기 → 끄기 → 다시 켜도 같은 주소로 묶여 있음
#[tokio::test]
async fn pairs_over_the_network_and_stays_paired() {
    if local_ip().is_none() {
        return; // 네트워크가 없는 기계(시험 서버 일부)에서는 건너뛴다
    }
    let dir = base("net");
    let a = Approve::new(dir.clone());
    assert_eq!(a.new_code().pair, None, "꺼져 있으면 코드를 만들지 않음");
    let v = a.start(Arc::new(fake())).await.unwrap();
    assert_eq!(
        a.start(Arc::new(fake())).await.unwrap().url,
        v.url,
        "두 번 켜도 같은 주소"
    );
    let port = port_of(&v);
    let code = v.pair.unwrap().url.split_once('#').unwrap().1.to_string();
    let body = format!(r#"{{"code":"{code}"}}"#);
    let post = format!(
        "POST /pair HTTP/1.1\r\nHost: x\r\nUser-Agent: Android\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
    let out = http(port, post.clone()).await;
    assert!(out.starts_with("HTTP/1.1 200"), "{out}");
    let key = out.split("\"key\":\"").nth(1).unwrap()[..64].to_string();
    assert!(
        http(port, post).await.starts_with("HTTP/1.1 403"),
        "코드는 한 번만"
    );
    let get = format!("GET /chats HTTP/1.1\r\nHost: x\r\nAuthorization: Bearer {key}\r\n\r\n");
    assert!(http(port, get.clone()).await.contains("메뉴판"));
    assert!(
        http(port, "GET /chats HTTP/1.1\r\nHost: x\r\n\r\n".into())
            .await
            .starts_with("HTTP/1.1 401")
    );
    assert_eq!(a.view().pair, None, "묶고 나면 코드가 사라짐");
    a.stop();
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    assert!(TcpStream::connect(("127.0.0.1", port)).await.is_err());
    // 앱을 다시 켠 것처럼
    let again = Approve::new(dir.clone());
    assert_eq!(again.view().phones.len(), 1);
    let v = again.start(Arc::new(fake())).await.unwrap();
    assert_eq!(port_of(&v), port, "같은 포트를 다시 씀");
    assert_eq!(v.pair, None, "묶인 휴대폰이 있으면 코드를 먼저 내놓지 않음");
    assert!(http(port, get).await.contains("메뉴판"));
    again.stop();
    std::fs::remove_dir_all(&dir).ok();
}
