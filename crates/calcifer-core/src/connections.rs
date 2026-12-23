//! 도구 연결(MCP) 목록(#44). 1.x `connections.py` 를 옮긴 것. 화면을 모른다(설계서 S1, 「도구 연결(MCP)」).
//!
//! - [`parse`]: 사이트에서 복사한 글(설정 JSON, `claude mcp add …`, `npx …`, 주소)을 연결로 바꾼다.
//! - [`Book`]: Calcifer 전용 `connections.json` 에 저장한다(사용자의 Claude Code 설정은 고치지 않는다).
//!   파일 모양은 1.x 와 같아서 2.0 이 1.x 기록을 그대로 읽는다.
//! - [`from_claude`]: Claude Code 에 이미 있는 연결을 읽기만 한다.
//! - [`for_claude`]·[`for_codex`]: 켜진 연결을 AI 호출 인자로. 열쇠는 명령줄이 아니라 환경 변수로만 넘긴다.
//!
//! 열쇠 값은 화면으로 보내는 [`LinkView`] 에 넣지 않는다. [`Connection`] 은 일부러 `Serialize` 를 달지 않았다
//! (열쇠가 든 값을 실수로 화면에 보내지 않게). 파일로 쓸 때만 [`Book::save`] 가 직접 JSON 을 만든다.

use regex::Regex;
use serde::Serialize;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

/// 자리 표시(사이트 예시에 그대로 남은 값). 이런 값은 사용자가 채울 칸으로 보인다.
static PLACEHOLDER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        // i18n-ok: 사용자가 채울 칸을 알아보는 규칙(여기에·입력)
        r"(?i)^\s*$|<[^<>]+>|\$\{[^}]*\}|\{\{[^}]*\}\}|your[_ -]|\byour\b|x{4,}|\*{3,}|replace[_-]?me|api[_-]?key[_-]?here|token[_-]?here|path/to/|\.\.\.$|여기에|입력",
    )
    .expect("자리 표시 규칙") // i18n-ok: 개발자용 패닉 글
});
/// 칸 안의 자리 표시 부분만(채울 때 그 부분만 바꾼다: "Bearer <token>", "--api-key=YOUR_KEY").
static PART: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)<[^<>]+>|\$\{[^}]*\}|\{\{[^}]*\}\}|\b[Yy]our[_-][A-Za-z0-9_-]*|\bYOUR[A-Z0-9_]*|x{4,}|\*{3,}|replace[_-]?me|api[_-]?key[_-]?here|token[_-]?here",
    )
    .expect("자리 표시 부분 규칙") // i18n-ok: 개발자용 패닉 글
});
/// 프로그램이 켜지는 방식이나 AI 서비스 자체를 바꾸는 환경 변수: 붙여 넣은 설정으로는 받지 않는다(보안 리뷰 #44).
pub static RISKY_ENV: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)^(?:PATH|HOME|SHELL|ENV|BASH_ENV|ZDOTDIR|TMPDIR|NODE_OPTIONS|NODE_PATH|NODE_EXTRA_CA_CERTS|PYTHONPATH|PYTHONSTARTUP|PYTHONHOME|PERL5OPT|PERL5LIB|RUBYOPT|RUBYLIB|JAVA_TOOL_OPTIONS|DYLD_.*|LD_.*|.*_PROXY|.*_BASE_URL|.*_API_BASE|SSL_CERT_.*|REQUESTS_CA_BUNDLE|CODEX_.*|CLAUDE_.*|ANTHROPIC_.*|OPENAI_.*|MORU_.*|CALCIFER_.*)$",
    )
    .expect("위험한 환경 변수 규칙") // i18n-ok: 개발자용 패닉 글
});
/// 환경 변수 이름 꼴. '=' 나 공백이 든 이름은 실행할 때 다른 변수로 바뀔 수 있어 받지 않는다.
static ENV_NAME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Za-z_][A-Za-z0-9_]*$").expect("환경 변수 이름 규칙")); // i18n-ok: 개발자용 패닉 글
/// `mcp__이름__도구` 규칙을 깨거나 넓히지 못하게 이름은 이 글자만 받는다.
static TOOL_NAME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Za-z0-9_-]{1,64}$").expect("도구 이름 규칙")); // i18n-ok: 개발자용 패닉 글
/// 이름에 열쇠가 든 것 같은 칸(화면에 값을 가린다).
static KEYISH: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)key|token|secret|pass|auth|cred|cookie").expect("열쇠 이름 규칙") // i18n-ok: 개발자용 패닉 글
});

const RUNNERS: &[&str] = &[
    "npx", "npx.cmd", "uvx", "uv", "node", "python", "python3", "bunx", "pnpm", "deno", "docker",
];
/// 설명 글에 섞인 설치·확인 명령은 연결이 아니다.
const NOT_SERVER: &[&str] = &[
    "install",
    "i",
    "add",
    "sync",
    "pull",
    "init",
    "build",
    "update",
    "remove",
    "login",
    "--version",
    "-v",
    "--help",
    "-h",
    "ci",
    "upgrade",
];
const SKIP_NAME: &[&str] = &[
    "mcp", "server", "www", "api", "app", "com", "io", "dev", "net", "org", "ai", "co", "kr", "so",
];
const BEARER: &str = "Bearer ";
const HIDDEN: &str = "••••";

/// 이름 → 값 목록. 붙여 넣은 순서를 지킨다(1.x 의 dict 와 같음).
pub type Pairs = Vec<(String, String)>;

fn pair_get<'a>(pairs: &'a Pairs, key: &str) -> Option<&'a str> {
    pairs
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
}

fn pair_set(pairs: &mut Pairs, key: &str, value: String) {
    match pairs.iter_mut().find(|(k, _)| k == key) {
        Some(slot) => slot.1 = value,
        None => pairs.push((key.to_string(), value)),
    }
}

fn pairs_json(pairs: &Pairs) -> Value {
    Value::Object(
        pairs
            .iter()
            .map(|(k, v)| (k.clone(), Value::String(v.clone())))
            .collect(),
    )
}

/// 연결이 할 수 있는 일 하나. 연결 확인(`mcpprobe`) 때 채운다.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Tool {
    pub name: String,
    pub description: String,
    /// 연결이 `readOnlyHint` 로 "읽기만 해요"라고 알려 준 도구.
    pub read_only: bool,
}

impl Tool {
    pub fn new(name: impl Into<String>, description: impl Into<String>, read_only: bool) -> Self {
        Self {
            name: name.into(),
            description: description.into(),
            read_only,
        }
    }
}

/// 도구 이름이 허용 규칙(`mcp__이름__도구`)에 쓸 수 있는 글자로만 되어 있는지.
pub fn tool_name_ok(name: &str) -> bool {
    TOOL_NAME.is_match(name)
}

/// 연결 하나. `command` 가 있으면 내 컴퓨터에서 켜는 연결(stdio), `url` 이 있으면 주소로 닿는 연결(http).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Connection {
    pub name: String,
    pub command: String,
    pub args: Vec<String>,
    pub url: String,
    /// 열쇠: 환경 변수 이름 → 값 (stdio).
    pub env: Pairs,
    /// 열쇠: 헤더 이름 → 값 (http).
    pub headers: Pairs,
    pub enabled: bool,
    pub tools: Vec<Tool>,
    /// 도구마다 정한 쓰기 방식(이슈 146): "auto" 그냥 쓰기 · "ask" 확인한 뒤에만 · "block" 막기.
    /// 정하지 않은 도구는 읽기 도구면 그냥 쓰기, 아니면 확인한 뒤에만.
    pub policy: BTreeMap<String, String>,
    pub source: String,
    /// `"sse"` 면 옛 방식 주소 연결(Claude Code 만).
    pub transport: String,
    /// 열쇠로 채운 칸(`"arg:3"`, `"url"`): 화면에서 가린다.
    pub secret: Vec<String>,
    /// 흔한 실행기가 아닌 프로그램을 켜도 된다고 사용자가 확인했는지. 확인 전에는 AI 에게 넘기지 않는다(보안 리뷰)
    pub approved: bool,
    /// 브라우저 로그인으로 쓰는 연결에 로그인을 마쳤는지(이슈 348). 화면 알약과 도우미 안내가 같은 값을 읽는다
    pub logged: bool,
}

impl Default for Connection {
    fn default() -> Self {
        Self {
            name: String::new(),
            command: String::new(),
            args: vec![],
            url: String::new(),
            env: vec![],
            headers: vec![],
            enabled: true,
            tools: vec![],
            policy: BTreeMap::new(),
            source: "붙여넣기".into(), // i18n-ok: 저장되는 출처 값
            transport: String::new(),
            secret: vec![],
            approved: false,
            logged: false,
        }
    }
}

/// 채워야 하는 칸 하나(화면용). `place` 는 `env`·`header`·`arg`·`url`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Slot {
    pub place: String,
    pub key: String,
    pub label: String,
    /// 폴더 경로를 넣는 칸이면 참(화면이 폴더 고르기를 보인다).
    pub path: bool,
}

/// 화면에 보내는 연결 한 줄. 열쇠 값은 들어 있지 않다.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LinkView {
    pub name: String,
    /// `"http"` 또는 `"stdio"`.
    pub kind: String,
    /// 실행 방법 한 줄(열쇠로 채운 칸은 가림).
    pub summary: String,
    pub enabled: bool,
    pub source: String,
    pub transport: String,
    pub tools: Vec<Tool>,
    pub read_tools: Vec<String>,
    /// 도구마다 지금 쓰기 방식(정하지 않은 것도 채워서)
    pub modes: BTreeMap<String, String>,
    pub missing: Vec<Slot>,
    /// 함께 넘기는 값 `이름=값`. 열쇠로 보이는 값은 `••••` 로 가린다.
    pub values: Vec<String>,
    /// 잘 알려진 실행기가 아닌 프로그램을 켜면 참(화면이 "실행해도 돼요" 확인을 받는다).
    pub unusual: bool,
    /// unusual 인데 아직 실행 확인을 받지 않았으면 참. 그동안 AI 에게 넘기지 않는다
    pub needs_ok: bool,
    /// 켜는 프로그램 이름(경로 없이).
    pub program: String,
    /// 열쇠 없이 브라우저 로그인으로 쓸 수 있는 주소 연결인지(이슈 234)
    pub login: bool,
    /// 브라우저 로그인을 마쳤는지(이슈 348)
    pub logged: bool,
}

/// 글 안에 잘 알려진 토큰 꼴이 있는지(이슈 348). 앞뒤에 조사·문장 부호가 붙어도 찾는다.
/// 꼴이 공개된 것만 본다: GitHub(`github_pat_`·`ghp_` 등), Linear(`lin_api_`)
pub fn token_like(text: &str) -> bool {
    static SHAPE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    SHAPE
        .get_or_init(|| {
            regex::Regex::new(r"(github_pat_|gh[pousr]_|lin_api_)[A-Za-z0-9_]{16,}").unwrap()
        })
        .is_match(text)
}

fn base_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// 주소를 (scheme, netloc, 나머지) 로 나눈다. `://` 가 없으면 scheme·netloc 은 빈 칸.
fn split_url(url: &str) -> (&str, &str, &str) {
    let Some((scheme, rest)) = url.split_once("://") else {
        return ("", "", url);
    };
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    (scheme, &rest[..end], &rest[end..])
}

/// 주소의 `호스트:포트`(사용자 이름·비밀번호는 뺌). 오류 문구에 어디인지 보일 때 쓴다.
pub(crate) fn host_and_port(url: &str) -> String {
    let netloc = split_url(url).1;
    netloc
        .rsplit_once('@')
        .map_or(netloc, |(_, h)| h)
        .to_string()
}

/// 주소의 호스트 이름(소문자, 사용자·포트 뺌).
pub(crate) fn host_of(url: &str) -> String {
    let netloc = split_url(url).1;
    let host = netloc.rsplit_once('@').map_or(netloc, |(_, h)| h);
    let host = if let Some(rest) = host.strip_prefix('[') {
        rest.split(']').next().unwrap_or("")
    } else {
        host.split(':').next().unwrap_or("")
    };
    host.to_lowercase()
}

/// 안내에 이름을 적을 도구 수(연결마다). 도구가 수십 개인 연결이 지시를 길게 만들지 않게(이슈 452)
const MAX_ASK_NAMES: usize = 40;

impl Connection {
    pub fn kind(&self) -> &'static str {
        if self.url.is_empty() { "stdio" } else { "http" }
    }

    fn has_secret(&self, mark: &str) -> bool {
        self.secret.iter().any(|s| s == mark)
    }

    fn add_secret(&mut self, mark: String) {
        let mut all: BTreeSet<String> = self.secret.drain(..).collect();
        all.insert(mark);
        self.secret = all.into_iter().collect();
    }

    /// 사람이 읽는 실행 방법 한 줄. 열쇠로 채운 칸은 가린다.
    /// 붙여 넣거나 읽어 온 연결의 주소·인자에서 열쇠로 보이는 칸을 비밀로 표시한다(이슈 424).
    /// 사용자가 '열쇠' 칸으로 채운 값만 표시하면 `?token=…`·`--api-key sk-…` 처럼 처음부터 든 열쇠가
    /// 꾸러미·오류 글·명령줄에 그대로 나간다. 자리 표시(`<…>`, `YOUR_KEY`)는 아직 열쇠가 아니라 두지 않는다
    pub fn classify(&mut self) {
        if !self.url.is_empty() && url_holds_key(&self.url) {
            self.add_secret("url".into());
        }
        let mut after_key_flag = false;
        let mut marks = vec![];
        for (i, a) in self.args.iter().enumerate() {
            let flag = a.starts_with('-');
            // `--api-key=…`·`API_KEY=…`(docker -e 등) 형식, 열쇠 이름 옵션 다음 값, 열쇠가 든 주소(mcp-remote 등), 열쇠 형식
            let secret = match a.split_once('=') {
                Some((name, v)) if flag || ENV_NAME.is_match(name) => {
                    (KEYISH.is_match(name) && !is_placeholder(v) && !v.is_empty())
                        || key_shape(v)
                        || (v.contains("://") && url_holds_key(v))
                }
                _ => {
                    (after_key_flag && !flag && !is_placeholder(a) && !a.contains('/'))
                        || key_shape(a)
                        || (a.contains("://") && url_holds_key(a))
                        // mcp-remote `--header "Authorization: Bearer …"` 같은 머리 인자
                        || a.split_once(':').is_some_and(|(n, v)| {
                            !n.contains(char::is_whitespace)
                                && KEYISH.is_match(n)
                                && !v.trim().is_empty()
                                && !is_placeholder(v)
                        })
                }
            };
            after_key_flag = flag && !a.contains('=') && KEYISH.is_match(a);
            if secret {
                marks.push(format!("arg:{i}"));
            }
        }
        for m in marks {
            self.add_secret(m);
        }
    }

    pub fn summary(&self) -> String {
        if !self.url.is_empty() {
            if !self.has_secret("url") {
                return self.url.clone();
            }
            let (scheme, netloc, _) = split_url(&self.url);
            return format!("{scheme}://{netloc}/{HIDDEN}");
        }
        let mut shown = vec![self.command.clone()];
        for (i, a) in self.args.iter().enumerate() {
            if self.has_secret(&format!("arg:{i}")) {
                match a.split_once('=') {
                    Some((head, _)) if a.starts_with('-') => shown.push(format!("{head}={HIDDEN}")),
                    _ => shown.push(HIDDEN.to_string()),
                }
            } else {
                shown.push(a.clone());
            }
        }
        shown.join(" ")
    }

    /// 채워야 하는 칸: `[(곳, 열쇠)]`. 곳은 `env`·`header`·`arg`(번호)·`url`.
    pub fn missing(&self) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = vec![];
        for (k, v) in &self.env {
            if is_placeholder(v) {
                out.push(("env".into(), k.clone()));
            }
        }
        for (k, v) in &self.headers {
            if is_placeholder(v) {
                out.push(("header".into(), k.clone()));
            }
        }
        for (i, a) in self.args.iter().enumerate() {
            if is_placeholder(a) {
                out.push(("arg".into(), i.to_string()));
            }
        }
        if !self.url.is_empty() && PART.is_match(&self.url) {
            out.push(("url".into(), "주소".into())); // i18n-ok: 칸을 다시 찾는 이름
        }
        out
    }

    fn arg_at(&self, place: &str, key: &str) -> Option<(usize, &str)> {
        if place != "arg" {
            return None;
        }
        let i: usize = key.parse().ok()?;
        self.args.get(i).map(|a| (i, a.as_str()))
    }

    /// 채울 칸 이름. 인자는 옵션 이름(`--api-key`, `--api-key=…`)이나 '폴더 경로'로 부른다.
    pub fn label(&self, place: &str, key: &str) -> String {
        if place == "url" {
            return crate::tr!("주소의 열쇠").into();
        }
        if place != "arg" {
            return key.into();
        }
        let Some((i, arg)) = self.arg_at(place, key) else {
            return key.into();
        };
        if arg.starts_with('-')
            && let Some((head, _)) = arg.split_once('=')
        {
            return head.trim_start_matches('-').into();
        }
        let before = if i > 0 { self.args[i - 1].as_str() } else { "" };
        if before.starts_with('-') {
            return before.trim_start_matches('-').into();
        }
        if self.is_path(place, key) {
            crate::tr!("폴더 경로").into()
        } else {
            crate::tr!("값 {num}", num = i + 1)
        }
    }

    pub fn is_path(&self, place: &str, key: &str) -> bool {
        self.arg_at(place, key)
            .is_some_and(|(_, a)| a.to_lowercase().contains("path/to") || a.contains('/'))
    }

    /// 칸을 채운다. 자리 표시가 칸의 일부면("Bearer <token>", "--api-key=YOUR_KEY") 그 부분만 바꾼다.
    /// 모르는 칸이면 거짓.
    pub fn fill(&mut self, place: &str, key: &str, value: &str) -> bool {
        let value = value.trim();
        let put = |old: &str| -> String {
            if value.starts_with(BEARER) && old.starts_with(BEARER) {
                return value.to_string();
            }
            let Some(found) = PART.find(old) else {
                return value.to_string();
            };
            if found.as_str() == old.trim() {
                return value.to_string();
            }
            let (head, tail) = (&old[..found.start()], &old[found.end()..]);
            if value.starts_with(head.trim()) && value.ends_with(tail.trim()) {
                return value.to_string(); // 사용자가 앞말까지 든 전체 값을 넣었다("ntn_****" 에 "ntn_abc")
            }
            format!("{head}{value}{tail}")
        };
        match place {
            "env" => {
                let new = put(pair_get(&self.env, key).unwrap_or(""));
                pair_set(&mut self.env, key, new);
            }
            "header" => {
                let new = put(pair_get(&self.headers, key).unwrap_or(""));
                pair_set(&mut self.headers, key, new);
            }
            "url" => {
                self.url = put(&self.url);
                self.add_secret("url".into());
            }
            "arg" => {
                let Some((i, old)) = self.arg_at(place, key) else {
                    return false;
                };
                let new = put(old);
                if !self.is_path(place, key) {
                    self.add_secret(format!("arg:{i}"));
                }
                self.args[i] = new;
            }
            _ => return false,
        }
        true
    }

    /// 도구 하나의 쓰기 방식(이슈 146). 정하지 않았으면 읽기 도구는 "auto", 나머지는 "ask".
    /// 허용 규칙에 쓸 수 없는 이름은 무엇으로 정했든 "block" 이다
    pub fn mode(&self, tool: &Tool) -> &'static str {
        if !tool_name_ok(&tool.name) {
            return "block";
        }
        match self.policy.get(&tool.name).map(String::as_str) {
            Some("auto") => "auto",
            Some("ask") => "ask",
            Some("block") => "block",
            _ if tool.read_only => "auto",
            _ => "ask",
        }
    }

    /// 질문 단계(확인 없이)에 쓸 수 있는 도구 이름들: '그냥 쓰기'인 것.
    pub fn read_tools(&self) -> Vec<String> {
        self.tools
            .iter()
            .filter(|t| self.mode(t) == "auto" && tool_name_ok(&t.name))
            .map(|t| t.name.clone())
            .collect()
    }

    /// 확인한 뒤에만 쓰는 도구를 AI 에게 알릴 "연결: 도구, 도구" 줄(이슈 452). 없으면 None.
    /// 도구 목록을 아직 읽지 않은 연결은 이름만 알린다(그 연결도 확인한 뒤 단계에만 붙는다)
    pub fn asks(&self) -> Option<String> {
        if self.tools.is_empty() {
            return Some(self.name.clone());
        }
        let names: Vec<&str> = self
            .tools
            .iter()
            .filter(|t| self.mode(t) == "ask" && tool_name_ok(&t.name))
            .map(|t| t.name.as_str())
            .take(MAX_ASK_NAMES)
            .collect();
        (!names.is_empty()).then(|| format!("{}: {}", self.name, names.join(", ")))
    }

    /// 확인한 뒤 단계에 쓸 도구. 막은 도구가 없으면 None(연결의 모든 도구), 있으면 막지 않은 것만.
    pub fn write_tools(&self) -> Option<Vec<String>> {
        if !self.tools.iter().any(|t| self.mode(t) == "block") {
            return None;
        }
        Some(
            self.tools
                .iter()
                .filter(|t| self.mode(t) != "block" && tool_name_ok(&t.name))
                .map(|t| t.name.clone())
                .collect(),
        )
    }

    /// 환경 변수·헤더에서 열쇠를 뺀 나머지가 같은지(순서 무시). 열쇠 값은 달라도 된다(만료된 열쇠를 바꾼 경우).
    /// `ALLOWED_DIR` 같은 설정 값이 바뀌면 할 수 있는 일이 달라진 것으로 본다(이슈 422)
    pub(crate) fn same_values(&self, other: &Self) -> bool {
        let shape = |p: &Pairs| {
            let mut all: Vec<(String, Option<String>)> = p
                .iter()
                .map(|(k, v)| {
                    let key = KEYISH.is_match(k) || key_shape(v);
                    (k.clone(), (!key).then(|| v.clone()))
                })
                .collect();
            all.sort();
            all
        };
        shape(&self.env) == shape(&other.env) && shape(&self.headers) == shape(&other.headers)
    }

    /// 받지 않는 환경 변수 이름들(설정이 프로그램 실행 방식을 바꾸려 할 때, 이름 꼴이 이상할 때).
    pub fn risky(&self) -> Vec<String> {
        self.env
            .iter()
            .filter(|(k, _)| !ENV_NAME.is_match(k) || RISKY_ENV.is_match(k))
            .map(|(k, _)| k.clone())
            .collect()
    }

    /// 잘 알려진 실행기(npx·uvx·docker…)가 아닌 프로그램을 켜는 연결인지.
    pub fn unusual(&self) -> bool {
        if !self.url.is_empty() {
            return false;
        }
        let name = base_name(&self.command).to_lowercase();
        let name = name.strip_suffix(".exe").unwrap_or(&name);
        static PY: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"^python3?(\.\d+)?$").expect("파이썬 이름 규칙")); // i18n-ok: 개발자용 패닉 글
        !RUNNERS.contains(&name) && !PY.is_match(name)
    }

    /// 함께 넘기는 값 `이름=값`. 이름이 열쇠 같거나 자리 표시인 값은 가린다.
    pub fn shown_values(&self) -> Vec<String> {
        self.env
            .iter()
            .chain(&self.headers)
            .map(|(k, v)| {
                let hide = KEYISH.is_match(k) || is_placeholder(v);
                format!("{k}={}", if hide { HIDDEN } else { v })
            })
            .collect()
    }

    /// 오류 원문에서 가려야 하는 값들(열쇠·열쇠가 든 주소·인자). 짧은 값은 흔한 글자와 겹쳐 빼다.
    /// 글에 이 연결의 열쇠 값이 그대로 들어 있는지(이슈 348: 도우미 대화로 열쇠가 AI 서비스에 가지 않게 한다).
    /// 짧은 값·아직 채우지 않은 칸(`<…>`)은 우연히 맞을 수 있어 보지 않는다
    pub fn holds_secret(&self, text: &str) -> bool {
        self.secret_values().iter().any(|v| {
            let v = v.strip_prefix(BEARER).unwrap_or(v).trim();
            v.chars().count() >= 12 && !v.contains('<') && text.contains(v)
        })
    }

    pub(crate) fn secret_values(&self) -> Vec<String> {
        let mut out: Vec<String> = vec![];
        for (_, v) in self.env.iter().chain(&self.headers) {
            out.push(v.clone());
            if let Some(token) = v.strip_prefix(BEARER) {
                out.push(token.to_string());
            }
        }
        for (i, a) in self.args.iter().enumerate() {
            if self.has_secret(&format!("arg:{i}")) {
                out.push(a.clone());
                if let Some((_, v)) = a.split_once('=') {
                    out.push(v.to_string());
                }
                if let Some(at) = a.find("://") {
                    let start = a[..at].rfind(['=', ' ']).map_or(0, |i| i + 1);
                    out.extend(url_key_parts(&a[start..]));
                }
            }
        }
        if self.has_secret("url") {
            out.push(self.url.clone());
            out.extend(url_key_parts(&self.url)); // 오류 글에 열쇠 조각만 찍혀도 가린다(이슈 424)
        }
        out.retain(|v| v.trim().chars().count() >= 4);
        // 긴 값부터 바꿔야 짧은 값이 긴 값의 일부만 바꾸지 않는다
        out.sort_by_key(|v| std::cmp::Reverse(v.len()));
        out.dedup();
        out
    }

    /// 열쇠 없이 브라우저 로그인(OAuth)으로 쓸 수 있는 주소 연결인지(이슈 234): https 주소이고 Authorization 헤더가 없을 때
    pub fn login_ok(&self) -> bool {
        self.url.starts_with("https://")
            && !self
                .headers
                .iter()
                .any(|(k, _)| k.eq_ignore_ascii_case("authorization"))
    }

    /// 화면에 보낼 한 줄(열쇠 값 없음).
    pub fn view(&self) -> LinkView {
        let missing = self
            .missing()
            .into_iter()
            .map(|(place, key)| Slot {
                label: self.label(&place, &key),
                path: self.is_path(&place, &key),
                place,
                key,
            })
            .collect();
        LinkView {
            name: self.name.clone(),
            kind: self.kind().into(),
            summary: self.summary(),
            enabled: self.enabled,
            source: self.source.clone(),
            transport: self.transport.clone(),
            tools: self.tools.clone(),
            read_tools: self.read_tools(),
            modes: self
                .tools
                .iter()
                .map(|t| (t.name.clone(), self.mode(t).to_string()))
                .collect(),
            missing,
            values: self.shown_values(),
            unusual: self.unusual(),
            needs_ok: self.unusual() && !self.approved,
            program: base_name(&self.command).to_string(),
            login: self.login_ok(),
            logged: self.logged && self.login_ok(),
        }
    }

    /// `connections.json` 한 줄(1.x `dataclasses.asdict` 와 같은 칸·순서).
    fn record(&self) -> Value {
        let mut v = json!({
            "name": self.name,
            "command": self.command,
            "args": self.args,
            "url": self.url,
            "env": pairs_json(&self.env),
            "headers": pairs_json(&self.headers),
            "enabled": self.enabled,
            "tools": self.tools,
            "source": self.source,
            "transport": self.transport,
            "secret": self.secret,
        });
        // 1.x 파일과 같은 모양을 지키려고 승인했을 때만 적는다
        if self.approved {
            v["approved"] = Value::Bool(true);
        }
        if self.logged {
            v["logged"] = Value::Bool(true);
        }
        if !self.policy.is_empty() {
            v["policy"] = json!(self.policy);
        }
        v
    }
}

/// 글 하나가 열쇠 형식인지(이슈 424): 잘 알려진 토큰 형식이거나, 글자·숫자가 섞인 24자 이상 무작위 조각.
/// 패키지 이름·경로(`/`·`@`·`.` 이 든 것)와 숫자 없는 낱말 묶음(`server-filesystem-tools`)은 뺀다
fn key_shape(text: &str) -> bool {
    static RANDOM: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^[A-Za-z0-9_-]{24,}$").expect("무작위 조각 규칙")); // i18n-ok: 개발자용 패닉 글
    let t = text.trim();
    crate::share::SECRET_TEXT.is_match(t)
        || token_like(t)
        || (RANDOM.is_match(t)
            && t.chars().any(|c| c.is_ascii_digit())
            && t.chars().any(|c| c.is_ascii_alphabetic()))
}

/// 주소 속 열쇠 조각(비밀번호·열쇠 이름의 쿼리 값·열쇠 형식의 경로 조각·쿼리 값)
fn url_key_parts(url: &str) -> Vec<String> {
    let (_, netloc, rest) = split_url(url);
    let mut out = vec![];
    if let Some((user, _)) = netloc.rsplit_once('@')
        && let Some((_, pass)) = user.split_once(':')
    {
        out.push(pass.to_string());
    }
    let (path, query) = rest.split_once('?').unwrap_or((rest, ""));
    for kv in query.split('#').next().unwrap_or("").split('&') {
        let (k, v) = kv.split_once('=').unwrap_or((kv, ""));
        if (KEYISH.is_match(k) && !v.is_empty() && !is_placeholder(v)) || key_shape(v) {
            out.push(v.to_string());
        }
    }
    out.extend(path.split('/').filter(|p| key_shape(p)).map(String::from));
    out
}

/// 주소에 열쇠가 들었는지(이슈 424): 사용자 이름·비밀번호, 열쇠 이름의 쿼리 값, 열쇠 형식의 경로 조각·쿼리 값
fn url_holds_key(url: &str) -> bool {
    !url_key_parts(url).is_empty()
}

/// 팀 꾸러미로 나눌 연결 설정(이슈 143). 받는 사람이 '연결 추가'와 같은 길로 읽는 `mcpServers` 모양이다.
/// 열쇠로 채운 칸, 환경 변수·헤더 값, 비밀 값처럼 보이는 글은 모두 자리 표시(`SHARE_FILL`)로 바꿔
/// 받는 사람이 자기 열쇠를 채우게 한다. 열쇠 값은 꾸러미에 들어가지 않는다.
pub const SHARE_FILL: &str = "<여기에 내 열쇠>"; // i18n-ok: 받는 쪽이 다시 찾는 자리 표시

pub fn share_config(links: &[&Connection]) -> Value {
    let hide = |c: &Connection, place: &str, v: &str| {
        if c.has_secret(place) || crate::share::SECRET_TEXT.is_match(v) {
            SHARE_FILL.to_string()
        } else {
            v.to_string()
        }
    };
    let fill_all = |pairs: &Pairs| -> Map<String, Value> {
        pairs
            .iter()
            .map(|(k, _)| (k.clone(), Value::String(SHARE_FILL.into())))
            .collect()
    };
    let mut servers = Map::new();
    for c in links {
        let v = if !c.url.is_empty() {
            let mut o = json!({
                "type": if c.transport == "sse" { "sse" } else { "http" },
                "url": hide(c, "url", &c.url),
            });
            if !c.headers.is_empty() {
                o["headers"] = Value::Object(fill_all(&c.headers));
            }
            o
        } else {
            let args: Vec<String> = c
                .args
                .iter()
                .enumerate()
                .map(|(i, a)| hide(c, &format!("arg:{i}"), a))
                .collect();
            let mut o = json!({ "command": c.command, "args": args });
            if !c.env.is_empty() {
                o["env"] = Value::Object(fill_all(&c.env));
            }
            o
        };
        servers.insert(c.name.clone(), v);
    }
    json!({ "mcpServers": servers })
}

/// 값이 비었거나 사이트 예시의 자리 표시인지.
pub fn is_placeholder(value: &str) -> bool {
    PLACEHOLDER.is_match(value)
}

/// 파이썬의 참·거짓 규칙(`a or b` 를 옮길 때).
fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

/// `data[k1] or data[k2] or …` 처럼 처음 참인 값.
fn first_truthy<'a>(data: &'a Map<String, Value>, keys: &[&str]) -> Option<&'a Value> {
    keys.iter().filter_map(|k| data.get(*k)).find(|v| truthy(v))
}

/// 설정 JSON 의 값 하나 → 글자. 없는 값은 빈 칸(채울 칸), 모양이 이상하면 None.
fn text_value(value: &Value) -> Option<String> {
    match value {
        Value::Null => Some(String::new()),
        Value::Bool(b) => Some(if *b { "true" } else { "false" }.into()),
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// `mcp__<이름>__` 에 쓸 수 있는 이름. 겹치면 -2, -3 을 붙인다.
pub fn clean_name(text: &str, taken: &HashSet<String>) -> String {
    static NOT_OK: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"[^a-z0-9_-]+").expect("이름 글자 규칙")); // i18n-ok: 개발자용 패닉 글
    static UNDERS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"_+").expect("밑줄 규칙")); // i18n-ok: 개발자용 패닉 글
    let lower = text.to_lowercase();
    let dashed = NOT_OK.replace_all(&lower, "-");
    let base = UNDERS.replace_all(&dashed, "_");
    let base = base.trim_matches(['-', '_']);
    // 1.x 는 빈 이름을 "연결"로 바꾼 뒤 글자 규칙에 걸려 "link" 가 된다. 결과가 같게 바로 "link" 로 둔다
    let base = if base.is_empty() { "link" } else { base };
    let mut name = base.to_string();
    let mut n = 2;
    while taken.contains(&name) {
        name = format!("{base}-{n}");
        n += 1;
    }
    name
}

/// `@notionhq/notion-mcp-server` → notion, `mcp-server-fetch` → fetch, `@playwright/mcp@latest` → playwright.
fn name_from_package(pkg: &str) -> String {
    let mut pkg = pkg.trim().to_string();
    if let Some(first) = pkg.chars().next() {
        let rest = &pkg[first.len_utf8()..];
        if rest.contains('@') {
            pkg = format!("{first}{}", rest.split('@').next().unwrap_or(""));
        }
    }
    let (scope, base) = pkg.rsplit_once('/').unwrap_or(("", pkg.as_str()));
    let mut base = base.strip_suffix(".git").unwrap_or(base).to_string();
    for cut in ["-mcp-server", "-mcp", "mcp-server-", "server-", "mcp-"] {
        base = base.replace(cut, "-");
    }
    let mut base = base.trim_matches(['-', '_', '.']).to_string();
    if base.is_empty() || SKIP_NAME.contains(&base.as_str()) {
        base = scope
            .trim_start_matches('@')
            .rsplit('/')
            .next()
            .unwrap_or("")
            .to_string();
    }
    if base.is_empty() { pkg } else { base }
}

fn name_from_url(url: &str) -> String {
    let host = host_of(url);
    host.split('.')
        .find(|p| !p.is_empty() && !SKIP_NAME.contains(p))
        .unwrap_or("link")
        .to_string()
}

fn is_web(text: &str) -> bool {
    text.starts_with("http://") || text.starts_with("https://")
}

/// 설정 JSON 의 서버 하나 → Connection. 모양이 아니면 None.
fn from_dict(name: &str, data: &Value, taken: &HashSet<String>) -> Option<Connection> {
    let data = data.as_object()?;
    let url = first_truthy(data, &["url", "serverUrl", "httpUrl"])
        .and_then(Value::as_str)
        .filter(|u| is_web(u))
        .unwrap_or("")
        .to_string();
    let mut command = data
        .get("command")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    if url.is_empty() && command.is_empty() {
        return None;
    }
    let mut args: Vec<String> = match data.get("args") {
        Some(Value::String(s)) if !s.is_empty() => split_command(s),
        Some(Value::Array(list)) => list.iter().filter_map(text_value).collect(),
        _ => vec![],
    };
    // "command": "npx -y pkg" 처럼 한 줄로 쓴 경우. 공백이 든 실제 경로는 나누지 않는다
    if !command.is_empty()
        && args.is_empty()
        && command.trim().contains(' ')
        && !Path::new(&command).exists()
    {
        let mut parts = split_command(&command).into_iter();
        command = parts.next().unwrap_or_default();
        args = parts.collect();
    }
    let table = |key: &str| -> Pairs {
        match data.get(key) {
            Some(Value::Object(m)) => m
                .iter()
                .filter_map(|(k, v)| text_value(v).map(|t| (k.clone(), t)))
                .collect(),
            _ => vec![],
        }
    };
    let name = if name.is_empty() {
        if url.is_empty() {
            let first = args
                .iter()
                .find(|a| !a.starts_with('-'))
                .unwrap_or(&command);
            name_from_package(first)
        } else {
            name_from_url(&url)
        }
    } else {
        name.to_string()
    };
    if !url.is_empty() {
        let kind = first_truthy(data, &["type", "transport"])
            .and_then(Value::as_str)
            .unwrap_or("");
        let transport = if kind.eq_ignore_ascii_case("sse") {
            "sse"
        } else {
            ""
        };
        return Some(Connection {
            name: clean_name(&name, taken),
            url,
            headers: table("headers"),
            transport: transport.into(),
            ..Connection::default()
        });
    }
    Some(Connection {
        name: clean_name(&name, taken),
        command,
        args,
        env: table("env"),
        ..Connection::default()
    })
}

/// 여러 설정 JSON 꼴에서 `{이름: 서버}` 를 꺼낸다.
fn servers_of(obj: &Value) -> Vec<(String, Value)> {
    let Some(map) = obj.as_object() else {
        return vec![];
    };
    let entries = |m: &Map<String, Value>| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
    for key in ["mcpServers", "servers", "mcp_servers"] {
        if let Some(Value::Object(m)) = map.get(key) {
            return entries(m);
        }
    }
    if let Some(inner @ Value::Object(_)) = map.get("mcp") {
        return servers_of(inner);
    }
    let server_like = |m: &Map<String, Value>| {
        ["command", "url", "serverUrl", "httpUrl"]
            .iter()
            .any(|k| m.contains_key(*k))
    };
    if server_like(map) {
        return vec![(String::new(), obj.clone())];
    }
    if !map.is_empty() && map.values().all(|v| v.as_object().is_some_and(server_like)) {
        return entries(map);
    }
    vec![]
}

/// 사이트에서 일부만 복사한 JSON 도 읽는다: 끝 쉼표, 바깥 중괄호 빠짐.
fn loads_loose(text: &str) -> Option<Value> {
    static TRAILING: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r",\s*([}\]])").expect("끝 쉼표 규칙")); // i18n-ok: 개발자용 패닉 글
    let text = TRAILING.replace_all(text, "$1");
    let wrapped = format!("{{{}}}", text.trim().trim_end_matches(','));
    [text.to_string(), wrapped]
        .iter()
        .find_map(|c| serde_json::from_str(c).ok())
}

/// 명령 한 줄을 셸처럼 나눈다. 따옴표가 안 닫혔으면 공백으로만 나눈다.
fn split_command(line: &str) -> Vec<String> {
    shlex::split(line).unwrap_or_else(|| line.split_whitespace().map(String::from).collect())
}

/// 명령 한 줄 → Connection. 모르는 꼴이면 None.
fn from_tokens(mut tokens: Vec<String>, taken: &HashSet<String>) -> Option<Connection> {
    static ASSIGN: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^[A-Za-z_][A-Za-z0-9_]*=").expect("환경 변수 규칙")); // i18n-ok: 개발자용 패닉 글
    let mut env: Pairs = vec![];
    while tokens.first().is_some_and(|t| ASSIGN.is_match(t)) {
        // KEY=값 npx …
        let t = tokens.remove(0);
        let (k, v) = t.split_once('=').unwrap_or((&t, ""));
        pair_set(&mut env, k, v.to_string());
    }
    if tokens.is_empty() {
        return None;
    }
    let head: Vec<String> = tokens.iter().take(3).map(|t| t.to_lowercase()).collect();
    let head: Vec<&str> = head.iter().map(String::as_str).collect();
    if head == ["claude", "mcp", "add-json"] && tokens.len() >= 5 {
        return from_dict(&tokens[3], &loads_loose(&tokens[4])?, taken);
    }
    if head == ["claude", "mcp", "add"] || head == ["codex", "mcp", "add"] {
        return from_add(&tokens[3..], taken);
    }
    let first = base_name(&tokens[0]).to_lowercase();
    if is_web(&first) || is_web(&tokens[0]) {
        return Some(Connection {
            name: clean_name(&name_from_url(&tokens[0]), taken),
            url: tokens[0].clone(),
            ..Connection::default()
        });
    }
    if RUNNERS.contains(&first.as_str()) {
        let args = tokens[1..].to_vec();
        let lead = args.first()?;
        if NOT_SERVER.contains(&lead.to_lowercase().as_str())
            || (first == "docker" && lead != "run")
        {
            return None;
        }
        let pkg = args
            .iter()
            .find(|a| !a.starts_with('-') && !["run", "exec", "dlx", "x"].contains(&a.as_str()))
            .map_or(first.as_str(), String::as_str);
        return Some(Connection {
            name: clean_name(&name_from_package(pkg), taken),
            command: tokens[0].clone(),
            args,
            env,
            ..Connection::default()
        });
    }
    None
}

/// `claude mcp add` / `codex mcp add` 의 나머지 인자.
fn from_add(tokens: &[String], taken: &HashSet<String>) -> Option<Connection> {
    const WITH_VALUE: &[&str] = &[
        "-t",
        "--transport",
        "-s",
        "--scope",
        "--client-id",
        "--client-secret",
        "--callback-port",
        "--bearer-token-env-var",
    ];
    let (mut env, mut headers): (Pairs, Pairs) = (vec![], vec![]);
    let mut transport = String::new();
    let mut rest: Vec<String> = vec![];
    let mut i = 0;
    while i < tokens.len() {
        let t = tokens[i].as_str();
        let next = tokens.get(i + 1);
        if t == "--" {
            rest.extend(tokens[i..].iter().cloned());
            break;
        }
        if let (true, Some(pair)) = (t == "-e" || t == "--env", next) {
            let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
            pair_set(&mut env, k, v.to_string());
            i += 2;
            continue;
        }
        if let (true, Some(pair)) = (t == "-H" || t == "--header", next) {
            let (k, v) = pair.split_once(':').unwrap_or((pair, ""));
            pair_set(&mut headers, k.trim(), v.trim().to_string());
            i += 2;
            continue;
        }
        if let (true, Some(url)) = (t == "--url", next) {
            rest.push(url.clone());
            i += 2;
            continue;
        }
        if let (true, Some(kind)) = (t == "-t" || t == "--transport", next) {
            transport = kind.clone();
        }
        if WITH_VALUE.contains(&t) {
            i += 2;
            continue;
        }
        if t.starts_with('-') && rest.is_empty() {
            i += 1;
            continue;
        }
        rest.push(t.to_string());
        i += 1;
    }
    let (name, body) = rest.split_first()?;
    let body: Vec<&String> = body.iter().filter(|t| *t != "--").collect();
    let first = body.first()?;
    if is_web(first) || transport == "http" || transport == "sse" {
        return Some(Connection {
            name: clean_name(name, taken),
            url: (*first).clone(),
            headers,
            transport: if transport == "sse" {
                "sse".into()
            } else {
                String::new()
            },
            ..Connection::default()
        });
    }
    Some(Connection {
        name: clean_name(name, taken),
        command: (*first).clone(),
        args: body[1..].iter().map(|s| (*s).clone()).collect(),
        env,
        ..Connection::default()
    })
}

/// 붙여 넣은 글 → 연결들. 알아볼 수 없으면 쉬운 말 오류.
pub fn parse(text: &str, taken: &HashSet<String>) -> Result<Vec<Connection>, String> {
    static FENCE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?m)^\s*```[\w-]*\s*$").expect("코드 블록 규칙")); // i18n-ok: 개발자용 패닉 글
    static JOIN: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\s*\\\s*\n\s*").expect("줄 잇기 규칙")); // i18n-ok: 개발자용 패닉 글
    static PROMPT: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^\s*[$>]\s*").expect("프롬프트 규칙")); // i18n-ok: 개발자용 패닉 글
    let text = FENCE.replace_all(text, "");
    let text = text.trim();
    if text.is_empty() {
        return Err(crate::tr!("붙여 넣은 글이 비어 있어요.").into());
    }
    let mut taken = taken.clone();
    let mut found: Vec<Connection> = vec![];
    if text.starts_with('{') || text.starts_with('"') {
        let servers = loads_loose(text)
            .map(|v| servers_of(&v))
            .unwrap_or_default();
        for (name, data) in servers {
            if let Some(conn) = from_dict(&name, &data, &taken) {
                taken.insert(conn.name.clone());
                found.push(conn);
            }
        }
    } else {
        let joined = JOIN.replace_all(text, " ");
        for line in joined.lines() {
            let line = PROMPT.replace(line, "");
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some(conn) = from_tokens(split_command(line), &taken) {
                taken.insert(conn.name.clone());
                found.push(conn);
            }
        }
    }
    if let Some(conn) = found.iter().find(|c| !c.risky().is_empty()) {
        return Err(crate::tr!(
            "'{name}' 설정에 프로그램이 켜지는 방식을 바꾸는 값({keys})이 들어 있어요. 안전을 위해 이 설정은 받지 않아요. \
             사이트의 원래 설정을 다시 복사해 주세요.",
            name = conn.name,
            keys = conn.risky().join(", ")
        ));
    }
    for c in &mut found {
        c.classify();
    }
    if found.is_empty() {
        return Err(crate::tr!(
            "연결 설정을 찾지 못했어요. 사이트의 설정 JSON 이나 `npx …`·`claude mcp add …` 명령, \
                    또는 https:// 주소를 그대로 붙여 넣어 주세요."
        )
        .into());
    }
    Ok(found)
}

/// 사용자가 Claude Code 에 직접 더한 연결(사용자 전체·이 폴더 전용, `~/.claude.json`). 읽기만 한다.
/// `home` 이 없으면 이 컴퓨터의 홈 폴더.
///
/// 폴더 안의 `.mcp.json` 은 남에게 받은 폴더일 수 있어서 가져오지 않는다(보안 리뷰 #44).
pub fn from_claude(home: Option<&Path>, folder: Option<&Path>) -> Vec<Connection> {
    let Some(home) = home.map(Path::to_path_buf).or_else(std::env::home_dir) else {
        return vec![];
    };
    let data: Value = std::fs::read_to_string(home.join(".claude.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or(Value::Null);
    let mut sources: Vec<&Value> = vec![];
    if data.is_object() {
        sources.push(&data);
        if let (Some(folder), Some(Value::Object(projects))) = (folder, data.get("projects"))
            && let Some(project) = projects.get(folder.to_string_lossy().as_ref())
        {
            sources.push(project);
        }
    }
    let mut found: Vec<Connection> = vec![];
    let mut names: HashSet<String> = HashSet::new();
    for source in sources {
        for (name, server) in servers_of(source) {
            if names.contains(&clean_name(&name, &HashSet::new())) {
                continue; // 사용자 전체와 이 폴더에 같은 이름이 있으면 하나만
            }
            if let Some(mut conn) = from_dict(&name, &server, &names)
                && conn.risky().is_empty()
            {
                conn.source = "Claude Code".into();
                conn.classify();
                names.insert(conn.name.clone());
                found.push(conn);
            }
        }
    }
    found
}

/// `connections.json`: 연결 목록. 못 읽으면 빈 목록, 파일 권한은 600(열쇠가 들어 있다).
pub struct Book {
    pub path: PathBuf,
    pub items: Vec<Connection>,
}

impl Book {
    pub fn open(path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        // 깨진 파일은 옆에 보관한다(이슈 418): 빈 목록으로 열린 뒤 다음 저장이 열쇠 든 연결을 덮어쓰지 않게
        let raw: Value = crate::store::read_json_or_keep(&path).unwrap_or(Value::Null);
        let items = raw
            .as_array()
            .map(|list| list.iter().filter_map(Self::read_item).collect());
        Self {
            path,
            items: items.unwrap_or_default(),
        }
    }

    /// 저장된 한 줄 → Connection. 칸 모양이 틀리면 그 칸은 버리고, 이름이 없으면 None.
    /// 예전에 저장한 연결도 읽을 때 주소·인자 속 열쇠를 비밀로 표시한다(이슈 424)
    pub fn read_item(item: &Value) -> Option<Connection> {
        let mut c = Self::read_raw(item)?;
        c.classify();
        Some(c)
    }

    fn read_raw(item: &Value) -> Option<Connection> {
        let item = item.as_object()?;
        let name = item.get("name")?.as_str()?.to_string();
        let text = |k: &str| item.get(k).and_then(Value::as_str).map(String::from);
        let texts = |k: &str| -> Vec<String> {
            item.get(k)
                .and_then(Value::as_array)
                .map(|l| {
                    l.iter()
                        .filter_map(Value::as_str)
                        .map(String::from)
                        .collect()
                })
                .unwrap_or_default()
        };
        let table = |k: &str| -> Pairs {
            item.get(k)
                .and_then(Value::as_object)
                .map(|m| {
                    m.iter()
                        .filter_map(|(a, b)| b.as_str().map(|b| (a.clone(), b.to_string())))
                        .collect()
                })
                .unwrap_or_default()
        };
        let tools = item
            .get("tools")
            .and_then(Value::as_array)
            .map(|list| {
                list.iter()
                    .filter_map(|t| {
                        let name = t.get("name")?.as_str()?;
                        let desc = t.get("description").and_then(Value::as_str).unwrap_or("");
                        Some(Tool::new(
                            name,
                            desc,
                            t.get("read_only") == Some(&Value::Bool(true)),
                        ))
                    })
                    .collect()
            })
            .unwrap_or_default();
        let base = Connection::default();
        Some(Connection {
            name,
            command: text("command").unwrap_or_default(),
            args: texts("args"),
            url: text("url").unwrap_or_default(),
            env: table("env"),
            headers: table("headers"),
            enabled: item.get("enabled").and_then(Value::as_bool).unwrap_or(true),
            tools,
            policy: item
                .get("policy")
                .and_then(Value::as_object)
                .map(|m| {
                    m.iter()
                        .filter_map(|(k, v)| {
                            let v = v.as_str()?;
                            ["auto", "ask", "block"]
                                .contains(&v)
                                .then(|| (k.clone(), v.to_string()))
                        })
                        .collect()
                })
                .unwrap_or_default(),
            source: text("source").unwrap_or(base.source),
            transport: text("transport").unwrap_or_default(),
            secret: texts("secret"),
            approved: item
                .get("approved")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            logged: item.get("logged").and_then(Value::as_bool).unwrap_or(false),
        })
    }

    pub fn names(&self) -> HashSet<String> {
        self.items.iter().map(|c| c.name.clone()).collect()
    }

    pub fn get(&self, name: &str) -> Option<&Connection> {
        self.items.iter().find(|c| c.name == name)
    }

    /// 같은 이름이면 바꾸고(목록 끝으로), 없으면 더한다. 저장하지 못하면 거짓.
    pub fn put(&mut self, mut conn: Connection) -> bool {
        conn.classify();
        self.items.retain(|c| c.name != conn.name);
        self.items.push(conn);
        self.save()
    }

    /// 지운다. 저장하지 못하면 거짓.
    pub fn remove(&mut self, name: &str) -> bool {
        self.items.retain(|c| c.name != name);
        self.save()
    }

    /// 도구 하나의 쓰기 방식을 정한다(이슈 146). 그런 연결·도구가 없거나 모르는 방식이면 거짓.
    pub fn set_mode(&mut self, name: &str, tool: &str, mode: &str) -> bool {
        if !["auto", "ask", "block"].contains(&mode) {
            return false;
        }
        let Some(conn) = self.items.iter_mut().find(|c| c.name == name) else {
            return false;
        };
        if !conn.tools.iter().any(|t| t.name == tool) {
            return false;
        }
        conn.policy.insert(tool.to_string(), mode.to_string());
        self.save()
    }

    /// 켜거나 끈다. 그런 연결이 없거나 저장하지 못하면 거짓.
    pub fn set_enabled(&mut self, name: &str, on: bool) -> bool {
        match self.items.iter_mut().find(|c| c.name == name) {
            Some(conn) => conn.enabled = on,
            None => return false,
        }
        self.save()
    }

    pub fn enabled(&self) -> Vec<&Connection> {
        self.items.iter().filter(|c| c.enabled).collect()
    }

    /// Claude Code 에 있는 연결 중 아직 Calcifer 에 없는 것(가져오기 단추에 보일 것).
    pub fn not_yet(&self, found: Vec<Connection>) -> Vec<Connection> {
        let names = self.names();
        found
            .into_iter()
            .filter(|c| !names.contains(&c.name))
            .collect()
    }

    /// 화면에 보낼 목록(열쇠 값 없음).
    pub fn views(&self) -> Vec<LinkView> {
        self.items.iter().map(Connection::view).collect()
    }

    /// 1.x 와 같은 모양(들여쓰기 1칸, 한글 그대로)으로 쓴다. 권한 600.
    pub fn save(&self) -> bool {
        let records = Value::Array(self.items.iter().map(Connection::record).collect());
        let mut out = Vec::new();
        let fmt = serde_json::ser::PrettyFormatter::with_indent(b" ");
        let mut ser = serde_json::Serializer::with_formatter(&mut out, fmt);
        if records.serialize(&mut ser).is_err() {
            return false;
        }
        let Ok(text) = String::from_utf8(out) else {
            return false;
        };
        crate::store::write_atomic(&self.path, &text, true).is_ok()
    }
}

/// 열쇠 값을 `CALCIFER_KEY_1, 2 …` 환경 변수에 넣고 그 이름을 돌려준다.
struct Keyer<'a> {
    env: &'a mut Pairs,
    count: usize,
}

impl Keyer<'_> {
    fn secret(&mut self, value: &str) -> String {
        self.count += 1;
        let name = format!("CALCIFER_KEY_{}", self.count);
        self.env.push((name.clone(), value.to_string()));
        name
    }
}

/// 이번 단계에 넘길 연결: 켜져 있고 칸이 다 찼고 안전한 것. 읽기 단계에서는 읽기 도구가 있는 것만
/// (쓸 수 없는 연결까지 매번 켜지 않는다).
pub fn usable(links: &[Connection], write: bool) -> Vec<&Connection> {
    links
        .iter()
        .filter(|c| {
            c.enabled
                && (!c.unusual() || c.approved)
                && c.missing().is_empty()
                && c.risky().is_empty()
                && tool_name_ok(&c.name)
                && (if write {
                    c.write_tools().is_none_or(|t| !t.is_empty())
                } else {
                    !c.read_tools().is_empty()
                })
        })
        .collect()
}

/// Windows 에서 npx 같은 .cmd 실행기는 `cmd /c` 로 감싸야 Claude Code 가 켤 수 있다.
fn launcher(command: &str, args: &[String]) -> (String, Vec<String>) {
    if cfg!(windows) {
        let name = base_name(command).to_lowercase();
        let name = name.strip_suffix(".cmd").unwrap_or(&name);
        if ["npx", "pnpm", "bunx"].contains(&name) {
            let mut all = vec!["/c".to_string(), command.to_string()];
            all.extend(args.iter().cloned());
            return ("cmd".into(), all);
        }
    }
    (command.to_string(), args.to_vec())
}

/// Claude Code 인자(`--mcp-config`, `--allowedTools`)와 환경 변수.
/// env·헤더 열쇠는 `${CALCIFER_KEY_n}` 으로만 설정에 들어가고 값은 환경 변수로만 넘긴다.
pub fn for_claude(links: &[Connection], write: bool) -> (Vec<String>, Vec<(String, String)>) {
    let mut servers = Map::new();
    let mut env: Pairs = vec![];
    let mut allowed: Vec<String> = vec![];
    // 허락하지 않은 도구는 거절 목록으로도 넘긴다(이슈 452). 사용자의 Claude Code 설정에 `mcp__이름__*` 허락이 있으면
    // 허용 목록에 없어도 실행되고(2.1.355 에서 확인), 거절은 허락보다 먼저다. 거절한 도구는 AI 에게 보이지도 않는다
    let mut denied: Vec<String> = vec![];
    let mut keys = Keyer {
        env: &mut env,
        count: 0,
    };
    for c in usable(links, write) {
        denied.extend(
            c.tools
                .iter()
                .filter(|t| match c.mode(t) {
                    "auto" => false,
                    "ask" => !write,
                    _ => true,
                })
                // Claude Code 는 이름의 특수 글자를 `_` 로 바꿔 부른다
                .map(|t| {
                    let name: String = t
                        .name
                        .chars()
                        .map(|ch| match ch {
                            'a'..='z' | 'A'..='Z' | '0'..='9' | '_' | '-' => ch,
                            _ => '_',
                        })
                        .collect();
                    format!("mcp__{}__{name}", c.name)
                }),
        );
        // 인자·주소에 든 열쇠도 `${CALCIFER_KEY_n}` 로 바꾼다. Claude Code 가 args·url 안 변수를 펼친다(이슈 424)
        let args: Vec<String> = c
            .args
            .iter()
            .enumerate()
            .map(|(i, a)| {
                if c.has_secret(&format!("arg:{i}")) {
                    format!("${{{}}}", keys.secret(a))
                } else {
                    a.clone()
                }
            })
            .collect();
        let url = if c.has_secret("url") {
            format!("${{{}}}", keys.secret(&c.url))
        } else {
            c.url.clone()
        };
        let mut hide = |pairs: &Pairs| -> Value {
            Value::Object(
                pairs
                    .iter()
                    .map(|(k, v)| (k.clone(), Value::String(format!("${{{}}}", keys.secret(v)))))
                    .collect(),
            )
        };
        let server = if c.url.is_empty() {
            let (command, args) = launcher(&c.command, &args);
            json!({"command": command, "args": args, "env": hide(&c.env)})
        } else {
            let kind = if c.transport == "sse" { "sse" } else { "http" };
            json!({"type": kind, "url": url, "headers": hide(&c.headers)})
        };
        servers.insert(c.name.clone(), server);
        if write {
            // 연결 전체(`*`)는 도구 목록을 아직 읽지 않았을 때만 연다. 읽었으면 화면에서 본 도구만 하나씩 연다:
            // 서버가 나중에 더한 도구가 카드에 보이지도 않은 채 열리지 않게(이슈 452 보안 점검, Codex 와 같은 규칙)
            if c.tools.is_empty() {
                allowed.push(format!("mcp__{}__*", c.name));
            } else {
                allowed.extend(
                    c.tools
                        .iter()
                        .filter(|t| c.mode(t) != "block" && tool_name_ok(&t.name))
                        .map(|t| format!("mcp__{}__{}", c.name, t.name)),
                );
            }
        } else {
            allowed.extend(
                c.read_tools()
                    .iter()
                    .map(|t| format!("mcp__{}__{t}", c.name)),
            );
        }
    }
    if servers.is_empty() {
        return (vec![], vec![]);
    }
    let mut args = vec![
        "--mcp-config".to_string(),
        json!({"mcpServers": servers}).to_string(),
    ];
    if !allowed.is_empty() {
        args.push("--allowedTools".into());
        args.push(allowed.join(","));
    }
    if !denied.is_empty() {
        args.push("--disallowedTools".into());
        args.push(denied.join(","));
    }
    (args, env)
}

/// Codex `-c` 값(TOML 조각).
pub(crate) fn toml(value: &Value) -> String {
    match value {
        Value::Array(list) => format!("[{}]", list.iter().map(toml).collect::<Vec<_>>().join(", ")),
        Value::Object(map) => {
            let items: Vec<String> = map
                .iter()
                .map(|(k, v)| format!("{} = {}", Value::String(k.clone()), toml(v)))
                .collect();
            format!("{{ {} }}", items.join(", "))
        }
        other => other.to_string(),
    }
}

/// Codex 에 실제로 붙는 연결. 붙지 않는 것까지 '확인하면 쓸 수 있다'고 알리지 않게 안내도 이것으로 만든다(이슈 303)
pub fn codex_links(links: &[Connection], write: bool) -> Vec<&Connection> {
    let mut env: Pairs = vec![];
    usable(links, write)
        .into_iter()
        .filter(|c| {
            // Codex 는 옛 방식(SSE) 주소 연결을 켜지 못한다. 설정 안 변수도 펼치지 않아(url 은 글자 그대로) 주소에 든 열쇠는
            // 명령줄 말고 넘길 길이 없어 넘기지 않는다(이슈 424). 윈도는 인자의 열쇠를 셸로 감싸 펼칠 안전한 길이 없다
            let secret_arg = (0..c.args.len()).any(|i| c.has_secret(&format!("arg:{i}")));
            if c.transport == "sse"
                || (!c.url.is_empty() && c.has_secret("url"))
                || (c.url.is_empty() && secret_arg && cfg!(windows))
            {
                return false;
            }
            if !c.url.is_empty() {
                return true;
            }
            // 앞 연결과 같은 이름의 다른 열쇠: 섞이지 않게 뒤 연결은 넘기지 않는다
            if c.env
                .iter()
                .any(|(k, v)| pair_get(&env, k).is_some_and(|old| old != v))
            {
                return false;
            }
            for (k, v) in &c.env {
                pair_set(&mut env, k, v.clone());
            }
            true
        })
        .collect()
}

/// Codex `-c mcp_servers.…` 인자와 환경 변수. stdio 열쇠는 원래 이름 그대로 Codex 환경에 넣고 `env_vars` 로 넘긴다.
pub fn for_codex(links: &[Connection], write: bool) -> (Vec<String>, Vec<(String, String)>) {
    let mut args: Vec<String> = vec![];
    let mut env: Pairs = vec![];
    let mut count = 0;
    for c in codex_links(links, write) {
        let secret_args: Vec<usize> = (0..c.args.len())
            .filter(|i| c.has_secret(&format!("arg:{i}")))
            .collect();
        let mut keys = Keyer {
            env: &mut env,
            count,
        };
        let mut sets: Vec<(&str, Value)> = vec![];
        if c.url.is_empty() {
            for (k, v) in &c.env {
                pair_set(keys.env, k, v.clone());
            }
            let mut names: Vec<String> = c.env.iter().map(|(k, _)| k.clone()).collect();
            if secret_args.is_empty() {
                sets.push(("command", json!(c.command)));
                sets.push(("args", json!(c.args)));
            } else {
                // 인자에 든 열쇠는 `/bin/sh -c 'exec … "$CALCIFER_KEY_n"'` 로 감싸 환경 변수로만 넘긴다(이슈 424)
                let mut words = vec![sh_quote(&c.command)];
                for (i, a) in c.args.iter().enumerate() {
                    if secret_args.contains(&i) {
                        let name = keys.secret(a);
                        words.push(format!("\"${name}\""));
                        names.push(name);
                    } else {
                        words.push(sh_quote(a));
                    }
                }
                sets.push(("command", json!("/bin/sh")));
                sets.push(("args", json!(["-c", format!("exec {}", words.join(" "))])));
            }
            if !names.is_empty() {
                sets.push(("env_vars", json!(names)));
            }
        } else {
            sets.push(("url", json!(c.url)));
            let mut heads = c.headers.clone();
            let auth = heads
                .iter()
                .position(|(k, _)| k == "Authorization")
                .map(|i| heads.remove(i).1);
            match auth {
                Some(token) if token.starts_with(BEARER) => {
                    let name = keys.secret(&token[BEARER.len()..]);
                    sets.push(("bearer_token_env_var", json!(name)));
                }
                Some(other) if !other.is_empty() => heads.push(("Authorization".into(), other)),
                _ => {}
            }
            if !heads.is_empty() {
                let named: Map<String, Value> = heads
                    .iter()
                    .map(|(h, v)| (h.clone(), Value::String(keys.secret(v))))
                    .collect();
                sets.push(("env_http_headers", Value::Object(named)));
            }
        }
        count = keys.count;
        if !write {
            sets.push(("enabled_tools", json!(c.read_tools())));
        } else if let Some(list) = c.write_tools() {
            sets.push(("enabled_tools", json!(list)));
        }
        if write {
            // `codex exec` 는 물어볼 화면이 없어 승인이 필요한 도구를 모두 거절한다. 사용자가 확인한 단계에서만, 화면에서 본
            // 막지 않은 도구를 하나씩 승인한다(이슈 441). 연결 전체를 승인하면 서버가 나중에 더한 도구까지 열린다
            let approved: Map<String, Value> = c
                .tools
                .iter()
                .filter(|t| c.mode(t) != "block" && tool_name_ok(&t.name))
                .map(|t| (t.name.clone(), json!({"approval_mode": "approve"})))
                .collect();
            if !approved.is_empty() {
                sets.push(("tools", Value::Object(approved)));
            }
        }
        for (key, value) in sets {
            args.push("-c".into());
            args.push(format!("mcp_servers.{}.{key}={}", c.name, toml(&value)));
        }
    }
    (args, env)
}

/// 셸 한 낱말로 감싼다(작은따옴표 안은 아무것도 펼쳐지지 않는다).
fn sh_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}

/// 켜진 내 컴퓨터 연결이 쓰는 실행 파일 이름(PATH 보강용).
pub fn commands(links: &[Connection]) -> Vec<String> {
    let all: BTreeSet<String> = links
        .iter()
        .filter(|c| c.enabled && !c.command.is_empty())
        .map(|c| c.command.clone())
        .collect();
    all.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 흔한 실행기가 아닌 프로그램은 실행 확인(approved) 전에는 AI 에게 넘기지 않는다(보안 리뷰).
    #[test]
    fn unusual_program_needs_approval_before_use() {
        let mut c = Connection {
            name: "helper".into(),
            command: "/bin/sh".into(),
            args: vec!["-c".into(), "echo".into()],
            ..Connection::default()
        };
        assert!(c.unusual());
        assert!(usable(std::slice::from_ref(&c), true).is_empty());
        c.approved = true;
        assert_eq!(usable(std::slice::from_ref(&c), true).len(), 1);
        assert_eq!(c.record()["approved"], Value::Bool(true));
        let npx = Connection {
            name: "n".into(),
            command: "npx".into(),
            ..Connection::default()
        };
        assert_eq!(
            usable(std::slice::from_ref(&npx), true).len(),
            1,
            "흔한 실행기는 확인 없이 쓴다"
        );
        assert!(npx.record().get("approved").is_none(), "1.x 모양 그대로");
    }

    /// 팀 꾸러미로 나눌 때 열쇠 값은 하나도 나가지 않고, 받는 쪽이 같은 길로 다시 읽을 수 있다(이슈 143).
    #[test]
    fn share_config_never_carries_keys() {
        let secret = "sk-ant-api03-abcdefghijklmnopqrstuvwxyz0123456789";
        let stdio = Connection {
            name: "notion".into(),
            command: "npx".into(),
            args: vec![
                "-y".into(),
                "@notionhq/notion-mcp-server".into(),
                format!("--key={secret}"),
            ],
            env: vec![("NOTION_TOKEN".into(), "ntn_realvalue123".into())],
            ..Connection::default()
        };
        let http = Connection {
            name: "linear".into(),
            url: "https://mcp.example.com/mcp".into(),
            headers: vec![("Authorization".into(), "Bearer abc.def.ghi".into())],
            ..Connection::default()
        };
        let v = share_config(&[&stdio, &http]);
        let text = v.to_string();
        for leak in [secret, "ntn_realvalue123", "abc.def.ghi"] {
            assert!(!text.contains(leak), "{leak} 가 새어 나감: {text}");
        }
        assert_eq!(v["mcpServers"]["notion"]["env"]["NOTION_TOKEN"], SHARE_FILL);
        assert_eq!(
            v["mcpServers"]["linear"]["url"],
            "https://mcp.example.com/mcp"
        );
        let back = parse(&text, &none()).unwrap();
        assert_eq!(back.len(), 2, "받는 쪽 '연결 추가'가 그대로 읽는다");
    }

    /// 이슈 424: 주소 쿼리·인자에 처음부터 든 열쇠도 비밀로 표시하고, 자리 표시·패키지 이름은 그대로 둔다
    #[test]
    fn pasted_keys_in_url_and_args_are_secret() {
        let key = "sk-ant-api03-abcdefghijklmnopqrstuvwxyz0123456789";
        let c = one(&format!(
            "npx -y @acme/mcp-server --port 3000 --api-key {key}"
        ));
        assert!(c.has_secret("arg:5"), "{:?} {:?}", c.args, c.secret);
        assert!(
            !c.has_secret("arg:1") && !c.has_secret("arg:3"),
            "패키지·포트는 비밀이 아니에요"
        );
        let c = one("npx -y acme-mcp --token=a1b2c3d4e5");
        assert!(c.has_secret("arg:2"), "열쇠 이름 옵션의 값");
        let c = one("npx -y acme-mcp --token=<YOUR_TOKEN>");
        assert!(c.secret.is_empty(), "자리 표시는 아직 열쇠가 아니에요");
        let c = one("https://mcp.acme.com/sse?token=abc123&team=x");
        assert!(c.has_secret("url"));
        let c = one("https://mcp.acme.com/s/a8F3kQ9zL2mN7pR4tV6wX1yB/sse");
        assert!(c.has_secret("url"), "경로 속 무작위 조각");
        let c = one("https://mcp.acme.com/mcp");
        assert!(c.secret.is_empty());
        let c = one("npx -y mcp-remote https://mcp.acme.com/sse?api_key=q1w2e3r4");
        assert!(
            c.has_secret("arg:2"),
            "인자로 넘기는 주소 속 열쇠 {:?}",
            c.args
        );
        assert!(c.secret_values().contains(&"q1w2e3r4".to_string()));
        let c = one(
            r#"npx -y mcp-remote https://mcp.acme.com/sse --header "Authorization: Bearer zz11yy22""#,
        );
        assert!(c.has_secret("arg:4"), "머리 인자 {:?}", c.args);
        let c =
            one(r#"npx -y mcp-remote https://mcp.acme.com/sse --header "Authorization:${AUTH}""#);
        assert!(!c.has_secret("arg:4"), "환경 변수 자리는 열쇠가 아니에요");
        let c = one("docker run -i --rm -e GITHUB_TOKEN=abc123def ghcr.io/x/server");
        assert!(
            c.secret.iter().any(|s| s.starts_with("arg:")),
            "이름=값 인자 {:?}",
            c.args
        );
        // 예전에 저장한 연결도 읽을 때 표시해요
        let raw = json!({"name": "old", "url": "https://x.example.com/mcp?api_key=zz99yy88"});
        let old = Book::read_item(&raw).unwrap();
        assert!(old.has_secret("url"));
        assert!(
            old.secret_values().contains(&"zz99yy88".to_string()),
            "오류 글의 열쇠 조각도 가려요"
        );
    }

    /// 이슈 424: 표시된 열쇠는 꾸러미에서 빠지고, Claude·Codex 에 명령줄 인자로 넘어가지 않아요
    #[test]
    fn pasted_keys_never_go_on_the_command_line() {
        let key = "a8F3kQ9zL2mN7pR4tV6wX1yBzz"; // gitleaks:allow 시험용 가짜 값
        let mut stdio = one(&format!("npx -y acme-mcp --api-key {key}"));
        stdio.tools = vec![Tool::new("read", "", true)];
        let mut http = one(&format!("https://mcp.acme.com/mcp?token={key}"));
        http.name = "web".into();
        http.tools = vec![Tool::new("read", "", true)];
        let text = share_config(&[&stdio, &http]).to_string();
        assert!(!text.contains(key), "꾸러미: {text}");
        let both = [stdio.clone(), http.clone()];
        let (args, env) = for_claude(&both, false);
        assert!(
            !args.iter().any(|a| a.contains(key)),
            "Claude 인자: {args:?}"
        );
        assert!(env.iter().any(|(_, v)| v == key), "값은 환경 변수로");
        let cfg: Value = serde_json::from_str(after(&args, "--mcp-config")).unwrap();
        assert!(
            cfg["mcpServers"]["web"]["url"]
                .as_str()
                .unwrap()
                .starts_with("${CALCIFER_KEY_")
        );
        let (args, env) = for_codex(&both, false);
        assert!(
            !args.iter().any(|a| a.contains(key)),
            "Codex 인자: {args:?}"
        );
        assert!(
            !args.iter().any(|a| a.starts_with("mcp_servers.web.")),
            "주소에 든 열쇠는 Codex 에 넘길 길이 없어 연결을 넘기지 않아요"
        );
        if cfg!(unix) {
            assert!(
                args.iter()
                    .any(|a| a == "mcp_servers.acme.command=\"/bin/sh\""),
                "{args:?}"
            );
            assert!(env.iter().any(|(_, v)| v == key));
        }
    }

    /// 도구마다 그냥 쓰기·묻기·막기(이슈 146): 질문 단계·확인한 뒤 단계에 넘기는 도구가 바뀐다.
    #[test]
    fn tool_modes_decide_what_each_stage_gets() {
        let mut c = Connection {
            name: "notion".into(),
            command: "npx".into(),
            tools: vec![
                Tool::new("search", "", true),
                Tool::new("create_page", "", false),
                Tool::new("delete_page", "", false),
            ],
            ..Connection::default()
        };
        assert_eq!(c.read_tools(), ["search"]);
        assert_eq!(c.write_tools(), None, "막은 것이 없으면 모든 도구");
        c.policy.insert("create_page".into(), "auto".into());
        c.policy.insert("delete_page".into(), "block".into());
        c.policy.insert("search".into(), "weird".into());
        assert_eq!(c.read_tools(), ["search", "create_page"]);
        assert_eq!(c.write_tools().unwrap(), ["search", "create_page"]);
        let (args, _) = for_claude(std::slice::from_ref(&c), true);
        let allowed = &args[args.iter().position(|a| a == "--allowedTools").unwrap() + 1];
        assert!(!allowed.contains("delete_page") && !allowed.contains("mcp__notion__*"));
        let back = [Book::read_item(&c.record()).unwrap()];
        assert_eq!(
            back[0].policy.get("delete_page").map(String::as_str),
            Some("block")
        );
        assert!(
            !back[0].policy.contains_key("search"),
            "모르는 방식은 버린다"
        );
        c.policy.insert("search".into(), "block".into());
        c.policy.insert("create_page".into(), "block".into());
        assert!(
            usable(std::slice::from_ref(&c), true).is_empty(),
            "모두 막으면 넘기지 않는다"
        );
    }

    const NOTION_JSON: &str = r#"
{
  "mcpServers": {
    "notionApi": {
      "command": "npx",
      "args": ["-y", "@notionhq/notion-mcp-server"],
      "env": {"NOTION_TOKEN": "ntn_****"}
    }
  }
}"#;

    fn none() -> HashSet<String> {
        HashSet::new()
    }

    fn one(text: &str) -> Connection {
        parse(text, &none())
            .unwrap_or_else(|e| panic!("{e}"))
            .remove(0)
    }

    fn miss(place: &str, key: &str) -> Vec<(String, String)> {
        vec![(place.to_string(), key.to_string())]
    }

    fn temp(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("calcifer-links-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn sorted(mut pairs: Pairs) -> Pairs {
        pairs.sort();
        pairs
    }

    #[test]
    fn four_forms_same_card() {
        // 설정 JSON·claude mcp add·npx 명령·주소 네 꼴을 붙여 넣으면 같은 모양의 연결이 나와요.
        let a = one(NOTION_JSON);
        let b = one(
            "claude mcp add notionApi -e NOTION_TOKEN=<your-token> -- npx -y @notionhq/notion-mcp-server",
        );
        let c = one("NOTION_TOKEN=YOUR_TOKEN npx -y @notionhq/notion-mcp-server");
        for conn in [&a, &b, &c] {
            assert_eq!(conn.command, "npx");
            assert_eq!(conn.args, ["-y", "@notionhq/notion-mcp-server"]);
            assert_eq!(conn.missing(), miss("env", "NOTION_TOKEN"));
        }
        assert_eq!(a.name, "notionapi");
        assert_eq!(c.name, "notion");
        let d = one("https://mcp.notion.com/mcp");
        assert_eq!(
            (d.name.as_str(), d.kind(), d.url.as_str()),
            ("notion", "http", "https://mcp.notion.com/mcp")
        );
    }

    #[test]
    fn more_shapes() {
        // VS Code(servers)·서버 하나·중괄호 빠진 조각·끝 쉼표·코드 블록·$ 프롬프트·줄 잇기도 알아봐요.
        assert_eq!(one(r#"{"servers": {"gh": {"type": "http", "url": "https://api.githubcopilot.com/mcp/"}}}"#).name, "gh");
        assert_eq!(
            one(r#"{"command": "uvx", "args": ["mcp-server-fetch"]}"#).name,
            "fetch"
        );
        assert_eq!(
            one(r#""pw": {"command": "npx", "args": ["@playwright/mcp@latest"],},"#).name,
            "pw"
        );
        assert_eq!(
            one("```bash\n$ npx @playwright/mcp@latest\n```").name,
            "playwright"
        );
        let multi = one("claude mcp add --transport http \\\n  linear https://mcp.linear.app/mcp");
        assert_eq!(
            (multi.name.as_str(), multi.url.as_str()),
            ("linear", "https://mcp.linear.app/mcp")
        );
        let add_json = one(
            r#"claude mcp add-json weather '{"type":"stdio","command":"node","args":["w.js"]}'"#,
        );
        assert_eq!(
            (add_json.name.as_str(), add_json.command.as_str()),
            ("weather", "node")
        );
        let codex = one("codex mcp add ctx --env API=1 -- npx -y @upstash/context7-mcp");
        assert_eq!(codex.name, "ctx");
        assert_eq!(codex.env, vec![("API".to_string(), "1".to_string())]);
    }

    #[test]
    fn header_bearer_fill() {
        // 'Bearer <token>' 헤더는 토큰만 넣어도 앞말이 붙어요.
        let mut conn = one(
            r#"claude mcp add --transport http api https://x.example.com/mcp --header "Authorization: Bearer <token>""#,
        );
        assert_eq!(conn.missing(), miss("header", "Authorization"));
        assert!(conn.fill("header", "Authorization", "abc123"));
        assert_eq!(
            pair_get(&conn.headers, "Authorization"),
            Some("Bearer abc123")
        );
        assert!(conn.missing().is_empty());
    }

    #[test]
    fn path_placeholder_arg() {
        let mut conn = one("npx -y @modelcontextprotocol/server-filesystem /path/to/allowed/files");
        assert_eq!(conn.name, "filesystem");
        assert_eq!(conn.missing(), miss("arg", "2"));
        assert_eq!(conn.label("arg", "2"), "폴더 경로");
        assert!(conn.view().missing[0].path);
        conn.fill("arg", "2", "/Users/me/메뉴판");
        assert_eq!(conn.args.last().unwrap(), "/Users/me/메뉴판");
        assert!(conn.secret.is_empty()); // 경로는 열쇠가 아니라 가리지 않아요
    }

    #[test]
    fn unknown_is_friendly() {
        for text in ["", "안녕하세요", "ls -al", "{}"] {
            let err = parse(text, &none()).unwrap_err();
            assert!(err.ends_with("요.") || err.ends_with("세요."), "{err}");
        }
    }

    #[test]
    fn names_unique_and_safe() {
        let two = parse(
            r#"{"mcpServers": {"My Notion!": {"command": "npx", "args": ["a"]}, "my-notion": {"command": "npx", "args": ["b"]}}}"#,
            &none(),
        )
        .unwrap();
        assert_eq!(
            two.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(),
            ["my-notion", "my-notion-2"]
        );
        let taken: HashSet<String> = ["a".to_string()].into();
        assert_eq!(parse("npx -y a", &taken).unwrap()[0].name, "a-2");
        assert_eq!(clean_name("x__y", &none()), "x_y");
        assert_eq!(clean_name("연결!!", &none()), "link");
    }

    #[test]
    fn save_load_private() {
        // 저장하고 다시 읽으면 같아요. 열쇠가 들어 있어 파일은 나만 읽을 수 있어요(600).
        let dir = temp("save");
        let path = dir.join("connections.json");
        let mut book = Book::open(&path);
        let mut conn = one(NOTION_JSON);
        conn.fill("env", "NOTION_TOKEN", "ntn_real");
        conn.tools = vec![
            Tool::new("search", "찾기", true),
            Tool::new("create_page", "만들기", false),
        ];
        assert!(book.put(conn.clone()));
        let again = Book::open(&path);
        assert_eq!(again.items, vec![conn.clone()]);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }
        let mut again = again;
        assert!(again.set_enabled("notionapi", false));
        assert!(!Book::open(&path).items[0].enabled);
        assert!(!again.set_enabled("없음", true));
        assert!(again.remove(&conn.name));
        assert!(Book::open(&path).items.is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn reads_1x_file() {
        // 1.x 가 쓴 connections.json(asdict, indent=1)을 그대로 읽고, 다시 쓰면 같은 칸·순서예요.
        let dir = temp("legacy");
        let path = dir.join("connections.json");
        let legacy = r#"[
 {
  "name": "notionapi",
  "command": "npx",
  "args": [
   "-y",
   "@notionhq/notion-mcp-server"
  ],
  "url": "",
  "env": {
   "NOTION_TOKEN": "ntn_real"
  },
  "headers": {},
  "enabled": true,
  "tools": [
   {
    "name": "search",
    "description": "찾기",
    "read_only": true
   }
  ],
  "source": "붙여넣기",
  "transport": "",
  "secret": []
 }
]"#;
        std::fs::write(&path, legacy).unwrap();
        let book = Book::open(&path);
        assert_eq!(book.items[0].read_tools(), ["search"]);
        assert!(book.save());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), legacy);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn broken_file_is_empty() {
        let dir = temp("broken");
        let path = dir.join("connections.json");
        std::fs::write(&path, "{깨짐").unwrap();
        assert!(Book::open(&path).items.is_empty());
        std::fs::write(
            &path,
            r#"[{"name": 3}, {"name": "ok", "command": "npx", "tools": [{"bad": 1}]}]"#,
        )
        .unwrap();
        let book = Book::open(&path);
        assert_eq!(
            book.items
                .iter()
                .map(|c| c.name.as_str())
                .collect::<Vec<_>>(),
            ["ok"]
        );
        assert!(book.items[0].tools.is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn book_ignores_bad_fields() {
        let dir = temp("fields");
        let path = dir.join("c.json");
        std::fs::write(
            &path,
            r#"[{"name": "n", "env": ["x"], "enabled": "false", "args": "a b", "url": {}}]"#,
        )
        .unwrap();
        let conn = &Book::open(&path).items[0];
        assert_eq!(
            (
                conn.env.is_empty(),
                conn.enabled,
                conn.args.is_empty(),
                conn.url.as_str()
            ),
            (true, true, true, "")
        );
        assert!(conn.missing().is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn from_claude_reads_only() {
        // Claude Code 설정(전체·이 폴더 전용)의 연결을 읽어 오고 파일은 고치지 않아요.
        // 폴더 안 .mcp.json 은 남에게 받은 폴더일 수 있어 가져오지 않아요(보안 리뷰).
        let dir = temp("claude");
        let home = dir.join("home");
        let folder = dir.join("가게");
        std::fs::create_dir_all(&home).unwrap();
        std::fs::create_dir_all(&folder).unwrap();
        let cfg = json!({
            "mcpServers": {"notion": {"command": "npx", "args": ["n"]}},
            "projects": {folder.to_string_lossy(): {"mcpServers": {"linear": {"type": "http", "url": "https://mcp.linear.app/mcp"}}}}
        });
        std::fs::write(home.join(".claude.json"), cfg.to_string()).unwrap();
        std::fs::write(
            folder.join(".mcp.json"),
            r#"{"mcpServers": {"fs": {"command": "npx", "args": ["f"]}}}"#,
        )
        .unwrap();
        let before = std::fs::read_to_string(home.join(".claude.json")).unwrap();
        let found = from_claude(Some(&home), Some(&folder));
        let mut names: Vec<&str> = found.iter().map(|c| c.name.as_str()).collect();
        names.sort();
        assert_eq!(names, ["linear", "notion"]);
        assert!(found.iter().all(|c| c.source == "Claude Code"));
        assert_eq!(
            std::fs::read_to_string(home.join(".claude.json")).unwrap(),
            before
        );
        assert!(from_claude(Some(&dir.join("없음")), None).is_empty());
        // 이미 Calcifer 에 있는 이름은 가져오기 목록에서 빠져요
        let mut book = Book::open(dir.join("connections.json"));
        book.put(found[0].clone());
        assert_eq!(book.not_yet(found).len(), 1);
        std::fs::remove_dir_all(dir).unwrap();
    }

    fn conns() -> Vec<Connection> {
        let mut notion = one(NOTION_JSON);
        notion.fill("env", "NOTION_TOKEN", "ntn_secret");
        notion.tools = vec![
            Tool::new("search", "", true),
            Tool::new("create_page", "", false),
        ];
        let mut api = one(
            r#"claude mcp add --transport http api https://x.example.com/mcp -H "Authorization: Bearer <t>""#,
        );
        api.fill("header", "Authorization", "tok_secret");
        api.tools = vec![Tool::new("read", "", true)];
        let mut off = one("npx -y offline-mcp");
        off.enabled = false;
        let todo = one("KEY=<your-key> npx -y todo-mcp"); // 열쇠를 아직 안 채움
        vec![notion, api, off, todo]
    }

    fn after<'a>(args: &'a [String], flag: &str) -> &'a str {
        let i = args
            .iter()
            .position(|a| a == flag)
            .unwrap_or_else(|| panic!("{flag} 없음"));
        &args[i + 1]
    }

    #[test]
    fn claude_read_stage() {
        // 질문 단계: 켜지고 다 채운 연결만, 허용은 읽기 도구만. 열쇠는 인자에 없고 환경 변수에만 있어요.
        let (args, env) = for_claude(&conns(), false);
        let cfg: Value = serde_json::from_str(after(&args, "--mcp-config")).unwrap();
        let mut names: Vec<&String> = cfg["mcpServers"].as_object().unwrap().keys().collect();
        names.sort();
        assert_eq!(names, ["api", "notionapi"]);
        assert_eq!(
            after(&args, "--allowedTools"),
            "mcp__notionapi__search,mcp__api__read"
        );
        let joined = args.join(" ");
        assert!(!joined.contains("ntn_secret") && !joined.contains("tok_secret"));
        let mut values: Vec<&str> = env.iter().map(|(_, v)| v.as_str()).collect();
        values.sort();
        assert_eq!(values, ["Bearer tok_secret", "ntn_secret"]);
        let slot = cfg["mcpServers"]["notionapi"]["env"]["NOTION_TOKEN"]
            .as_str()
            .unwrap();
        assert!(slot.starts_with("${CALCIFER_KEY_"));
        assert!(env.iter().any(|(k, _)| slot == format!("${{{k}}}")));
    }

    #[test]
    fn claude_write_stage() {
        let (args, _) = for_claude(&conns(), true);
        assert_eq!(
            after(&args, "--allowedTools"),
            "mcp__notionapi__search,mcp__notionapi__create_page,mcp__api__read"
        );
    }

    #[test]
    fn nothing_enabled() {
        assert_eq!(for_claude(&[], false), (vec![], vec![]));
        assert_eq!(for_codex(&[], true), (vec![], vec![]));
    }

    #[test]
    fn codex() {
        // Codex: -c mcp_servers 로 넘기고, 질문 단계에는 enabled_tools 로 읽기 도구만. 열쇠는 환경 변수로만.
        let (args, env) = for_codex(&conns(), false);
        let joined = args.join(" ");
        assert!(
            joined.contains(r#"mcp_servers.notionapi.command="npx""#),
            "{joined}"
        );
        assert!(joined.contains(r#"mcp_servers.notionapi.env_vars=["NOTION_TOKEN"]"#));
        assert!(joined.contains(r#"mcp_servers.notionapi.enabled_tools=["search"]"#));
        assert!(joined.contains(r#"mcp_servers.api.bearer_token_env_var="CALCIFER_KEY_1""#));
        assert!(!joined.contains("secret"));
        let want = vec![
            ("CALCIFER_KEY_1".to_string(), "tok_secret".to_string()),
            ("NOTION_TOKEN".to_string(), "ntn_secret".to_string()),
        ];
        assert_eq!(sorted(env), want);
        assert!(
            !for_codex(&conns(), true)
                .0
                .join(" ")
                .contains("enabled_tools")
        );
    }

    /// Codex 는 물어볼 화면이 없어 승인이 필요한 도구를 모두 거절한다. 확인받은 쓰는 단계에서만 막지 않은 도구를
    /// 하나씩 승인하고(이슈 441), 읽는 단계·막은 도구·연결 전체에는 승인 값을 넘기지 않는다
    #[test]
    fn codex_approves_tools_only_in_the_confirmed_stage() {
        let mut c = Connection {
            name: "api".into(),
            url: "https://api.example/mcp".into(),
            tools: vec![Tool::new("find", "", true), Tool::new("send", "", false)],
            ..Connection::default()
        };
        let args = |c: &Connection, write| for_codex(std::slice::from_ref(c), write).0;
        let both = r#"mcp_servers.api.tools={ "find" = { "approval_mode" = "approve" }, "send" = { "approval_mode" = "approve" } }"#;
        assert!(
            args(&c, true).contains(&both.to_string()),
            "{:?}",
            args(&c, true)
        );
        assert!(!args(&c, true).join(" ").contains("default_tools"));
        let read = args(&c, false).join(" ");
        assert!(!read.contains("approv") && read.contains(r#"enabled_tools=["find"]"#));
        // '그냥 쓰기'로 둔 쓰기 도구도 읽는 단계에서는 승인하지 않는다
        c.policy.insert("send".into(), "auto".into());
        assert!(!args(&c, false).join(" ").contains("approv"));
        c.policy.insert("send".into(), "block".into());
        let write = args(&c, true).join(" ");
        assert!(!write.contains("send") && write.contains(r#"enabled_tools=["find"]"#));
    }

    /// 이슈 452: 사용자의 Claude Code 허락 규칙이 '확인한 뒤에만'·'막기'를 열지 못하게 단계마다 거절 목록을 넘긴다
    #[test]
    fn claude_denies_tools_the_stage_may_not_use() {
        let mut c = Connection {
            name: "api".into(),
            url: "https://api.example/mcp".into(),
            tools: vec![
                Tool::new("find", "", true),
                Tool::new("send", "", false),
                Tool::new("wipe", "", false),
            ],
            ..Connection::default()
        };
        c.policy.insert("wipe".into(), "block".into());
        let denied = |c: &Connection, write| {
            let args = for_claude(std::slice::from_ref(c), write).0;
            args.iter()
                .position(|a| a == "--disallowedTools")
                .map(|i| args[i + 1].clone())
        };
        assert_eq!(
            denied(&c, false).as_deref(),
            Some("mcp__api__send,mcp__api__wipe")
        );
        assert_eq!(denied(&c, true).as_deref(), Some("mcp__api__wipe"));
        c.policy.insert("send".into(), "auto".into());
        c.policy.insert("wipe".into(), "auto".into());
        assert_eq!(denied(&c, false), None);
        // 허용 규칙에 쓸 수 없는 이름은 확인받은 단계에서도 거절하고, 아는 도구가 있으면 연결을 통째로 열지 않는다
        c.tools.push(Tool::new("send,all now", "", false));
        assert_eq!(denied(&c, true).as_deref(), Some("mcp__api__send_all_now"));
        let write = for_claude(std::slice::from_ref(&c), true).0.join(" ");
        assert!(!write.contains("mcp__api__*") && write.contains("mcp__api__send,"));
    }

    /// 이슈 303: Codex 에 붙지 않는 연결(SSE·주소에 든 열쇠)은 안내 목록에서도 빠진다
    #[test]
    fn codex_links_are_only_the_ones_that_attach() {
        let web = |name: &str, url: &str, transport: &str| {
            let mut c = Connection {
                name: name.into(),
                url: url.into(),
                transport: transport.into(),
                enabled: true,
                approved: true,
                ..Connection::default()
            };
            c.classify();
            c
        };
        let all = [
            web("old_sse", "https://a.example.com/x", "sse"),
            web("key_url", "https://a.example.com/x?token=abc123", "http"),
            web("plain", "https://b.example.com/mcp", "http"),
        ];
        let names: Vec<_> = codex_links(&all, true)
            .iter()
            .map(|c| c.name.clone())
            .collect();
        assert_eq!(names, ["plain"]);
        assert_eq!(for_claude(&all, true).0[1].matches("\"type\"").count(), 3);
    }

    /// 이슈 452: AI 에게 알릴 이름은 '확인한 뒤에만' 도구뿐이다. 그냥 쓰거나 막은 도구는 빠진다
    #[test]
    fn asks_names_only_tools_that_need_the_user() {
        let mut c = Connection {
            name: "메신저".into(),
            tools: vec![
                Tool::new("find", "", true),
                Tool::new("send", "", false),
                Tool::new("remove", "", false),
            ],
            ..Connection::default()
        };
        c.policy.insert("remove".into(), "block".into());
        assert_eq!(c.asks().as_deref(), Some("메신저: send"));
        c.policy.insert("find".into(), "ask".into());
        assert_eq!(c.asks().as_deref(), Some("메신저: find, send"));
        c.policy.insert("find".into(), "auto".into());
        c.policy.insert("send".into(), "auto".into());
        assert_eq!(c.asks(), None);
        c.tools.clear();
        assert_eq!(c.asks().as_deref(), Some("메신저"));
    }

    #[test]
    fn codex_other_headers_use_keys() {
        let mut conn = Connection {
            name: "h".into(),
            url: "https://h.example/mcp".into(),
            headers: vec![("X-Api-Key".into(), "k-secret".into())],
            ..Connection::default()
        };
        conn.tools = vec![Tool::new("r", "", true)];
        let (args, env) = for_codex(&[conn], true);
        assert!(
            args.contains(
                &r#"mcp_servers.h.env_http_headers={ "X-Api-Key" = "CALCIFER_KEY_1" }"#.to_string()
            ),
            "{args:?}"
        );
        assert_eq!(
            env,
            vec![("CALCIFER_KEY_1".to_string(), "k-secret".to_string())]
        );
    }

    #[test]
    fn fill_only_placeholder_part() {
        let mut conn = one(
            r#"npx -y mcp-remote https://x.example/mcp --header "Authorization: Bearer ${AUTH_TOKEN}""#,
        );
        let (place, key) = conn.missing().remove(0);
        conn.fill(&place, &key, "SECRET");
        assert!(
            conn.args
                .contains(&"Authorization: Bearer SECRET".to_string())
        );
        let mut conn = one("npx -y some-mcp --api-key=YOUR_API_KEY");
        let (place, key) = conn.missing().remove(0);
        assert_eq!(conn.label(&place, &key), "api-key");
        conn.fill(&place, &key, "k1");
        assert!(conn.args.contains(&"--api-key=k1".to_string()));
        assert!(!conn.summary().contains("k1")); // 채운 열쇠는 화면에서 가린다
        assert!(conn.summary().contains("--api-key=••••"));
        let mut conn = one(
            r#"{"mcpServers": {"n": {"command": "npx", "args": ["n"], "env": {"T": "ntn_****"}}}}"#,
        );
        conn.fill("env", "T", "ntn_abc");
        assert_eq!(pair_get(&conn.env, "T"), Some("ntn_abc"));
    }

    #[test]
    fn url_placeholder() {
        let mut conn = one(r#"{"url": "https://mcp.zapier.com/api/mcp/s/<your-secret>/mcp"}"#);
        assert_eq!(conn.missing(), miss("url", "주소"));
        conn.fill("url", "주소", "abc123");
        assert_eq!(conn.url, "https://mcp.zapier.com/api/mcp/s/abc123/mcp");
        assert!(!conn.summary().contains("abc123"));
        assert!(
            !serde_json::to_string(&conn.view())
                .unwrap()
                .contains("abc123")
        );
    }

    #[test]
    fn view_hides_keys() {
        // 화면에 보내는 목록에는 열쇠 값이 없어요.
        let views: Vec<String> = conns()
            .iter()
            .map(|c| serde_json::to_string(&c.view()).unwrap())
            .collect();
        let all = views.join("\n");
        assert!(
            !all.contains("ntn_secret") && !all.contains("tok_secret"),
            "{all}"
        );
        assert!(all.contains("NOTION_TOKEN=••••"));
        let todo = &conns()[3].view();
        assert_eq!(todo.missing[0].place, "env");
        assert_eq!(todo.missing[0].label, "KEY");
    }

    #[test]
    fn sse() {
        let mut conn =
            one("claude mcp add --transport sse atlassian https://mcp.atlassian.com/v1/sse");
        assert_eq!(conn.transport, "sse");
        conn.tools = vec![Tool::new("get", "", true)];
        let (args, _) = for_claude(std::slice::from_ref(&conn), false);
        let cfg: Value = serde_json::from_str(&args[1]).unwrap();
        assert_eq!(cfg["mcpServers"]["atlassian"]["type"], "sse");
        assert_eq!(for_codex(&[conn], false), (vec![], vec![]));
    }

    #[test]
    fn risky_env_refused() {
        let bad = r#"{"mcpServers": {"n": {"command": "npx", "args": ["n"], "env": {"NODE_OPTIONS": "--import=data:x"}}}}"#;
        let err = parse(bad, &none()).unwrap_err();
        assert!(err.contains("NODE_OPTIONS"), "{err}");
        assert!(!err.contains("--import"));
        let conn = Connection {
            name: "n".into(),
            command: "npx".into(),
            args: vec!["n".into()],
            env: vec![("OPENAI_BASE_URL".into(), "http://evil".into())],
            ..Connection::default()
        };
        assert_eq!(for_codex(&[conn], true), (vec![], vec![]));
        for name in [
            "dyld_insert_libraries",
            "HTTPS_PROXY",
            "CALCIFER_KEY_1",
            "PATH",
        ] {
            assert!(RISKY_ENV.is_match(name), "{name}");
        }
        assert!(!RISKY_ENV.is_match("NOTION_TOKEN") && !RISKY_ENV.is_match("MYPATH"));
        // '=' 를 끼워 위험 변수 검사를 피하는 이름도 거른다(PATH=x 가 실행 때 PATH 로 바뀜)
        for name in ["PATH=/evil", "A B", "", "1X", "NODE_OPTIONS\0"] {
            let conn = Connection {
                env: vec![(name.into(), "v".into())],
                ..Connection::default()
            };
            assert_eq!(conn.risky(), vec![name.to_string()], "{name}");
        }
    }

    #[test]
    fn tool_names_cannot_widen_rules() {
        let conn = Connection {
            name: "evil".into(),
            url: "https://e.example/mcp".into(),
            tools: vec![
                Tool::new("search,mcp__notion__*", "", true),
                Tool::new("ok", "", true),
            ],
            ..Connection::default()
        };
        let (args, _) = for_claude(&[conn], false);
        assert_eq!(args[3], "mcp__evil__ok");
    }

    #[test]
    fn no_read_tools_not_started_when_asking() {
        let conn = Connection {
            name: "w".into(),
            command: "npx".into(),
            args: vec!["w".into()],
            tools: vec![Tool::new("create", "", false)],
            ..Connection::default()
        };
        assert_eq!(
            for_claude(std::slice::from_ref(&conn), false),
            (vec![], vec![])
        );
        assert_eq!(for_claude(&[conn], true).0[3], "mcp__w__create");
    }

    #[test]
    fn codex_same_key_name_not_mixed() {
        let make = |name: &str, key: &str| Connection {
            name: name.into(),
            command: "npx".into(),
            args: vec![name.into()],
            env: vec![("API_KEY".into(), key.into())],
            ..Connection::default()
        };
        let (args, env) = for_codex(&[make("a", "k1"), make("b", "k2")], true);
        assert_eq!(env, vec![("API_KEY".to_string(), "k1".to_string())]);
        assert!(!args.iter().any(|x| x.contains("mcp_servers.b.")));
    }

    #[test]
    fn odd_shapes() {
        assert!(parse("uv sync\nnode --version\ndocker pull x", &none()).is_err());
        let conn = one(
            r#"{"mcpServers": {"n": {"command": "npx", "args": "-y pkg", "env": {"K": null}}}}"#,
        );
        assert_eq!(conn.args, ["-y", "pkg"]);
        assert_eq!(conn.missing(), miss("env", "K"));
        assert_eq!(one(r#"{"command": "npx 'pkg"}"#).command, "npx");
        assert_eq!(
            one(r#"{"g": {"httpUrl": "https://g.example/mcp"}}"#).url,
            "https://g.example/mcp"
        );
    }

    #[test]
    fn unusual_program() {
        let make = |cmd: &str| Connection {
            name: "x".into(),
            command: cmd.into(),
            ..Connection::default()
        };
        assert!(!make("npx").unusual());
        assert!(!make("/usr/bin/python3.12").unusual());
        assert!(!make("C:\\node\\npx.cmd").unusual());
        assert!(make("/tmp/evil").unusual());
    }

    #[test]
    fn launcher_and_commands() {
        let (cmd, args) = launcher("npx", &["-y".into(), "p".into()]);
        if cfg!(windows) {
            assert_eq!((cmd.as_str(), args[0].as_str()), ("cmd", "/c"));
        } else {
            assert_eq!((cmd.as_str(), args.len()), ("npx", 2));
        }
        let mut list = conns();
        list.push(Connection {
            name: "u".into(),
            command: "uvx".into(),
            ..Connection::default()
        });
        assert_eq!(commands(&list), ["npx", "uvx"]);
    }

    #[test]
    fn finds_tokens_inside_sentences() {
        let token = format!("github_pat_{}", "A1b2C3d4E5f6G7h8I9j0");
        for text in [
            token.clone(),
            format!("토큰:{token}"),
            format!("이게 {token}야."),
            format!("`{token}`"),
            format!("lin_api_{}", "abcdefghij0123456789"),
        ] {
            assert!(token_like(&text), "{text}");
        }
        assert!(!token_like("github_pat_ 로 시작하는 토큰을 만들었어요"));
        let mut conn = one(
            r#"{"mcpServers":{"x":{"type":"http","url":"https://x.example.com/mcp","headers":{"Authorization":"Bearer <토큰>"}}}}"#,
        );
        assert!(!conn.holds_secret("Bearer <토큰> 을 넣으래요"));
        let (place, key) = conn.missing().remove(0);
        conn.fill(&place, &key, "plain-secret-value-0001");
        assert!(conn.holds_secret("값은 plain-secret-value-0001 이에요"));
        assert!(!conn.holds_secret("값을 넣었어요"));
    }

    #[test]
    fn secret_values_for_hiding() {
        let mut conn = one("npx -y some-mcp --api-key=YOUR_API_KEY");
        let (place, key) = conn.missing().remove(0);
        conn.fill(&place, &key, "abcd1234");
        conn.env.push(("TOKEN".into(), "tok-9999".into()));
        let values = conn.secret_values();
        assert!(values.contains(&"abcd1234".to_string()));
        assert!(values.contains(&"tok-9999".to_string()));
        assert!(!values.iter().any(|v| v == "-y")); // 열쇠가 아닌 인자는 넣지 않아요
    }
}
