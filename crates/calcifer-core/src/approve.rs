//! 휴대폰에서 보기(이슈 156·399): 같은 와이파이의 휴대폰 브라우저에서 대화 목록·상태·답을 보고, 확인을 기다리는
//! 변경 계획에 '변경 시작'·'그대로 두기'를 고른다.
//!
//! - 사용자가 켠 동안에만, 폴더 보여 주기(lan)와 다른 포트에서 듣는다.
//! - 묶은 휴대폰만 본다. 한 번 쓰는 QR 로 휴대폰마다 다른 비밀값을 건네고, 휴대폰은 요청마다 그 값으로 서명한다
//!   ([`devices`]). 서명 없이 받을 수 있는 것은 대화가 들어 있지 않은 빈 화면뿐이다.
//! - 쿠키를 쓰지 않는다. 쿠키는 포트를 가리지 않아서, 같은 컴퓨터의 다른 포트에 뜬 서버(AI 가 만든 페이지·개발 서버)에도
//!   넘어가고 그 페이지가 대신 부를 수도 있다.
//! - 휴대폰에서는 지우기·명령 허락을 주지 않는다. '변경 시작'은 파일 바꾸기만 허락한다(컴퓨터에서와 같은 기본값).
//! - HTTP(암호화 없음)라 같은 와이파이에서 오가는 내용을 엿보거나, 작정하면 휴대폰이 받는 화면을 바꿔치기할 수 있다.
//!   그래서 모르는 사람과 함께 쓰는 와이파이에서는 켜지 말라고 화면에 알린다.

mod chats;
mod devices;

pub use chats::{Chat, Line, Thread};
pub use devices::Shown;

use crate::lan::local_ip;
use crate::net_serve::{self, Reply, Request, Rules};
use devices::{Admit, Book, Code, PairError, Run, Signed};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tokio::net::TcpListener;
use tokio::sync::Notify;

const MAX_BODY: usize = 1024;
/// 확인을 기다리는 대화 하나
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Asking {
    pub id: String,
    /// 휴대폰에서는 허락하지 않아 보이기만 하는 것: 지울 파일, 돌릴 명령, 연결한 도구로 할 일(이슈 452)
    pub deletes: Vec<String>,
    pub runs: Vec<String>,
    pub outs: Vec<String>,
    /// 이번 변경을 되돌릴 수 없으면 그 이유(되돌릴 수 있으면 빈 글)
    pub note: String,
    /// 어느 확인인지(확인을 기다리기 시작할 때마다 새로 매기는 번호). 답은 이 번호가 지금 기다리는 확인과 같을 때만 받는다
    /// (이슈 418: 휴대폰이 옛 계획을 보이는 동안 같은 대화가 새 계획으로 바뀌면, 보지 않은 계획을 승인할 수 있었다)
    pub seq: u64,
}

/// 대화를 보여 주고 답을 받는 쪽(Calcifer)
pub trait Approver: Send + Sync {
    fn chats(&self) -> Vec<Chat>;
    fn thread(&self, id: &str) -> Option<Thread>;
    /// 답. `seq` 가 지금 기다리는 확인의 번호와 같을 때만 넘긴다. 지우기·명령은 허락하지 않는다
    fn answer(&self, id: &str, seq: u64, yes: bool) -> bool;
}

pub(crate) fn chats_of(core: &crate::run::Calcifer) -> Vec<Chat> {
    chats::list(core)
}

pub(crate) fn thread_of(core: &crate::run::Calcifer, id: &str) -> Option<Thread> {
    chats::thread(core, id)
}

/// 설정 화면에 보일 상태
#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct View {
    pub on: bool,
    /// 켜 둔 주소(코드 없음). 이미 묶은 휴대폰이 여는 주소
    pub url: Option<String>,
    /// 묶기 코드가 살아 있을 때만
    pub pair: Option<Pair>,
    pub phones: Vec<Shown>,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Pair {
    /// 코드가 붙은 주소. 코드는 `#` 뒤에 있어 요청·기록에 실리지 않는다
    pub url: String,
    /// 남은 초
    pub left: i64,
    /// QR 한 변의 칸 수와, 어두운 칸을 그린 SVG path
    pub size: i32,
    pub path: String,
}

struct State {
    base: PathBuf,
    book: Book,
    code: Option<Code>,
    /// 듣고 있는 포트와 멈추는 신호
    on: Option<(u16, Arc<Notify>)>,
    run: Run,
}

impl State {
    /// 지금 주소(`IP:포트`). 와이파이가 바뀌면 이것도 바뀐다
    fn host(&self) -> Option<String> {
        let (port, _) = self.on.as_ref()?;
        Some(format!("{}:{port}", local_ip()?))
    }
}

/// 켜 둔 서버와 묶은 휴대폰
#[derive(Clone)]
pub struct Approve {
    state: Arc<Mutex<State>>,
    /// 켜기는 한 번에 하나만
    opening: Arc<tokio::sync::Mutex<()>>,
}

fn now() -> i64 {
    crate::messenger::now()
}

impl Approve {
    /// `base` 는 앱 자료 폴더(묶은 휴대폰을 적는 곳)
    pub fn new(base: PathBuf) -> Approve {
        Approve {
            state: Arc::new(Mutex::new(State {
                book: Book::open(&base),
                base,
                code: None,
                on: None,
                run: Run::new(),
            })),
            opening: Arc::default(),
        }
    }

    /// 켜져 있고 묶은 휴대폰이 있는지
    pub fn has_phone(&self) -> bool {
        let st = self.state.lock().unwrap();
        st.on.is_some() && !st.book.devices.is_empty()
    }

    pub fn view(&self) -> View {
        let st = self.state.lock().unwrap();
        let host = st.host();
        View {
            on: st.on.is_some(),
            url: host.as_ref().map(|h| format!("http://{h}/")),
            pair: host.as_ref().and_then(|h| {
                let code = st.code.as_ref().filter(|c| now() <= c.until)?;
                let url = format!("http://{h}/#{}", code.text);
                let (size, path) = qr(&url)?;
                Some(Pair {
                    left: code.until - now(),
                    url,
                    size,
                    path,
                })
            }),
            // 꺼져 있으면 주소를 모르니 '다시 묶기'를 말하지 않는다
            phones: match &host {
                Some(h) => st.book.shown(h),
                None => {
                    let mut all = st.book.shown("");
                    all.iter_mut().for_each(|p| p.moved = false);
                    all
                }
            },
        }
    }

    /// 켠다(이미 켰으면 그대로). 이 주소로 묶은 휴대폰이 하나도 없으면 묶기 코드도 함께 만든다
    pub async fn start(&self, approver: Arc<dyn Approver>) -> Result<View, String> {
        // 동시에 두 번 켜면 먼저 뜬 서버를 끌 길이 없어진다(보안 리뷰)
        let _opening = self.opening.lock().await;
        if self.view().on {
            return Ok(self.view());
        }
        if local_ip().is_none() {
            return Err(crate::tr!("와이파이나 유선 네트워크에 연결돼 있지 않아요.").into());
        }
        // 지난번 포트를 먼저 잡아야 묶어 둔 휴대폰이 같은 주소로 다시 들어온다
        let last = self.state.lock().unwrap().book.port;
        let listener = match last {
            Some(p) => TcpListener::bind(("0.0.0.0", p)).await.ok(),
            None => None,
        };
        let listener = match listener {
            Some(l) => l,
            None => TcpListener::bind("0.0.0.0:0")
                .await
                .map_err(|e| crate::tr!("주소를 열지 못했어요: {e}", e = e))?,
        };
        let port = listener.local_addr().map_err(|e| e.to_string())?.port();
        let stop = Arc::new(Notify::new());
        {
            let mut st = self.state.lock().unwrap();
            // 적은 다음에만 바꾼다. 먼저 바꾸면 저장하지 못한 채 다음 켜기가 되는 것처럼 보인다(코드 리뷰)
            let mut next = st.book.clone();
            next.sweep(now());
            next.port = Some(port);
            if next.port != st.book.port || next.devices.len() != st.book.devices.len() {
                next.save(&st.base)?;
                st.book = next;
            }
            st.run = Run::new();
            st.on = Some((port, Arc::clone(&stop)));
            let host = st.host().unwrap_or_default();
            if st.book.shown(&host).iter().all(|p| p.moved) {
                st.code = Some(Code::new(now()));
            }
        }
        tokio::spawn(serve(listener, Arc::clone(&self.state), approver, stop));
        Ok(self.view())
    }

    pub fn stop(&self) {
        let mut st = self.state.lock().unwrap();
        if let Some((_, n)) = st.on.take() {
            n.notify_one();
        }
        st.code = None;
    }

    /// 휴대폰을 더 묶을 새 코드(`on`), 또는 띄운 코드 거두기. 앞의 코드는 못 쓰게 된다
    pub fn code(&self, on: bool) -> View {
        {
            let mut st = self.state.lock().unwrap();
            st.code = (on && st.on.is_some()).then(|| Code::new(now()));
        }
        self.view()
    }

    /// 휴대폰 하나를 끊는다. 다음 요청부터 바로 거절한다
    pub fn forget(&self, id: &str) -> Result<View, String> {
        {
            let mut st = self.state.lock().unwrap();
            let base = st.base.clone();
            st.book.forget(&base, id)?;
        }
        Ok(self.view())
    }
}

/// 주소를 QR 로. (한 변의 칸 수, 어두운 칸들의 SVG path)
fn qr(text: &str) -> Option<(i32, String)> {
    let code = qrcodegen::QrCode::encode_text(text, qrcodegen::QrCodeEcc::Medium).ok()?;
    let n = code.size();
    let mut path = String::new();
    for y in 0..n {
        for x in (0..n).filter(|x| code.get_module(*x, y)) {
            path.push_str(&format!("M{x} {y}h1v1h-1z"));
        }
    }
    Some((n, path))
}

async fn serve(
    listener: TcpListener,
    state: Arc<Mutex<State>>,
    approver: Arc<dyn Approver>,
    stop: Arc<Notify>,
) {
    let rules = Rules {
        max_body: MAX_BODY,
        stall: net_serve::STALL,
        always: &[
            ("Referrer-Policy", "no-referrer"),
            ("X-Frame-Options", "DENY"),
        ],
    };
    net_serve::run(listener, stop, rules, move |r| {
        respond(&state, approver.as_ref(), r)
    })
    .await;
}

fn json(status: u16, v: &impl Serialize) -> Reply {
    Reply::new(
        status,
        "application/json",
        serde_json::to_vec(v).unwrap_or_default(),
    )
}

#[derive(Deserialize)]
struct AnswerIn {
    id: String,
    seq: u64,
    yes: bool,
}

/// 요청의 서명(`X-Calcifer: <번호>.<hex>`)
fn signed(r: &Request) -> Option<Signed<'_>> {
    let (n, mac) = r.field("x-calcifer")?.split_once('.')?;
    let (method, target) = r.line();
    Some(Signed {
        n: n.parse().ok()?,
        mac,
        method,
        target,
        body: &r.body,
        host: &r.to,
    })
}

/// 요청 하나에 답한다
fn respond(state: &Mutex<State>, approver: &dyn Approver, r: &Request) -> Reply {
    let (method, target) = r.line();
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    // 끈 뒤에 남은 연결로 온 요청
    if state.lock().unwrap().on.is_none() {
        return Reply::text(503, crate::tr!("꺼져 있어요."));
    }
    // 묶지 않은 기기가 부를 수 있는 것은 이 둘뿐: 빈 화면과 묶기
    match (method, path) {
        ("GET", "/") => return page(&state.lock().unwrap().run.id),
        ("POST", "/pair") => return pair(state, r),
        _ => {}
    }
    {
        let mut st = state.lock().unwrap();
        let State {
            base, book, run, ..
        } = &mut *st;
        let admit = signed(r).map_or(Admit::No, |s| book.admit(base, &s, run, now()));
        // `run` 은 비밀이 아니다. 서버가 다시 켜진 뒤 열려 있던 화면이 새 값으로 다시 서명하게 알려 준다
        match admit {
            Admit::Yes => {}
            Admit::No => return json(401, &serde_json::json!({ "run": run.id })),
            Admit::Used(last) => return json(409, &serde_json::json!({ "last": last })),
        }
    }
    match (method, path) {
        ("GET", "/chats") => json(200, &approver.chats()),
        ("GET", "/chat") => match query.strip_prefix("id=").and_then(|id| approver.thread(id)) {
            Some(t) => json(200, &t),
            None => Reply::text(404, crate::tr!("없는 대화예요.")),
        },
        // 같은 휴대폰이 새 코드로 다시 묶은 뒤 옛 줄을 스스로 지운다
        ("POST", "/leave") => {
            let mut st = state.lock().unwrap();
            let base = st.base.clone();
            let id = signed(r).and_then(|s| st.book.who(&s, &st.run));
            let ok = id.is_some_and(|id| st.book.forget(&base, &id).is_ok());
            json(200, &serde_json::json!({ "ok": ok }))
        }
        ("POST", "/answer") => {
            let Ok(a) = serde_json::from_slice::<AnswerIn>(&r.body) else {
                return Reply::text(400, crate::tr!("답을 읽지 못했어요."));
            };
            // 지금 확인을 기다리는 대화의, 화면에 보인 그 계획에만 답한다(번호 비교는 answer 가 잠금 안에서)
            json(
                200,
                &serde_json::json!({ "ok": approver.answer(&a.id, a.seq, a.yes) }),
            )
        }
        ("GET", _) => Reply::text(404, crate::tr!("없는 주소예요.")),
        _ => Reply::text(405, crate::tr!("할 수 없는 요청이에요.")),
    }
}

fn pair(state: &Mutex<State>, r: &Request) -> Reply {
    let mut st = state.lock().unwrap();
    let agent = r.field("user-agent").unwrap_or("");
    let State {
        base,
        book,
        code,
        run,
        ..
    } = &mut *st;
    let got = signed(r).map_or(Err(PairError::Code), |s| {
        book.pair(base, code, &s, run, agent, now())
    });
    match got {
        Ok(()) => json(200, &serde_json::json!({ "ok": true })),
        Err(PairError::Code) => Reply::text(
            403,
            crate::tr!(
                "코드가 지났거나 이미 썼어요. 컴퓨터에서 '휴대폰 추가'를 누르고 다시 찍어 주세요."
            ),
        ),
        Err(PairError::Full) => Reply::text(
            409,
            crate::tr!("묶을 수 있는 휴대폰이 꽉 찼어요. 컴퓨터에서 하나를 끊어 주세요."),
        ),
        Err(PairError::Save(e)) => Reply::text(500, &e),
    }
}

/// 휴대폰 화면에 쓰는 글(지금 언어). `page.html` 이 `T.<이름>` 으로 읽는다
fn page_texts() -> serde_json::Value {
    use crate::tr;
    let texts = [
        ("loading", tr!("불러오는 중이에요.")),
        ("pairTitle", tr!("휴대폰을 묶어 주세요")),
        (
            "pairHow",
            tr!(
                "컴퓨터의 Calcifer 에서 설정, 모바일 연동을 열고 QR 코드를 이 휴대폰의 카메라로 찍어 주세요."
            ),
        ),
        ("cutTitle", tr!("이 휴대폰의 연결이 끊겼어요")),
        (
            "cutHow",
            tr!("다시 보려면 컴퓨터에서 '휴대폰 추가'를 누르고 QR 코드를 찍어 주세요."),
        ),
        ("pairFailed", tr!("묶지 못했어요")),
        (
            "noStore",
            tr!("개인 정보 보호 창에서는 연결을 기억하지 못해요. 보통 창에서 열어 주세요."),
        ),
        (
            "offline",
            tr!("컴퓨터와 연결이 끊겼어요. 컴퓨터가 켜져 있고 같은 와이파이인지 봐 주세요."),
        ),
        ("noPc", tr!("컴퓨터에 연결하지 못했어요")),
        (
            "noPcHow",
            tr!(
                "컴퓨터가 켜져 있고 같은 와이파이인지 봐 주세요. 그래도 안 되면 컴퓨터에서 설정, 모바일 연동을 열어 주세요."
            ),
        ),
        (
            "tip",
            tr!("다음에도 보려면 이 페이지를 즐겨찾기에 넣어 주세요."),
        ),
        ("chats", tr!("대화 목록")),
        (
            "empty",
            tr!("아직 대화가 없어요. 컴퓨터에서 시작하면 여기에 보여요."),
        ),
        ("older", tr!("더 오래된 대화는 컴퓨터에서 볼 수 있어요.")),
        ("back", tr!("뒤로")),
        ("ask", tr!("확인해 주세요")),
        ("running", tr!("진행 중")),
        ("queued", tr!("순서를 기다려요")),
        ("unread", tr!("새 답")),
        ("failed", tr!("실패")),
        ("now", tr!("방금")),
        ("minutes", tr!("{n}분 전")),
        ("hours", tr!("{n}시간 전")),
        ("days", tr!("{n}일 전")),
        ("mine", tr!("내 요청")),
        ("answer", tr!("답")),
        ("plan", tr!("변경 계획")),
        ("error", tr!("끝내지 못했어요")),
        ("earlier", tr!("앞의 글은 컴퓨터에서 볼 수 있어요.")),
        (
            "limit",
            tr!("사용량 한도에 닿아 멈췄어요. 자세한 것은 컴퓨터에서 봐 주세요."),
        ),
        ("working", tr!("일하고 있어요")),
        ("more", tr!("외 {n}개")),
        ("gone", tr!("이 대화는 지금 볼 수 없어요.")),
        (
            "notHere",
            tr!("여기서 시작하면 아래 일은 하지 않아요. 함께 하려면 컴퓨터에서 답해 주세요."),
        ),
        ("deletes", tr!("지울 파일: {names}")),
        ("runs", tr!("실행할 명령: {names}")),
        ("undo", tr!("끝난 뒤 컴퓨터에서 되돌릴 수 있어요.")),
        ("go", tr!("변경 시작")),
        ("goFiles", tr!("파일만 바꾸고 시작")),
        ("keep", tr!("그대로 두기")),
        ("started", tr!("시작했어요.")),
        ("startedFiles", tr!("시작했어요. 파일만 바꿔요.")),
        ("kept", tr!("그대로 두었어요.")),
        ("stale", tr!("컴퓨터에서 이미 답했거나 계획이 바뀌었어요.")),
        ("notSent", tr!("보내지 못했어요. 다시 눌러 주세요.")),
    ];
    let mut all: serde_json::Map<_, _> = texts
        .into_iter()
        .map(|(k, v)| (k.to_string(), v.into()))
        .collect();
    all.insert("max".into(), chats::CHATS.into());
    all.into()
}

/// 휴대폰 화면. 대화는 들어 있지 않다. 스크립트는 이 응답에만 맞는 번호(nonce)가 붙은 것만 돈다
fn page(run: &str) -> Reply {
    let nonce = uuid::Uuid::new_v4().simple().to_string();
    let csp = format!(
        "default-src 'none'; script-src 'nonce-{nonce}'; style-src 'unsafe-inline'; connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'"
    );
    Reply::new(200, "text/html; charset=utf-8", page_html(&nonce, run))
        .with("Content-Security-Policy", csp)
}

fn page_html(nonce: &str, run: &str) -> String {
    // 스크립트 안에 그대로 들어가므로 태그를 닫지 못하게 `<` 를 바꿔 둔다
    let texts = page_texts().to_string().replace('<', "\\u003c");
    let mut html = PAGE
        .replace("@@nonce@@", nonce)
        .replace("@@run@@", run)
        .replace("@@tokens@@", TOKENS)
        .replace("@@texts@@", &texts);
    if crate::i18n::lang() == crate::i18n::Lang::En {
        html = html.replace("lang=\"ko\"", "lang=\"en\"");
    }
    html
}

const PAGE: &str = include_str!("approve/page.html");
/// 색은 앱과 같은 토큰을 쓴다(어두운 값은 휴대폰 설정을 따라감)
const TOKENS: &str = include_str!("../../../ui/src/tokens.css");

#[cfg(test)]
mod tests {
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
                more: false,
                ask: self.waiting.first().cloned(),
            })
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
                deletes: vec!["옛메뉴.html".into()],
                runs: vec![],
                outs: vec![],
                note: String::new(),
                seq: 4,
            }],
            answered: M::default(),
        }
    }

    fn base(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("calcifer-approve-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// 휴대폰이 보내는 요청. 번호는 부를 때마다 커진다
    fn request(method: &str, target: &str, by: Option<(&str, &str)>, body: &str) -> Request {
        use std::sync::atomic::{AtomicU64, Ordering};
        static N: AtomicU64 = AtomicU64::new(1);
        let n = N.fetch_add(1, Ordering::Relaxed);
        let mark = by.map_or(String::new(), |(secret, run)| {
            let mac = devices::sign(secret, run, n, method, target, body);
            format!("\r\nX-Calcifer: {n}.{mac}")
        });
        Request {
            head: format!("{method} {target} HTTP/1.1\r\nHost: x\r\nUser-Agent: iPhone{mark}"),
            body: body.as_bytes().to_vec(),
            to: "h".into(),
        }
    }

    /// 서버를 띄우지 않고 묶은 휴대폰 하나를 만든다. (상태, 비밀값, run)
    fn paired(base: &std::path::Path) -> (Mutex<State>, String, String) {
        let (mut book, run) = (Book::default(), Run::new());
        let mut code = Some(Code::new(now()));
        let text = code.as_ref().unwrap().text.clone();
        let (body, secret) = devices::salted(&text);
        let r = request("POST", "/pair", Some((&text, &run.id)), &body);
        book.pair(base, &mut code, &signed(&r).unwrap(), &run, "iPhone", now())
            .unwrap();
        let id = run.id.clone();
        let st = State {
            base: base.to_path_buf(),
            book,
            code: None,
            on: Some((1, Arc::default())),
            run,
        };
        (Mutex::new(st), secret, id)
    }

    /// 이슈 399 완료 기준: 묶지 않은 기기는 아무것도 못 본다
    #[test]
    fn unpaired_devices_are_refused() {
        let dir = base("refused");
        let (state, secret, run) = paired(&dir);
        let f = fake();
        // 거절 응답에는 이번에 켠 번호(run)만 있다. run 은 무작위라 "c1" 같은 짧은 글자가 우연히 들 수 있어 통째로 비교한다
        let refused = serde_json::json!({ "run": run }).to_string();
        let wrong = "0".repeat(32);
        for k in [
            None,
            Some(("", run.as_str())),
            Some((wrong.as_str(), run.as_str())),
            Some((&secret[..31], run.as_str())),
            Some((secret.as_str(), "옛 run")),
        ] {
            for (m, t, b) in [
                ("GET", "/chats", ""),
                ("GET", "/chat?id=c1", ""),
                ("GET", "/nope", ""),
                ("POST", "/leave", "{}"),
                ("POST", "/answer", r#"{"id":"c1","seq":4,"yes":true}"#),
            ] {
                let r = respond(&state, &f, &request(m, t, k, b));
                assert_eq!(r.status, 401, "{m} {t} {k:?}");
                let body = String::from_utf8(r.bytes()).unwrap();
                assert_eq!(body, refused, "{m} {t} {k:?}");
            }
        }
        // 서명 없이 받는 화면에는 대화가 없다
        let page = respond(&state, &f, &request("GET", "/", None, ""));
        assert_eq!(page.status, 200);
        let body = String::from_utf8(page.bytes()).unwrap();
        assert!(!body.contains("메뉴판") && !body.contains("카페"));
        assert!(f.answered.lock().unwrap().is_empty());
        // 끊으면 같은 휴대폰도 바로 거절
        let id = state.lock().unwrap().book.devices[0].id.clone();
        assert_eq!(
            respond(
                &state,
                &f,
                &request("GET", "/chats", Some((&secret, &run)), "")
            )
            .status,
            200
        );
        state.lock().unwrap().book.forget(&dir, &id).unwrap();
        assert_eq!(
            respond(
                &state,
                &f,
                &request("GET", "/chats", Some((&secret, &run)), "")
            )
            .status,
            401
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_paired_phone_reads_and_answers() {
        let dir = base("answers");
        let (state, secret, run) = paired(&dir);
        let f = fake();
        let ask = |m: &str, t: &str, b: &str| {
            respond(&state, &f, &request(m, t, Some((&secret, &run)), b))
        };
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
        // 다시 묶은 휴대폰은 옛 줄을 스스로 끊는다
        assert_eq!(ask("POST", "/leave", "{}").status, 200);
        assert!(state.lock().unwrap().book.devices.is_empty());
        assert_eq!(ask("GET", "/chats", "").status, 401);
        // 끈 뒤에 남은 연결로 온 요청에는 아무것도 주지 않는다
        state.lock().unwrap().on = None;
        assert_eq!(
            respond(&state, &f, &request("GET", "/", None, "")).status,
            503
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn page_runs_only_its_own_script_in_both_languages() {
        let ko = page_html("n1", "r1");
        let en = crate::i18n::with_lang(crate::i18n::Lang::En, || page_html("n1", "r1"));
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
        let (a, b) = (page("r"), page("r"));
        let csp = a.field("Content-Security-Policy").unwrap().to_string();
        assert!(csp.contains("script-src 'nonce-") && !csp.contains("script-src 'unsafe"));
        assert_ne!(
            Some(csp.as_str()),
            b.field("Content-Security-Policy"),
            "응답마다 다른 번호"
        );
    }

    /// 묶은 휴대폰 파일을 읽지 못하면 몇 번을 눌러도 켜지지 않는다(켜진 척하고 묶기만 실패하지 않게, 코드 리뷰)
    #[cfg(unix)]
    #[tokio::test]
    async fn unreadable_book_never_half_starts() {
        use std::os::unix::fs::PermissionsExt;
        if local_ip().is_none() {
            return;
        }
        let dir = base("unread");
        let file = dir.join("phones.json");
        std::fs::write(&file, "{}").unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o000)).unwrap();
        if std::fs::read(&file).is_ok() {
            return; // root 로 도는 시험 기계
        }
        let a = Approve::new(dir.clone());
        for _ in 0..2 {
            assert!(a.start(Arc::new(fake())).await.is_err());
            assert!(!a.view().on);
        }
        std::fs::remove_dir_all(&dir).ok();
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
        assert_eq!(a.code(true).pair, None, "꺼져 있으면 코드를 만들지 않음");
        let v = a.start(Arc::new(fake())).await.unwrap();
        assert_eq!(
            a.start(Arc::new(fake())).await.unwrap().url,
            v.url,
            "두 번 켜도 같은 주소"
        );
        let port = port_of(&v);
        let text = v.pair.unwrap().url.split_once('#').unwrap().1.to_string();
        let (body, secret) = devices::salted(&text);
        let run_of = |page: &str| page.split("let RUN=\"").nth(1).unwrap()[..32].to_string();
        let home = "GET / HTTP/1.1\r\nHost: x\r\n\r\n";
        let run = run_of(&http(port, home.into()).await);
        let raw = |r: Request| {
            let n = r.body.len();
            let body = String::from_utf8(r.body).unwrap();
            format!("{}\r\nContent-Length: {n}\r\n\r\n{body}", r.head)
        };
        let post = raw(request("POST", "/pair", Some((&text, &run)), &body));
        assert!(
            !post.contains(&secret) && !post.contains(&text),
            "비밀값은 네트워크로 나가지 않음"
        );
        let out = http(port, post.clone()).await;
        assert!(out.starts_with("HTTP/1.1 200"), "{out}");
        assert!(!out.contains(&secret));
        assert!(
            http(port, post).await.starts_with("HTTP/1.1 403"),
            "코드는 한 번만"
        );
        let get = raw(request("GET", "/chats", Some((&secret, &run)), ""));
        assert!(http(port, get.clone()).await.contains("메뉴판"));
        assert!(http(port, get.clone()).await.starts_with("HTTP/1.1 409"));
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
        // 이 시험은 127.0.0.1 로 묶었다. 안내하는 주소(와이파이)로 묶은 휴대폰이 있을 때도 본다
        let host_is = |h: String| again.state.lock().unwrap().book.devices[0].host = h;
        host_is(format!("{}:{port}", local_ip().unwrap()));
        let v = again.start(Arc::new(fake())).await.unwrap();
        host_is(format!("127.0.0.1:{port}"));
        assert_eq!(port_of(&v), port, "같은 포트를 다시 씀");
        assert_eq!(v.pair, None, "묶인 휴대폰이 있으면 코드를 먼저 내놓지 않음");
        assert!(
            http(port, get).await.starts_with("HTTP/1.1 401"),
            "다시 켜기 전에 엿본 요청은 안 됨"
        );
        let run = run_of(&http(port, home.into()).await);
        let get = raw(request("GET", "/chats", Some((&secret, &run)), ""));
        assert!(http(port, get).await.contains("메뉴판"));
        again.stop();
        std::fs::remove_dir_all(&dir).ok();
    }
}
