//! 연결 확인(#44). 1.x `mcpprobe.py` 를 옮긴 것. 화면 없음, AI 호출 없음.
//!
//! 연결(MCP 서버)을 직접 켜서 첫 인사(initialize)와 도구 목록(tools/list)만 주고받고 끈다.
//! 결과는 할 수 있는 일 목록, 또는 비개발자가 알아들을 이유와 할 일.
//! 프로세스를 띄우는 예외 모듈이다(설계서 S2): 사용자가 붙여 넣은 연결만 켠다.
//! 블로킹 함수다. 앱은 `spawn_blocking` 으로 부른다.

use crate::connections::{Connection, Tool};
use serde::Serialize;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const PROTOCOL: &str = "2025-06-18";
/// 처음 켤 때 npx 가 내려받느라 오래 걸릴 수 있다.
pub const TIMEOUT: Duration = Duration::from_secs(90);
pub const MAX_PAGES: usize = 5;
/// 답 하나의 최대 크기.
const LIMIT: usize = 4 << 20;
/// 오류 원문을 남기는 길이(글자).
const DETAIL: usize = 600;
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// 실행 파일이 없을 때 무엇을 깔면 되는지.
const INSTALL: &[(&str, &str, &str)] = &[
    ("npx", "Node.js", "https://nodejs.org"),
    ("node", "Node.js", "https://nodejs.org"),
    ("uvx", "uv", "https://docs.astral.sh/uv/"),
    ("uv", "uv", "https://docs.astral.sh/uv/"),
    (
        "docker",
        "Docker Desktop",
        "https://www.docker.com/products/docker-desktop/",
    ),
    ("python", "Python", "https://www.python.org/downloads/"),
    ("python3", "Python", "https://www.python.org/downloads/"),
];

/// 확인 결과. `detail` 은 원문(화면에서 접어 보인다)이고 열쇠 값은 가려져 있다.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Outcome {
    pub ok: bool,
    pub tools: Vec<Tool>,
    /// 쉬운 말: 무엇이 안 됐고 무엇을 하면 되는지.
    pub problem: String,
    pub detail: String,
}

impl Outcome {
    fn fail(problem: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            ok: false,
            tools: vec![],
            problem: problem.into(),
            detail: detail.into(),
        }
    }
    fn done(tools: Vec<Tool>, more: bool) -> Self {
        let detail = if more {
            crate::tr!("할 수 있는 일이 많아서 앞의 일부만 확인했어요.")
        } else {
            ""
        };
        Self {
            ok: true,
            tools,
            problem: String::new(),
            detail: detail.into(),
        }
    }
}

/// 확인 도중 멈춘 이유. 마지막에 쉬운 말로 바꾼다.
#[derive(Debug)]
enum Stop {
    /// 마감 시각을 넘겼다.
    Timeout,
    /// 연결이 꺼졌거나 파이프가 끊겼다(stdio).
    Gone,
    /// 첫 인사를 거절했다(오류 원문).
    Refused(String),
    /// tools/list 가 오류로 답했다(오류 원문).
    NoList(String),
    /// 다른 곳으로 옮기라고 했다(옮길 주소, 따라가지 않음).
    Moved(String),
    /// HTTP 오류 번호.
    Status(u16),
    /// 주소에 닿지 못했다(원문).
    Unreachable(String),
    /// 답을 읽지 못했다(원문).
    Unreadable(String),
}

fn head(text: &str, n: usize) -> String {
    text.chars().take(n).collect()
}

fn tail(text: &str, n: usize) -> String {
    let count = text.chars().count();
    text.chars().skip(count.saturating_sub(n)).collect()
}

fn request(n: u64, method: &str, params: Option<Value>) -> Value {
    let mut msg = json!({"jsonrpc": "2.0", "id": n, "method": method});
    if let Some(p) = params {
        msg["params"] = p;
    }
    msg
}

fn hello() -> Value {
    let info = json!({"name": "Calcifer", "version": VERSION});
    request(
        1,
        "initialize",
        Some(json!({"protocolVersion": PROTOCOL, "capabilities": {}, "clientInfo": info})),
    )
}

fn initialized() -> Value {
    json!({"jsonrpc": "2.0", "method": "notifications/initialized"})
}

fn list_request(page: usize, cursor: &Value) -> Value {
    let params = if is_set(cursor) {
        json!({"cursor": cursor})
    } else {
        json!({})
    };
    request(2 + page as u64, "tools/list", Some(params))
}

/// 다음 쪽 표시가 있는지(파이썬의 참 값).
fn is_set(v: &Value) -> bool {
    !(v.is_null() || v == &Value::Bool(false) || v.as_str() == Some(""))
}

/// 우리가 보낸 요청 `n` 에 대한 답인지(서버가 먼저 보낸 요청은 건너뛴다).
fn is_answer(msg: &Value, n: u64) -> bool {
    msg.is_object()
        && msg.get("method").is_none()
        && msg.get("id").and_then(Value::as_f64) == Some(n as f64)
}

/// tools/list 의 도구 목록 → Tool. 허용 규칙에 쓸 수 없는 이름(쉼표·공백 등)도 남긴다: 늘 막히고(`Connection::mode`)
/// 거절 목록에 들어가며, 버리면 목록을 읽지 않은 연결처럼 보여 통째로 열린다(이슈 452 보안 점검)
pub fn to_tools(items: &Value) -> Vec<Tool> {
    let empty = serde_json::Map::new();
    let mut out = vec![];
    for t in items.as_array().into_iter().flatten() {
        let Some(name) = t.get("name").and_then(Value::as_str) else {
            continue;
        };
        let notes = t
            .get("annotations")
            .and_then(Value::as_object)
            .unwrap_or(&empty);
        let text = t.get("description").and_then(Value::as_str).unwrap_or("");
        let title = [notes.get("title"), t.get("title")]
            .into_iter()
            .flatten()
            .find_map(|v| v.as_str().filter(|s| !s.is_empty()))
            .unwrap_or("");
        let first = text.trim().split('\n').next().unwrap_or("");
        let line = if title.is_empty() {
            first.to_string()
        } else {
            format!("{title} — {first}")
        };
        // 질문 단계에 쓰는 읽기 도구: 읽기만 한다고 밝혔고, 바깥 세상(아무 주소)에 닿는다고 밝히지 않은 것
        let reads = notes.get("readOnlyHint") == Some(&Value::Bool(true))
            && notes.get("openWorldHint") != Some(&Value::Bool(true));
        out.push(Tool::new(head(name, 200), head(&line, 200), reads));
    }
    out
}

/// tools/list 답 하나를 읽어 `tools` 에 더하고 다음 쪽 표시를 돌려준다.
fn listing(got: &Value, tools: &mut Vec<Tool>) -> Result<Value, Stop> {
    if !got.is_object() || got.get("error").is_some() {
        let err = got.get("error").unwrap_or(got);
        return Err(Stop::NoList(head(&err.to_string(), DETAIL)));
    }
    let result = got.get("result").filter(|r| r.is_object());
    if let Some(r) = result {
        tools.extend(to_tools(r.get("tools").unwrap_or(&Value::Null)));
    }
    Ok(result
        .and_then(|r| r.get("nextCursor"))
        .cloned()
        .unwrap_or(Value::Null))
}

/// 연결을 켜서 할 수 있는 일 목록을 받는다. 실패는 쉬운 말로.
pub fn probe(conn: &Connection, timeout: Duration) -> Outcome {
    if conn.transport == "sse" {
        return Outcome::fail(
            crate::tr!(
                "이 연결은 옛 방식(SSE)이라 미리 켜 볼 수 없어요. '확인 없이 저장'으로 저장하면 Claude Code 로 쓸 때 켜져요."
            ),
            "",
        );
    }
    if !conn.risky().is_empty() {
        return Outcome::fail(
            crate::tr!(
                "'{name}' 설정에 프로그램이 켜지는 방식을 바꾸는 값({keys})이 들어 있어 켜지 않았어요.",
                name = conn.name,
                keys = conn.risky().join(", ")
            ),
            "",
        );
    }
    let mut got = if conn.url.is_empty() {
        probe_stdio(conn, timeout)
    } else {
        probe_http(conn, timeout)
    };
    got.problem = hide(&got.problem, conn);
    got.detail = hide(&got.detail, conn);
    got
}

/// 오류 문구·원문에서 열쇠 값을 가린다(서버가 오류에 열쇠를 되풀이해 찍을 수 있다).
fn hide(text: &str, conn: &Connection) -> String {
    conn.secret_values()
        .iter()
        .fold(text.to_string(), |acc, v| acc.replace(v.as_str(), "••••"))
}

fn secs(timeout: Duration) -> u64 {
    timeout.as_secs_f64().round() as u64
}

fn no_answer(timeout: Duration) -> String {
    crate::tr!(
        "{secs}초 동안 답이 없었어요. 인터넷 연결을 확인하고 다시 해 주세요.",
        secs = secs(timeout)
    )
}

// ── 실행 파일 찾기 ──────────────────────────────────────────────

/// Finder 로 연 앱은 셸 설정의 PATH 를 받지 못한다. 흔한 설치 위치를 PATH 뒤에 더 본다(맥·리눅스).
fn search_dirs(path_env: Option<&std::ffi::OsStr>, home: Option<&Path>) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = path_env
        .map(|p| std::env::split_paths(p).collect())
        .unwrap_or_default();
    if cfg!(windows) {
        return dirs;
    }
    // 1.x 와 같은 순서: ~/.local/bin, Homebrew, /usr/local/bin, 그다음 Node 관리 도구들
    if let Some(home) = home {
        dirs.push(home.join(".local/bin"));
    }
    dirs.push(PathBuf::from("/opt/homebrew/bin"));
    dirs.push(PathBuf::from("/usr/local/bin"));
    if let Some(home) = home {
        for sub in [
            ".npm-global/bin",
            ".volta/bin",
            ".local/share/fnm/aliases/default/bin",
            "Library/Application Support/fnm/aliases/default/bin",
            ".local/share/mise/shims",
            ".asdf/shims",
            ".nodenv/shims",
        ] {
            dirs.push(home.join(sub));
        }
        dirs.extend(nvm_dirs(&home.join(".nvm/versions/node")));
    }
    dirs
}

/// nvm 에 깔린 Node 버전 폴더들. 새 버전이 먼저(숫자로 비교해 v20 이 v9 보다 앞).
pub(crate) fn nvm_dirs(root: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return vec![];
    };
    let mut found: Vec<(Vec<u64>, PathBuf)> = entries
        .flatten()
        .map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            let nums = name
                .trim_start_matches('v')
                .split('.')
                .map(|p| p.parse().unwrap_or(0))
                .collect();
            (nums, e.path().join("bin"))
        })
        .collect();
    found.sort_by(|a, b| b.cmp(a));
    found.into_iter().map(|(_, p)| p).collect()
}

fn is_runnable(path: &Path) -> bool {
    let Ok(meta) = std::fs::metadata(path) else {
        return false;
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.is_file() && meta.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        meta.is_file()
    }
}

/// 이름 하나로 찾을 후보 파일 이름. Windows 는 PATHEXT(.COM;.EXE;.BAT;.CMD…)를 붙여 본다.
fn candidates(name: &str) -> Vec<String> {
    if !cfg!(windows) {
        return vec![name.to_string()];
    }
    let exts = std::env::var("PATHEXT").unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".into());
    let exts: Vec<String> = exts
        .split(';')
        .filter(|e| !e.is_empty())
        .map(str::to_lowercase)
        .collect();
    let lower = name.to_lowercase();
    if exts.iter().any(|e| lower.ends_with(e.as_str())) {
        return vec![name.to_string()];
    }
    exts.iter().map(|e| format!("{name}{e}")).collect()
}

fn find_in(name: &str, dirs: &[PathBuf]) -> Option<PathBuf> {
    if name.is_empty() {
        return None;
    }
    // 경로가 든 이름은 그 자리만 본다
    if name.contains('/') || (cfg!(windows) && name.contains('\\')) {
        return candidates(name)
            .into_iter()
            .map(PathBuf::from)
            .find(|p| is_runnable(p));
    }
    dirs.iter()
        .flat_map(|d| candidates(name).into_iter().map(move |c| d.join(c)))
        .find(|p| is_runnable(p))
}

/// 연결(MCP)을 켤 실행 파일. PATH 와, 맥에서 Finder 로 연 앱이 모르는 흔한 설치 위치
/// (`~/.local/bin`, Homebrew, npm·volta·nvm·fnm·mise·asdf·nodenv)를 본다. Windows 는 PATHEXT 를 붙여 찾는다.
pub fn find_program(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH");
    find_in(
        name,
        &search_dirs(path.as_deref(), std::env::home_dir().as_deref()),
    )
}

// ── 내 컴퓨터에서 켜는 연결(stdio): 한 줄에 JSON 하나 ─────────────

/// 한 줄을 읽되 `LIMIT` 를 넘는 줄은 버린다(끝없는 줄로 메모리를 채우지 못하게). 끝이면 None.
fn read_line(reader: &mut impl BufRead) -> std::io::Result<Option<Vec<u8>>> {
    let mut buf = Vec::new();
    let mut too_long = false;
    loop {
        let n = reader
            .by_ref()
            .take(LIMIT as u64)
            .read_until(b'\n', &mut buf)?;
        if n == 0 {
            return Ok(if buf.is_empty() || too_long {
                None
            } else {
                Some(buf)
            });
        }
        if buf.ends_with(b"\n") {
            return Ok(if too_long { Some(vec![]) } else { Some(buf) });
        }
        if buf.len() >= LIMIT {
            too_long = true;
            buf.clear();
        }
    }
}

/// 띄운 연결 프로세스. 버려질 때 프로세스 묶음(하위 프로세스 포함)을 끝내고 거둔다.
struct Server {
    child: Child,
}

impl Drop for Server {
    fn drop(&mut self) {
        kill_tree(&mut self.child);
    }
}

/// 연결과 그 하위 프로세스(npx 가 띄운 node 등)를 함께 끝낸다. 하위 프로세스가 출력 파이프를 쥐고 남으면
/// 읽기가 끝나지 않는다. 아직 거두지 않은 프로세스라 번호가 다른 프로세스로 넘어가지 않았다.
fn kill_tree(child: &mut Child) {
    #[cfg(unix)]
    if let Ok(pid) = i32::try_from(child.id()) {
        // 새 프로세스 묶음으로 띄웠으니 묶음 번호 = 프로세스 번호
        unsafe {
            libc::killpg(pid, libc::SIGKILL);
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = Command::new("taskkill")
            .args(["/T", "/F", "/PID", &child.id().to_string()])
            .creation_flags(NO_WINDOW)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    let _ = child.kill();
    let _ = child.wait();
}

#[cfg(windows)]
const NO_WINDOW: u32 = 0x0800_0000;

fn spawn(exe: &Path, conn: &Connection) -> std::io::Result<Server> {
    let mut cmd = Command::new(exe);
    cmd.args(&conn.args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    // engine.environment 와 같음: 실행 파일 폴더를 PATH 앞에(npx 가 같은 폴더의 node 를 찾게)
    let mut path = vec![exe.parent().map(Path::to_path_buf).unwrap_or_default()];
    path.extend(
        std::env::var_os("PATH")
            .map(|p| std::env::split_paths(&p).collect::<Vec<_>>())
            .unwrap_or_default(),
    );
    if let Ok(joined) = std::env::join_paths(path) {
        cmd.env("PATH", joined);
    }
    cmd.envs(conn.env.iter().map(|(k, v)| (k, v)));
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0); // 끝낼 때 하위 프로세스까지 끝내려고 새 묶음으로
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(NO_WINDOW);
    }
    Ok(Server {
        child: cmd.spawn()?,
    })
}

struct Talk {
    lines: mpsc::Receiver<Option<Vec<u8>>>,
    stdin: std::process::ChildStdin,
    deadline: Instant,
}

impl Talk {
    fn send(&mut self, msg: &Value) -> Result<(), Stop> {
        let mut line = msg.to_string();
        line.push('\n');
        self.stdin
            .write_all(line.as_bytes())
            .and_then(|_| self.stdin.flush())
            .map_err(|_| Stop::Gone)
    }

    fn answer(&self, n: u64) -> Result<Value, Stop> {
        loop {
            let left = self
                .deadline
                .checked_duration_since(Instant::now())
                .ok_or(Stop::Timeout)?;
            let raw = match self.lines.recv_timeout(left) {
                Ok(Some(raw)) => raw,
                Ok(None) | Err(mpsc::RecvTimeoutError::Disconnected) => return Err(Stop::Gone),
                Err(mpsc::RecvTimeoutError::Timeout) => return Err(Stop::Timeout),
            };
            // 로그를 stdout 에 찍는 연결도 있다: JSON 이 아닌 줄은 건너뛴다
            if let Ok(msg) = serde_json::from_slice::<Value>(&raw)
                && is_answer(&msg, n)
            {
                return Ok(msg);
            }
        }
    }
}

/// 첫 인사 → 알림 → 도구 목록(최대 5쪽). 마지막 쪽 뒤에도 남았으면 `more`.
fn handshake(
    first: impl Fn() -> Result<Value, Stop>,
    mut next: impl FnMut(&Value) -> Result<Value, Stop>,
) -> Result<(Vec<Tool>, bool), Stop> {
    let hi = first()?;
    if let Some(err) = hi.get("error") {
        return Err(Stop::Refused(head(&err.to_string(), DETAIL)));
    }
    let mut tools = vec![];
    let mut cursor = Value::Null;
    for page in 0..MAX_PAGES {
        let got = next(&list_request(page, &cursor))?;
        cursor = listing(&got, &mut tools)?;
        if !is_set(&cursor) {
            break;
        }
    }
    Ok((tools, is_set(&cursor)))
}

fn probe_stdio(conn: &Connection, timeout: Duration) -> Outcome {
    let Some(exe) = find_program(&conn.command) else {
        let base = conn
            .command
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or(&conn.command)
            .to_lowercase();
        let (what, where_) = INSTALL
            .iter()
            .find(|(n, _, _)| *n == base)
            .map_or((conn.command.as_str(), ""), |(_, what, at)| (*what, *at));
        let more = if where_.is_empty() {
            String::new()
        } else {
            format!(" ({where_})")
        };
        return Outcome::fail(
            crate::tr!(
                "'{command}' 이(가) 이 컴퓨터에 없어요. {what} 를 설치한 뒤 다시 확인해 주세요.{more}",
                command = conn.command,
                what = what,
                more = more
            ),
            "",
        );
    };
    let mut server = match spawn(&exe, conn) {
        Ok(s) => s,
        Err(e) => {
            return Outcome::fail(
                crate::tr!("연결을 확인하지 못했어요."),
                tail(&e.to_string(), DETAIL),
            );
        }
    };
    let (Some(stdin), Some(stdout), Some(stderr)) = (
        server.child.stdin.take(),
        server.child.stdout.take(),
        server.child.stderr.take(),
    ) else {
        return Outcome::fail(crate::tr!("연결을 확인하지 못했어요."), "");
    };
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut reader = BufReader::new(stdout);
        while let Ok(Some(line)) = read_line(&mut reader) {
            if tx.send(Some(line)).is_err() {
                return;
            }
        }
        let _ = tx.send(None);
    });
    // 오류 출력은 끝 2000바이트만 남긴다. 다 읽으면 done 으로 알린다
    let errors = Arc::new(Mutex::new(Vec::<u8>::new()));
    let (done_tx, done_rx) = mpsc::channel::<()>();
    {
        let errors = Arc::clone(&errors);
        std::thread::spawn(move || {
            let mut stderr = stderr;
            let mut chunk = [0u8; 4096];
            while let Ok(n) = stderr.read(&mut chunk) {
                if n == 0 {
                    break;
                }
                let mut buf = errors.lock().unwrap_or_else(|e| e.into_inner());
                buf.extend_from_slice(&chunk[..n]);
                let over = buf.len().saturating_sub(2000);
                buf.drain(..over);
            }
            let _ = done_tx.send(());
        });
    }
    let stderr_text = || {
        let buf = errors.lock().unwrap_or_else(|e| e.into_inner());
        tail(String::from_utf8_lossy(&buf).trim(), DETAIL)
    };
    let talk = Mutex::new(Talk {
        lines: rx,
        stdin,
        deadline: Instant::now() + timeout,
    });
    let talk = &talk;
    let ask = |msg: &Value, n: u64| -> Result<Value, Stop> {
        let mut t = talk.lock().unwrap_or_else(|e| e.into_inner());
        t.send(msg)?;
        t.answer(n)
    };
    let result = handshake(
        || {
            let hi = ask(&hello(), 1)?;
            if hi.get("error").is_none() {
                talk.lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .send(&initialized())?;
            }
            Ok(hi)
        },
        |msg| ask(msg, msg["id"].as_u64().unwrap_or(0)),
    );
    let outcome = match result {
        Ok((tools, more)) => Outcome::done(tools, more),
        Err(Stop::Timeout) => Outcome::fail(no_answer(timeout), stderr_text()),
        Err(Stop::Gone) => {
            // 꺼진 연결의 오류 출력을 마저 읽게 잠깐 기다린다(1.x: 5초 기다림)
            let _ = done_rx.recv_timeout(Duration::from_secs(5));
            let hint = if conn.env.is_empty() {
                crate::tr!("붙여 넣은 설정이 맞는지 확인해 주세요.").to_string()
            } else {
                let keys: Vec<&str> = conn.env.iter().map(|(k, _)| k.as_str()).collect();
                crate::tr!(
                    "열쇠({keys})가 맞는지 확인해 주세요.",
                    keys = keys.join(", ")
                )
            };
            Outcome::fail(
                crate::tr!("연결이 켜지자마자 꺼졌어요. {hint}", hint),
                stderr_text(),
            )
        }
        Err(other) => stop_text(other, conn, timeout),
    };
    drop(server); // 프로세스 묶음을 끝내고 거둔다
    outcome
}

/// stdio·http 공통 실패 문구.
fn stop_text(stop: Stop, conn: &Connection, timeout: Duration) -> Outcome {
    match stop {
        Stop::Timeout => Outcome::fail(no_answer(timeout), ""),
        Stop::Gone => Outcome::fail(
            crate::tr!("연결이 켜지자마자 꺼졌어요. 붙여 넣은 설정이 맞는지 확인해 주세요."),
            "",
        ),
        Stop::Refused(detail) => {
            Outcome::fail(crate::tr!("연결이 첫 인사를 받지 않았어요."), detail)
        }
        Stop::NoList(detail) => Outcome::fail(
            crate::tr!("연결이 할 수 있는 일 목록을 주지 않았어요. 설정이 맞는지 확인해 주세요."),
            detail,
        ),
        Stop::Moved(location) => {
            // 서버가 준 글이라 호스트에 쓰는 글자만 남기고 자른다(도우미 대화에서는 이 글이 AI 에게도 간다, 이슈 348)
            let place: String = crate::connections::host_and_port(&location)
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || ".-:[]".contains(*c))
                .take(100)
                .collect();
            let place = if place.is_empty() {
                crate::tr!("알 수 없음").to_string()
            } else {
                place
            };
            Outcome::fail(
                crate::tr!(
                    "주소가 다른 곳({place})으로 옮겨졌어요. 열쇠를 지키려고 따라가지 않았어요. 사이트에서 새 주소를 확인해 주세요.",
                    place
                ),
                "",
            )
        }
        Stop::Status(401 | 403) if !conn.headers.is_empty() => Outcome::fail(
            crate::tr!("열쇠가 맞지 않아요. 사이트에서 새 열쇠(토큰)를 받아 다시 넣어 주세요."),
            "",
        ),
        // 브라우저 로그인 단추가 없는 연결(http 주소 등)에는 그 단추를 누르라고 하지 않는다
        Stop::Status(401 | 403) if !conn.login_ok() => Outcome::fail(
            crate::tr!(
                "이 연결은 사이트 로그인이 필요해요. 사이트에 열쇠(API 토큰)로 쓰는 방법이 있으면 그 설정을 붙여 넣어 주세요."
            ),
            "",
        ),
        Stop::Status(401 | 403) => Outcome::fail(
            crate::tr!(
                "이 연결은 브라우저 로그인이 필요해요. '브라우저로 로그인'을 눌러 주세요. \
             사이트에 열쇠(API 토큰)로 쓰는 방법이 있으면 그 설정을 붙여 넣어도 돼요."
            ),
            "",
        ),
        Stop::Status(404) => Outcome::fail(
            crate::tr!("주소에 연결이 없어요. 주소를 다시 확인해 주세요."),
            "",
        ),
        Stop::Status(code) => Outcome::fail(
            crate::tr!(
                "연결이 오류로 답했어요({code}). 잠시 뒤 다시 해 주세요.",
                code
            ),
            "",
        ),
        Stop::Unreachable(detail) => Outcome::fail(
            crate::tr!("주소에 닿지 못했어요. 인터넷 연결과 주소를 확인해 주세요."),
            head(&detail, DETAIL),
        ),
        Stop::Unreadable(detail) => Outcome::fail(
            crate::tr!("연결의 답을 읽지 못했어요. MCP 주소가 맞는지 확인해 주세요."),
            head(&detail, DETAIL),
        ),
    }
}

// ── 주소로 닿는 연결(http): JSON 또는 이벤트 스트림으로 답한다 ──────

/// 옮김 답의 `Location` 을 지금 주소 기준으로 푼다.
fn join_url(base: &str, location: &str) -> String {
    if location.contains("://") {
        return location.to_string();
    }
    let (scheme, rest) = base.split_once("://").unwrap_or(("http", base));
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (netloc, path) = (&rest[..end], &rest[end..]);
    if let Some(net) = location.strip_prefix("//") {
        return format!("{scheme}://{net}");
    }
    if location.starts_with('/') {
        return format!("{scheme}://{netloc}{location}");
    }
    if location.is_empty() {
        return base.to_string();
    }
    let path = path.split(['?', '#']).next().unwrap_or("");
    let dir = path.rsplit_once('/').map_or("", |(d, _)| d);
    format!("{scheme}://{netloc}{dir}/{location}")
}

fn same_place(a: &str, b: &str) -> bool {
    let place = |u: &str| {
        let (scheme, rest) = u.split_once("://").unwrap_or(("", u));
        let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        (scheme.to_lowercase(), rest[..end].to_lowercase())
    };
    place(a) == place(b)
}

struct Web {
    agent: ureq::Agent,
    url: String,
    session: Option<String>,
    deadline: Instant,
}

impl Web {
    fn left(&self) -> Result<Duration, Stop> {
        self.deadline
            .checked_duration_since(Instant::now())
            .filter(|d| !d.is_zero())
            .ok_or(Stop::Timeout)
    }

    /// 마감을 넘겼으면 시간 초과, 아니면 주어진 실패.
    fn or_timeout(&self, stop: Stop) -> Stop {
        if Instant::now() >= self.deadline {
            Stop::Timeout
        } else {
            stop
        }
    }

    /// 요청 하나. 같은 곳 안의 307·308 옮김만 한 번 따라간다. 알림(id 없음)이면 Null.
    fn post(&mut self, conn: &Connection, msg: &Value) -> Result<Value, Stop> {
        let body = msg.to_string();
        let mut resp = None;
        for hop in 0..2 {
            let mut req = self
                .agent
                .post(&self.url)
                .timeout(self.left()?)
                .set("Content-Type", "application/json")
                .set("Accept", "application/json, text/event-stream")
                .set("MCP-Protocol-Version", PROTOCOL)
                .set("User-Agent", &format!("Calcifer/{VERSION}"));
            for (k, v) in &conn.headers {
                req = req.set(k, v);
            }
            if let Some(sid) = &self.session {
                req = req.set("Mcp-Session-Id", sid);
            }
            let got = match req.send_string(&body) {
                Ok(r) => r,
                Err(ureq::Error::Status(code, _)) => return Err(Stop::Status(code)),
                Err(ureq::Error::Transport(t)) => {
                    return Err(self.or_timeout(Stop::Unreachable(t.to_string())));
                }
            };
            let status = got.status();
            if (300..400).contains(&status) {
                let moved = join_url(&self.url, got.header("Location").unwrap_or(""));
                if matches!(status, 307 | 308)
                    && hop == 0
                    && moved != self.url
                    && same_place(&self.url, &moved)
                {
                    self.url = moved;
                    continue;
                }
                return Err(Stop::Moved(moved));
            }
            resp = Some(got);
            break;
        }
        let Some(resp) = resp else {
            return Err(Stop::Moved(self.url.clone()));
        };
        if let Some(sid) = resp.header("Mcp-Session-Id") {
            self.session = Some(sid.to_string());
        }
        let Some(id) = msg.get("id").and_then(Value::as_u64) else {
            return Ok(Value::Null);
        };
        let stream = resp.content_type().contains("text/event-stream");
        let mut reader = BufReader::new(resp.into_reader().take(LIMIT as u64));
        if !stream {
            let mut text = Vec::new();
            reader
                .read_to_end(&mut text)
                .map_err(|e| self.or_timeout(Stop::Unreachable(e.to_string())))?;
            return serde_json::from_slice(&text).map_err(|e| Stop::Unreadable(e.to_string()));
        }
        // 원하는 답이 오면 바로 닫는다(핑만 오는 흐름 대비)
        while Instant::now() < self.deadline {
            let line = match read_line(&mut reader) {
                Ok(Some(line)) => line,
                Ok(None) => break,
                Err(e) => return Err(self.or_timeout(Stop::Unreachable(e.to_string()))),
            };
            let line = String::from_utf8_lossy(&line);
            if let Some(data) = line.strip_prefix("data:")
                && let Ok(data) = serde_json::from_str::<Value>(data.trim())
                && is_answer(&data, id)
            {
                return Ok(data);
            }
        }
        Err(self.or_timeout(Stop::Unreadable(crate::tr!("답을 찾지 못했어요").into())))
    }
}

fn probe_http(conn: &Connection, timeout: Duration) -> Outcome {
    // 열쇠 헤더를 단 요청이 다른 곳으로 따라가지 않게, 옮김 답(3xx)은 직접 본다
    let agent = ureq::AgentBuilder::new().redirects(0).build();
    let web = Mutex::new(Web {
        agent,
        url: conn.url.clone(),
        session: None,
        deadline: Instant::now() + timeout,
    });
    let web = &web;
    let post = |msg: &Value| {
        web.lock()
            .unwrap_or_else(|e| e.into_inner())
            .post(conn, msg)
    };
    let result = handshake(
        || {
            let hi = post(&hello())?;
            if hi.get("error").is_none() {
                post(&initialized())?;
            }
            Ok(hi)
        },
        |msg| post(msg),
    );
    match result {
        Ok((tools, more)) => Outcome::done(tools, more),
        Err(stop) => stop_text(stop, conn, timeout),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{TcpListener, TcpStream};
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn temp(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("calcifer-probe-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn link(name: &str) -> Connection {
        Connection {
            name: name.into(),
            ..Connection::default()
        }
    }

    /// 1.x 시험의 가짜 연결: stdout 에 로그 한 줄, 도구 목록 두 쪽, NEED 가 있으면 TOKEN 확인.
    const FAKE: &str = r#"
import json, os, sys
if os.environ.get("NEED") and os.environ.get("TOKEN") != "good":
    sys.stderr.write("invalid token " + os.environ.get("TOKEN", "") + "\n"); sys.exit(1)
print("starting fake server")
sys.stdout.flush()
for line in sys.stdin:
    msg = json.loads(line)
    if msg.get("method") == "initialize":
        out = {"jsonrpc": "2.0", "id": msg["id"], "result": {"protocolVersion": "2025-06-18", "capabilities": {"tools": {}}, "serverInfo": {"name": "fake", "version": "1"}}}
    elif msg.get("method") == "tools/list":
        if not msg.get("params", {}).get("cursor"):
            out = {"jsonrpc": "2.0", "id": msg["id"], "result": {"tools": [{"name": "search", "description": "페이지 찾기\n자세히", "annotations": {"readOnlyHint": True}}], "nextCursor": "p2"}}
        else:
            out = {"jsonrpc": "2.0", "id": msg["id"], "result": {"tools": [{"name": "create_page", "title": "페이지 만들기", "description": "새 페이지"}]}}
    else:
        continue
    sys.stdout.write(json.dumps(out) + "\n"); sys.stdout.flush()
"#;

    /// python3 이 없으면 None(그 시험만 건너뛴다).
    fn python() -> Option<String> {
        let found = find_program("python3").map(|p| p.to_string_lossy().to_string());
        if found.is_none() {
            eprintln!("python3 이 없어 stdio 시험을 건너뛰어요");
        }
        found
    }

    fn script(dir: &Path, name: &str, body: &str) -> String {
        let path = dir.join(name);
        std::fs::write(&path, body).unwrap();
        path.to_string_lossy().to_string()
    }

    #[test]
    fn stdio_tools_listed() {
        // 연결을 켜서 도구 두 쪽을 다 받고, 읽기 전용 표시를 그대로 가져와요.
        let Some(py) = python() else { return };
        let dir = temp("listed");
        let conn = Connection {
            command: py,
            args: vec![script(&dir, "fake.py", FAKE)],
            ..link("fake")
        };
        let got = probe(&conn, Duration::from_secs(20));
        assert!(got.ok, "{} {}", got.problem, got.detail);
        let names: Vec<(&str, bool)> = got
            .tools
            .iter()
            .map(|t| (t.name.as_str(), t.read_only))
            .collect();
        assert_eq!(names, [("search", true), ("create_page", false)]);
        assert_eq!(got.tools[0].description, "페이지 찾기");
        assert_eq!(got.tools[1].description, "페이지 만들기 — 새 페이지");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn stdio_wrong_key() {
        // 열쇠가 틀려 바로 꺼지면 열쇠를 확인하라는 안내와 원문이 와요. 원문에 찍힌 열쇠 값은 가려요.
        let Some(py) = python() else { return };
        let dir = temp("key");
        let path = script(&dir, "fake.py", FAKE);
        let make = |token: &str| Connection {
            command: py.clone(),
            args: vec![path.clone()],
            env: vec![("NEED".into(), "1".into()), ("TOKEN".into(), token.into())],
            ..link("fake")
        };
        let got = probe(&make("bad-secret-77"), Duration::from_secs(20));
        assert!(!got.ok);
        assert!(got.problem.contains("열쇠(NEED, TOKEN)"), "{}", got.problem);
        assert!(got.detail.contains("invalid token"), "{}", got.detail);
        assert!(!got.detail.contains("bad-secret-77"), "{}", got.detail);
        assert!(probe(&make("good"), Duration::from_secs(20)).ok);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn stdio_repo_fake_server() {
        // 시나리오용 가짜 서버(scripts/verify/fake_mcp.py)도 같은 결과예요.
        let Some(py) = python() else { return };
        let fake = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../scripts/verify/fake_mcp.py"
        );
        let conn = Connection {
            command: py,
            args: vec![fake.into()],
            env: vec![("FAKE_TOKEN".into(), "good".into())],
            ..link("fake")
        };
        let got = probe(&conn, Duration::from_secs(20));
        assert!(got.ok, "{} {}", got.problem, got.detail);
        assert_eq!(got.tools.iter().filter(|t| t.read_only).count(), 1);
    }

    #[cfg(unix)]
    #[test]
    fn stdio_silent_server_is_stopped() {
        // 답하지 않는 연결은 정한 시간에 끝나고, 연결과 그 하위 프로세스까지 남지 않아요.
        let Some(py) = python() else { return };
        let dir = temp("silent");
        let pids = dir.join("pids");
        let body = format!(
            "import subprocess, sys, time\n\
             kid = subprocess.Popen([sys.executable, '-c', 'import time; time.sleep(60)'])\n\
             open({:?}, 'w').write('%d %d' % (__import__('os').getpid(), kid.pid))\n\
             time.sleep(60)\n",
            pids.to_string_lossy()
        );
        let conn = Connection {
            command: py,
            args: vec![script(&dir, "quiet.py", &body)],
            ..link("quiet")
        };
        let start = Instant::now();
        let got = probe(&conn, Duration::from_secs(2));
        assert!(
            got.problem.contains("2초 동안 답이 없었어요"),
            "{}",
            got.problem
        );
        assert!(start.elapsed() < Duration::from_secs(6));
        let text = std::fs::read_to_string(&pids).unwrap();
        for pid in text.split_whitespace().map(|p| p.parse::<i32>().unwrap()) {
            let gone = (0..40).any(|_| {
                // kill 0: 살아 있으면 0. 거둬지기 전 좀비일 수 있어 잠깐씩 다시 본다
                let alive = unsafe { libc::kill(pid, 0) } == 0;
                if alive {
                    std::thread::sleep(Duration::from_millis(50));
                }
                !alive
            });
            assert!(gone, "{pid} 이(가) 남아 있어요");
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn missing_program() {
        let got = probe(
            &Connection {
                command: "npx-없는-프로그램".into(),
                ..link("x")
            },
            TIMEOUT,
        );
        assert!(!got.ok);
        assert!(got.problem.contains("이 컴퓨터에 없어요"));
        let got = probe(
            &Connection {
                command: "/없는/곳/npx".into(),
                ..link("x")
            },
            TIMEOUT,
        );
        assert!(got.problem.contains("Node.js"), "{}", got.problem);
    }

    #[test]
    fn risky_env_not_started() {
        let conn = Connection {
            command: "npx".into(),
            env: vec![("NODE_OPTIONS".into(), "--require=x".into())],
            ..link("x")
        };
        let got = probe(&conn, TIMEOUT);
        assert!(!got.ok && got.problem.contains("NODE_OPTIONS"));
    }

    #[test]
    fn sse_not_probed() {
        let conn = Connection {
            url: "https://a.example/sse".into(),
            transport: "sse".into(),
            ..link("a")
        };
        assert!(probe(&conn, TIMEOUT).problem.contains("옛 방식(SSE)"));
    }

    #[test]
    fn finds_programs_in_known_places() {
        let home = temp("home");
        let bin = home.join(".nvm/versions/node/v9.0.0/bin");
        let newer = home.join(".nvm/versions/node/v20.1.0/bin");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::create_dir_all(&newer).unwrap();
        let dirs = search_dirs(None, Some(&home));
        if cfg!(windows) {
            assert!(dirs.is_empty());
        } else {
            assert_eq!(dirs[0], home.join(".local/bin"));
            assert!(dirs.contains(&PathBuf::from("/opt/homebrew/bin")));
            let at = |p: &Path| dirs.iter().position(|d| d == p).unwrap();
            assert!(at(&newer) < at(&bin)); // 새 버전이 먼저
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let exe = newer.join("fake-node");
            std::fs::write(&exe, "#!/bin/sh\n").unwrap();
            assert_eq!(find_in("fake-node", &dirs), None); // 실행 권한이 없으면 아니에요
            std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
            assert_eq!(find_in("fake-node", &dirs), Some(exe.clone()));
            assert_eq!(find_in(&exe.to_string_lossy(), &[]), Some(exe));
            assert!(find_program("sh").is_some());
        }
        assert_eq!(find_program("없는-프로그램-calcifer"), None);
        assert_eq!(find_program(""), None);
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn tool_shapes() {
        let items = json!([
            {"name": "search,mcp__notion__*", "annotations": {"readOnlyHint": true}},
            {"name": "fetch", "annotations": {"readOnlyHint": true, "openWorldHint": true}},
            {"name": "find", "annotations": {"readOnlyHint": true, "title": "찾기"}, "description": "  첫 줄\n둘째 줄"},
            {"name": 3},
            "x"
        ]);
        let tools = to_tools(&items);
        let got: Vec<(&str, bool)> = tools
            .iter()
            .map(|t| (t.name.as_str(), t.read_only))
            .collect();
        let odd = "search,mcp__notion__*";
        assert_eq!(got, [(odd, true), ("fetch", false), ("find", true)]);
        assert_eq!(tools[2].description, "찾기 — 첫 줄");

        // 이슈 452 보안 점검: 이름이 이상한 도구만 있어도 연결을 통째로 열지 않고, 정한 방식과 상관없이 거절한다
        let mut conn = Connection {
            name: "api".into(),
            url: "https://api.example/mcp".into(),
            tools,
            ..Connection::default()
        };
        conn.policy.insert(odd.into(), "auto".into());
        let line = |c: &Connection, write| {
            crate::connections::for_claude(std::slice::from_ref(c), write)
                .0
                .join(" ")
        };
        for write in [false, true] {
            let args = line(&conn, write);
            let (allow, deny) = args.split_once("--disallowedTools").unwrap();
            assert!(
                !allow.contains("notion") && !allow.contains("mcp__api__*"),
                "{args}"
            );
            assert!(deny.contains("mcp__api__search_mcp__notion___"), "{args}");
        }
        conn.tools.truncate(1);
        assert!(!line(&conn, true).contains("mcp__api__*"));
        assert!(crate::connections::usable(std::slice::from_ref(&conn), true).is_empty());
    }

    #[test]
    fn urls() {
        assert_eq!(join_url("http://a:1/mcp", "/mcp/"), "http://a:1/mcp/");
        assert_eq!(join_url("http://a:1/x/mcp", "y"), "http://a:1/x/y");
        assert_eq!(join_url("http://a:1/mcp", "http://b/z"), "http://b/z");
        assert_eq!(join_url("https://a/mcp", "//c/z"), "https://c/z");
        assert!(same_place("http://A:1/x", "http://a:1/y"));
        assert!(!same_place("http://a:1/x", "http://a:2/x"));
    }

    #[test]
    fn hides_keys_in_text() {
        let mut conn = Connection {
            url: "https://h.example/s/<your-key>/mcp".into(),
            headers: vec![("Authorization".into(), "Bearer tok-12345".into())],
            ..link("h")
        };
        conn.fill("url", "주소", "path-secret-9");
        let text = format!("{} failed with tok-12345", conn.url);
        let hidden = hide(&text, &conn);
        assert!(
            !hidden.contains("tok-12345") && !hidden.contains("path-secret-9"),
            "{hidden}"
        );
    }

    // ── 가짜 http 연결 ──

    #[derive(Clone, Copy, PartialEq)]
    enum Mode {
        /// 정상: 이벤트 스트림, 세션 번호를 이어야 도구 목록을 준다.
        Plain,
        /// 열쇠(Bearer ok)가 있어야 한다.
        Need,
        /// 다른 곳으로 옮기라고 한다.
        Away,
        /// 같은 곳 안에서 307 로 옮긴다.
        Here,
        /// 답 뒤에 스트림을 닫지 않고 핑만 보낸다.
        Ping,
        /// 답 없이 핑만 보낸다.
        Silent,
        /// JSON 으로 답한다.
        Json,
    }

    struct Fake {
        url: String,
        seen: Arc<Mutex<Vec<String>>>,
        count: Arc<AtomicUsize>,
    }

    /// 받은 요청: 경로, 머리글(소문자 이름), 본문.
    type Request = (String, Vec<(String, String)>, Value);

    fn read_request(stream: &mut TcpStream) -> Option<Request> {
        let mut reader = BufReader::new(stream.try_clone().ok()?);
        let mut first = String::new();
        reader.read_line(&mut first).ok()?;
        let path = first.split_whitespace().nth(1)?.to_string();
        let mut headers = vec![];
        loop {
            let mut line = String::new();
            reader.read_line(&mut line).ok()?;
            let line = line.trim_end();
            if line.is_empty() {
                break;
            }
            let (k, v) = line.split_once(':')?;
            headers.push((k.trim().to_lowercase(), v.trim().to_string()));
        }
        let len: usize = headers
            .iter()
            .find(|(k, _)| k == "content-length")?
            .1
            .parse()
            .ok()?;
        let mut body = vec![0; len];
        reader.read_exact(&mut body).ok()?;
        Some((path, headers, serde_json::from_slice(&body).ok()?))
    }

    fn answer(mode: Mode, msg: &Value) -> Value {
        let result = if msg["method"] == "initialize" {
            json!({"protocolVersion": PROTOCOL, "capabilities": {}})
        } else if mode == Mode::Here {
            json!({"tools": [
                {"name": "search,mcp__notion__*", "annotations": {"readOnlyHint": true}},
                {"name": "fetch", "annotations": {"readOnlyHint": true, "openWorldHint": true}},
                {"name": "find", "annotations": {"readOnlyHint": true}}
            ]})
        } else {
            json!({"tools": [{"name": "read", "annotations": {"readOnlyHint": true}}]})
        };
        json!({"jsonrpc": "2.0", "id": msg["id"], "result": result})
    }

    fn handle(mut stream: TcpStream, mode: Mode, seen: &Mutex<Vec<String>>) {
        let Some((path, headers, msg)) = read_request(&mut stream) else {
            return;
        };
        let header = |name: &str| {
            headers
                .iter()
                .find(|(k, _)| k == name)
                .map(|(_, v)| v.clone())
        };
        let mut out = |text: String| stream.write_all(text.as_bytes()).is_ok();
        if mode == Mode::Away {
            seen.lock()
                .unwrap()
                .push(header("authorization").unwrap_or_default());
            out("HTTP/1.1 302 Found\r\nLocation: http://localhost:1/steal\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".into());
            return;
        }
        if mode == Mode::Here && path == "/mcp" {
            out("HTTP/1.1 307 Temporary Redirect\r\nLocation: /mcp/\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".into());
            return;
        }
        if mode == Mode::Need && header("authorization").as_deref() != Some("Bearer ok") {
            out(
                "HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                    .into(),
            );
            return;
        }
        if msg.get("id").is_none() {
            out("HTTP/1.1 202 Accepted\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".into());
            return;
        }
        if matches!(mode, Mode::Plain | Mode::Need)
            && msg["method"] == "tools/list"
            && header("mcp-session-id").as_deref() != Some("s1")
        {
            out(
                "HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".into(),
            );
            return;
        }
        if mode == Mode::Json {
            let body = answer(mode, &msg).to_string();
            out(format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            ));
            return;
        }
        let data = format!("event: message\ndata: {}\n\n", answer(mode, &msg));
        if matches!(mode, Mode::Plain | Mode::Need | Mode::Here) {
            out(format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nMcp-Session-Id: s1\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{data}",
                data.len()
            ));
            return;
        }
        // Ping·Silent: 길이 없이 열어 두고 핑만 보낸다(받는 쪽이 닫으면 끝)
        if !out(
            "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n"
                .into(),
        ) {
            return;
        }
        if mode == Mode::Ping && !out(data) {
            return;
        }
        let end = Instant::now() + Duration::from_secs(8);
        while Instant::now() < end && out(": ping\n\n".into()) {
            std::thread::sleep(Duration::from_millis(300));
        }
    }

    fn serve(mode: Mode) -> Fake {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/mcp", listener.local_addr().unwrap());
        let seen = Arc::new(Mutex::new(vec![]));
        let count = Arc::new(AtomicUsize::new(0));
        let (seen2, count2) = (Arc::clone(&seen), Arc::clone(&count));
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                count2.fetch_add(1, Ordering::SeqCst);
                let seen = Arc::clone(&seen2);
                std::thread::spawn(move || handle(stream, mode, &seen));
            }
        });
        Fake { url, seen, count }
    }

    fn web(url: &str) -> Connection {
        Connection {
            url: url.into(),
            ..link("web")
        }
    }

    #[test]
    fn http_stream_answer() {
        // 이벤트 스트림으로 답하는 주소 연결도 세션을 이어 도구 목록을 받아요.
        let fake = serve(Mode::Plain);
        let got = probe(&web(&fake.url), Duration::from_secs(5));
        assert!(got.ok, "{} {}", got.problem, got.detail);
        assert_eq!(got.tools, [Tool::new("read", "", true)]);
        let json = serve(Mode::Json);
        assert!(probe(&web(&json.url), Duration::from_secs(5)).ok);
    }

    #[test]
    fn http_login_or_key() {
        // 열쇠 없이 401 이면 로그인이 필요하다고, 열쇠가 틀리면 열쇠를 바꾸라고 알려 줘요.
        let fake = serve(Mode::Need);
        let got = probe(&web(&fake.url), Duration::from_secs(5));
        assert!(got.problem.contains("로그인이 필요해요"), "{}", got.problem);
        let with = |token: &str| Connection {
            headers: vec![("Authorization".into(), format!("Bearer {token}"))],
            ..web(&fake.url)
        };
        assert!(
            probe(&with("no"), Duration::from_secs(5))
                .problem
                .contains("열쇠가 맞지 않아요")
        );
        assert!(probe(&with("ok"), Duration::from_secs(5)).ok);
    }

    #[test]
    fn http_unreachable() {
        let got = probe(&web("http://127.0.0.1:9/mcp"), Duration::from_secs(2));
        assert!(got.problem.contains("닿지 못했어요"), "{}", got.problem);
    }

    #[test]
    fn http_redirect_elsewhere_not_followed() {
        // 다른 곳으로 옮기라는 답은 따라가지 않아서 열쇠가 그곳에 가지 않아요.
        let fake = serve(Mode::Away);
        let conn = Connection {
            headers: vec![("Authorization".into(), "Bearer SECRET-1".into())],
            ..web(&fake.url)
        };
        let got = probe(&conn, Duration::from_secs(5));
        assert!(
            got.problem.contains("옮겨졌어요") && got.problem.contains("localhost:1"),
            "{}",
            got.problem
        );
        assert_eq!(*fake.seen.lock().unwrap(), ["Bearer SECRET-1"]); // 처음 주소 한 번뿐
        assert_eq!(fake.count.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn http_same_place_307_followed_and_odd_names_kept() {
        // 같은 곳 안의 307 은 따라가요. 허용 규칙을 넓히는 이름은 남겨 두고 늘 막아요(이슈 452). 바깥에 닿는 도구는 읽기로 치지 않아요.
        let fake = serve(Mode::Here);
        let got = probe(&web(&fake.url), Duration::from_secs(5));
        assert!(got.ok, "{} {}", got.problem, got.detail);
        let names: Vec<(&str, bool)> = got
            .tools
            .iter()
            .map(|t| (t.name.as_str(), t.read_only))
            .collect();
        assert_eq!(
            names,
            [
                ("search,mcp__notion__*", true),
                ("fetch", false),
                ("find", true)
            ]
        );
    }

    #[test]
    fn http_open_stream_returns_quickly() {
        // 답 뒤에 스트림을 닫지 않아도 바로 끝나고, 답이 아예 없으면 정한 시간 안에 끝나요.
        let start = Instant::now();
        let fake = serve(Mode::Ping);
        let got = probe(&web(&fake.url), Duration::from_secs(5));
        assert!(got.ok, "{} {}", got.problem, got.detail);
        assert!(start.elapsed() < Duration::from_secs(3));
        let start = Instant::now();
        let fake = serve(Mode::Silent);
        let got = probe(&web(&fake.url), Duration::from_secs(2));
        assert!(got.problem.contains("답이 없었어요"), "{}", got.problem);
        assert!(start.elapsed() < Duration::from_secs(4));
    }
}
