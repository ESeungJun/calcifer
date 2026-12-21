//! 컴퓨터 앱 화면 대신 조작하기(이슈 256).
//!
//! 설정에서 허락한 앱이 있으면, Calcifer 실행 파일을 `--desktop-mcp` 로 띄우는 조작 연결(MCP, 이름 `desktop`)을 단계에 붙인다.
//! - 허락 목록은 앱이 연결 인자로 넘기고, 연결은 도구를 부를 때마다 그 목록과 막는 앱 목록으로 다시 확인한다.
//! - 허락은 앱 이름이 아니라 번들 ID 로 한다(이슈 296). 이름이 같은 다른 앱은 허락을 이어받지 못한다.
//!   AI 가 다른 앱 이름을 대도 조작하지 않는다(남이 만든 조작 도구는 도구 이름으로만 막을 수 있어 직접 만든다).
//! - 보기(`desktop_apps`·`desktop_look`)는 질문 단계에서도, 누르기·입력·키는 계획을 확인받은 뒤 단계에서만(연결 정책 "ask").
//!   '읽기도 확인 받기'를 켠 앱(이슈 298)은 질문 단계 연결에 넘기지 않아, 계획을 확인받은 뒤에만 창을 읽는다.
//! - 터미널·시스템 설정·키체인·Calcifer 자신처럼 컴퓨터 전체를 바꿀 수 있는 앱은 허락할 수 없다.
//! - 맥은 System Events(손쉬운 사용 권한)로 창의 요소를 읽고 누른다. 화면 캡처를 쓰지 않아 화면 기록 권한은 필요 없다.
//!   다른 운영체제는 아직 붙이지 않는다(연결을 만들지 않음).

use crate::connections::{Connection, Tool};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::{BufRead, Write};
use std::path::Path;

/// 연결 이름. 대화 내역에는 `desktop <도구>` 로 보인다
pub const NAME: &str = "desktop";
/// 연결로 띄울 때 실행 파일에 주는 인자
pub const FLAG: &str = "--desktop-mcp";
/// 허락할 수 있는 앱 수
pub const MAX_APPS: usize = 10;
/// 한 번에 보여 줄 화면 요소 수
const LOOK_MAX: usize = 300;
/// 한 번에 입력할 글자 수
const TYPE_MAX: usize = 2000;
/// 아는 MCP 판(새것부터)
const PROTOCOLS: &[&str] = &["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
/// 창 읽기·조작 한 번의 시간 제한(초). 넘으면 osascript 를 끝낸다(맥에서만 씀)
#[cfg(target_os = "macos")]
const LOOK_SECS: u64 = 60;
#[cfg(target_os = "macos")]
const ACT_SECS: u64 = 20;

/// (도구, 쓰기 방식). 여기 없는 도구는 넘기지 않는다
const TOOLS: &[(&str, &str)] = &[
    ("desktop_apps", "auto"),
    ("desktop_look", "auto"),
    ("desktop_press", "ask"),
    ("desktop_type", "ask"),
    ("desktop_key", "ask"),
];

/// 허락할 수 없는 앱(소문자, 이름이나 보이는 이름이 같으면 막음). 명령 실행·설정·비밀번호·자동화 도구
// i18n-ok-begin: 운영체제가 쓰는 앱 이름(비교용)
const BLOCKED: &[&str] = &[
    "terminal",
    "터미널",
    "iterm",
    "iterm2",
    "warp",
    "system settings",
    "system preferences",
    "시스템 설정",
    "시스템 환경설정",
    "keychain access",
    "키체인 접근",
    "passwords",
    "암호",
    "1password",
    "1password 7",
    "bitwarden",
    "script editor",
    "스크립트 편집기",
    "automator",
    "shortcuts",
    "단축어",
    "activity monitor",
    "활성 상태 보기",
    "console",
    "콘솔",
    "finder",
    "calcifer",
    "calcifer-app",
    "moru",
    "morustudio",
    "system events",
    "securityagent",
    "loginwindow",
    // 명령을 실행할 수 있는 개발 도구·터미널(보안 리뷰 #256)
    "visual studio code",
    "code",
    "cursor",
    "windsurf",
    "zed",
    "xcode",
    "ghostty",
    "alacritty",
    "kitty",
    "wezterm",
    "wezterm-gui",
    "hyper",
    "tabby",
    "script debugger",
    "docker",
    "docker desktop",
    "utm",
    // 다른 앱을 대신 움직이는 자동화 도구
    "raycast",
    "alfred",
    "keyboard maestro",
    "keyboard maestro engine",
    "hammerspoon",
    "bettertouchtool",
    // 원격 조작
    "screen sharing",
    "화면 공유",
    "teamviewer",
    "anydesk",
    // 시스템 도구
    "disk utility",
    "디스크 유틸리티",
    "installer",
    "설치 프로그램",
    "app store",
    // 다른 AI 앱(그 안의 에이전트에게 같은 일을 시킬 수 있음)
    "claude",
    "chatgpt",
    "codex",
    // 브라우저는 웹사이트 대신 조작(허락한 사이트만)으로
    "safari",
    "google chrome",
    "chrome",
    "arc",
    "firefox",
    "microsoft edge",
    "brave browser",
    "opera",
    "whale",
    "네이버 웨일",
];
// i18n-ok-end

/// 허락할 수 없는 앱의 번들 ID(이슈 296). `.` 으로 끝나면 그 접두어의 모든 앱(범주), 아니면 그 ID 와 그 아래(`ID.…`)
const BLOCKED_BUNDLES: &[&str] = &[
    // 터미널
    "com.apple.Terminal",
    "com.googlecode.iterm2",
    "dev.warp.",
    "com.mitchellh.ghostty",
    "org.alacritty",
    "net.kovidgoyal.kitty",
    "com.github.wez.wezterm",
    "co.zeit.hyper",
    "org.tabby",
    // 명령을 실행할 수 있는 개발 도구·가상 머신·게임 엔진·AI 작업 앱
    "com.apple.dt.",
    "com.microsoft.VSCode",
    "com.microsoft.VSCodeInsiders",
    "com.todesktop.230313mzl4w4u92",
    "com.exafunction.windsurf",
    "dev.zed.",
    "com.jetbrains.",
    "com.google.android.studio",
    "com.sublimetext.",
    "com.panic.Nova",
    "com.github.GitHubClient",
    "com.DanPristupov.Fork",
    "com.cryptic-apps.",
    "com.docker.",
    "com.utmapp.",
    "com.parallels.",
    "com.vmware.",
    "org.virtualbox.",
    "org.godotengine.",
    "com.unity3d.",
    "com.stablyai.",
    "com.apple.ScriptEditor2",
    "com.latenightsw.",
    "com.apple.Automator",
    // 다른 앱을 대신 움직이는 자동화 도구
    "com.apple.shortcuts",
    "com.raycast.",
    "com.runningwithcrayons.",
    "com.stairways.keyboardmaestro",
    "org.hammerspoon.",
    "com.hegenberg.",
    // 원격 조작·화면 공유·폰 미러링
    "com.apple.ScreenSharing",
    "com.apple.ScreenContinuity",
    "com.teamviewer.",
    "com.philandro.",
    "com.google.chromeremotedesktop",
    "com.realvnc.",
    "com.microsoft.rdc",
    // 시스템 설정·암호·시스템 도구
    "com.apple.systempreferences",
    "com.apple.keychainaccess",
    "com.apple.Passwords",
    "com.apple.ActivityMonitor",
    "com.apple.Console",
    "com.apple.finder",
    "com.apple.systemevents",
    "com.apple.SecurityAgent",
    "com.apple.loginwindow",
    "com.apple.DiskUtility",
    "com.apple.installer",
    "com.apple.AppStore",
    "com.apple.MigrateAssistant",
    "com.apple.bootcampassistant",
    "com.apple.VoiceOverUtility",
    "com.apple.backup.launcher",
    "com.apple.airport.",
    "com.apple.SystemProfiler",
    "com.1password.",
    "com.agilebits.",
    "com.bitwarden.",
    "com.lastpass.",
    "com.dashlane.",
    "com.toss.npki-agent",
    // 네트워크를 바꾸는 VPN
    "io.tailscale.",
    "net.tunnelblick.",
    "com.wireguard.",
    // 다른 AI 앱(그 안의 에이전트에게 같은 일을 시킬 수 있음)
    "com.anthropic.",
    "com.openai.",
    // 브라우저는 웹사이트 대신 조작(허락한 사이트만)으로
    "com.apple.Safari",
    "com.apple.SafariTechnologyPreview",
    "com.google.Chrome",
    "company.thebrowser.",
    "org.mozilla.",
    "com.microsoft.edgemac",
    "com.brave.Browser",
    "com.operasoftware.",
    "com.naver.Whale",
    "com.vivaldi.",
    "org.chromium.",
    "com.kagi.",
    // Calcifer 자신(옛 이름 포함)
    "io.github.eseungjun.calcifer",
    "io.github.eseungjun.moru",
];

/// 허락한 앱 하나(이슈 296): 사람이 보는 이름과 번들 ID. 조작할 앱은 번들 ID 로만 찾는다.
/// `read_ask`: 창 읽기도 계획을 확인받은 뒤에만(이슈 298). 끈 값은 저장하지 않는다
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct App {
    pub name: String,
    pub bundle: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub read_ask: bool,
}

/// 번들 ID 꼴인가: 영문·숫자·`.`·`-`·`_` 만, 점이 하나 이상, 점으로 시작·끝나지 않음
pub fn bundle_ok(id: &str) -> bool {
    (3..=155).contains(&id.len())
        && id.contains('.')
        && !id.starts_with('.')
        && !id.ends_with('.')
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
}

/// 허락할 수 없는 번들 ID 인가(대소문자 무시)
pub fn blocked_bundle(id: &str) -> bool {
    let id = id.trim().to_ascii_lowercase();
    BLOCKED_BUNDLES.iter().any(|b| {
        let b = b.to_ascii_lowercase();
        if b.ends_with('.') {
            id.starts_with(&b)
        } else {
            id == b || id.starts_with(&format!("{b}."))
        }
    })
}

/// 허락할 수 있는 앱인지 확인하고 다듬는다(이름·번들 ID 둘 다 막는 목록과 대조)
pub fn app_check(a: &App) -> Result<App, String> {
    let name = app_ok(&a.name)?;
    let bundle = a.bundle.trim();
    if !bundle_ok(bundle) {
        return Err(crate::tr!("앱을 설치된 앱 목록에서 골라 주세요.").into());
    }
    if blocked_bundle(bundle) {
        return Err(crate::tr!(
            "'{name}' 은 명령 실행·다른 앱 조작처럼 허용 범위를 넘을 수 있는 앱이라 허용할 수 없어요.",
            name = name
        ));
    }
    Ok(App {
        name,
        bundle: bundle.to_string(),
        read_ask: a.read_ask,
    })
}

/// 허락할 수 없는 앱인가
pub fn blocked(name: &str) -> bool {
    let n = name.trim().to_lowercase();
    BLOCKED.contains(&n.as_str())
}

/// 이름에 넣지 않는 글자: 제어 문자와 보이지 않는 서식 문자(헷갈리는 이름이 저장되지 않게)
fn odd_char(c: char) -> bool {
    c.is_control()
        || matches!(c as u32, 0xAD | 0x180E | 0x200B..=0x200F | 0x202A..=0x202E | 0x2060..=0x2064 | 0x2066..=0x2069 | 0xFEFF)
}

/// 사용자가 쓴 앱 이름을 다듬어 확인한다
pub fn app_ok(input: &str) -> Result<String, String> {
    let name = input.trim();
    if name.is_empty() || name.chars().count() > 60 || name.chars().any(odd_char) {
        return Err(crate::tr!("앱 이름을 적어 주세요. 예: 메모").into());
    }
    if blocked(name) {
        return Err(crate::tr!(
            "'{name}' 은 명령 실행·다른 앱 조작처럼 허용 범위를 넘을 수 있는 앱이라 허용할 수 없어요.",
            name = name
        ));
    }
    Ok(name.to_string())
}

/// 앱 목록에서 쓸 수 있는 것만(번들 ID 대소문자 무시 중복 없이, 상한까지)
pub fn apps(list: &[App]) -> Vec<App> {
    let mut out: Vec<App> = vec![];
    for a in list {
        if let Ok(a) = app_check(a)
            && !out.iter().any(|o| o.bundle.eq_ignore_ascii_case(&a.bundle))
        {
            out.push(a);
        }
    }
    out.truncate(MAX_APPS);
    out
}

/// 설정 값(`desktop_apps`)에서 허락한 앱. 예전 이름 글자(문자열)는 번들 ID 가 없어 쓰지 않는다(설정 화면이 옮긴다)
pub fn saved(v: Option<&Value>) -> Vec<App> {
    let list: Vec<App> = v
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|x| serde_json::from_value::<App>(x.clone()).ok())
                .collect()
        })
        .unwrap_or_default();
    apps(&list)
}

/// 예전 이름 목록을 번들 ID 로 옮긴다(이슈 296). 이름이 설치된 앱의 이름과 같으면 그 앱으로,
/// 못 찾았거나 막는 앱이면 그 이름을 두 번째 목록으로 돌려준다(설정 화면이 알린다)
pub fn migrate(v: Option<&Value>, installed: &[App]) -> (Vec<App>, Vec<String>) {
    let mut list: Vec<App> = vec![];
    let mut lost: Vec<String> = vec![];
    for x in v.and_then(Value::as_array).into_iter().flatten() {
        if let Some(name) = x.as_str() {
            let found = installed
                .iter()
                .find(|a| a.name.trim().to_lowercase() == name.trim().to_lowercase())
                .and_then(|a| app_check(a).ok());
            match found {
                Some(a) => list.push(a),
                None => lost.push(name.trim().to_string()),
            }
        } else if let Ok(a) = serde_json::from_value::<App>(x.clone()) {
            list.push(a);
        }
    }
    (apps(&list), lost)
}

/// 고를 수 있는 앱: 설치된 앱 중 허락할 수 있는 것(번들 ID 중복 없이, 이름 순)
pub fn pickable(installed: &[App]) -> Vec<App> {
    let mut out: Vec<App> = vec![];
    for a in installed {
        if let Ok(a) = app_check(a)
            && !out.iter().any(|o| o.bundle.eq_ignore_ascii_case(&a.bundle))
        {
            out.push(a);
        }
    }
    out.sort_by_key(|a| a.name.to_lowercase());
    out
}

/// 이 컴퓨터에 설치된 앱(이름, 번들 ID). 맥만, 다른 운영체제는 빈 목록
pub fn installed() -> Vec<App> {
    #[cfg(target_os = "macos")]
    {
        Mac::installed()
    }
    #[cfg(not(target_os = "macos"))]
    {
        vec![]
    }
}

/// 이 운영체제에서 앱 조작을 붙일 수 있나
pub fn supported() -> bool {
    cfg!(target_os = "macos")
}

/// 허락한 앱이 있으면 붙일 조작 연결. `exe` 는 Calcifer 실행 파일.
/// `write` 가 아니면(질문 단계) '읽기도 확인 받기'를 켠 앱은 넘기지 않는다(이슈 298): 서버가 인자에 없는 앱을 거절하므로 그 앱 창은 읽지 못한다
pub fn connection(saved: &[App], exe: &Path, write: bool) -> Option<Connection> {
    // 실행 인자에는 번들 ID 만 넘긴다(번들 ID 꼴이 아닌 항목은 apps 가 뺀다: 자리 표시 글자로 연결 전체가 빠지지 않게)
    let list: Vec<String> = apps(saved)
        .into_iter()
        .filter(|a| write || !a.read_ask)
        .map(|a| a.bundle)
        .collect();
    if list.is_empty() || !supported() {
        return None;
    }
    let mut c = Connection {
        name: NAME.into(),
        command: exe.display().to_string(),
        args: vec![
            FLAG.into(),
            serde_json::to_string(&list).unwrap_or_default(),
        ],
        enabled: true,
        approved: true,
        source: "calcifer".into(),
        ..Connection::default()
    };
    for (name, mode) in TOOLS {
        c.tools.push(Tool::new(*name, "", *mode == "auto"));
        c.policy.insert((*name).into(), (*mode).into());
    }
    Some(c)
}

/// 앱 창의 요소 하나. `path` 는 창에서부터 자식 번호를 따라간 자리(다시 찾을 때 쓴다)
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Element {
    pub path: Vec<usize>,
    pub role: String,
    pub name: String,
    pub desc: String,
    pub value: String,
}

/// 맨 앞 창 하나를 본 것: 창 제목과 요소들(앞 `limit` 개), 전체 요소 수
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Screen {
    pub title: String,
    pub items: Vec<Element>,
    pub total: usize,
}

/// 운영체제에 붙는 쪽. 시험에서는 가짜를 쓴다.
/// 열기·저장 창이나 다른 대화 상자가 떠 있으면 보기·누르기·입력·키 모두 하지 않는다(그 창으로 막아 둔 파일을 읽지 못하게)
pub trait Backend {
    /// 켜져 있는 앱 (프로세스 이름, 보이는 이름, 번들 ID)
    fn running(&mut self) -> Result<Vec<(String, String, String)>, String>;
    /// 앱의 맨 앞 창(앞에서부터 `limit` 개 요소)
    fn look(&mut self, process: &str, limit: usize) -> Result<Screen, String>;
    /// `expect.path` 자리의 요소를 누른다. 창 제목이 `title` 이 아니거나 그 자리 요소의 역할·이름·설명·값이 `expect` 와 다르면 누르지 않고 오류
    fn press(&mut self, process: &str, title: &str, expect: &Element) -> Result<(), String>;
    /// 그 앱의 입력 칸 커서 자리에 글을 넣는다(넣지 못하면 앞으로 가져와 치고, 앞 앱이 바뀌면 멈춤)
    fn type_text(&mut self, process: &str, text: &str) -> Result<(), String>;
    /// 앱을 앞으로 가져와 키를 누른다(앞 앱이 그 앱이 아니면 누르지 않음)
    fn key(&mut self, process: &str, key: &Key) -> Result<(), String>;
}

/// 누를 수 있는 키(앱을 끄거나 숨기는 조합은 뺀다)
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Key {
    Code(u16),
    Cmd(char, bool),
}

/// 키 이름을 읽는다: enter·tab·escape·delete·space·up·down·left·right, 편집용 cmd+a·c·v·x·z·s·f·b·i·u·n, cmd+shift+z
pub fn key_of(name: &str) -> Option<Key> {
    let n = name.trim().to_lowercase();
    let code = match n.as_str() {
        "enter" | "return" => Some(36),
        "tab" => Some(48),
        "escape" | "esc" => Some(53),
        "delete" | "backspace" => Some(51),
        "space" => Some(49),
        "left" => Some(123),
        "right" => Some(124),
        "down" => Some(125),
        "up" => Some(126),
        _ => None,
    };
    if let Some(c) = code {
        return Some(Key::Code(c));
    }
    // cmd 조합은 앱 안에서 쓰는 편집 키만(허용 목록). 열기 창(cmd+o·cmd+shift+g)·화면 캡처(cmd+shift+3~5)·
    // 서비스 메뉴·사용자가 건 전역 단축키처럼 다른 앱이나 막아 둔 파일에 닿는 조합은 못 누르게(보안 리뷰 #256)
    match n.as_str() {
        "cmd+shift+z" => Some(Key::Cmd('z', true)),
        _ => {
            let c = n.strip_prefix("cmd+")?;
            let mut cs = c.chars();
            let c = cs.next()?;
            (cs.next().is_none() && "acvxzsfbiun".contains(c)).then_some(Key::Cmd(c, false))
        }
    }
}

/// 조작 연결 하나(표준 입출력으로 도는 MCP 서버). 허락 목록과 마지막으로 본 요소(번들 ID 별)를 들고 있다.
/// 운영체제 쪽(`Backend`)에는 앱을 번들 ID 로 넘긴다
pub struct Server<B: Backend> {
    allowed: Vec<App>,
    /// 이 단계에서는 못 쓰고 계획을 확인받은 뒤에만 쓰는 앱(이슈 298). 허락으로 쓰지 않고 안내에만 쓴다
    later: Vec<App>,
    backend: B,
    seen: HashMap<String, Screen>,
    /// 계획 확인 판정(이슈 310). 없으면 판정하지 않는다(개발 버전처럼 도우미 서버 없이 도는 경우)
    gate: Option<Gate>,
}

/// 계획 확인 판정(이슈 310): 지금 확인받은 단계가 돌고 있으면 그 단계에 등록된 번들 ID 목록, 아니면 None.
/// 도구를 부를 때마다 다시 묻는다(단계가 끝난 뒤 남은 연결로 누르지 못하게)
pub type Gate = Box<dyn Fn() -> Option<Vec<String>> + Send>;

/// 단계 표 하나: 요청마다 새로 만드는 난수(이슈 310). 쓰기 단계의 조작 연결 인자와 도우미 등록에 같은 값을 쓴다
pub fn stage_token() -> String {
    format!(
        "{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    )
}

/// 단계 표 꼴(영문자·숫자 32~128자)인지
pub fn stage_ok(token: &str) -> bool {
    (32..=128).contains(&token.len()) && token.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// 쓰기 단계의 조작 연결에 단계 표를 붙인다(중계가 도우미에 그대로 넘긴다)
pub fn with_stage(mut c: Connection, token: &str) -> Connection {
    c.args.push(token.to_string());
    c
}

/// 조작 연결의 실행 인자에 든 번들 ID 목록(단계 등록에 쓴다)
pub fn bundles_of(c: &Connection) -> Vec<String> {
    c.args
        .get(1)
        .and_then(|a| serde_json::from_str(a).ok())
        .unwrap_or_default()
}

fn text(s: impl Into<String>) -> Value {
    json!({ "content": [{ "type": "text", "text": s.into() }] })
}

fn fail(s: impl Into<String>) -> Value {
    json!({ "content": [{ "type": "text", "text": s.into() }], "isError": true })
}

fn schema(props: Value, required: &[&str]) -> Value {
    json!({ "type": "object", "properties": props, "required": required })
}

impl<B: Backend> Server<B> {
    pub fn new(allowed: Vec<App>, backend: B) -> Self {
        Self {
            allowed: apps(&allowed),
            later: vec![],
            backend,
            seen: HashMap::new(),
            gate: None,
        }
    }

    /// 계획 확인 판정을 붙인다(이슈 310): 확인받은 단계가 아니면 누르기·입력·키와 '읽기도 확인 받기' 앱 읽기를 거절한다
    pub fn gated(mut self, gate: Gate) -> Self {
        self.gate = Some(gate);
        self
    }

    /// 판정이 없으면 None, 있으면 지금 확인받은 단계의 앱 목록(확인 전이면 안쪽이 None)
    fn stage(&self) -> Option<Option<Vec<String>>> {
        self.gate.as_ref().map(|g| g())
    }

    /// 설정에는 있지만 '읽기도 확인 받기'라 이 단계 인자에 없는 앱(이슈 298). AI 가 그 앱을 부르면 거절하되 계획을 세우라고 안내한다
    pub fn later(mut self, saved: &[App]) -> Self {
        let allowed = &self.allowed;
        self.later = apps(saved)
            .into_iter()
            .filter(|a| a.read_ask && !allowed.iter().any(|x| x.bundle == a.bundle))
            .collect();
        self
    }

    /// 허락한 앱(이름이나 번들 ID 로 부름)이면 켜져 있는 그 앱의 번들 ID. 허락하지 않았거나 꺼져 있으면 오류.
    /// 켜진 앱은 번들 ID 로만 찾는다: 이름이 같은 다른 앱은 조작하지 않는다(이슈 296)
    /// `stage` 는 이 도구 호출을 시작할 때 한 번 물은 판정이다(도중에 단계가 끝나도 한 호출 안에서는 같은 답으로 본다)
    fn process(
        &mut self,
        app: &str,
        stage: &Option<Option<Vec<String>>>,
    ) -> Result<String, String> {
        let want = app.trim().to_lowercase();
        let named = |a: &&App| a.name.to_lowercase() == want || a.bundle.to_lowercase() == want;
        let hit = self.allowed.iter().find(named).cloned();
        // 확인받은 단계가 아닌데 '읽기도 확인 받기' 앱이면, 인자에 있어도 확인 뒤로 미룬다(이슈 310)
        let wait = hit
            .clone()
            .filter(|a| a.read_ask && matches!(stage, Some(None)));
        let found = hit
            .filter(|_| wait.is_none())
            .filter(|a| !blocked(&a.name) && !blocked_bundle(&a.bundle))
            // 확인받은 단계면 그 단계에 등록한 앱만
            .filter(|a| match stage {
                Some(Some(list)) => list.iter().any(|b| b.eq_ignore_ascii_case(&a.bundle)),
                _ => true,
            });
        let Some(a) = found else {
            if let Some(l) = wait.as_ref().or_else(|| self.later.iter().find(named)) {
                return Err(crate::tr!(
                    "'{app}' 은 사용자가 계획을 확인한 뒤에만 볼 수 있어요. 이 앱에서 할 일을 계획에 적어 확인을 받아 주세요.",
                    app = l.name
                ));
            }
            return Err(crate::tr!(
                "'{app}' 은 허용한 앱이 아니에요. Calcifer 설정 › 웹·앱 쓰기 › 컴퓨터 앱 대신 조작에서 허용한 앱만 조작할 수 있어요.",
                app = app.trim()
            ));
        };
        let running = self.backend.running()?;
        running
            .into_iter()
            .find(|(_, _, b)| b.eq_ignore_ascii_case(&a.bundle))
            .filter(|(n, d, b)| !blocked(n) && !blocked(d) && !blocked_bundle(b))
            .map(|(_, _, b)| b)
            .ok_or_else(|| {
                crate::tr!(
                    "'{app}' 이 켜져 있지 않아요. 앱을 먼저 열어 달라고 사용자에게 말해 주세요.",
                    app = app.trim()
                )
            })
    }

    fn tools() -> Value {
        let app = json!({ "type": "string", "description": "허락한 앱 이름" }); // i18n-ok: AI 에게 주는 도구 설명
        json!({ "tools": [
            { "name": "desktop_apps", "description": "List the apps the user allowed and whether each is running.", // i18n-ok: AI 에게 주는 도구 설명
              "inputSchema": schema(json!({}), &[]), "annotations": { "readOnlyHint": true } },
            { "name": "desktop_look", "description": "Read the elements of the front window of an allowed app (index, role, name, value). Call before pressing.", // i18n-ok: AI 에게 주는 도구 설명
              "inputSchema": schema(json!({ "app": app }), &["app"]), "annotations": { "readOnlyHint": true } },
            { "name": "desktop_press", "description": "Press the element with the given index from the last desktop_look of that app.", // i18n-ok: AI 에게 주는 도구 설명
              "inputSchema": schema(json!({ "app": app, "index": { "type": "integer" } }), &["app", "index"]) },
            { "name": "desktop_type", "description": "Bring the app to the front and type text into the focused field. Text cannot contain line breaks or tabs: press enter or tab with desktop_key.", // i18n-ok: AI 에게 주는 도구 설명
              "inputSchema": schema(json!({ "app": app, "text": { "type": "string" } }), &["app", "text"]) },
            { "name": "desktop_key", "description": "Bring the app to the front and press a key: enter, tab, escape, delete, space, up, down, left, right, cmd+a, cmd+c, cmd+v, cmd+x, cmd+z, cmd+shift+z, cmd+s, cmd+f, cmd+b, cmd+i, cmd+u, cmd+n.", // i18n-ok: AI 에게 주는 도구 설명
              "inputSchema": schema(json!({ "app": app, "key": { "type": "string" } }), &["app", "key"]) },
        ]})
    }

    /// 도구 하나를 부른다
    pub fn call(&mut self, name: &str, args: &Value) -> Value {
        let s = |k: &str| {
            args.get(k)
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string()
        };
        // 누르기·입력·키는 확인받은 단계가 돌고 있을 때만(이슈 310). 도우미가 직접 지킨다
        let stage = self.stage();
        if matches!(name, "desktop_press" | "desktop_type" | "desktop_key")
            && matches!(stage, Some(None))
        {
            return fail(crate::tr!(
                "계획을 확인받은 단계에서만 누르거나 입력할 수 있어요. 이 앱에서 할 일을 계획에 적어 확인을 받아 주세요."
            ));
        }
        let unconfirmed = matches!(stage, Some(None));
        let result = match name {
            "desktop_apps" => self.backend.running().map(|run| {
                let mut lines: Vec<String> = self
                    .allowed
                    .iter()
                    .map(|a| {
                        if unconfirmed && a.read_ask {
                            return format!("{}: only after the user confirms the plan", a.name); // i18n-ok: AI 에게 주는 도구 결과
                        }
                        let on = run.iter().any(|(_, _, b)| b.eq_ignore_ascii_case(&a.bundle));
                        format!("{}: {}", a.name, if on { "running" } else { "not running" }) // i18n-ok: AI 에게 주는 도구 결과
                    })
                    .collect();
                // 확인 뒤에만 쓰는 앱도 알려 준다: 질문 단계에서 '허락 안 됨'으로 오해하지 않고 계획에 넣게
                lines.extend(self.later.iter().map(|a| format!("{}: only after the user confirms the plan", a.name))); // i18n-ok: AI 에게 주는 도구 결과
                if lines.is_empty() {
                    "(no allowed apps)".to_string() // i18n-ok: AI 에게 주는 도구 결과
                } else {
                    lines.join("\n")
                }
            }),
            "desktop_look" => self.process(&s("app"), &stage).and_then(|p| {
                let screen = self.backend.look(&p, LOOK_MAX)?;
                // 앱 글자는 JSON 문자열로 넣는다: 줄바꿈·따옴표로 가짜 번호 줄을 만들지 못하게
                let q = |s: &str| {
                    serde_json::to_string(&s.chars().take(120).collect::<String>()).unwrap_or_default()
                };
                let mut lines = vec![format!("window {}", q(&screen.title))]; // i18n-ok: AI 에게 주는 도구 결과
                lines.extend(screen.items.iter().enumerate().map(|(i, e)| {
                    let opt = |k: &str, v: &str| {
                        if v.is_empty() {
                            String::new()
                        } else {
                            format!(" {k}={}", q(v))
                        }
                    };
                    format!(
                        "[{i}] {}{}{}{}",
                        q(&e.role),
                        opt("name", &e.name),
                        opt("desc", &e.desc),
                        opt("value", &e.value)
                    )
                }));
                if screen.total > screen.items.len() {
                    lines.push(format!(
                        "(first {} of {} elements)",
                        screen.items.len(),
                        screen.total
                    )); // i18n-ok: AI 에게 주는 도구 결과
                }
                let empty = screen.items.is_empty();
                self.seen.insert(p, screen);
                if empty {
                    lines.push("(no elements)".to_string()); // i18n-ok: AI 에게 주는 도구 결과
                }
                Ok(lines.join("\n"))
            }),
            "desktop_press" => self.process(&s("app"), &stage).and_then(|p| {
                let index = args
                    .get("index")
                    .and_then(Value::as_u64)
                    .unwrap_or(u64::MAX) as usize;
                let (title, expect) = self
                    .seen
                    .get(&p)
                    .and_then(|v| v.items.get(index).map(|e| (v.title.clone(), e.clone())))
                    .ok_or_else(|| {
                        crate::tr!("그 번호의 요소가 없어요. desktop_look 으로 먼저 살펴 주세요.")
                            .to_string()
                    })?;
                self.backend.press(&p, &title, &expect)?;
                // 누른 뒤에는 화면이 바뀌므로 다시 살펴보게 한다
                self.seen.remove(&p);
                Ok(format!("pressed [{index}] {}", expect.role)) // i18n-ok: AI 에게 주는 도구 결과
            }),
            "desktop_type" => self.process(&s("app"), &stage).and_then(|p| {
                let t = s("text");
                if t.is_empty() || t.chars().count() > TYPE_MAX {
                    return Err(crate::tr!("입력할 글은 1~2000자여야 해요.").into());
                }
                // 줄바꿈·탭은 desktop_key 로만(입력 중에 단축키·다른 칸으로 넘어가지 않게)
                if t.chars().any(odd_char) {
                    return Err(crate::tr!("입력할 글에는 줄바꿈·탭을 넣을 수 없어요. desktop_key 의 enter·tab 을 써 주세요.").into());
                }
                self.backend.type_text(&p, &t)?;
                self.seen.remove(&p);
                Ok("typed".to_string()) // i18n-ok: AI 에게 주는 도구 결과
            }),
            "desktop_key" => self.process(&s("app"), &stage).and_then(|p| {
                let k = key_of(&s("key"))
                    .ok_or_else(|| crate::tr!("누를 수 없는 키예요.").to_string())?;
                self.backend.key(&p, &k)?;
                self.seen.remove(&p);
                Ok("pressed key".to_string()) // i18n-ok: AI 에게 주는 도구 결과
            }),
            _ => Err(crate::tr!("모르는 도구예요.").into()),
        };
        match result {
            Ok(t) => text(t),
            Err(e) => fail(e),
        }
    }

    /// JSON-RPC 요청 하나에 답한다(알림이면 None)
    pub fn handle(&mut self, req: &Value) -> Option<Value> {
        let id = req.get("id").cloned()?;
        let method = req.get("method").and_then(Value::as_str).unwrap_or("");
        let result = match method {
            "initialize" => {
                // 아는 판이면 그 판으로, 모르는 판이면 이 서버가 아는 가장 새 판으로 답한다
                let asked = req
                    .pointer("/params/protocolVersion")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                let version = PROTOCOLS
                    .iter()
                    .find(|v| **v == asked)
                    .unwrap_or(&PROTOCOLS[0]);
                json!({
                    "protocolVersion": version,
                    "capabilities": { "tools": {} },
                    "serverInfo": { "name": "calcifer-desktop", "version": env!("CARGO_PKG_VERSION") },
                })
            }
            "ping" => json!({}),
            "tools/list" => Self::tools(),
            "tools/call" => {
                let name = req
                    .pointer("/params/name")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                let args = req
                    .pointer("/params/arguments")
                    .cloned()
                    .unwrap_or(json!({}));
                self.call(name, &args)
            }
            _ => {
                return Some(json!({ "jsonrpc": "2.0", "id": id,
                    "error": { "code": -32601, "message": "method not found" } })); // i18n-ok: 프로토콜 오류
            }
        };
        Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
    }

    /// 한 줄에 요청 하나씩 읽어 답한다(입력이 끝나면 돌아온다)
    pub fn serve(&mut self, input: impl BufRead, output: impl Write) {
        self.serve_lines(input.lines().map_while(Result::ok), output);
    }

    /// 요청 줄마다 답한다. 중계가 이미 읽은 줄을 다시 답할 때도 쓴다(이슈 311)
    pub fn serve_lines(&mut self, input: impl IntoIterator<Item = String>, mut output: impl Write) {
        for line in input {
            let Ok(req) = serde_json::from_str::<Value>(&line) else {
                let err = json!({ "jsonrpc": "2.0", "id": null,
                    "error": { "code": -32700, "message": "parse error" } }); // i18n-ok: 프로토콜 오류
                let _ = writeln!(output, "{err}");
                let _ = output.flush();
                continue;
            };
            if let Some(res) = self.handle(&req) {
                let _ = writeln!(output, "{res}");
                let _ = output.flush();
            }
        }
    }
}

/// 맥: System Events 를 JXA(osascript -l JavaScript)로 부른다. 앱 이름·글자는 인자로만 넘겨 스크립트에 끼워 넣지 않는다
#[cfg(target_os = "macos")]
pub struct Mac;

#[cfg(target_os = "macos")]
impl Mac {
    /// 앱 폴더(/Applications·유틸리티·시스템 앱·내 Applications, 한 단계 아래 폴더까지)의 .app 을 모아
    /// 보이는 이름(한국어면 '메모')과 번들 ID 를 읽는다. 손쉬운 사용·자동화 권한 없이 된다
    fn installed() -> Vec<App> {
        let mut roots = vec![
            std::path::PathBuf::from("/Applications"),
            std::path::PathBuf::from("/Applications/Utilities"),
            std::path::PathBuf::from("/System/Applications"),
            std::path::PathBuf::from("/System/Applications/Utilities"),
        ];
        if let Some(home) = std::env::var_os("HOME") {
            roots.push(std::path::PathBuf::from(home).join("Applications"));
        }
        let mut paths: Vec<String> = vec![];
        let is_app = |p: &Path| p.extension().is_some_and(|e| e == "app");
        for r in &roots {
            for e in std::fs::read_dir(r).into_iter().flatten().flatten() {
                let p = e.path();
                if is_app(&p) {
                    paths.push(p.display().to_string());
                } else if p.is_dir() && !p.is_symlink() && !roots.contains(&p) {
                    // Setapp 처럼 앱을 묶어 둔 폴더 한 단계
                    for e in std::fs::read_dir(&p).into_iter().flatten().flatten() {
                        if is_app(&e.path()) {
                            paths.push(e.path().display().to_string());
                        }
                    }
                }
            }
        }
        paths.truncate(2000);
        // i18n-ok-begin: 운영체제에 넘기는 스크립트
        let script = r#"ObjC.import("Foundation");
function run(argv) {
  const fm = $.NSFileManager.defaultManager;
  return JSON.stringify(JSON.parse(argv[0]).map((p) => {
    const b = $.NSBundle.bundleWithPath(p);
    return [ObjC.unwrap(fm.displayNameAtPath(p)) || "", b.isNil() ? "" : (ObjC.unwrap(b.bundleIdentifier) || "")];
  }));
}"#;
        // i18n-ok-end
        let arg = serde_json::to_string(&paths).unwrap_or_default();
        let Ok(Some(out)) =
            crate::engine::run_jxa(script, &[&arg], std::time::Duration::from_secs(ACT_SECS))
        else {
            return vec![];
        };
        let rows: Vec<(String, String)> = serde_json::from_slice(&out.stdout).unwrap_or_default();
        rows.into_iter()
            .map(|(n, b)| App {
                name: n.trim().trim_end_matches(".app").to_string(),
                bundle: b,
                read_ask: false,
            })
            .filter(|a| !a.name.is_empty() && !a.bundle.is_empty())
            .collect()
    }

    fn run(script: &str, args: &[&str], secs: u64) -> Result<String, String> {
        let full = format!("{}\n{script}", Self::LIB);
        let out = crate::engine::run_jxa(&full, args, std::time::Duration::from_secs(secs))
            .map_err(|e| e.to_string())?;
        let Some(out) = out else {
            return Err(crate::tr!(
                "그 앱의 창이 너무 크거나 응답이 없어 제때 끝내지 못했어요. 창을 작게 하거나 다른 방법을 써 주세요."
            )
            .into());
        };
        if out.status.success() {
            return Ok(String::from_utf8_lossy(&out.stdout).trim().to_string());
        }
        let err = String::from_utf8_lossy(&out.stderr);
        if err.contains("calcifer:dialog") {
            return Err(crate::tr!("그 앱에 열기·저장 창이나 대화 상자가 떠 있어 조작하지 않았어요. 사용자에게 닫아 달라고 말해 주세요.").into());
        }
        if err.contains("calcifer:nowindow") {
            return Err(crate::tr!(
                "그 앱에 열린 창이 없어요. 사용자에게 창을 열어 달라고 말해 주세요."
            )
            .into());
        }
        // -25211: 손쉬운 사용 권한 없음(-1719 는 '없는 요소'와 같이 쓰여 숫자만으로 가르지 않는다)
        // i18n-ok: 운영체제 오류 문구와 비교
        if err.contains("-25211") || err.contains("assistive") || err.contains("보조 접근") {
            return Err(crate::tr!(
                "앱 조작 도우미(Calcifer Desktop)에 손쉬운 사용 권한이 없어 앱을 조작하지 못했어요. 시스템 설정 › 개인정보 보호 및 보안 › 손쉬운 사용에서 Calcifer Desktop 을 켜 달라고 사용자에게 말해 주세요."
            )
            .into());
        }
        // -1743: 자동화(System Events 보내기) 거절
        if err.contains("-1743") {
            return Err(crate::tr!(
                "앱 조작 도우미(Calcifer Desktop)가 System Events 를 쓰도록 허용되지 않았어요. 시스템 설정 › 개인정보 보호 및 보안 › 자동화에서 Calcifer Desktop 아래 System Events 를 켜 달라고 사용자에게 말해 주세요."
            )
            .into());
        }
        Err(err.lines().last().unwrap_or("").chars().take(300).collect())
    }

    // i18n-ok-begin: 운영체제에 넘기는 스크립트
    const LIB: &'static str = r#"
const SE = Application("System Events");
// 앱은 번들 ID 로 찾는다(이름이 같은 다른 앱을 잡지 않게, 이슈 296)
function proc(argv) {
  const ps = SE.processes.whose({ bundleIdentifier: argv[0] });
  if (ps.length === 0) throw new Error("calcifer:nowindow");
  return ps[0];
}
function win(argv) {
  const p = proc(argv);
  if (p.windows.length === 0) throw new Error("calcifer:nowindow");
  const w = p.windows[0];
  if (blocked(w)) throw new Error("calcifer:dialog");
  return w;
}
// 열기·저장 창이나 대화 상자가 떠 있으면 true(그때는 아무것도 하지 않는다)
function blocked(w) {
  try { if (w.sheets.length > 0) return true; } catch (_) {}
  let sub = "";
  try { sub = String(w.subrole() || ""); } catch (_) {}
  return sub === "AXDialog" || sub === "AXSystemDialog";
}
function title(w) { try { return String(w.name() || ""); } catch (_) { return ""; } }
function str(v) { return v === null || v === undefined ? "" : String(v); }
function get(f) { try { return f(); } catch (_) { return null; } }
// 창의 요소를 깊이마다 한 번에 읽는다(요소마다 따로 묻지 않게): [[자리, 역할, 이름, 설명, 값], ...]
function scan(w, limit) {
  const items = [];
  let total = 0;
  let spec = w.uiElements;
  for (let d = 0; d < 15; d++) {
    const roles = get(() => spec.role());
    if (roles === null) break;
    const names = get(() => spec.name());
    const descs = get(() => spec.description());
    const vals = get(() => spec.value());
    let found = false;
    (function walk(r, n, ds, v, path) {
      if (!Array.isArray(r)) {
        found = true;
        total++;
        if (items.length < limit) items.push([path, str(r), str(n), str(ds), str(v)]);
        return;
      }
      for (let i = 0; i < r.length; i++)
        walk(r[i], n && n[i], ds && ds[i], v && v[i], path.concat([i]));
    })(roles, names, descs, vals, []);
    if (!found) break;
    spec = spec.uiElements;
  }
  return { items: items, total: total };
}
function at(w, path) { let e = w; for (const i of path) e = e.uiElements[i]; return e; }
function one(e) {
  return [str(get(() => e.role())), str(get(() => e.name())), str(get(() => e.description())), str(get(() => e.value()))];
}
// 그 앱을 맨 앞으로 가져온 뒤 맨 앞 앱이 그 앱인지
function front(argv) {
  proc(argv).frontmost = true;
  delay(0.2);
  return isFront(argv);
}
function isFront(argv) { return SE.processes.whose({ frontmost: true }).bundleIdentifier()[0] === argv[0]; }
"#;
    // i18n-ok-end
}

#[cfg(target_os = "macos")]
impl Backend for Mac {
    fn running(&mut self) -> Result<Vec<(String, String, String)>, String> {
        // i18n-ok-begin: 운영체제에 넘기는 스크립트
        let out = Self::run(
            r#"function run() {
  const ps = SE.processes.whose({ backgroundOnly: false });
  const n = ps.name(), d = ps.displayedName(), b = ps.bundleIdentifier();
  return JSON.stringify(n.map((x, i) => [x, d[i] || x, b[i] || ""]));
}"#,
            &[],
            ACT_SECS,
        )?;
        // i18n-ok-end
        serde_json::from_str(&out).map_err(|e| e.to_string())
    }

    fn look(&mut self, process: &str, limit: usize) -> Result<Screen, String> {
        // i18n-ok-begin: 운영체제에 넘기는 스크립트
        let out = Self::run(
            r#"function run(argv) {
  const w = win(argv);
  const s = scan(w, Number(argv[1]));
  return JSON.stringify([title(w), s.total, s.items]);
}"#,
            &[process, &limit.to_string()],
            LOOK_SECS,
        )?;
        // i18n-ok-end
        type Row = (Vec<usize>, String, String, String, String);
        let (title, total, rows): (String, usize, Vec<Row>) =
            serde_json::from_str(&out).map_err(|e| e.to_string())?;
        Ok(Screen {
            title,
            total,
            items: rows
                .into_iter()
                .map(|(path, role, name, desc, value)| Element {
                    path,
                    role,
                    name,
                    desc,
                    value,
                })
                .collect(),
        })
    }

    fn press(&mut self, process: &str, title: &str, expect: &Element) -> Result<(), String> {
        let path = serde_json::to_string(&expect.path).unwrap_or_default();
        let want =
            serde_json::to_string(&[&expect.role, &expect.name, &expect.desc, &expect.value])
                .unwrap_or_default();
        // i18n-ok-begin: 운영체제에 넘기는 스크립트
        let out = Self::run(
            r#"function run(argv) {
  const w = win(argv);
  if (title(w) !== argv[3]) return 'changed';
  let e;
  try { e = at(w, JSON.parse(argv[1])); } catch (_) { return 'changed'; }
  if (JSON.stringify(one(e)) !== argv[2]) return 'changed';
  e.actions.byName('AXPress').perform();
  return 'ok';
}"#,
            &[process, &path, &want, title],
            ACT_SECS,
        )?;
        // i18n-ok-end
        if out == "ok" {
            Ok(())
        } else {
            Err(crate::tr!("화면이 바뀌었어요. desktop_look 으로 다시 살펴 주세요.").into())
        }
    }

    fn type_text(&mut self, process: &str, text: &str) -> Result<(), String> {
        // 먼저 입력 칸의 커서 자리(AXSelectedText)에 바로 넣는다: 한글 입력기 상태와 상관없고, 앞 앱이 바뀌어도 다른 앱으로 가지 않는다.
        // 그 칸이 받지 않으면 한 번만 앞으로 가져와 짧게 나눠 치고, 칠 때마다 맨 앞 앱이 그대로인지 본다(바뀌면 멈춤)
        let chars: Vec<char> = text.chars().collect();
        let parts: Vec<String> = chars.chunks(40).map(|c| c.iter().collect()).collect();
        let parts = serde_json::to_string(&parts).unwrap_or_default();
        // i18n-ok-begin: 운영체제에 넘기는 스크립트
        let out = Self::run(
            r#"function run(argv) {
  win(argv);
  const p = proc(argv);
  const f = get(() => p.attributes.byName("AXFocusedUIElement").value());
  if (f) {
    const before = str(get(() => f.value()));
    try {
      f.attributes.byName("AXSelectedText").value = argv[1];
      const after = str(get(() => f.value()));
      if (after !== before && after.indexOf(argv[1]) >= 0) return 'ok';
    } catch (_) {}
  }
  if (!front(argv)) return 'notfront';
  const parts = JSON.parse(argv[2]);
  for (let i = 0; i < parts.length; i++) {
    if (!isFront(argv)) return 'moved';
    SE.keystroke(parts[i]);
  }
  return 'ok';
}"#,
            &[process, text, &parts],
            ACT_SECS * 3,
        )?;
        // i18n-ok-end
        match out.as_str() {
            "ok" => Ok(()),
            "moved" => Err(crate::tr!(
                "입력 중에 다른 앱이 앞으로 나와 멈췄어요. 일부만 입력됐을 수 있어요."
            )
            .into()),
            _ => Err(crate::tr!("그 앱을 맨 앞으로 가져오지 못해 입력하지 않았어요.").into()),
        }
    }

    fn key(&mut self, process: &str, key: &Key) -> Result<(), String> {
        let (kind, a, shift) = match key {
            Key::Code(c) => ("code", c.to_string(), false),
            Key::Cmd(c, s) => ("cmd", c.to_string(), *s),
        };
        // i18n-ok-begin: 운영체제에 넘기는 스크립트
        let out = Self::run(
            r#"function run(argv) {
  win(argv);
  if (!front(argv)) return 'notfront';
  if (argv[1] === 'code') SE.keyCode(Number(argv[2]));
  else SE.keystroke(argv[2], { using: argv[3] === '1' ? ['command down', 'shift down'] : ['command down'] });
  return 'ok';
}"#,
            &[process, kind, &a, if shift { "1" } else { "0" }],
            ACT_SECS,
        )?;
        // i18n-ok-end
        if out == "ok" {
            Ok(())
        } else {
            Err(crate::tr!("그 앱을 맨 앞으로 가져오지 못해 키를 누르지 않았어요.").into())
        }
    }
}

/// 실제로 조작할 앱: 실행 인자의 목록 중 이 컴퓨터 설정(`desktop_apps`)에도 있는 것만.
/// 다른 프로그램이 `--desktop-mcp` 로 이 실행 파일을 띄워 Calcifer 의 권한을 빌려도 사용자가 설정 화면에서 허락한 앱 밖으로는 못 가게
pub fn allowed_of(arg: &str, saved: &[App]) -> Vec<App> {
    let asked: Vec<String> = serde_json::from_str(arg).unwrap_or_default();
    apps(saved)
        .into_iter()
        .filter(|s| asked.iter().any(|b| b.eq_ignore_ascii_case(&s.bundle)))
        .collect()
}

/// 이 컴퓨터 설정(`ui.json`)의 허락한 앱. 설정 언어도 맞춘다. 허락 목록은 실행 인자만 믿지 않고 이것과 겹친 것만 쓴다(#102)
pub fn load_saved() -> Vec<App> {
    let Some(base) = crate::paths::default_base() else {
        return vec![];
    };
    let data = crate::paths::current(&base);
    let prefs = crate::store::Prefs::open(data.join("ui.json"));
    crate::i18n::set(
        prefs
            .data
            .get("lang")
            .and_then(|v| v.as_str())
            .unwrap_or("ko"),
    );
    saved(prefs.data.get("desktop_apps"))
}

/// `--desktop-mcp <허락 목록 JSON>` 으로 띄웠을 때: 표준 입출력으로 조작 연결을 돌린다. `saved` 는 이 컴퓨터 설정의 허락 목록
pub fn serve_stdio(arg: &str, saved: &[App]) {
    let allowed = allowed_of(arg, saved);
    #[cfg(target_os = "macos")]
    {
        let stdin = std::io::stdin();
        Server::new(allowed, Mac)
            .later(saved)
            .serve(stdin.lock(), std::io::stdout());
    }
    #[cfg(not(target_os = "macos"))]
    let _ = allowed;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 부른 것을 적어 두는 가짜 운영체제
    #[derive(Default)]
    struct Fake {
        calls: Vec<String>,
        title: String,
        screen: Vec<Element>,
        /// 켜진 앱을 바꿀 때(없으면 메모·터미널·Mail)
        running: Option<Vec<(String, String, String)>>,
    }

    fn app(name: &str, bundle: &str) -> App {
        App {
            name: name.into(),
            bundle: bundle.into(),
            read_ask: false,
        }
    }

    fn memo() -> App {
        app("메모", "com.apple.Notes")
    }

    fn el(role: &str, name: &str) -> Element {
        Element {
            role: role.into(),
            name: name.into(),
            ..Element::default()
        }
    }

    impl Backend for Fake {
        fn running(&mut self) -> Result<Vec<(String, String, String)>, String> {
            let r = |n: &str, d: &str, b: &str| (n.to_string(), d.to_string(), b.to_string());
            Ok(match &self.running {
                Some(list) => list.clone(),
                None => vec![
                    r("Notes", "메모", "com.apple.Notes"),
                    r("Terminal", "터미널", "com.apple.Terminal"),
                    r("Mail", "Mail", "com.apple.mail"),
                ],
            })
        }
        fn look(&mut self, p: &str, limit: usize) -> Result<Screen, String> {
            self.calls.push(format!("look {p}"));
            let items = self
                .screen
                .iter()
                .take(limit)
                .enumerate()
                .map(|(i, e)| Element {
                    path: vec![i],
                    ..e.clone()
                })
                .collect();
            Ok(Screen {
                title: self.title.clone(),
                items,
                total: self.screen.len(),
            })
        }
        // 맥 쪽과 같은 기준: 창 제목과 그 자리 요소의 역할·이름·설명·값
        fn press(&mut self, p: &str, title: &str, e: &Element) -> Result<(), String> {
            let i = e.path[0];
            let same = self.screen.get(i).is_some_and(|n| {
                (&n.role, &n.name, &n.desc, &n.value) == (&e.role, &e.name, &e.desc, &e.value)
            });
            if title != self.title || !same {
                return Err("changed".into());
            }
            self.calls.push(format!("press {p} {i}"));
            Ok(())
        }
        fn type_text(&mut self, p: &str, t: &str) -> Result<(), String> {
            self.calls.push(format!("type {p} {t}"));
            Ok(())
        }
        fn key(&mut self, p: &str, k: &Key) -> Result<(), String> {
            self.calls.push(format!("key {p} {k:?}"));
            Ok(())
        }
    }

    fn server() -> Server<Fake> {
        let fake = Fake {
            screen: vec![el("AXButton", "새 메모"), el("AXTextArea", "")],
            ..Fake::default()
        };
        Server::new(vec![memo()], fake)
    }

    fn is_err(v: &Value) -> bool {
        v.get("isError") == Some(&json!(true))
    }

    #[test]
    fn only_allowed_apps_are_touched() {
        // 허락 목록 시험: 허락하지 않은 앱·막는 앱은 보기·누르기·입력·키 모두 하지 않는다
        let mut s = server();
        for (tool, args) in [
            ("desktop_look", json!({"app": "Mail"})),
            ("desktop_type", json!({"app": "Mail", "text": "hi"})),
            ("desktop_key", json!({"app": "Terminal", "key": "enter"})),
            ("desktop_look", json!({"app": "터미널"})),
            ("desktop_press", json!({"app": "Mail", "index": 0})),
        ] {
            assert!(is_err(&s.call(tool, &args)), "{tool} {args}");
        }
        assert!(
            s.backend.calls.is_empty(),
            "허락하지 않은 앱에는 아무것도 하지 않아요: {:?}",
            s.backend.calls
        );
        // 보이는 이름(메모)으로 허락하면 번들 ID 로 그 앱을 조작한다
        assert!(!is_err(&s.call("desktop_look", &json!({"app": "메모"}))));
        assert_eq!(s.backend.calls, ["look com.apple.Notes"]);
    }

    #[test]
    fn blocked_apps_cannot_be_allowed() {
        assert!(
            app_ok("Terminal").is_err()
                && app_ok("시스템 설정").is_err()
                && app_ok("Calcifer").is_err()
        );
        assert!(app_ok("메모").is_ok() && app_ok(" ").is_err() && app_ok("a\nb").is_err());
        assert_eq!(
            apps(&[
                memo(),
                app("메모", "com.apple.notes"),
                app("Terminal", "com.apple.Terminal"),
                app("Mail", "com.apple.mail"),
            ]),
            [memo(), app("Mail", "com.apple.mail")]
        );
        // 허락 목록에 막는 앱을 넣어 띄워도 서버가 다시 거른다
        let mut s = Server::new(vec![app("Terminal", "com.apple.Terminal")], Fake::default());
        assert!(is_err(&s.call("desktop_look", &json!({"app": "Terminal"}))));
    }

    #[test]
    fn press_needs_a_fresh_look_and_the_same_element() {
        let mut s = server();
        assert!(
            is_err(&s.call("desktop_press", &json!({"app": "메모", "index": 0}))),
            "살펴보기 전에는 누르지 않아요"
        );
        s.call("desktop_look", &json!({"app": "메모"}));
        // 그사이 화면이 바뀌면 누르지 않는다
        s.backend.screen[0] = el("AXButton", "지우기");
        assert!(is_err(
            &s.call("desktop_press", &json!({"app": "메모", "index": 0}))
        ));
        s.call("desktop_look", &json!({"app": "메모"}));
        assert!(!is_err(
            &s.call("desktop_press", &json!({"app": "메모", "index": 0}))
        ));
        assert!(
            s.backend
                .calls
                .contains(&"press com.apple.Notes 0".to_string())
        );
        // 누른 뒤에는 다시 살펴야 한다
        assert!(is_err(
            &s.call("desktop_press", &json!({"app": "메모", "index": 0}))
        ));
    }

    #[test]
    fn keys_are_limited() {
        assert_eq!(key_of("Enter"), Some(Key::Code(36)));
        assert_eq!(key_of("cmd+shift+z"), Some(Key::Cmd('z', true)));
        assert_eq!(key_of("cmd+q"), None);
        assert_eq!(key_of("cmd+w"), None);
        // 열기 창·화면 캡처·서비스 단축키는 못 누른다
        for k in [
            "cmd+o",
            "cmd+shift+g",
            "cmd+shift+3",
            "cmd+shift+a",
            "cmd+space",
            "cmd+tab",
            "cmd+,",
        ] {
            assert_eq!(key_of(k), None, "{k}");
        }
        assert_eq!(key_of("ctrl+alt+del"), None);
        let mut s = server();
        assert!(is_err(
            &s.call("desktop_key", &json!({"app": "메모", "key": "cmd+q"}))
        ));
        assert!(!is_err(
            &s.call("desktop_key", &json!({"app": "메모", "key": "cmd+s"}))
        ));
        assert!(is_err(
            &s.call("desktop_type", &json!({"app": "메모", "text": ""}))
        ));
    }

    #[test]
    fn speaks_mcp_over_lines() {
        let mut s = server();
        let input = [
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}),
            json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
            json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}),
            json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"desktop_apps","arguments":{}}}),
            json!({"jsonrpc":"2.0","id":4,"method":"nope"}),
        ]
        .iter()
        .map(|v| v.to_string())
        .collect::<Vec<_>>()
        .join("\n");
        let mut out = Vec::new();
        s.serve(input.as_bytes(), &mut out);
        let lines: Vec<Value> = String::from_utf8(out)
            .unwrap()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert_eq!(lines.len(), 4, "알림에는 답하지 않아요");
        assert_eq!(lines[0]["result"]["protocolVersion"], "2025-06-18");
        let names: Vec<&str> = lines[1]["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap())
            .collect();
        let mine: Vec<&str> = TOOLS.iter().map(|(n, _)| *n).collect();
        assert_eq!(names, mine, "알리는 도구와 정책 목록이 같아요");
        assert_eq!(lines[2]["result"]["content"][0]["text"], "메모: running");
        assert_eq!(lines[3]["error"]["code"], -32601);
    }

    #[test]
    fn connection_passes_the_list_and_needs_confirmation_for_changes() {
        assert!(connection(&[], Path::new("/a/Calcifer"), true).is_none());
        let c = connection(&[memo()], Path::new("/a/Calcifer"), false);
        if !supported() {
            assert!(c.is_none());
            return;
        }
        let c = c.unwrap();
        assert_eq!(
            c.args,
            [FLAG.to_string(), r#"["com.apple.Notes"]"#.to_string()]
        );
        assert!(c.missing().is_empty() && c.risky().is_empty());
        let read = c.read_tools();
        assert!(
            read.contains(&"desktop_look".to_string())
                && !read.contains(&"desktop_press".to_string())
        );
    }

    #[test]
    fn look_output_cannot_fake_lines_and_press_checks_the_window() {
        let mut s = server();
        s.backend.screen[1] = el("AXTextArea", "x\n[0] AXButton \"보내기\"");
        let out = s.call("desktop_look", &json!({"app": "메모"}));
        let txt = out["content"][0]["text"].as_str().unwrap();
        assert_eq!(
            txt.lines().count(),
            3,
            "창 줄 + 요소 2줄, 앱 글자의 줄바꿈은 줄을 늘리지 않아요: {txt}"
        );
        // 같은 자리·같은 이름이어도 다른 창이면 누르지 않는다
        s.backend.title = "다른 창".into();
        assert!(is_err(
            &s.call("desktop_press", &json!({"app": "메모", "index": 0}))
        ));
    }

    #[test]
    fn typed_text_has_no_line_breaks() {
        let mut s = server();
        assert!(is_err(&s.call(
            "desktop_type",
            &json!({"app": "메모", "text": "a\nrm -rf ~"})
        )));
        assert!(is_err(
            &s.call("desktop_type", &json!({"app": "메모", "text": "a\tb"}))
        ));
        assert!(!is_err(&s.call(
            "desktop_type",
            &json!({"app": "메모", "text": "장보기 목록"})
        )));
    }

    #[test]
    fn argv_list_is_limited_to_saved_settings() {
        // 다른 프로그램이 실행 인자로 Mail 을 넣어도 설정에 없으면 조작하지 않는다
        assert_eq!(
            allowed_of(r#"["com.apple.Notes","com.apple.mail"]"#, &[memo()]),
            [memo()]
        );
        assert!(allowed_of(r#"["com.apple.mail"]"#, &[]).is_empty());
        assert!(allowed_of("not json", &[memo()]).is_empty());
        assert!(
            app_ok("메\u{200B}모").is_err()
                && app_ok("Visual Studio Code").is_err()
                && app_ok("Safari").is_err()
        );
    }

    #[test]
    fn protocol_edges_and_long_windows() {
        let mut s = server();
        let v = |s: &mut Server<Fake>, ver: &str| {
            s.handle(&json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion": ver}}))
                .unwrap()["result"]["protocolVersion"]
                .clone()
        };
        assert_eq!(v(&mut s, "2025-06-18"), "2025-06-18");
        assert_eq!(
            v(&mut s, "2099-01-01"),
            PROTOCOLS[0],
            "모르는 판은 아는 가장 새 판으로"
        );
        let mut out = Vec::new();
        s.serve("{not json\n".as_bytes(), &mut out);
        let line: Value = serde_json::from_slice(&out).unwrap();
        assert_eq!(line["error"]["code"], -32700);
        // 앞 일부만 보였으면 잘렸다고 알린다
        s.backend.screen = (0..LOOK_MAX + 5)
            .map(|i| el("AXButton", &i.to_string()))
            .collect();
        let txt = s.call("desktop_look", &json!({"app": "메모"}))["content"][0]["text"]
            .as_str()
            .unwrap()
            .to_string();
        assert!(
            txt.contains(&format!("of {} elements", LOOK_MAX + 5)),
            "{}",
            &txt[txt.len() - 80..]
        );
        // 번들 ID 꼴이 아닌 항목(자리 표시 글자)은 연결에서 빼서 연결 전체가 빠지지 않게
        if supported() {
            let c = connection(
                &[memo(), app("<앱 이름>", "<번들>")],
                Path::new("/a/Calcifer"),
                true,
            )
            .unwrap();
            assert_eq!(c.args[1], r#"["com.apple.Notes"]"#);
            assert!(c.missing().is_empty());
        }
    }

    #[test]
    fn same_name_with_another_bundle_is_not_touched() {
        // 이름이 같고 번들 ID 가 다른 앱은 조작하지 않아요(이슈 296)
        let mut s = server();
        s.backend.running = Some(vec![(
            "Notes".into(),
            "메모".into(),
            "com.example.notes".into(),
        )]);
        for (tool, args) in [
            ("desktop_look", json!({"app": "메모"})),
            ("desktop_type", json!({"app": "메모", "text": "hi"})),
            ("desktop_key", json!({"app": "메모", "key": "enter"})),
        ] {
            assert!(is_err(&s.call(tool, &args)), "{tool}");
        }
        assert!(s.backend.calls.is_empty(), "{:?}", s.backend.calls);
        let out = s.call("desktop_apps", &json!({}));
        assert_eq!(out["content"][0]["text"], "메모: not running");
        // 번들 ID 로 불러도 같은 앱
        s.backend.running = None;
        assert!(!is_err(
            &s.call("desktop_look", &json!({"app": "com.apple.Notes"}))
        ));
    }

    #[test]
    fn blocked_bundles_cannot_be_picked() {
        // 막는 범주의 앱은 고를 수 없어요(이슈 296): 이름이 막는 목록에 없어도 번들 ID·접두어로 막는다
        for id in [
            "com.jetbrains.intellij",
            "com.google.Chrome.canary",
            "dev.warp.Warp-Stable",
            "com.stablyai.orca",
            "com.apple.ScreenContinuity",
            "COM.APPLE.TERMINAL",
            "io.github.eseungjun.calcifer",
        ] {
            assert!(blocked_bundle(id), "{id}");
            assert!(app_check(&app("아무 이름", id)).is_err(), "{id}");
        }
        for id in [
            "com.apple.Notes",
            "com.kakao.KakaoTalkMac",
            "com.google.Chromecast",
            "com.apple.mail",
        ] {
            assert!(!blocked_bundle(id), "{id}");
        }
        // 번들 ID 꼴이 아니면 고를 수 없다
        for id in ["", "notes", ".a.b", "a.b.", "a b.c", "a.b\nc"] {
            assert!(app_check(&app("메모", id)).is_err(), "{id:?}");
        }
        let list = pickable(&[
            app("Xcode", "com.apple.dt.Xcode"),
            app("메모", "com.apple.Notes"),
            app("카카오톡", "com.kakao.KakaoTalkMac"),
            app("Orca", "com.stablyai.orca"),
            app("메모 사본", "com.apple.Notes"),
        ]);
        assert_eq!(
            list,
            [
                app("메모", "com.apple.Notes"),
                app("카카오톡", "com.kakao.KakaoTalkMac")
            ]
        );
    }

    #[test]
    fn old_name_lists_move_to_bundles() {
        // 예전 이름 목록이 번들 ID 로 옮겨져요(이슈 296). 못 찾은 이름·막는 앱은 알린다
        let installed = [
            memo(),
            app("Mail", "com.apple.mail"),
            app("터미널", "com.apple.Terminal"),
        ];
        let old = json!(["메모", "mail", "없는 앱", "터미널", {"name": "카카오톡", "bundle": "com.kakao.KakaoTalkMac"}]);
        let (list, lost) = migrate(Some(&old), &installed);
        assert_eq!(
            list,
            [
                memo(),
                app("Mail", "com.apple.mail"),
                app("카카오톡", "com.kakao.KakaoTalkMac")
            ]
        );
        assert_eq!(lost, ["없는 앱", "터미널"]);
        // 예전 이름 글자는 옮기기 전에는 허락으로 쓰지 않는다
        assert_eq!(
            saved(Some(&old)),
            [app("카카오톡", "com.kakao.KakaoTalkMac")]
        );
        assert!(saved(None).is_empty());
    }

    #[test]
    fn writes_are_refused_without_a_confirmed_stage() {
        // 확인 단계 없으면 쓰기 거절(이슈 310): 도우미가 직접 지킨다. 보기는 그대로 된다
        let confirmed = std::sync::Arc::new(std::sync::Mutex::new(None::<Vec<String>>));
        let c = confirmed.clone();
        let mut s = server().gated(Box::new(move || c.lock().unwrap().clone()));
        assert!(!is_err(&s.call("desktop_look", &json!({"app": "메모"}))));
        for (tool, args) in [
            ("desktop_press", json!({"app": "메모", "index": 0})),
            ("desktop_type", json!({"app": "메모", "text": "hi"})),
            ("desktop_key", json!({"app": "메모", "key": "enter"})),
        ] {
            let r = s.call(tool, &args);
            assert!(is_err(&r), "{tool}");
            assert!(r.to_string().contains("계획을 확인받은 단계에서만"), "{r}");
        }
        assert!(
            s.backend.calls.iter().all(|c| c.starts_with("look")),
            "{:?}",
            s.backend.calls
        );
        // 확인받은 단계가 등록되면 누른다. 그 단계에 등록하지 않은 앱은 여전히 거절
        *confirmed.lock().unwrap() = Some(vec!["com.apple.Notes".into()]);
        assert!(!is_err(
            &s.call("desktop_press", &json!({"app": "메모", "index": 0}))
        ));
        *confirmed.lock().unwrap() = Some(vec!["com.apple.mail".into()]);
        assert!(is_err(&s.call("desktop_look", &json!({"app": "메모"}))));
        // 단계가 끝나면(등록이 풀리면) 남은 연결로도 누르지 못한다
        *confirmed.lock().unwrap() = None;
        assert!(is_err(
            &s.call("desktop_key", &json!({"app": "메모", "key": "enter"}))
        ));
    }

    #[test]
    fn read_ask_apps_are_not_read_without_a_confirmed_stage() {
        // read_ask 앱은 단계 없으면 읽기 거절(이슈 310): 중계 인자에 그 앱이 있어도 도우미가 막는다
        let mail = App {
            read_ask: true,
            ..app("Mail", "com.apple.mail")
        };
        let list = [memo(), mail];
        let all = r#"["com.apple.Notes","com.apple.mail"]"#;
        let mut s = Server::new(allowed_of(all, &list), Fake::default())
            .later(&list)
            .gated(Box::new(|| None));
        let r = s.call("desktop_look", &json!({"app": "Mail"}));
        assert!(is_err(&r));
        assert!(r.to_string().contains("계획을 확인한 뒤에만"), "{r}");
        assert!(s.backend.calls.is_empty());
        let r = s.call("desktop_apps", &json!({}));
        assert!(
            r.to_string()
                .contains("Mail: only after the user confirms the plan"),
            "{r}"
        );
        // 확인받은 단계면 읽는다
        let mut s = Server::new(allowed_of(all, &list), Fake::default())
            .later(&list)
            .gated(Box::new(|| {
                Some(vec!["com.apple.Notes".into(), "com.apple.mail".into()])
            }));
        assert!(!is_err(&s.call("desktop_look", &json!({"app": "Mail"}))));
    }

    #[test]
    fn stage_token_is_long_and_fresh() {
        let (a, b) = (stage_token(), stage_token());
        assert!(stage_ok(&a) && a.len() == 64 && a != b);
        assert!(
            !stage_ok("짧음")
                && !stage_ok(&"a".repeat(31))
                && !stage_ok(&format!("{}!", "a".repeat(40)))
        );
    }

    #[test]
    fn read_ask_apps_are_read_only_after_confirmation() {
        // 읽기 확인을 켠 앱은 질문 단계에서 창을 읽지 않아요(이슈 298)
        let mail = App {
            read_ask: true,
            ..app("Mail", "com.apple.mail")
        };
        let list = [memo(), mail.clone()];
        if supported() {
            let read = connection(&list, Path::new("/a/Calcifer"), false).unwrap();
            assert_eq!(read.args[1], r#"["com.apple.Notes"]"#);
            let write = connection(&list, Path::new("/a/Calcifer"), true).unwrap();
            assert_eq!(write.args[1], r#"["com.apple.Notes","com.apple.mail"]"#);
            // 읽기 확인 앱만 있으면 질문 단계에는 연결이 없다
            assert!(
                connection(std::slice::from_ref(&mail), Path::new("/a/Calcifer"), false).is_none()
            );
        }
        // 질문 단계의 서버는 인자에 없는 Mail 을 거절한다(설정에 있어도)
        let mut s =
            Server::new(allowed_of(r#"["com.apple.Notes"]"#, &list), Fake::default()).later(&list);
        let r = s.call("desktop_look", &json!({"app": "Mail"}));
        assert!(is_err(&r));
        assert!(r.to_string().contains("계획을 확인한 뒤에만"));
        assert!(s.backend.calls.is_empty());
        // 앱 목록에도 '확인 뒤에만'으로 보인다(허락 안 됨으로 오해하지 않게)
        let r = s.call("desktop_apps", &json!({}));
        assert!(
            r.to_string()
                .contains("Mail: only after the user confirms the plan")
        );
        let mut s = Server::new(
            allowed_of(r#"["com.apple.Notes","com.apple.mail"]"#, &list),
            Fake::default(),
        );
        assert!(!is_err(&s.call("desktop_look", &json!({"app": "Mail"}))));
        // 저장: 끈 값은 적지 않고, 켠 값은 그대로 남는다
        assert_eq!(
            json!(memo()),
            json!({"name": "메모", "bundle": "com.apple.Notes"})
        );
        assert_eq!(saved(Some(&json!([&mail]))), [mail]);
    }
}
