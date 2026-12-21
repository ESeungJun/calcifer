//! 같은 와이파이로 보여 주기(이슈 142): 대화 폴더를 같은 네트워크의 휴대폰·다른 컴퓨터에서 링크로 열게 한다.
//!
//! - 사용자가 켠 동안에만 듣는다. 마지막 링크를 끄면 듣기를 멈춘다.
//! - 링크마다 추측할 수 없는 열쇠(UUID v4)가 붙는다. 열쇠가 맞는 요청만 그 폴더를 보여 준다.
//! - 읽기만 한다(GET·HEAD). 숨김·제외 폴더, 비밀값 이름·내용으로 보이는 파일은 보여 주지 않고,
//!   폴더 밖(`..`·바로 가기)으로 나가는 경로는 실제 경로로 풀어 막는다.
//! - `index.html` 이 있는 폴더는 그 페이지가 열려서, 만든 작은 앱을 휴대폰에서 바로 써 볼 수 있다.
//! - HTTP(암호화 없음)라 같은 와이파이에서 링크를 엿본 사람은 볼 수 있다. 화면에 그대로 알린다.

use crate::share;
use serde::Serialize;
use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Notify;

/// 보여 줄 파일 크기 상한
const MAX_FILE: u64 = 50 * 1024 * 1024;
/// 요청 머리 상한
const MAX_HEAD: usize = 8 * 1024;

#[derive(Clone)]
struct Share {
    chat: String,
    root: PathBuf,
}

#[derive(Default)]
struct State {
    port: Option<u16>,
    shares: HashMap<String, Share>,
    stop: Option<Arc<Notify>>,
}

/// 켜 둔 링크들과 듣는 자리
#[derive(Clone, Default)]
pub struct Lan {
    state: Arc<Mutex<State>>,
    /// 듣기 시작을 한 번에 하나만(이슈 418: 동시에 켜면 리스너가 둘 떠 하나가 끄기 신호를 받지 못했다)
    opening: Arc<tokio::sync::Mutex<()>>,
}

/// 켜 둔 링크 하나
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Link {
    pub url: String,
}

/// 이 컴퓨터의 같은 네트워크 주소(보내는 것 없이 경로만 물어본다)
pub fn local_ip() -> Option<IpAddr> {
    let s = UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("192.0.2.1:9").ok()?;
    let ip = s.local_addr().ok()?.ip();
    (!ip.is_loopback() && !ip.is_unspecified()).then_some(ip)
}

impl Lan {
    /// 이 대화의 켜 둔 링크
    pub fn get(&self, chat: &str) -> Option<Link> {
        let st = self.state.lock().unwrap();
        let port = st.port?;
        let ip = local_ip()?;
        st.shares
            .iter()
            .find(|(_, s)| s.chat == chat)
            .map(|(token, _)| Link {
                url: format!("http://{ip}:{port}/s/{token}/"),
            })
    }

    /// 링크를 켠다(이미 켰으면 그 링크). 처음이면 듣기를 시작한다
    pub async fn start(&self, chat: &str, root: &Path) -> Result<Link, String> {
        if local_ip().is_none() {
            return Err(crate::tr!("와이파이나 유선 네트워크에 연결돼 있지 않아요.").into());
        }
        let root = root
            .canonicalize()
            .map_err(|_| crate::tr!("폴더를 찾지 못했어요.").to_string())?;
        // 홈·디스크 맨 위·그 위쪽이나 비밀 폴더(앱 데이터 포함)는 보여 주지 않는다(이슈 418 보안 리뷰).
        // 홈을 열면 앱 데이터의 연결 열쇠 파일까지 링크로 열렸다. 홈도 정규화해야 윈도(\\?\C:\…)에서 비교가 맞다
        let home = std::env::home_dir().map(|h| h.canonicalize().unwrap_or(h));
        let secrets = crate::engine::secret_paths();
        if inside_secret(&root, &secrets) {
            return Err(crate::tr!(
                "비밀값이 들어 있을 수 있는 폴더라 보여 줄 수 없어요. 보여 줄 파일을 다른 폴더에 넣어 그 폴더로 대화를 열어 주세요."
            )
            .into());
        }
        if too_wide(&root, home.as_deref(), &secrets) {
            return Err(crate::tr!(
                "홈 폴더나 디스크 맨 위는 보여 줄 수 없어요. 보여 줄 파일을 폴더 하나에 넣어 그 폴더로 대화를 열어 주세요."
            )
            .into());
        }
        if let Some(l) = self.get(chat) {
            return Ok(l);
        }
        let _opening = self.opening.lock().await;
        // 같은 대화의 켜기가 동시에 두 번 와도 링크는 하나만
        if let Some(l) = self.get(chat) {
            return Ok(l);
        }
        let need = self.state.lock().unwrap().port.is_none();
        if need {
            let listener = TcpListener::bind("0.0.0.0:0")
                .await
                .map_err(|e| crate::tr!("링크를 열지 못했어요: {e}", e = e))?;
            let port = listener.local_addr().map_err(|e| e.to_string())?.port();
            let stop = Arc::new(Notify::new());
            {
                let mut st = self.state.lock().unwrap();
                st.port = Some(port);
                st.stop = Some(Arc::clone(&stop));
            }
            tokio::spawn(serve(listener, Arc::clone(&self.state), stop));
        }
        let token = uuid::Uuid::new_v4().simple().to_string();
        self.state.lock().unwrap().shares.insert(
            token,
            Share {
                chat: chat.into(),
                root,
            },
        );
        self.get(chat)
            .ok_or_else(|| crate::tr!("링크를 만들지 못했어요.").into())
    }

    /// 이 대화의 링크를 끈다. 남은 링크가 없으면 듣기를 멈춘다
    pub fn stop(&self, chat: &str) {
        let mut st = self.state.lock().unwrap();
        st.shares.retain(|_, s| s.chat != chat);
        if st.shares.is_empty() {
            if let Some(n) = st.stop.take() {
                n.notify_one();
            }
            st.port = None;
        }
    }
}

/// 같은 와이파이 서버가 한 번에 받는 연결 수(이슈 418: 빈 연결 수백 개로 파일 핸들을 다 쓰지 못하게)
pub(crate) const MAX_CONN: usize = 32;

async fn serve(listener: TcpListener, state: Arc<Mutex<State>>, stop: Arc<Notify>) {
    let gate = Arc::new(tokio::sync::Semaphore::new(MAX_CONN));
    loop {
        tokio::select! {
            _ = stop.notified() => break,
            got = listener.accept() => {
                // 한도가 차면 받은 연결을 바로 닫는다
                if let (Ok((sock, _)), Ok(permit)) = (got, Arc::clone(&gate).try_acquire_owned()) {
                    let st = Arc::clone(&state);
                    tokio::spawn(async move {
                        let _ = tokio::time::timeout(Duration::from_secs(30), handle(sock, st)).await;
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
    pub location: Option<String>,
}

impl Reply {
    fn text(status: u16, msg: &str) -> Self {
        Reply {
            status,
            kind: "text/plain; charset=utf-8",
            body: msg.as_bytes().to_vec(),
            location: None,
        }
    }
}

async fn handle(mut sock: TcpStream, state: Arc<Mutex<State>>) {
    let mut buf = vec![0u8; MAX_HEAD];
    let mut n = 0;
    loop {
        match tokio::time::timeout(Duration::from_secs(10), sock.read(&mut buf[n..])).await {
            Ok(Ok(0)) | Err(_) | Ok(Err(_)) => return,
            Ok(Ok(k)) => n += k,
        }
        if buf[..n].windows(4).any(|w| w == b"\r\n\r\n") || n == MAX_HEAD {
            break;
        }
    }
    let head = String::from_utf8_lossy(&buf[..n]).to_string();
    let line = head.lines().next().unwrap_or("");
    let mut parts = line.split(' ');
    let method = parts.next().unwrap_or("");
    let target = parts.next().unwrap_or("");
    let shares = state.lock().unwrap().shares.clone();
    let reply = if method == "GET" || method == "HEAD" {
        let roots: HashMap<String, PathBuf> =
            shares.into_iter().map(|(k, s)| (k, s.root)).collect();
        respond(&roots, target)
    } else {
        Reply::text(405, crate::tr!("읽기만 할 수 있어요."))
    };
    let mut out = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\n",
        reply.status,
        reason(reply.status),
        reply.kind,
        reply.body.len()
    );
    if let Some(l) = &reply.location {
        out.push_str(&format!("Location: {l}\r\n"));
    }
    out.push_str("\r\n");
    let _ = sock.write_all(out.as_bytes()).await;
    if method != "HEAD" {
        let _ = sock.write_all(&reply.body).await;
    }
    let _ = sock.shutdown().await;
}

fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        301 => "Moved Permanently",
        400 => "Bad Request",
        404 => "Not Found",
        405 => "Method Not Allowed",
        413 => "Payload Too Large",
        _ => "Error",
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

fn kind_of(name: &str) -> &'static str {
    match share::suffix(name).to_lowercase().as_str() {
        ".html" | ".htm" => "text/html; charset=utf-8",
        ".css" => "text/css; charset=utf-8",
        ".js" | ".mjs" => "text/javascript; charset=utf-8",
        ".json" => "application/json",
        ".txt" | ".md" | ".csv" => "text/plain; charset=utf-8",
        ".png" => "image/png",
        ".jpg" | ".jpeg" => "image/jpeg",
        ".gif" => "image/gif",
        ".webp" => "image/webp",
        ".svg" => "image/svg+xml",
        ".ico" => "image/x-icon",
        ".pdf" => "application/pdf",
        ".mp4" => "video/mp4",
        ".mp3" => "audio/mpeg",
        ".woff2" => "font/woff2",
        _ => "application/octet-stream",
    }
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn enc(s: &str) -> String {
    s.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

/// 요청 경로 하나에 답한다(읽기만). `roots`: 열쇠 → 실제 폴더
pub fn respond(roots: &HashMap<String, PathBuf>, target: &str) -> Reply {
    let path = target.split(['?', '#']).next().unwrap_or("");
    let Some(rest) = path.strip_prefix("/s/") else {
        return Reply::text(404, crate::tr!("없는 링크예요."));
    };
    let (token, sub) = rest.split_once('/').unwrap_or((rest, ""));
    let Some(root) = roots.get(token) else {
        return Reply::text(404, crate::tr!("꺼졌거나 없는 링크예요."));
    };
    if !path[3 + token.len()..].starts_with('/') {
        return Reply {
            location: Some(format!("/s/{token}/")),
            ..Reply::text(301, "")
        };
    }
    let Some(rel) = decode(sub) else {
        return Reply::text(400, crate::tr!("주소를 읽지 못했어요."));
    };
    let segs: Vec<&str> = rel.split('/').filter(|s| !s.is_empty()).collect();
    if segs
        .iter()
        .any(|s| *s == ".." || share::skipped(s) || s.contains(['\\', ':', '\0']))
    {
        return Reply::text(404, crate::tr!("보여 주지 않는 파일이에요."));
    }
    let Ok(real) = root.join(segs.join("/")).canonicalize() else {
        return Reply::text(404, crate::tr!("없는 파일이에요."));
    };
    let secrets = crate::engine::secret_paths();
    if hidden(root, &real, &secrets) {
        return Reply::text(404, crate::tr!("보여 주지 않는 파일이에요."));
    }
    if real.is_dir() {
        if !rel.is_empty() && !rel.ends_with('/') {
            return Reply {
                location: Some(format!("{path}/")),
                ..Reply::text(301, "")
            };
        }
        if let Ok(index) = real.join("index.html").canonicalize()
            && index.is_file()
        {
            if hidden(root, &index, &secrets) {
                return Reply::text(404, crate::tr!("보여 주지 않는 파일이에요."));
            }
            return file(&index, "index.html");
        }
        return listing(&real, &segs);
    }
    let shown = segs.join("/");
    if share::secret(&shown) {
        return Reply::text(
            404,
            crate::tr!("비밀값이 들었을 수 있는 파일이라 보여 주지 않아요."),
        );
    }
    file(&real, &shown)
}

/// 바로 가기를 푼 실제 경로로 다시 본다(이슈 418). 요청 주소만 보면 `pub -> .git` 같은 링크로
/// 숨김·비밀 파일이 나간다. 폴더 밖이거나, 실제 경로의 조각 중 숨김·제외가 있거나, 실제 이름이 비밀값 꼴이면 숨긴다.
fn hidden(root: &Path, real: &Path, secrets: &[PathBuf]) -> bool {
    let Ok(rel) = real.strip_prefix(root) else {
        return true;
    };
    if inside_secret(real, secrets) {
        return true;
    }
    let parts: Vec<String> = rel
        .iter()
        .map(|c| c.to_string_lossy().into_owned())
        .collect();
    parts.iter().any(|c| share::skipped(c)) || (!real.is_dir() && share::secret(&parts.join("/")))
}

/// 링크로 내주면 안 되는 넓은 폴더: 맨 위·홈·홈의 상위 폴더, 비밀 폴더를 안에 품은 폴더(`~/Library`·윈도 `AppData`,
/// 목록에 없는 다른 앱 설정·쿠키가 함께 있다). 경로는 정규화한 값으로 준다
fn too_wide(root: &Path, home: Option<&Path>, secrets: &[PathBuf]) -> bool {
    let root = unaliased(root);
    root.parent().is_none()
        || home.is_some_and(|h| h.starts_with(&root))
        || secrets.iter().any(|s| s.starts_with(&root))
}

/// 비밀 폴더(앱 데이터 포함) 안인지
fn inside_secret(p: &Path, secrets: &[PathBuf]) -> bool {
    let p = unaliased(p);
    secrets.iter().any(|s| p.starts_with(s))
}

/// 맥의 데이터 볼륨 별칭(`/System/Volumes/Data/Users/…`)은 정규화해도 `/Users/…` 로 바뀌지 않는다.
/// 별칭으로 연 폴더가 홈·비밀 폴더 검사를 비켜 가지 않게 떼어 내고 비교한다(이슈 418 보안 2회차)
fn unaliased(p: &Path) -> PathBuf {
    if cfg!(target_os = "macos")
        && let Ok(rest) = p.strip_prefix("/System/Volumes/Data")
    {
        return Path::new("/").join(rest);
    }
    p.to_path_buf()
}

fn file(real: &Path, rel: &str) -> Reply {
    let Ok(meta) = std::fs::metadata(real) else {
        return Reply::text(404, crate::tr!("없는 파일이에요."));
    };
    if meta.len() > MAX_FILE {
        return Reply::text(413, crate::tr!("너무 큰 파일이라 보여 주지 않아요."));
    }
    if share::secret_text(real, meta.len()) {
        return Reply::text(
            404,
            crate::tr!("비밀값이 들었을 수 있는 파일이라 보여 주지 않아요."),
        );
    }
    match std::fs::read(real) {
        Ok(body) => Reply {
            status: 200,
            kind: kind_of(rel),
            body,
            location: None,
        },
        Err(_) => Reply::text(404, crate::tr!("파일을 읽지 못했어요.")),
    }
}

fn listing(dir: &Path, segs: &[&str]) -> Reply {
    let mut names: Vec<(bool, String)> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .filter_map(|e| {
                    let name = e.file_name().to_string_lossy().to_string();
                    let ft = e.file_type().ok()?;
                    let is_dir = ft.is_dir();
                    (!share::skipped(&name)
                        && !ft.is_symlink()
                        && (is_dir || !share::secret(&name)))
                    .then_some((is_dir, name))
                })
                .collect()
        })
        .unwrap_or_default();
    names.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let title = segs.last().copied().unwrap_or(crate::tr!("폴더"));
    let mut html = format!(
        "<!doctype html><meta charset=utf-8><meta name=viewport content=\"width=device-width,initial-scale=1\"><title>{}</title><style>body{{font:16px system-ui;margin:20px;word-break:keep-all}}a{{display:block;padding:8px 0}}</style><h1>{}</h1>",
        esc(title),
        esc(title)
    );
    if !segs.is_empty() {
        // 태그·주소는 코드에 두고 사전 글은 esc 를 거친다(사전이 마크업을 바꾸지 못하게)
        html.push_str(&format!(
            "<a href=\"../\">{}</a>",
            esc(crate::tr!("← 위로"))
        ));
    }
    for (is_dir, name) in names {
        let slash = if is_dir { "/" } else { "" };
        html.push_str(&format!(
            "<a href=\"{}{slash}\">{}{slash}</a>",
            enc(&name),
            esc(&name)
        ));
    }
    Reply {
        status: 200,
        kind: "text/html; charset=utf-8",
        body: html.into_bytes(),
        location: None,
    }
}

/// 링크를 켜기 전 보여 줄 것: 보일 파일 수와 빼는 비밀값 파일들
#[derive(Clone, Debug, Serialize)]
pub struct Preview {
    pub shown: usize,
    pub sample: Vec<String>,
    pub secret: Vec<String>,
    pub app: bool,
}

pub fn preview(root: &Path) -> Preview {
    let c = share::candidates(root);
    let shown: Vec<&share::Candidate> = c.files.iter().filter(|f| !f.secret).collect();
    Preview {
        shown: shown.len(),
        sample: shown.iter().take(8).map(|f| f.rel.clone()).collect(),
        secret: c
            .files
            .iter()
            .filter(|f| f.secret)
            .take(20)
            .map(|f| f.rel.clone())
            .collect(),
        app: root.join("index.html").is_file(),
    }
}

/// 시험용: 듣는 자리
pub fn addr(lan: &Lan) -> Option<SocketAddr> {
    lan.state
        .lock()
        .unwrap()
        .port
        .map(|p| SocketAddr::from(([127, 0, 0, 1], p)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp() -> PathBuf {
        let d =
            std::env::temp_dir().join(format!("calcifer-lan-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(d.join("앱/img")).unwrap();
        std::fs::create_dir_all(d.join(".git")).unwrap();
        std::fs::write(d.join("소개.md"), "안녕").unwrap();
        std::fs::write(d.join(".env"), "KEY=1").unwrap();
        std::fs::write(d.join("앱/index.html"), "<h1>앱</h1>").unwrap();
        std::fs::write(d.join(".git/config"), "x").unwrap();
        std::fs::write(
            d.join("notes.txt"),
            // 시험용 가짜 키는 이어 붙여 만든다(소스에 키 꼴을 남기지 않게)
            format!("aws_secret_access_key = {}{}", "AK", "IAABCDEFGHIJKLMNOP"),
        )
        .unwrap();
        d.canonicalize().unwrap()
    }

    #[test]
    fn serves_only_safe_files_inside_the_folder() {
        let root = tmp();
        let roots: HashMap<String, PathBuf> = [("t0k".to_string(), root.clone())].into();
        let r = respond(&roots, "/s/t0k/%EC%86%8C%EA%B0%9C.md");
        assert_eq!((r.status, r.body.as_slice()), (200, "안녕".as_bytes()));
        assert_eq!(respond(&roots, "/s/bad/소개.md").status, 404, "모르는 열쇠");
        assert_eq!(respond(&roots, "/s/t0k/.env").status, 404, "숨김·비밀값");
        assert_eq!(respond(&roots, "/s/t0k/.git/config").status, 404);
        assert_eq!(
            respond(&roots, "/s/t0k/../../etc/passwd").status,
            404,
            "폴더 밖"
        );
        assert_eq!(respond(&roots, "/s/t0k/%2e%2e/x").status, 404);
        let r = respond(&roots, "/s/t0k/");
        let page = String::from_utf8(r.body).unwrap();
        assert!(page.contains("소개.md") && !page.contains(".env") && !page.contains(".git"));
        assert_eq!(
            respond(&roots, "/s/t0k").location.as_deref(),
            Some("/s/t0k/")
        );
        let app = respond(&roots, "/s/t0k/%EC%95%B1/");
        assert_eq!((app.status, app.kind), (200, "text/html; charset=utf-8"));
        assert_eq!(
            respond(&roots, "/s/t0k/%EC%95%B1").status,
            301,
            "앱 폴더는 / 로 맞춰야 상대 경로가 맞는다"
        );
        // 바로 가기로 폴더 밖을 가리켜도 막는다
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink("/etc", root.join("밖")).unwrap();
            assert_eq!(respond(&roots, "/s/t0k/%EB%B0%96/hosts").status, 404);
            // 폴더 안 바로 가기로 숨김·비밀 파일을 가리켜도 막는다(이슈 418)
            std::os::unix::fs::symlink(".git", root.join("pub")).unwrap();
            std::os::unix::fs::symlink(".env", root.join("cfg.txt")).unwrap();
            std::fs::create_dir_all(root.join("웹")).unwrap();
            std::os::unix::fs::symlink("../.env", root.join("웹/index.html")).unwrap();
            assert_eq!(respond(&roots, "/s/t0k/pub/config").status, 404);
            assert_eq!(respond(&roots, "/s/t0k/cfg.txt").status, 404);
            let web = respond(&roots, "/s/t0k/%EC%9B%B9/");
            assert!(web.status == 404 && !web.body.starts_with(b"KEY"));
        }
        let p = preview(&root);
        assert!(p.secret.iter().any(|s| s == ".env") && p.shown >= 2 && !p.app);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn wide_or_secret_folders_are_not_shared() {
        let home = Path::new("/Users/me");
        let secrets = [PathBuf::from(
            "/Users/me/Library/Application Support/Calcifer",
        )];
        assert!(too_wide(Path::new("/"), Some(home), &secrets), "맨 위");
        assert!(too_wide(home, Some(home), &secrets), "홈");
        assert!(
            too_wide(Path::new("/Users"), Some(home), &secrets),
            "홈의 상위 폴더"
        );
        assert!(
            too_wide(&home.join("Library"), Some(home), &secrets),
            "비밀 폴더를 품은 폴더"
        );
        assert!(
            inside_secret(&secrets[0].join("snapshots"), &secrets),
            "앱 데이터 안"
        );
        assert!(!too_wide(&home.join("작업/웹"), Some(home), &secrets));
        assert!(!inside_secret(&home.join("작업/웹"), &secrets));
        if cfg!(target_os = "macos") {
            assert!(
                too_wide(
                    Path::new("/System/Volumes/Data/Users/me"),
                    Some(home),
                    &secrets
                ),
                "데이터 볼륨 별칭"
            );
            assert!(inside_secret(
                &Path::new("/System/Volumes/Data").join(secrets[0].strip_prefix("/").unwrap()),
                &secrets
            ));
        }
        // 실제 폴더를 정규화한 홈으로(윈도는 \\?\ 꼴이 된다): 정규화한 홈과 그 안의 폴더 비교가 맞아야 한다
        let real = tmp();
        let real_home = real.canonicalize().unwrap();
        std::fs::create_dir_all(real.join("웹")).unwrap();
        let sub = real.join("웹").canonicalize().unwrap();
        assert!(too_wide(&real_home, Some(&real_home), &[]));
        assert!(!too_wide(&sub, Some(&real_home), &[]));
        let _ = std::fs::remove_dir_all(&real);
    }

    #[tokio::test]
    async fn listens_only_while_a_link_is_on() {
        let root = tmp();
        let lan = Lan::default();
        let Ok(link) = lan.start("a", &root).await else {
            return; // 네트워크가 없는 곳(시험 기계)에서는 건너뛴다
        };
        assert!(link.url.contains("/s/") && link.url.starts_with("http://"));
        assert_eq!(
            lan.start("a", &root).await.unwrap(),
            link,
            "같은 대화는 같은 링크"
        );
        let at = addr(&lan).unwrap();
        let token = link.url.rsplit("/s/").next().unwrap().trim_end_matches('/');
        let mut s = TcpStream::connect(at).await.unwrap();
        s.write_all(
            format!("GET /s/{token}/%EC%86%8C%EA%B0%9C.md HTTP/1.1\r\nHost: x\r\n\r\n").as_bytes(),
        )
        .await
        .unwrap();
        let mut got = String::new();
        s.read_to_string(&mut got).await.unwrap();
        assert!(got.starts_with("HTTP/1.1 200") && got.ends_with("안녕"));
        let mut s = TcpStream::connect(at).await.unwrap();
        s.write_all(b"POST /s/x/ HTTP/1.1\r\n\r\n").await.unwrap();
        let mut got = String::new();
        s.read_to_string(&mut got).await.unwrap();
        assert!(got.starts_with("HTTP/1.1 405"));
        lan.stop("a");
        assert!(lan.get("a").is_none() && addr(&lan).is_none());
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert!(TcpStream::connect(at).await.is_err(), "끄면 듣지 않는다");
        let _ = std::fs::remove_dir_all(&root);
    }
}
