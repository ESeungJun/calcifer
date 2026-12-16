//! 컴퓨터 앱 화면 대신 조작하기(이슈 256).
//!
//! 설정에서 허락한 앱이 있으면, Calcifer 실행 파일을 `--desktop-mcp` 로 띄우는 조작 연결(MCP, 이름 `desktop`)을 단계에 붙인다.
//! - 허락 목록은 앱이 연결 인자로 넘기고, 연결은 도구를 부를 때마다 그 목록과 막는 앱 목록으로 다시 확인한다.
//!   AI 가 다른 앱 이름을 대도 조작하지 않는다(남이 만든 조작 도구는 도구 이름으로만 막을 수 있어 직접 만든다).
//! - 보기(`desktop_apps`·`desktop_look`)는 질문 단계에서도, 누르기·입력·키는 계획을 확인받은 뒤 단계에서만(연결 정책 "ask").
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

/// (도구, 쓰기 방식). 여기 없는 도구는 넘기지 않는다
const TOOLS: &[(&str, &str)] = &[
    ("desktop_apps", "auto"),
    ("desktop_look", "auto"),
    ("desktop_press", "ask"),
    ("desktop_type", "ask"),
    ("desktop_key", "ask"),
];

/// 허락할 수 없는 앱(소문자, 이름이나 보이는 이름이 같으면 막음). 명령 실행·설정·비밀번호·자동화 도구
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
    "system events",
    "securityagent",
    "loginwindow",
];

/// 허락할 수 없는 앱인가
pub fn blocked(name: &str) -> bool {
    let n = name.trim().to_lowercase();
    BLOCKED.contains(&n.as_str())
}

/// 사용자가 쓴 앱 이름을 다듬어 확인한다
pub fn app_ok(input: &str) -> Result<String, String> {
    let name = input.trim();
    if name.is_empty() || name.chars().count() > 60 || name.chars().any(char::is_control) {
        return Err(crate::tr!("앱 이름을 적어 주세요. 예: 메모").into());
    }
    if blocked(name) {
        return Err(crate::tr!(
            "'{name}' 은 컴퓨터 전체를 바꿀 수 있는 앱이라 허락할 수 없어요.",
            name = name
        ));
    }
    Ok(name.to_string())
}

/// 저장된 앱 목록에서 쓸 수 있는 것만(대소문자 무시 중복 없이, 상한까지)
pub fn apps(saved: &[String]) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for s in saved {
        if let Ok(a) = app_ok(s)
            && !out.iter().any(|o| o.to_lowercase() == a.to_lowercase())
        {
            out.push(a);
        }
    }
    out.truncate(MAX_APPS);
    out
}

/// 이 운영체제에서 앱 조작을 붙일 수 있나
pub fn supported() -> bool {
    cfg!(target_os = "macos")
}

/// 허락한 앱이 있으면 붙일 조작 연결. `exe` 는 Calcifer 실행 파일
pub fn connection(saved: &[String], exe: &Path) -> Option<Connection> {
    let list = apps(saved);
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

/// 앱 창의 요소 하나
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Element {
    pub role: String,
    pub name: String,
    pub value: String,
}

/// 운영체제에 붙는 쪽. 시험에서는 가짜를 쓴다
pub trait Backend {
    /// 켜져 있는 앱 (이름, 보이는 이름)
    fn running(&mut self) -> Result<Vec<(String, String)>, String>;
    /// 앱의 맨 앞 창 요소들(앞에서부터 `limit` 개)
    fn look(&mut self, process: &str, limit: usize) -> Result<Vec<Element>, String>;
    /// `index` 번 요소를 누른다. 그 자리 요소가 `expect` 와 다르면 누르지 않고 오류
    fn press(&mut self, process: &str, index: usize, expect: &Element) -> Result<(), String>;
    /// 앱을 앞으로 가져와 글자를 친다(앞 앱이 그 앱이 아니면 치지 않음)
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

/// 키 이름을 읽는다: enter·tab·escape·delete·space·up·down·left·right, cmd+글자, cmd+shift+글자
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
    let (shift, rest) = match n.strip_prefix("cmd+shift+") {
        Some(r) => (true, r),
        None => (false, n.strip_prefix("cmd+")?),
    };
    let mut cs = rest.chars();
    let c = cs.next()?;
    // q 끄기 · h 숨기기 · m 내리기 · w 창 닫기 · tab 앱 바꾸기 는 빼서 다른 앱으로 넘어가거나 창을 잃지 않게
    if cs.next().is_some() || !c.is_ascii_alphanumeric() || matches!(c, 'q' | 'h' | 'm' | 'w') {
        return None;
    }
    Some(Key::Cmd(c, shift))
}

/// 조작 연결 하나(표준 입출력으로 도는 MCP 서버). 허락 목록과 마지막으로 본 요소를 들고 있다
pub struct Server<B: Backend> {
    allowed: Vec<String>,
    backend: B,
    seen: HashMap<String, Vec<Element>>,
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
    pub fn new(allowed: Vec<String>, backend: B) -> Self {
        Self {
            allowed: apps(&allowed),
            backend,
            seen: HashMap::new(),
        }
    }

    /// 허락한 앱이면 켜져 있는 그 앱의 프로세스 이름. 허락하지 않았거나 꺼져 있으면 오류
    fn process(&mut self, app: &str) -> Result<String, String> {
        let want = app.trim().to_lowercase();
        let ok = |n: &str| {
            self.allowed
                .iter()
                .any(|a| a.to_lowercase() == n.to_lowercase())
        };
        if blocked(&want) || !ok(&want) {
            return Err(crate::tr!(
                "'{app}' 은 허락한 앱이 아니에요. Calcifer 설정 › 도구 연결에서 허락한 앱만 조작할 수 있어요.",
                app = app.trim()
            ));
        }
        let running = self.backend.running()?;
        running
            .into_iter()
            .find(|(n, d)| n.to_lowercase() == want || d.to_lowercase() == want)
            .filter(|(n, d)| !blocked(n) && !blocked(d))
            .map(|(n, _)| n)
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
            { "name": "desktop_type", "description": "Bring the app to the front and type text into the focused field.", // i18n-ok: AI 에게 주는 도구 설명
              "inputSchema": schema(json!({ "app": app, "text": { "type": "string" } }), &["app", "text"]) },
            { "name": "desktop_key", "description": "Bring the app to the front and press a key: enter, tab, escape, delete, space, up, down, left, right, cmd+<letter>, cmd+shift+<letter> (not q, h, m, w).", // i18n-ok: AI 에게 주는 도구 설명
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
        let result = match name {
            "desktop_apps" => self.backend.running().map(|run| {
                let lines: Vec<String> = self
                    .allowed
                    .iter()
                    .map(|a| {
                        let on = run.iter().any(|(n, d)| {
                            n.to_lowercase() == a.to_lowercase()
                                || d.to_lowercase() == a.to_lowercase()
                        });
                        format!("{a}: {}", if on { "running" } else { "not running" }) // i18n-ok: AI 에게 주는 도구 결과
                    })
                    .collect();
                lines.join("\n")
            }),
            "desktop_look" => self.process(&s("app")).and_then(|p| {
                let els = self.backend.look(&p, LOOK_MAX)?;
                let lines: Vec<String> = els
                    .iter()
                    .enumerate()
                    .map(|(i, e)| {
                        let v: String = e.value.chars().take(120).collect();
                        format!(
                            "[{i}] {} \"{}\"{}",
                            e.role,
                            e.name,
                            if v.is_empty() {
                                String::new()
                            } else {
                                format!(" = \"{v}\"")
                            }
                        )
                    })
                    .collect();
                self.seen.insert(p, els);
                Ok(if lines.is_empty() {
                    "(no elements)".to_string()
                } else {
                    lines.join("\n")
                }) // i18n-ok: AI 에게 주는 도구 결과
            }),
            "desktop_press" => self.process(&s("app")).and_then(|p| {
                let index = args
                    .get("index")
                    .and_then(Value::as_u64)
                    .unwrap_or(u64::MAX) as usize;
                let expect = self
                    .seen
                    .get(&p)
                    .and_then(|v| v.get(index))
                    .cloned()
                    .ok_or_else(|| {
                        crate::tr!("그 번호의 요소가 없어요. desktop_look 으로 먼저 살펴 주세요.")
                            .to_string()
                    })?;
                self.backend.press(&p, index, &expect)?;
                // 누른 뒤에는 화면이 바뀌므로 다시 살펴보게 한다
                self.seen.remove(&p);
                Ok(format!(
                    "pressed [{index}] {} \"{}\"",
                    expect.role, expect.name
                )) // i18n-ok: AI 에게 주는 도구 결과
            }),
            "desktop_type" => self.process(&s("app")).and_then(|p| {
                let t = s("text");
                if t.is_empty() || t.chars().count() > TYPE_MAX {
                    return Err(crate::tr!("입력할 글은 1~2000자여야 해요.").into());
                }
                self.backend.type_text(&p, &t)?;
                self.seen.remove(&p);
                Ok("typed".to_string()) // i18n-ok: AI 에게 주는 도구 결과
            }),
            "desktop_key" => self.process(&s("app")).and_then(|p| {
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
                let version = req
                    .pointer("/params/protocolVersion")
                    .and_then(Value::as_str)
                    .unwrap_or("2025-06-18");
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
    pub fn serve(&mut self, input: impl BufRead, mut output: impl Write) {
        for line in input.lines() {
            let Ok(line) = line else { break };
            let Ok(req) = serde_json::from_str::<Value>(&line) else {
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
    fn run(script: &str, args: &[&str]) -> Result<String, String> {
        let out = std::process::Command::new("/usr/bin/osascript")
            .arg("-l")
            .arg("JavaScript")
            .arg("-e")
            .arg(script)
            .args(args)
            .output()
            .map_err(|e| e.to_string())?;
        if out.status.success() {
            return Ok(String::from_utf8_lossy(&out.stdout).trim().to_string());
        }
        let err = String::from_utf8_lossy(&out.stderr);
        // -1719·-25211: 손쉬운 사용 권한 없음, -1743: 자동화 권한 없음
        if err.contains("-1719")
            || err.contains("-25211")
            || err.contains("-1743")
            || err.contains("assistive")
        {
            return Err(crate::tr!(
                "Calcifer 에 손쉬운 사용 권한이 없어 앱을 조작하지 못했어요. 시스템 설정 › 개인정보 보호 및 보안 › 손쉬운 사용에서 Calcifer 를 켜 달라고 사용자에게 말해 주세요."
            )
            .into());
        }
        Err(err.lines().last().unwrap_or("").chars().take(300).collect())
    }

    // i18n-ok-begin: 운영체제에 넘기는 스크립트
    const ELEMENTS: &'static str = r#"
function els(argv) {
  const se = Application("System Events");
  const p = se.processes.byName(argv[0]);
  const w = p.windows[0];
  const all = w.entireContents();
  return all.slice(0, Number(argv[1]));
}
function desc(e) {
  let role = "", name = "", value = "";
  try { role = e.role(); } catch (_) {}
  try { name = e.name() || ""; } catch (_) {}
  if (!name) { try { name = e.description() || ""; } catch (_) {} }
  try { const v = e.value(); value = v === null || v === undefined ? "" : String(v); } catch (_) {}
  return [String(role), String(name), value];
}
"#;
    // i18n-ok-end
}

#[cfg(target_os = "macos")]
impl Backend for Mac {
    fn running(&mut self) -> Result<Vec<(String, String)>, String> {
        // i18n-ok-begin: 운영체제에 넘기는 스크립트
        let out = Self::run(
            r#"function run() {
  const se = Application("System Events");
  const ps = se.processes.whose({ backgroundOnly: false });
  const n = ps.name(), d = ps.displayedName();
  return JSON.stringify(n.map((x, i) => [x, d[i] || x]));
}"#,
            &[],
        )?;
        // i18n-ok-end
        serde_json::from_str(&out).map_err(|e| e.to_string())
    }

    fn look(&mut self, process: &str, limit: usize) -> Result<Vec<Element>, String> {
        let script = format!(
            "{}\nfunction run(argv) {{ return JSON.stringify(els(argv).map(desc)); }}", // i18n-ok: 운영체제에 넘기는 스크립트
            Self::ELEMENTS
        );
        let out = Self::run(&script, &[process, &limit.to_string()])?;
        let rows: Vec<(String, String, String)> =
            serde_json::from_str(&out).map_err(|e| e.to_string())?;
        Ok(rows
            .into_iter()
            .map(|(role, name, value)| Element { role, name, value })
            .collect())
    }

    fn press(&mut self, process: &str, index: usize, expect: &Element) -> Result<(), String> {
        let script = format!(
            // i18n-ok-begin: 운영체제에 넘기는 스크립트
            "{}\nfunction run(argv) {{
  const all = els([argv[0], Number(argv[1]) + 1]);
  const e = all[Number(argv[1])];
  if (!e) return 'gone';
  const d = desc(e);
  if (d[0] !== argv[2] || d[1] !== argv[3]) return 'changed';
  e.actions.byName('AXPress').perform();
  return 'ok';
}}",
            // i18n-ok-end
            Self::ELEMENTS
        );
        match Self::run(
            &script,
            &[process, &index.to_string(), &expect.role, &expect.name],
        )?
        .as_str()
        {
            "ok" => Ok(()),
            _ => Err(crate::tr!("화면이 바뀌었어요. desktop_look 으로 다시 살펴 주세요.").into()),
        }
    }

    fn type_text(&mut self, process: &str, text: &str) -> Result<(), String> {
        // i18n-ok-begin: 운영체제에 넘기는 스크립트
        let out = Self::run(
            r#"function run(argv) {
  const se = Application("System Events");
  const p = se.processes.byName(argv[0]);
  p.frontmost = true;
  delay(0.2);
  const front = se.processes.whose({ frontmost: true }).name()[0];
  if (front !== argv[0]) return 'notfront';
  se.keystroke(argv[1]);
  return 'ok';
}"#,
            &[process, text],
        )?;
        // i18n-ok-end
        if out == "ok" {
            Ok(())
        } else {
            Err(crate::tr!("그 앱을 맨 앞으로 가져오지 못해 입력하지 않았어요.").into())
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
  const se = Application("System Events");
  const p = se.processes.byName(argv[0]);
  p.frontmost = true;
  delay(0.2);
  const front = se.processes.whose({ frontmost: true }).name()[0];
  if (front !== argv[0]) return 'notfront';
  if (argv[1] === 'code') se.keyCode(Number(argv[2]));
  else se.keystroke(argv[2], { using: argv[3] === '1' ? ['command down', 'shift down'] : ['command down'] });
  return 'ok';
}"#,
            &[process, kind, &a, if shift { "1" } else { "0" }],
        )?;
        // i18n-ok-end
        if out == "ok" {
            Ok(())
        } else {
            Err(crate::tr!("그 앱을 맨 앞으로 가져오지 못해 키를 누르지 않았어요.").into())
        }
    }
}

/// `--desktop-mcp <허락 목록 JSON>` 으로 띄웠을 때: 표준 입출력으로 조작 연결을 돌린다
pub fn serve_stdio(arg: &str) {
    let allowed: Vec<String> = serde_json::from_str(arg).unwrap_or_default();
    #[cfg(target_os = "macos")]
    {
        let stdin = std::io::stdin();
        Server::new(allowed, Mac).serve(stdin.lock(), std::io::stdout());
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
        screen: Vec<Element>,
    }

    fn el(role: &str, name: &str) -> Element {
        Element {
            role: role.into(),
            name: name.into(),
            value: String::new(),
        }
    }

    impl Backend for Fake {
        fn running(&mut self) -> Result<Vec<(String, String)>, String> {
            Ok(vec![
                ("Notes".into(), "메모".into()),
                ("Terminal".into(), "터미널".into()),
                ("Mail".into(), "Mail".into()),
            ])
        }
        fn look(&mut self, p: &str, _: usize) -> Result<Vec<Element>, String> {
            self.calls.push(format!("look {p}"));
            Ok(self.screen.clone())
        }
        fn press(&mut self, p: &str, i: usize, e: &Element) -> Result<(), String> {
            if self.screen.get(i) != Some(e) {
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
        Server::new(vec!["메모".into()], fake)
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
        // 보이는 이름(메모)으로 허락하면 프로세스 이름(Notes)으로 조작한다
        assert!(!is_err(&s.call("desktop_look", &json!({"app": "메모"}))));
        assert_eq!(s.backend.calls, ["look Notes"]);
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
                "메모".into(),
                "메모".into(),
                "Terminal".into(),
                "Mail".into()
            ]),
            ["메모", "Mail"]
        );
        // 허락 목록에 막는 앱을 넣어 띄워도 서버가 다시 거른다
        let mut s = Server::new(vec!["Terminal".into()], Fake::default());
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
        assert!(s.backend.calls.contains(&"press Notes 0".to_string()));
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
        assert!(connection(&[], Path::new("/a/Calcifer")).is_none());
        let c = connection(&["메모".into()], Path::new("/a/Calcifer"));
        if !supported() {
            assert!(c.is_none());
            return;
        }
        let c = c.unwrap();
        assert_eq!(c.args, [FLAG.to_string(), r#"["메모"]"#.to_string()]);
        assert!(c.missing().is_empty() && c.risky().is_empty());
        let read = c.read_tools();
        assert!(
            read.contains(&"desktop_look".to_string())
                && !read.contains(&"desktop_press".to_string())
        );
    }
}
