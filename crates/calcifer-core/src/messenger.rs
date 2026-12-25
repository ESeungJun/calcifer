//! 메신저로 일 맡기기(이슈 247). 1단계는 텔레그램 봇 하나.
//!
//! - 연결: 사용자가 BotFather 로 만든 봇 토큰을 넣는다. 앱은 롱 폴링(`getUpdates`)으로 글을 받아서
//!   이 컴퓨터에 들어오는 포트를 열지 않는다. 토큰은 앱 데이터 `messenger.json`(권한 600)에만 둔다.
//! - 본인 확인: 연결하면 1회용 코드(10분, 틀린 시도 5번이면 끝)를 화면에 보인다. 그 봇과의 1:1 채팅에서
//!   `/start 코드` 를 보낸 채팅·사람만 묶인다. 묶인 뒤에는 그 채팅·그 사람의 글만 받고, 나머지는 답하지 않고 버린다.
//! - 받은 글은 정해 둔 폴더의 새 대화에 '읽기만'으로 보낸다(파일을 바꾸거나 명령을 돌리지 않는다).
//!   끝나면 답을 짧게 줄여 같은 채팅으로 보낸다. 답 글은 텔레그램을 거쳐 간다(화면에 알린다).
//! - 여기에는 판단·저장·HTTP 만 두고, 대화를 만들고 보내는 일은 앱(`src-tauri/src/messenger.rs`)이 한다.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;
use std::time::Duration;

pub const FILE: &str = "messenger.json";

/// messenger.json 을 읽고 고쳐 쓰는 동안 잡는다(받기 고리와 화면 저장이 서로 덮어쓰지 않게)
static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

pub fn lock() -> std::sync::MutexGuard<'static, ()> {
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}
pub const DEFAULT_API: &str = "https://api.telegram.org";
/// 연결 코드가 유효한 시간(초)
pub const CODE_TTL: i64 = 600;
/// 한 사람이 연결 코드를 틀리게 보낼 수 있는 횟수. 넘으면 그 사람의 /start 는 받지 않는다
/// (사람마다 세서 남이 틀린 코드를 보내 주인의 묶기를 막을 수 없게)
pub const CODE_TRIES: u32 = 5;
/// 틀린 횟수를 세어 둘 사람 수
const CODE_PEOPLE: usize = 50;
/// 텔레그램 글 한 개 상한(4096자)보다 넉넉히 작게
pub const REPLY_MAX: usize = 3500;
/// 맡긴 글 길이 상한(글자)
pub const TASK_MAX: usize = 4000;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Config {
    pub token: String,
    /// 봇 이름(@ 없이). 화면에 보인다
    pub bot: String,
    /// 맡긴 일을 할 폴더
    #[serde(default)]
    pub folder: Option<String>,
    /// 고를 때 그 폴더의 실제 경로(이슈 502). 예전 설정에는 없다
    #[serde(default)]
    pub real: Option<String>,
    /// 묶인 1:1 채팅과 사람
    #[serde(default)]
    pub chat: Option<i64>,
    #[serde(default)]
    pub user: Option<i64>,
    #[serde(default)]
    pub code: Option<String>,
    #[serde(default)]
    pub code_until: i64,
    /// 사람(텔레그램 사용자 id)별 틀린 횟수
    #[serde(default)]
    pub misses: std::collections::BTreeMap<i64, u32>,
    /// 이 컴퓨터의 다른 대화도 끝나거나 확인이 필요하면 알릴지(이슈 399). 기본은 끔
    #[serde(default)]
    pub alert: bool,
    /// 다음에 받을 글 번호(getUpdates offset)
    #[serde(default)]
    pub offset: i64,
    /// 시험용 서버 주소. 화면에서는 바꾸지 못한다
    #[serde(default)]
    pub api: Option<String>,
}

/// 화면에 보이는 연결 상태(토큰은 보내지 않는다)
#[derive(Clone, Debug, Default, Serialize, PartialEq, Eq)]
pub struct View {
    pub connected: bool,
    pub bot: String,
    pub folder: Option<String>,
    pub paired: bool,
    /// 묶이기 전에만: 봇에게 보낼 코드와 남은 초
    pub code: Option<String>,
    pub code_left: i64,
    pub alert: bool,
    /// 마지막으로 받지 못한 까닭(앱이 채운다). 다시 받으면 비운다
    pub problem: Option<String>,
}

impl Config {
    pub fn open(base: &Path) -> Config {
        crate::store::read_json_or_keep(&base.join(FILE)).unwrap_or_default()
    }

    pub fn save(&self, base: &Path) -> Result<(), String> {
        let text = serde_json::to_string_pretty(self).unwrap_or_default();
        crate::store::write_atomic(&base.join(FILE), &text, true)
            .map_err(|e| crate::tr!("메신저 연결을 저장하지 못했어요: {e}", e = e))
    }

    pub fn connected(&self) -> bool {
        token_ok(&self.token)
    }

    pub fn paired(&self) -> bool {
        self.chat.is_some() && self.user.is_some()
    }

    /// 보낼 서버. 시험용 주소는 https 이거나 이 컴퓨터(127.0.0.1)일 때만 쓴다(토큰이 맨 글로 밖에 나가지 않게)
    pub fn api(&self) -> &str {
        match self.api.as_deref() {
            Some(a) if a.starts_with("https://") || a.starts_with("http://127.0.0.1:") => a,
            _ => DEFAULT_API,
        }
    }

    /// 새 연결 코드를 받는다(묶인 채팅은 풀린다)
    pub fn new_code(&mut self, now: i64) {
        self.chat = None;
        self.user = None;
        // 다른 사람이 묶을 수도 있으니 알림은 묶은 뒤에 다시 켜게 한다
        self.alert = false;
        self.code = Some(new_code());
        self.code_until = now + CODE_TTL;
        self.misses.clear();
    }

    pub fn view(&self, now: i64) -> View {
        let live = !self.paired() && self.code.is_some() && now <= self.code_until;
        View {
            connected: self.connected(),
            bot: self.bot.clone(),
            folder: self.folder.clone(),
            paired: self.paired(),
            code: if live { self.code.clone() } else { None },
            code_left: if live { self.code_until - now } else { 0 },
            alert: self.alert,
            problem: None,
        }
    }
}

pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// 지우기(연결 끊기). 파일이 없어도 괜찮다
pub fn forget(base: &Path) {
    let _ = std::fs::remove_file(base.join(FILE));
}

/// 봇 토큰 꼴(숫자:영숫자). URL 경로에 들어가므로 이 꼴만 받는다
pub fn token_ok(t: &str) -> bool {
    let Some((id, key)) = t.split_once(':') else {
        return false;
    };
    !id.is_empty()
        && id.len() <= 20
        && id.bytes().all(|b| b.is_ascii_digit())
        && (30..=80).contains(&key.len())
        && key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// 8자 코드(헷갈리는 0·O·1·I 빼고). OS 난수(uuid v4)에서 뽑는다
fn new_code() -> String {
    const ABC: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    uuid::Uuid::new_v4()
        .as_bytes()
        .iter()
        .take(8)
        .map(|b| ABC[(*b as usize) % ABC.len()] as char)
        .collect()
}

/// 봇 이름 꼴(텔레그램 사용자 이름: 영숫자와 _). 화면의 t.me 주소에 들어간다
pub fn bot_ok(name: &str) -> bool {
    (3..=64).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// 묶인 뒤의 명령 글인가(/start, /help, 뒤에 @봇이름이 붙은 꼴 포함). '/Users/…' 같은 경로 글은 일이다
fn command(text: &str) -> bool {
    let head = text.split_whitespace().next().unwrap_or("");
    let name = head.split('@').next().unwrap_or("");
    name == "/start" || name == "/help"
}

/// 받은 글 하나
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Incoming {
    pub update_id: i64,
    pub chat: i64,
    /// 1:1 채팅인지(단체방·채널은 받지 않는다)
    pub private: bool,
    pub user: i64,
    pub text: String,
}

/// getUpdates 답에서 글만 꺼낸다. 글이 아닌 것(사진·수정 등)도 update_id 는 넘겨 offset 을 올린다
pub fn parse_updates(v: &Value) -> Vec<Incoming> {
    let Some(items) = v.get("result").and_then(|r| r.as_array()) else {
        return vec![];
    };
    items
        .iter()
        .filter_map(|u| {
            let update_id = u.get("update_id")?.as_i64()?;
            let m = u.get("message");
            let get_i = |p: &[&str]| {
                let mut cur = m?;
                for k in p {
                    cur = cur.get(*k)?;
                }
                cur.as_i64()
            };
            Some(Incoming {
                update_id,
                chat: get_i(&["chat", "id"]).unwrap_or(0),
                private: m
                    .and_then(|m| m.pointer("/chat/type"))
                    .and_then(|t| t.as_str())
                    == Some("private"),
                user: get_i(&["from", "id"]).unwrap_or(0),
                text: m
                    .and_then(|m| m.get("text"))
                    .and_then(|t| t.as_str())
                    .unwrap_or("")
                    .to_string(),
            })
        })
        .collect()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// 코드가 맞아 이 채팅·사람을 묶는다
    Pair,
    /// 묶인 사람이 보낸 일
    Task(String),
    /// 묶인 사람에게 쓰는 법을 알려 준다(/start·/help)
    Help,
    /// 코드가 틀렸다(횟수를 센다, 답하지 않는다)
    Miss,
    /// 버린다(답하지 않는다)
    Ignore,
}

/// 받은 글을 어떻게 할지. 묶인 채팅·사람이 아니면 무엇을 보내도 일이 되지 않는다
pub fn decide(cfg: &Config, m: &Incoming, now: i64) -> Action {
    if !m.private || m.chat == 0 || m.user == 0 {
        return Action::Ignore;
    }
    let text = m.text.trim();
    if cfg.paired() {
        if cfg.chat != Some(m.chat) || cfg.user != Some(m.user) {
            return Action::Ignore;
        }
        if command(text) {
            return Action::Help;
        }
        if text.is_empty() {
            return Action::Ignore;
        }
        return Action::Task(text.chars().take(TASK_MAX).collect());
    }
    let Some(code) = cfg.code.as_deref() else {
        return Action::Ignore;
    };
    let Some(sent) = text.strip_prefix("/start") else {
        return Action::Ignore;
    };
    // 텔레그램 START 단추가 보내는 맨 /start 는 틀린 시도로 세지 않는다
    if sent.trim().is_empty()
        || now > cfg.code_until
        || cfg.misses.get(&m.user).copied().unwrap_or(0) >= CODE_TRIES
    {
        return Action::Ignore;
    }
    if sent.trim().eq_ignore_ascii_case(code) {
        Action::Pair
    } else if cfg.misses.len() >= CODE_PEOPLE && !cfg.misses.contains_key(&m.user) {
        // 모르는 사람이 계속 몰려와도 목록이 끝없이 늘지 않게(이슈 303). 맞는 코드는 위에서 먼저 받아, 남이 자리를
        // 다 채워도 주인은 묶을 수 있다
        Action::Ignore
    } else {
        Action::Miss
    }
}

/// 받은 글 하나를 반영한다: offset 을 올리고, 묶기·틀린 코드 횟수를 적는다. 할 일을 돌려준다
pub fn take(cfg: &mut Config, m: &Incoming, now: i64) -> Action {
    cfg.offset = cfg.offset.max(m.update_id + 1);
    let a = decide(cfg, m, now);
    match a {
        Action::Pair => {
            cfg.chat = Some(m.chat);
            cfg.user = Some(m.user);
            cfg.code = None;
            cfg.misses.clear();
        }
        Action::Miss => {
            *cfg.misses.entry(m.user).or_insert(0) += 1;
        }
        _ => {}
    }
    a
}

/// 답을 메신저로 보낼 만큼 줄인다
pub fn summary(answer: &str) -> String {
    let a = answer.trim();
    if a.chars().count() <= REPLY_MAX {
        return a.to_string();
    }
    let mut s: String = a.chars().take(REPLY_MAX).collect();
    s.push_str(crate::tr!("\n\n…(나머지는 Calcifer 에서 봐 주세요)"));
    s
}

// ── HTTP(텔레그램 Bot API) ─────────────────────────────────

fn agent(timeout: Duration) -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout(timeout)
        .build()
}

fn call(
    api: &str,
    token: &str,
    method: &str,
    body: Value,
    timeout: Duration,
) -> Result<Value, String> {
    if !token_ok(token) {
        return Err(crate::tr!("봇 토큰 꼴이 맞지 않아요.").into());
    }
    let url = format!("{}/bot{token}/{method}", api.trim_end_matches('/'));
    let res = agent(timeout).post(&url).send_json(body);
    let v: Value = match res {
        Ok(r) => r.into_json().map_err(|e| e.to_string())?,
        // 401·404 도 텔레그램은 JSON 으로 까닭을 준다. 토큰은 오류 글에 넣지 않는다
        Err(ureq::Error::Status(code, r)) => {
            let v: Value = r.into_json().unwrap_or_default();
            let why = v
                .get("description")
                .and_then(|d| d.as_str())
                .unwrap_or("")
                .to_string();
            return Err(if code == 401 || code == 404 {
                crate::tr!("봇 토큰이 맞지 않아요. BotFather 가 준 토큰을 다시 붙여 넣어 주세요.")
                    .into()
            } else {
                crate::tr!(
                    "메신저 서버가 거절했어요({code}): {why}",
                    code = code,
                    why = why
                )
            });
        }
        Err(e) => {
            return Err(crate::tr!(
                "메신저 서버에 닿지 못했어요: {e}",
                e = e.kind().to_string()
            ));
        }
    };
    if v.get("ok").and_then(|o| o.as_bool()) != Some(true) {
        let why = v.get("description").and_then(|d| d.as_str()).unwrap_or("");
        return Err(crate::tr!("메신저 서버가 거절했어요: {why}", why = why));
    }
    Ok(v)
}

/// 토큰이 맞는지 보고 봇 이름을 받는다
pub fn get_me(api: &str, token: &str) -> Result<String, String> {
    let v = call(
        api,
        token,
        "getMe",
        serde_json::json!({}),
        Duration::from_secs(15),
    )?;
    let name = v
        .pointer("/result/username")
        .and_then(|u| u.as_str())
        .unwrap_or("")
        .to_string();
    if !bot_ok(&name) {
        return Err(crate::tr!("메신저 서버가 알려 준 봇 이름이 이상해요.").into());
    }
    Ok(name)
}

/// 연결할 때 이미 쌓여 있던 글을 건너뛸 다음 글 번호(offset). 쌓인 글이 없으면 0
pub fn latest_offset(api: &str, token: &str) -> Result<i64, String> {
    let body = serde_json::json!({ "offset": -1, "limit": 1, "timeout": 0 });
    let v = call(api, token, "getUpdates", body, Duration::from_secs(15))?;
    Ok(parse_updates(&v)
        .iter()
        .map(|u| u.update_id + 1)
        .max()
        .unwrap_or(0))
}

/// 새 글을 기다려 받는다(최대 wait 초)
pub fn get_updates(cfg: &Config, wait: u64) -> Result<Vec<Incoming>, String> {
    let body = serde_json::json!({
        "offset": cfg.offset,
        "timeout": wait,
        "allowed_updates": ["message"],
    });
    let v = call(
        cfg.api(),
        &cfg.token,
        "getUpdates",
        body,
        Duration::from_secs(wait + 15),
    )?;
    Ok(parse_updates(&v))
}

/// 글 보내기(링크 미리보기 없이, 서식 없이 그대로)
pub fn send(cfg: &Config, chat: i64, text: &str) -> Result<(), String> {
    let body = serde_json::json!({
        "chat_id": chat,
        "text": text,
        "disable_web_page_preview": true,
    });
    call(
        cfg.api(),
        &cfg.token,
        "sendMessage",
        body,
        Duration::from_secs(20),
    )
    .map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOKEN: &str = "123456:ABCdefGHIjklMNOpqrSTUvwxYZ0123456789";

    fn msg(chat: i64, user: i64, text: &str) -> Incoming {
        Incoming {
            update_id: 10,
            chat,
            private: true,
            user,
            text: text.into(),
        }
    }

    fn fresh() -> Config {
        let mut c = Config {
            token: TOKEN.into(),
            bot: "calci_bot".into(),
            ..Default::default()
        };
        c.new_code(1000);
        c
    }

    #[test]
    fn token_shape() {
        assert!(token_ok(TOKEN));
        for bad in [
            "",
            "abc",
            "123:short",
            "12a:ABCdefGHIjklMNOpqrSTUvwxYZ0123456789",
            "123:ABC/../../x?ABCdefGHIjklMNOpqrSTU",
        ] {
            assert!(!token_ok(bad), "{bad}");
        }
    }

    #[test]
    fn pairs_only_with_the_shown_code() {
        let mut c = fresh();
        let code = c.code.clone().unwrap();
        assert_eq!(code.len(), 8);
        assert_eq!(
            take(&mut c, &msg(7, 70, "/start WRONG000"), 1001),
            Action::Miss
        );
        assert!(!c.paired());
        assert_eq!(
            take(
                &mut c,
                &msg(7, 70, &format!("/start {}", code.to_lowercase())),
                1002
            ),
            Action::Pair
        );
        assert_eq!((c.chat, c.user, c.code.clone()), (Some(7), Some(70), None));
        assert_eq!(c.offset, 11);
        // 묶인 뒤에는 그 사람 글이 일이 된다
        assert_eq!(
            take(&mut c, &msg(7, 70, " 메뉴 정리해 줘 "), 1003),
            Action::Task("메뉴 정리해 줘".into())
        );
        assert_eq!(take(&mut c, &msg(7, 70, "/help"), 1003), Action::Help);
        assert_eq!(
            take(&mut c, &msg(7, 70, "/start@calci_bot"), 1003),
            Action::Help
        );
        // '/' 로 시작하는 경로 글은 일이다
        assert_eq!(
            take(&mut c, &msg(7, 70, "/Users/me/메뉴.xlsx 요약해 줘"), 1003),
            Action::Task("/Users/me/메뉴.xlsx 요약해 줘".into())
        );
    }

    #[test]
    fn rejects_messages_from_others() {
        // 남이 보낸 글은 거절: 묶인 채팅·사람이 아니면 일이 되지 않고 답도 하지 않는다
        let mut c = fresh();
        let code = c.code.clone().unwrap();
        take(&mut c, &msg(7, 70, &format!("/start {code}")), 1001);
        assert_eq!(
            decide(&c, &msg(8, 80, "내 컴퓨터 파일 보여 줘"), 1002),
            Action::Ignore
        );
        assert_eq!(
            decide(&c, &msg(7, 80, "같은 방 다른 사람"), 1002),
            Action::Ignore
        );
        assert_eq!(
            decide(&c, &msg(8, 70, "같은 사람 다른 방"), 1002),
            Action::Ignore
        );
        // 단체방은 묶인 사람이 보내도 받지 않는다
        let group = Incoming {
            private: false,
            ..msg(7, 70, "단체방")
        };
        assert_eq!(decide(&c, &group, 1002), Action::Ignore);
        // 다시 /start 코드로 남이 묶을 수 없다
        assert_eq!(
            decide(&c, &msg(8, 80, &format!("/start {code}")), 1002),
            Action::Ignore
        );
    }

    #[test]
    fn code_expires_and_misses_are_counted_per_sender() {
        let c = fresh();
        let code = c.code.clone().unwrap();
        assert_eq!(
            decide(
                &c,
                &msg(7, 70, &format!("/start {code}")),
                1000 + CODE_TTL + 1
            ),
            Action::Ignore,
            "만료"
        );
        let mut c = fresh();
        let code = c.code.clone().unwrap();
        // START 단추의 맨 /start 는 세지 않는다
        assert_eq!(take(&mut c, &msg(7, 70, "/start"), 1001), Action::Ignore);
        assert!(c.misses.is_empty());
        // 남이 틀린 코드를 많이 보내도 그 사람만 막히고 주인은 묶인다
        for _ in 0..CODE_TRIES + 2 {
            take(&mut c, &msg(9, 90, "/start NOPE"), 1001);
        }
        assert_eq!(
            decide(&c, &msg(9, 90, &format!("/start {code}")), 1002),
            Action::Ignore,
            "많이 틀린 사람은 맞혀도 안 됨"
        );
        assert_eq!(
            take(&mut c, &msg(7, 70, &format!("/start {code}")), 1002),
            Action::Pair
        );
        assert!(c.paired() && c.misses.is_empty());
    }

    /// 이슈 303: 모르는 사람이 몰려와도 세어 두는 목록이 끝없이 늘지 않는다
    #[test]
    fn strangers_do_not_grow_the_list_forever() {
        let mut c = fresh();
        for i in 0..200 {
            take(&mut c, &msg(1000 + i, 5000 + i, "/start NOPE"), 1001);
        }
        assert_eq!(c.misses.len(), CODE_PEOPLE);
        let code = c.code.clone().unwrap();
        assert_eq!(
            take(&mut c, &msg(9000, 7, &format!("/start {code}")), 1002),
            Action::Pair,
            "남이 자리를 다 채워도 주인은 묶는다"
        );
    }

    #[test]
    fn bot_name_shape() {
        assert!(bot_ok("calci_shop_bot"));
        for bad in ["", "ab", "a/b?start=x", "봇이름", "a b"] {
            assert!(!bot_ok(bad), "{bad}");
        }
    }

    #[test]
    fn view_hides_token_and_stale_code() {
        let c = fresh();
        let v = c.view(1001);
        assert!(v.connected && !v.paired && v.code.is_some() && v.code_left == CODE_TTL - 1);
        assert!(!serde_json::to_string(&v).unwrap().contains(TOKEN));
        assert_eq!(c.view(1000 + CODE_TTL + 1).code, None);
    }

    #[test]
    fn parses_updates_and_skips_non_text() {
        let v = serde_json::json!({"ok": true, "result": [
            {"update_id": 5, "message": {"chat": {"id": 7, "type": "private"}, "from": {"id": 70}, "text": "안녕"}},
            {"update_id": 6, "message": {"chat": {"id": -100, "type": "group"}, "from": {"id": 70}, "text": "단체"}},
            {"update_id": 7, "edited_message": {}},
        ]});
        let got = parse_updates(&v);
        assert_eq!(got.len(), 3);
        assert_eq!(
            got[0],
            Incoming {
                update_id: 5,
                chat: 7,
                private: true,
                user: 70,
                text: "안녕".into()
            }
        );
        assert!(!got[1].private);
        assert_eq!(got[2].text, "");
    }

    #[test]
    fn summary_is_cut_for_the_messenger() {
        assert_eq!(summary("  짧은 답  "), "짧은 답");
        let long = "가".repeat(REPLY_MAX + 10);
        let s = summary(&long);
        assert!(s.chars().count() < 4096);
        assert!(s.contains("Calcifer 에서"));
    }

    #[test]
    fn saved_file_is_private() {
        let base = std::env::temp_dir().join(format!("calcifer-msgr-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let c = fresh();
        c.save(&base).unwrap();
        assert_eq!(Config::open(&base), c);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(base.join(FILE))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        forget(&base);
        assert_eq!(Config::open(&base), Config::default());
    }
}
