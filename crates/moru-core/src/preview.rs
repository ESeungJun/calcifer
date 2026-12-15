//! 만든 웹페이지 미리보기(이슈 141).
//! - 대화 폴더의 파일을 이 컴퓨터 안에서만 열리는 주소(127.0.0.1, 폴더마다 임의 조각)로 내준다. 읽기만 한다.
//! - 폴더 package.json 의 개발 서버(dev·start·serve)를 사용자가 누를 때 켜고, 끌 때 프로세스 묶음째 끈다.
//!
//! 미리보기 창은 주소가 앱 밖(http)이라 Tauri 가 앱 명령을 막는다. 창과 고르기 전달은 src-tauri/src/preview.rs.

use crate::engine;
use regex::Regex;
use serde::Serialize;
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::OnceCell;

/// 내주는 파일 한 개의 상한
const MAX_FILE: u64 = 50 * 1024 * 1024;
/// 요청 머리 상한
const MAX_HEAD: usize = 16 * 1024;
/// 개발 서버 기록은 끝의 몇 줄만 둔다
const LOG_LINES: usize = 40;
/// 켜기를 누른 뒤 주소가 나오기를 기다리는 시간
const WAIT_URL: Duration = Duration::from_secs(90);

/// 미리보기 상태(앱에 하나).
#[derive(Default)]
pub struct Previews {
    site: OnceCell<Site>,
    devs: Mutex<HashMap<String, Arc<Dev>>>,
}

/// 폴더 파일을 내주는 작은 웹 서버. 조각(token) → 폴더(정규 경로).
struct Site {
    port: u16,
    roots: Arc<Mutex<HashMap<String, PathBuf>>>,
}

impl Previews {
    /// 폴더 안 파일의 미리보기 주소. 같은 폴더는 같은 조각을 다시 쓴다.
    pub async fn page_url(&self, folder: &Path, file: &Path) -> Result<String, String> {
        let root = folder
            .canonicalize()
            .map_err(|_| "대화 폴더를 찾지 못했어요.".to_string())?;
        let real = file
            .canonicalize()
            .map_err(|_| "그 파일을 찾지 못했어요.".to_string())?;
        let rel = real
            .strip_prefix(&root)
            .map_err(|_| "이 대화 폴더 안의 파일만 미리 볼 수 있어요.".to_string())?;
        let rel: Vec<String> = rel
            .iter()
            .map(|c| c.to_string_lossy().into_owned())
            .collect();
        if rel.is_empty() || rel.iter().any(|c| c.starts_with('.')) {
            return Err("이 파일은 미리 볼 수 없어요.".into());
        }
        let site = self
            .site
            .get_or_try_init(Site::start)
            .await
            .map_err(|e| format!("미리보기를 준비하지 못했어요: {e}"))?;
        let token = {
            let mut roots = site.roots.lock().unwrap();
            match roots.iter().find(|(_, r)| **r == root) {
                Some((t, _)) => t.clone(),
                None => {
                    let t = uuid::Uuid::new_v4().simple().to_string();
                    roots.insert(t.clone(), root);
                    t
                }
            }
        };
        Ok(format!(
            "http://127.0.0.1:{}/{token}/{}",
            site.port,
            encode(&rel.join("/"))
        ))
    }

    /// 개발 서버 켜기. 이미 켜는 중·켜져 있으면 그 상태를 돌려준다.
    /// 주소가 나오거나, 프로세스가 끝나거나, 기다리는 시간이 지나면 돌아온다.
    pub async fn dev_start(&self, id: &str, folder: &Path) -> Result<DevStatus, String> {
        if let Some(d) = self.dev(id)
            && d.alive()
        {
            return Ok(d.status());
        }
        let plan = dev_plan(folder)
            .ok_or("이 폴더에는 켤 개발 서버가 없어요(package.json 의 dev·start).")?;
        let mut child =
            engine::start_dev(folder, &plan.program, &plan.args).map_err(|e| e.to_string())?;
        let dev = Arc::new(Dev {
            label: plan.label.clone(),
            pid: child.id().unwrap_or(0),
            inner: Mutex::new(DevInner {
                state: DevState::Starting,
                url: None,
                log: VecDeque::new(),
            }),
        });
        self.devs
            .lock()
            .unwrap()
            .insert(id.to_string(), dev.clone());
        if let Some(out) = child.stdout.take() {
            tokio::spawn(read_lines(out, dev.clone()));
        }
        if let Some(err) = child.stderr.take() {
            tokio::spawn(read_lines(err, dev.clone()));
        }
        let watcher = dev.clone();
        tokio::spawn(async move {
            let code = child.wait().await.ok().and_then(|s| s.code());
            watcher.exited(code);
        });
        let _ = tokio::time::timeout(WAIT_URL, async {
            while dev.inner.lock().unwrap().state == DevState::Starting {
                tokio::time::sleep(Duration::from_millis(200)).await;
            }
        })
        .await;
        Ok(dev.status())
    }

    /// 개발 서버 상태. 켠 적이 없으면 None.
    pub fn dev_status(&self, id: &str) -> Option<DevStatus> {
        self.dev(id).map(|d| d.status())
    }

    /// 개발 서버 끄기(프로세스 묶음째).
    pub fn dev_stop(&self, id: &str) {
        let dev = self.devs.lock().unwrap().remove(id);
        if let Some(d) = dev
            && d.alive()
        {
            engine::kill_tree(d.pid);
        }
    }

    /// 앱을 끌 때 켜 둔 개발 서버를 모두 끈다.
    pub fn stop_all(&self) {
        let all: Vec<Arc<Dev>> = self.devs.lock().unwrap().drain().map(|(_, d)| d).collect();
        for d in all {
            if d.alive() {
                engine::kill_tree(d.pid);
            }
        }
    }

    fn dev(&self, id: &str) -> Option<Arc<Dev>> {
        self.devs.lock().unwrap().get(id).cloned()
    }
}

// ---------- 개발 서버 ----------

/// 폴더에서 켤 수 있는 개발 서버 명령.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct DevPlan {
    /// 화면에 보이는 명령(예: npm run dev)
    pub label: String,
    /// package.json 에 적힌 스크립트 내용(예: vite). 사용자가 무엇이 돌지 보게 한다
    pub script: String,
    #[serde(skip)]
    pub program: String,
    #[serde(skip)]
    pub args: Vec<String>,
}

/// package.json 의 dev·start·serve 중 먼저 있는 것. 잠금 파일로 패키지 도구를 고른다.
pub fn dev_plan(folder: &Path) -> Option<DevPlan> {
    let pkg = folder.join("package.json");
    if std::fs::metadata(&pkg).ok()?.len() > 1024 * 1024 {
        return None;
    }
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(pkg).ok()?).ok()?;
    let scripts = v.get("scripts")?.as_object()?;
    let (name, body) = ["dev", "start", "serve"]
        .iter()
        .find_map(|n| scripts.get(*n).and_then(|s| s.as_str()).map(|s| (*n, s)))?;
    let has = |f: &str| folder.join(f).exists();
    let runner = if has("pnpm-lock.yaml") {
        "pnpm"
    } else if has("yarn.lock") {
        "yarn"
    } else if has("bun.lockb") || has("bun.lock") {
        "bun"
    } else {
        "npm"
    };
    Some(DevPlan {
        label: format!("{runner} run {name}"),
        script: clip(body.trim(), 200),
        program: runner.into(),
        args: vec!["run".into(), name.into()],
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DevState {
    /// 켜는 중(주소를 아직 못 찾음)
    Starting,
    /// 켜짐(주소를 찾음)
    Running,
    /// 켜졌다가 꺼짐
    Stopped,
    /// 주소가 나오기 전에 꺼짐
    Failed,
}

#[derive(Clone, Debug, Serialize)]
pub struct DevStatus {
    pub state: DevState,
    pub url: Option<String>,
    pub label: String,
    /// 끝의 기록 몇 줄(실패했을 때 보여 줌)
    pub log: Vec<String>,
}

struct Dev {
    label: String,
    pid: u32,
    inner: Mutex<DevInner>,
}

struct DevInner {
    state: DevState,
    url: Option<String>,
    log: VecDeque<String>,
}

impl Dev {
    fn alive(&self) -> bool {
        matches!(
            self.inner.lock().unwrap().state,
            DevState::Starting | DevState::Running
        )
    }

    fn status(&self) -> DevStatus {
        let g = self.inner.lock().unwrap();
        DevStatus {
            state: g.state,
            url: g.url.clone(),
            label: self.label.clone(),
            log: g.log.iter().cloned().collect(),
        }
    }

    fn line(&self, raw: &str) {
        let line = clip(ANSI.replace_all(raw, "").trim_end(), 300);
        let mut g = self.inner.lock().unwrap();
        if g.url.is_none()
            && let Some(u) = find_url(&line)
        {
            g.url = Some(u);
            if g.state == DevState::Starting {
                g.state = DevState::Running;
            }
        }
        if line.trim().is_empty() {
            return;
        }
        if g.log.len() == LOG_LINES {
            g.log.pop_front();
        }
        g.log.push_back(line);
    }

    fn exited(&self, code: Option<i32>) {
        let mut g = self.inner.lock().unwrap();
        g.state = if g.state == DevState::Running {
            DevState::Stopped
        } else {
            DevState::Failed
        };
        if let Some(c) = code
            && c != 0
        {
            g.log.push_back(format!("(끝난 코드 {c})"));
        }
    }
}

async fn read_lines<R: AsyncRead + Unpin>(r: R, dev: Arc<Dev>) {
    let mut lines = BufReader::new(r).lines();
    while let Ok(Some(l)) = lines.next_line().await {
        dev.line(&l);
    }
}

static ANSI: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\x1b\[[0-9;?]*[ -/]*[@-~]").unwrap());
static LOCAL_URL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(https?)://(localhost|127\.0\.0\.1|0\.0\.0\.0|\[::1\]|\[::\]):(\d{2,5})(/[^\s'"<>]*)?"#,
    )
    .unwrap()
});

/// 개발 서버 출력 한 줄에서 이 컴퓨터 안 주소를 찾는다. 다른 컴퓨터 주소는 쓰지 않는다.
pub fn find_url(line: &str) -> Option<String> {
    let line = ANSI.replace_all(line, "");
    let c = LOCAL_URL.captures(&line)?;
    let host = match &c[2] {
        "0.0.0.0" | "[::]" => "127.0.0.1",
        h => h,
    };
    let path = c.get(4).map(|m| m.as_str()).unwrap_or("/");
    Some(format!(
        "{}://{host}:{}{}",
        &c[1],
        &c[3],
        path.trim_end_matches(['.', ',', ')'])
    ))
}

// ---------- 고른 곳 → 입력칸 글 ----------

/// 미리보기 창에서 고른 곳을 입력칸에 넣을 글로 만든다. 보내기는 사용자가 한다.
pub fn pick_note(page: &str, tag: &str, sel: &str, text: &str, want: &str) -> String {
    let mut out = String::from("미리보기에서 고른 부분을 고쳐 줘.\n");
    out.push_str(&format!("- 페이지: {}\n", clip(&page_name(page), 120)));
    let tag: String = tag
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .take(30)
        .collect();
    out.push_str(&format!("- 고른 부분: <{tag}> {}\n", clip(sel.trim(), 200)));
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if !text.is_empty() {
        out.push_str(&format!("- 들어 있는 글: \"{}\"\n", clip(&text, 120)));
    }
    let want = want.trim();
    if want.is_empty() {
        out.push_str("- 바꿀 것: ");
    } else {
        out.push_str(&format!("- 바꿀 것: {}", clip(want, 300)));
    }
    out
}

/// 주소 경로를 읽기 쉬운 이름으로. 폴더 서버 주소면 앞의 임의 조각을 뺀다.
pub fn page_name(path: &str) -> String {
    let path = path.split(['?', '#']).next().unwrap_or("");
    let path = decode(path).unwrap_or_else(|| path.to_string());
    let rest = path.trim_start_matches('/');
    let rest = match rest.split_once('/') {
        Some((first, after))
            if first.len() == 32 && first.bytes().all(|b| b.is_ascii_hexdigit()) =>
        {
            after
        }
        _ => rest,
    };
    if rest.is_empty() {
        "/".into()
    } else {
        rest.to_string()
    }
}

fn clip(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(n).collect::<String>())
    }
}

// ---------- 폴더 파일 서버 ----------

impl Site {
    async fn start() -> std::io::Result<Site> {
        let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
        let port = listener.local_addr()?.port();
        let roots: Arc<Mutex<HashMap<String, PathBuf>>> = Arc::default();
        let shared = roots.clone();
        tokio::spawn(async move {
            loop {
                match listener.accept().await {
                    Ok((stream, _)) => {
                        let roots = shared.clone();
                        tokio::spawn(async move {
                            let _ = serve(stream, &roots, port).await;
                        });
                    }
                    Err(_) => tokio::time::sleep(Duration::from_millis(50)).await,
                }
            }
        });
        Ok(Site { port, roots })
    }
}

struct Reply {
    status: u16,
    kind: &'static str,
    body: Vec<u8>,
    head_only: bool,
}

async fn serve(
    mut s: TcpStream,
    roots: &Mutex<HashMap<String, PathBuf>>,
    port: u16,
) -> std::io::Result<()> {
    let mut buf = Vec::with_capacity(1024);
    let mut chunk = [0u8; 2048];
    let head = loop {
        let n = tokio::time::timeout(Duration::from_secs(10), s.read(&mut chunk))
            .await
            .map_err(|_| std::io::Error::from(std::io::ErrorKind::TimedOut))??;
        if n == 0 {
            return Ok(());
        }
        buf.extend_from_slice(&chunk[..n]);
        if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break String::from_utf8_lossy(&buf[..i]).into_owned();
        }
        if buf.len() > MAX_HEAD {
            return Ok(());
        }
    };
    let snapshot = roots.lock().unwrap().clone();
    let r = tokio::task::spawn_blocking(move || answer(&head, &snapshot, port))
        .await
        .map_err(std::io::Error::other)?;
    let reason = match r.status {
        200 => "OK",
        405 => "Method Not Allowed",
        _ => "Not Found",
    };
    let mut out = format!(
        "HTTP/1.1 {} {reason}\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n",
        r.status,
        r.kind,
        r.body.len()
    )
    .into_bytes();
    if !r.head_only {
        out.extend_from_slice(&r.body);
    }
    s.write_all(&out).await?;
    s.shutdown().await
}

/// 요청 머리 하나에 대한 답. 조각이 맞고, Host 가 이 서버이고, 폴더 안 일반 파일일 때만 내준다.
fn answer(head: &str, roots: &HashMap<String, PathBuf>, port: u16) -> Reply {
    let mut lines = head.split("\r\n");
    let mut first = lines.next().unwrap_or("").split(' ');
    let (method, target) = (first.next().unwrap_or(""), first.next().unwrap_or(""));
    let head_only = method == "HEAD";
    let miss = |status| Reply {
        status,
        kind: "text/html; charset=utf-8",
        body: "<!doctype html><meta charset=\"utf-8\"><p>이 폴더에서 그 파일을 찾지 못했어요.</p>"
            .as_bytes()
            .to_vec(),
        head_only,
    };
    if method != "GET" && !head_only {
        return miss(405);
    }
    // 다른 웹사이트가 자기 이름을 이 주소로 돌려(리바인딩) 읽어 가지 못하게 Host 를 본다
    let hosts = [format!("127.0.0.1:{port}"), format!("localhost:{port}")];
    let host_ok = lines
        .filter_map(|l| l.split_once(':'))
        .any(|(k, v)| k.eq_ignore_ascii_case("host") && hosts.iter().any(|h| h == v.trim()));
    if !host_ok {
        return miss(404);
    }
    let path = target.split(['?', '#']).next().unwrap_or("");
    let Some(rest) = path.strip_prefix('/') else {
        return miss(404);
    };
    let (token, rel) = rest.split_once('/').unwrap_or((rest, ""));
    let (Some(root), Some(rel)) = (roots.get(token), decode(rel)) else {
        return miss(404);
    };
    let Some(file) = file_in(root, &rel) else {
        return miss(404);
    };
    match std::fs::read(&file) {
        Ok(body) => Reply {
            status: 200,
            kind: kind_of(&file),
            body,
            head_only,
        },
        Err(_) => miss(404),
    }
}

/// 폴더 안의 일반 파일만. 숨김 이름(.git·.env 등)과 위로 가기, 링크로 폴더 밖에 닿는 것은 막는다.
fn file_in(root: &Path, rel: &str) -> Option<PathBuf> {
    let mut p = root.to_path_buf();
    for seg in rel.split('/') {
        if seg.is_empty() {
            continue;
        }
        if seg.starts_with('.') || seg.contains(['\\', ':', '\0']) {
            return None;
        }
        p.push(seg);
    }
    if rel.is_empty() || rel.ends_with('/') {
        p.push("index.html");
    }
    let real = p.canonicalize().ok()?;
    if !real.starts_with(root) {
        return None;
    }
    let meta = std::fs::metadata(&real).ok()?;
    (meta.is_file() && meta.len() <= MAX_FILE).then_some(real)
}

fn kind_of(p: &Path) -> &'static str {
    let ext = p
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "html" | "htm" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "json" | "map" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "ico" => "image/x-icon",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "txt" | "md" | "csv" => "text/plain; charset=utf-8",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "pdf" => "application/pdf",
        "wasm" => "application/wasm",
        _ => "application/octet-stream",
    }
}

fn decode(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let h = std::str::from_utf8(b.get(i + 1..i + 3)?).ok()?;
            out.push(u8::from_str_radix(h, 16).ok()?);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

fn encode(rel: &str) -> String {
    rel.bytes()
        .map(|c| match c {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' => {
                (c as char).to_string()
            }
            _ => format!("%{c:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("moru-preview-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d.canonicalize().unwrap()
    }

    fn get(path: &str, roots: &HashMap<String, PathBuf>) -> Reply {
        answer(
            &format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1:9"),
            roots,
            9,
        )
    }

    #[test]
    fn finds_local_address_in_dev_output() {
        assert_eq!(
            find_url("  ➜  Local:   http://localhost:5173/").as_deref(),
            Some("http://localhost:5173/")
        );
        assert_eq!(
            find_url("\x1b[32m- Local:\x1b[39m http://localhost:3000").as_deref(),
            Some("http://localhost:3000/")
        );
        assert_eq!(
            find_url("ready on http://0.0.0.0:8080/app.").as_deref(),
            Some("http://127.0.0.1:8080/app")
        );
        assert_eq!(find_url("Network: http://192.168.0.3:5173/"), None);
        assert_eq!(find_url("see https://evil.example:443/"), None);
    }

    #[test]
    fn dev_plan_reads_scripts_and_lockfile() {
        let d = dir("plan");
        assert_eq!(dev_plan(&d), None);
        std::fs::write(
            d.join("package.json"),
            r#"{"scripts":{"build":"vite build","start":"node server.js"}}"#,
        )
        .unwrap();
        let p = dev_plan(&d).unwrap();
        assert_eq!(
            (p.label.as_str(), p.script.as_str()),
            ("npm run start", "node server.js")
        );
        std::fs::write(
            d.join("package.json"),
            r#"{"scripts":{"start":"x","dev":"vite"}}"#,
        )
        .unwrap();
        std::fs::write(d.join("pnpm-lock.yaml"), "").unwrap();
        let p = dev_plan(&d).unwrap();
        assert_eq!(
            (p.program.as_str(), p.args.clone()),
            ("pnpm", vec!["run".to_string(), "dev".to_string()])
        );
        std::fs::write(
            d.join("package.json"),
            r#"{"scripts":{"build":"vite build"}}"#,
        )
        .unwrap();
        assert_eq!(dev_plan(&d), None);
    }

    #[test]
    fn serves_only_plain_files_inside_the_folder() {
        let d = dir("serve");
        let out = dir("serve-out");
        std::fs::write(d.join("index.html"), "<h1>가게</h1>").unwrap();
        std::fs::create_dir_all(d.join("css")).unwrap();
        std::fs::write(d.join("css/새 스타일.css"), "a{}").unwrap();
        std::fs::write(d.join(".env"), "KEY=1").unwrap();
        std::fs::write(out.join("secret.txt"), "비밀").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(out.join("secret.txt"), d.join("link.txt")).unwrap();
        let roots = HashMap::from([("t".to_string(), d.clone())]);

        let r = get("/t/index.html", &roots);
        assert_eq!((r.status, r.kind), (200, "text/html; charset=utf-8"));
        assert_eq!(get("/t/", &roots).status, 200, "폴더 주소는 index.html");
        let r = get(
            "/t/css/%EC%83%88%20%EC%8A%A4%ED%83%80%EC%9D%BC.css?v=1",
            &roots,
        );
        assert_eq!((r.status, r.kind), (200, "text/css; charset=utf-8"));
        for bad in [
            "/t/.env",
            "/t/../serve-out/secret.txt",
            "/t/%2e%2e/secret.txt",
            "/t/link.txt",
            "/x/index.html",
            "/t/none.html",
            "/t/css",
        ] {
            assert_eq!(get(bad, &roots).status, 404, "{bad}");
        }
        // 다른 이름(리바인딩)으로 온 요청과 쓰기 요청은 받지 않는다
        assert_eq!(
            answer(
                "GET /t/index.html HTTP/1.1\r\nHost: evil.example:9",
                &roots,
                9
            )
            .status,
            404
        );
        assert_eq!(
            answer(
                "POST /t/index.html HTTP/1.1\r\nHost: 127.0.0.1:9",
                &roots,
                9
            )
            .status,
            405
        );
        let r = answer(
            "HEAD /t/index.html HTTP/1.1\r\nhost: localhost:9",
            &roots,
            9,
        );
        assert!(r.status == 200 && r.head_only);
    }

    #[tokio::test]
    async fn page_url_serves_over_loopback() {
        let d = dir("url");
        std::fs::write(d.join("소개 페이지.html"), "<p>안녕</p>").unwrap();
        std::fs::write(d.join(".secret.html"), "x").unwrap();
        let p = Previews::default();
        let url = p.page_url(&d, &d.join("소개 페이지.html")).await.unwrap();
        assert!(
            url.starts_with("http://127.0.0.1:")
                && url.ends_with("/%EC%86%8C%EA%B0%9C%20%ED%8E%98%EC%9D%B4%EC%A7%80.html"),
            "{url}"
        );
        assert_eq!(
            p.page_url(&d, &d.join("소개 페이지.html")).await.unwrap(),
            url,
            "같은 폴더는 같은 조각"
        );
        assert!(p.page_url(&d, &d.join(".secret.html")).await.is_err());
        assert!(p.page_url(&d, &std::env::temp_dir()).await.is_err());

        let rest = url.trim_start_matches("http://");
        let (host, path) = rest.split_once('/').unwrap();
        let mut s = TcpStream::connect(host).await.unwrap();
        s.write_all(format!("GET /{path} HTTP/1.1\r\nHost: {host}\r\n\r\n").as_bytes())
            .await
            .unwrap();
        let mut got = String::new();
        s.read_to_string(&mut got).await.unwrap();
        assert!(
            got.starts_with("HTTP/1.1 200 OK") && got.ends_with("<p>안녕</p>"),
            "{got}"
        );
    }

    #[test]
    fn pick_note_is_plain_and_short() {
        let n = pick_note(
            "/0123456789abcdef0123456789abcdef/%EC%86%8C%EA%B0%9C.html",
            "button\"><b>",
            "main > a.cta",
            "  지금\n 예약  ",
            "",
        );
        assert_eq!(
            n,
            "미리보기에서 고른 부분을 고쳐 줘.\n- 페이지: 소개.html\n- 고른 부분: <buttonb> main > a.cta\n- 들어 있는 글: \"지금 예약\"\n- 바꿀 것: "
        );
        let n = pick_note("/about", "p", "p", "", &"가".repeat(400));
        assert!(
            n.contains("- 페이지: about\n") && !n.contains("들어 있는 글") && n.ends_with("가…")
        );
        assert_eq!(page_name("/"), "/");
    }

    #[test]
    fn dev_line_finds_address_and_keeps_tail() {
        let d = Dev {
            label: "npm run dev".into(),
            pid: 0,
            inner: Mutex::new(DevInner {
                state: DevState::Starting,
                url: None,
                log: VecDeque::new(),
            }),
        };
        for i in 0..50 {
            d.line(&format!("줄 {i}"));
        }
        d.line("\x1b[1mLocal\x1b[0m http://localhost:5173/");
        let s = d.status();
        assert_eq!(
            (s.state, s.url.as_deref(), s.log.len()),
            (DevState::Running, Some("http://localhost:5173/"), LOG_LINES)
        );
        d.exited(Some(1));
        assert_eq!(d.status().state, DevState::Stopped);
        assert!(!d.alive());
    }
}
