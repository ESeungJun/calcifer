//! 휴대폰에서 보기(이슈 156·399): 같은 와이파이의 휴대폰 브라우저에서 대화 목록·상태·답을 보고, 확인을 기다리는
//! 변경 계획에 '변경 시작'·'그대로 두기'를 고른다.
//!
//! - 사용자가 켠 동안에만, 폴더 보여 주기(lan)와 다른 포트에서 듣는다.
//! - 묶은 휴대폰만 본다. 한 번 쓰는 코드(QR)로 묶으면 휴대폰마다 다른 열쇠를 주고, 컴퓨터에는 해시만 둔다([`devices`]).
//!   열쇠 없이 받을 수 있는 것은 대화가 들어 있지 않은 빈 화면뿐이다.
//! - 열쇠는 쿠키가 아니라 `Authorization` 칸으로 받는다. 쿠키는 포트를 가리지 않아서, 같은 컴퓨터의 다른 포트에 뜬
//!   서버(AI 가 만든 페이지·개발 서버)에도 넘어가고 그 페이지가 대신 부를 수도 있다.
//! - 휴대폰에서는 지우기·명령 허락을 주지 않는다. '변경 시작'은 파일 바꾸기만 허락한다(컴퓨터에서와 같은 기본값).
//! - HTTP(암호화 없음)라 같은 와이파이에서 오가는 내용을 엿볼 수 있다. 화면에 그대로 알린다.

mod chats;
mod devices;

pub(crate) use chats::folder_label;
pub use chats::{Chat, Line, Thread};
pub use devices::Shown;

use crate::lan::local_ip;
use crate::net_serve::{self, Reply, Request, Rules};
use devices::{Book, Code, PairError};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tokio::net::TcpListener;
use tokio::sync::Notify;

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

/// 대화를 보여 주고 답을 받는 쪽(Calcifer)
pub trait Approver: Send + Sync {
    fn chats(&self) -> Vec<Chat>;
    fn thread(&self, id: &str) -> Option<Thread>;
    fn asking(&self) -> Vec<Asking>;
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
            })),
            opening: Arc::default(),
        }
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
            if st.book.port != Some(port) {
                st.book.port = Some(port);
                let base = st.base.clone();
                st.book.save(&base)?;
            }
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

    /// 휴대폰을 더 묶을 새 코드. 앞의 코드는 못 쓰게 된다
    pub fn new_code(&self) -> View {
        {
            let mut st = self.state.lock().unwrap();
            if st.on.is_some() {
                st.code = Some(Code::new(now()));
            }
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

#[derive(Deserialize)]
struct PairIn {
    code: String,
}

/// 요청 하나에 답한다
fn respond(state: &Mutex<State>, approver: &dyn Approver, r: &Request) -> Reply {
    let (method, target) = r.line();
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    // 묶지 않은 기기가 부를 수 있는 것은 이 둘뿐: 빈 화면과 묶기
    match (method, path) {
        ("GET", "/") => return page(),
        ("POST", "/pair") => return pair(state, r),
        _ => {}
    }
    let admitted = r
        .field("authorization")
        .and_then(|v| v.strip_prefix("Bearer "))
        .is_some_and(|key| {
            let mut st = state.lock().unwrap();
            let base = st.base.clone();
            st.book.admit(&base, key, now())
        });
    if !admitted {
        return Reply::text(401, crate::tr!("묶지 않은 기기예요."));
    }
    match (method, path) {
        ("GET", "/chats") => json(200, &approver.chats()),
        ("GET", "/chat") => match query.strip_prefix("id=").and_then(|id| approver.thread(id)) {
            Some(t) => json(200, &t),
            None => Reply::text(404, crate::tr!("없는 대화예요.")),
        },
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
    let Ok(given) = serde_json::from_slice::<PairIn>(&r.body) else {
        return Reply::text(400, crate::tr!("답을 읽지 못했어요."));
    };
    let mut st = state.lock().unwrap();
    // 휴대폰이 열쇠를 저장하는 자리는 연 주소다. 켜 둔 주소를 못 읽으면(와이파이가 막 끊김) 묶지 않는다
    let Some(host) = st.host() else {
        return Reply::text(
            503,
            crate::tr!("와이파이나 유선 네트워크에 연결돼 있지 않아요."),
        );
    };
    let agent = r.field("user-agent").unwrap_or("").to_string();
    let State {
        base, book, code, ..
    } = &mut *st;
    match book.pair(base, code, &given.code, &agent, &host, now()) {
        Ok(key) => json(200, &serde_json::json!({ "key": key })),
        Err(PairError::Code) => Reply::text(
            403,
            crate::tr!("코드가 지났거나 이미 썼어요. 컴퓨터에서 새 코드를 받아 주세요."),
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
    serde_json::json!({
        "loading": tr!("불러오는 중이에요."),
        "pairTitle": tr!("휴대폰을 묶어 주세요"),
        "pairHow": tr!("컴퓨터의 Calcifer 에서 설정, 모바일 연동을 열고 QR 코드를 이 휴대폰의 카메라로 찍어 주세요."),
        "cutTitle": tr!("이 휴대폰의 연결이 끊겼어요"),
        "cutHow": tr!("다시 보려면 컴퓨터에서 '휴대폰 추가'를 누르고 QR 코드를 찍어 주세요."),
        "pairFailed": tr!("묶지 못했어요"),
        "noStore": tr!("개인 정보 보호 창에서는 연결을 기억하지 못해요. 보통 창에서 열어 주세요."),
        "offline": tr!("컴퓨터와 연결이 끊겼어요. 같은 와이파이인지, 컴퓨터에서 '휴대폰에서 보기'가 켜져 있는지 봐 주세요."),
        "chats": tr!("대화"),
        "empty": tr!("아직 대화가 없어요. 컴퓨터에서 시작하면 여기에 보여요."),
        "back": tr!("뒤로"),
        "ask": tr!("확인해 주세요"),
        "running": tr!("진행 중"),
        "queued": tr!("순서를 기다려요"),
        "unread": tr!("새 답"),
        "failed": tr!("실패"),
        "now": tr!("방금"),
        "minutes": tr!("{n}분 전"),
        "hours": tr!("{n}시간 전"),
        "days": tr!("{n}일 전"),
        "plan": tr!("변경 계획"),
        "earlier": tr!("앞의 글은 컴퓨터에서 볼 수 있어요."),
        "limit": tr!("사용량 한도에 닿아 멈췄어요. 자세한 것은 컴퓨터에서 봐 주세요."),
        "working": tr!("일하는 중이에요"),
        "more": tr!("외 {n}개"),
        "gone": tr!("이 대화는 지금 볼 수 없어요."),
        "notHere": tr!("휴대폰에서는 아래 일을 허용하지 않아요. 필요하면 컴퓨터에서 골라 주세요."),
        "deletes": tr!("지울 파일 {n}개"),
        "runs": tr!("실행할 명령 {n}개"),
        "go": tr!("변경 시작"),
        "goFiles": tr!("파일만 바꾸고 시작"),
        "keep": tr!("그대로 두기"),
        "started": tr!("시작했어요."),
        "kept": tr!("그대로 두었어요."),
        "stale": tr!("이미 답했거나 계획이 바뀌었어요. 다시 확인해 주세요."),
        "notSent": tr!("보내지 못했어요. 다시 눌러 주세요."),
    })
}

/// 휴대폰 화면. 대화는 들어 있지 않다. 스크립트는 이 응답에만 맞는 번호(nonce)가 붙은 것만 돈다
fn page() -> Reply {
    let nonce = uuid::Uuid::new_v4().simple().to_string();
    let csp = format!(
        "default-src 'none'; script-src 'nonce-{nonce}'; style-src 'unsafe-inline'; connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'"
    );
    Reply::new(200, "text/html; charset=utf-8", page_html(&nonce))
        .with("Content-Security-Policy", csp)
}

fn page_html(nonce: &str) -> String {
    // 스크립트 안에 그대로 들어가므로 태그를 닫지 못하게 `<` 를 바꿔 둔다
    let texts = page_texts().to_string().replace('<', "\\u003c");
    let mut html = PAGE
        .replace("@@nonce@@", nonce)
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
#[path = "approve/tests.rs"]
mod tests;
