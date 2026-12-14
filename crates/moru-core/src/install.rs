//! AI 프로그램 설치·로그인을 앱 안에서(이슈 124).
//! 사용자가 직접 깐 프로그램이 있으면 그것을 쓰고, 없을 때만 공식 배포처에서 받는다.
//! - Claude Code: 공식 배포처의 확인값 목록(manifest.json)으로 받은 파일의 SHA-256 을 맞춘 뒤, 그 파일의 `install` 단계로 설치한다.
//! - Codex: 공식 설치 스크립트를 정해진 주소에서 받아 실행한다(스크립트가 받은 파일의 확인값을 맞춘다).
//!
//! 받는 곳·설치 방법: claude.ai/install.sh, github.com/openai/codex README (2026-12-15 확인)

use crate::engine::{self, ServiceId};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::mpsc;

pub const CLAUDE_DIST: &str = "https://downloads.claude.ai/claude-code-releases";
const CODEX_SCRIPT: &str = if cfg!(windows) {
    "https://chatgpt.com/codex/install.ps1"
} else {
    "https://chatgpt.com/codex/install.sh"
};
/// 설치·로그인을 기다리는 가장 긴 시간
const LIMIT: Duration = Duration::from_secs(600);
const BAD_FILE: &str =
    "받은 파일의 확인값이 공식 배포처와 맞지 않아 설치하지 않았어요. 잠시 뒤 다시 눌러 주세요.";
const NET: &str = "배포처에 연결하지 못했어요. 인터넷 연결을 확인한 뒤 다시 눌러 주세요.";

/// 공식 배포처가 쓰는 이 컴퓨터의 종류 이름(darwin-arm64 등). 자동 설치를 못 하는 종류면 None.
pub fn claude_platform() -> Option<String> {
    let arch = match std::env::consts::ARCH {
        "x86_64" => "x64",
        "aarch64" => "arm64",
        _ => return None,
    };
    let os = match std::env::consts::OS {
        "macos" => "darwin",
        "linux" => "linux",
        "windows" => "win32",
        _ => return None,
    };
    let musl = os == "linux"
        && ["/lib/libc.musl-x86_64.so.1", "/lib/libc.musl-aarch64.so.1"]
            .iter()
            .any(|p| Path::new(p).exists());
    Some(format!("{os}-{arch}{}", if musl { "-musl" } else { "" }))
}

/// 확인값 목록에서 이 컴퓨터 종류의 (파일 이름, SHA-256, 크기)를 꺼낸다.
/// 파일 이름은 claude·claude.exe 만 받는다(목록이 다른 경로를 가리키지 못하게).
pub fn parse_manifest(
    json: &[u8],
    platform: &str,
) -> Result<(String, String, Option<u64>), String> {
    let v: serde_json::Value = serde_json::from_slice(json)
        .map_err(|_| "배포처의 확인값 목록을 읽지 못했어요.".to_string())?;
    let p = &v["platforms"][platform];
    let sum = p["checksum"]
        .as_str()
        .unwrap_or_default()
        .to_ascii_lowercase();
    if sum.len() != 64 || !sum.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("이 컴퓨터 종류는 배포처 목록에 없어 자동 설치를 할 수 없어요.".into());
    }
    let bin = p["binary"].as_str().unwrap_or("claude").to_string();
    if bin != "claude" && bin != "claude.exe" {
        return Err("배포처의 확인값 목록이 올바르지 않아요.".into());
    }
    Ok((bin, sum, p["size"].as_u64()))
}

pub fn checksum_ok(bytes: &[u8], sum: &str) -> bool {
    let got: String = Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    got == sum
}

/// https 만 받는다. 시험은 이 기기 안(127.0.0.1)의 가짜 배포처만 http 로 받는다.
fn get(url: &str, limit: u64) -> Result<Vec<u8>, String> {
    if !(url.starts_with("https://") || url.starts_with("http://127.0.0.1:")) {
        return Err("공식 배포처 주소가 아니에요.".into());
    }
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout(LIMIT)
        .build();
    let resp = agent.get(url).call().map_err(|_| NET.to_string())?;
    let mut buf = Vec::new();
    resp.into_reader()
        .take(limit)
        .read_to_end(&mut buf)
        .map_err(|_| NET.to_string())?;
    Ok(buf)
}

/// Claude Code 실행 파일을 받아 확인값을 맞추고 dir 에 둔다. 맞지 않으면 아무것도 남기지 않는다.
pub fn fetch_claude(base: &str, dir: &Path) -> Result<PathBuf, String> {
    let version = String::from_utf8_lossy(&get(&format!("{base}/latest"), 64)?)
        .trim()
        .to_string();
    let ok_version = version.split('.').count() >= 3
        && version
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-');
    if !ok_version {
        return Err("배포처에서 올바른 버전을 받지 못했어요. 잠시 뒤 다시 눌러 주세요.".into());
    }
    let platform = claude_platform()
        .ok_or("이 컴퓨터 종류는 아직 자동 설치를 지원하지 않아요.".to_string())?;
    let manifest = get(&format!("{base}/{version}/manifest.json"), 1 << 20)?;
    let (bin, sum, size) = parse_manifest(&manifest, &platform)?;
    let bytes = get(&format!("{base}/{version}/{platform}/{bin}"), 1 << 30)?;
    if size.is_some_and(|s| s != bytes.len() as u64) || !checksum_ok(&bytes, &sum) {
        return Err(BAD_FILE.into());
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("내려받을 폴더를 만들지 못했어요: {e}"))?;
    let ext = if bin.ends_with(".exe") { ".exe" } else { "" };
    let path = dir.join(format!("claude-{version}-{platform}{ext}"));
    std::fs::write(&path, &bytes).map_err(|e| format!("받은 파일을 저장하지 못했어요: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755));
    }
    Ok(path)
}

/// 설치한다. 이미 있으면(사용자가 깐 것 포함) 아무것도 하지 않는다. 받은 파일은 data/downloads 에 잠깐 두고 지운다.
pub async fn install(id: ServiceId, data: &Path) -> Result<String, String> {
    let s = engine::service(id);
    if engine::executable(s.exe).is_some() {
        return Ok(format!("{} 가 이미 설치돼 있어요.", s.name));
    }
    let dir = data.join("downloads");
    match id {
        ServiceId::Claude => {
            let d = dir.clone();
            let bin = tokio::task::spawn_blocking(move || fetch_claude(CLAUDE_DIST, &d))
                .await
                .map_err(|_| "설치를 시작하지 못했어요.".to_string())??;
            let r = engine::run_setup(&bin, &["install".as_ref()], &dir, LIMIT).await;
            let _ = std::fs::remove_file(&bin);
            r?;
        }
        ServiceId::Codex => {
            let script = tokio::task::spawn_blocking(|| get(CODEX_SCRIPT, 1 << 20))
                .await
                .map_err(|_| "설치를 시작하지 못했어요.".to_string())??;
            if !cfg!(windows) && !script.starts_with(b"#!") {
                return Err("공식 설치 스크립트를 받지 못했어요. 잠시 뒤 다시 눌러 주세요.".into());
            }
            std::fs::create_dir_all(&dir)
                .map_err(|e| format!("내려받을 폴더를 만들지 못했어요: {e}"))?;
            let path = dir.join(if cfg!(windows) {
                "codex-install.ps1"
            } else {
                "codex-install.sh"
            });
            std::fs::write(&path, &script)
                .map_err(|e| format!("설치 스크립트를 저장하지 못했어요: {e}"))?;
            let r = if cfg!(windows) {
                let mut args: Vec<&std::ffi::OsStr> =
                    ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"]
                        .into_iter()
                        .map(std::ffi::OsStr::new)
                        .collect();
                args.push(path.as_os_str());
                engine::run_setup(Path::new("powershell"), &args, &dir, LIMIT).await
            } else {
                engine::run_setup(Path::new("sh"), &[path.as_os_str()], &dir, LIMIT).await
            };
            let _ = std::fs::remove_file(&path);
            r?;
        }
    }
    if engine::executable(s.exe).is_none() {
        return Err(format!(
            "설치는 끝났지만 {} 를 찾지 못했어요. Moru 를 다시 열어 주세요.",
            s.name
        ));
    }
    Ok(format!("{} 설치를 마쳤어요.", s.name))
}

/// 로그인 중에 화면이 보내는 것
pub enum LoginCtl {
    /// 붙여 넣은 코드
    Code(String),
    Cancel,
}

/// 로그인 중에 화면에 알리는 것
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LoginEvent {
    /// 브라우저가 안 열리면 열 주소
    Url {
        url: String,
    },
    /// 코드를 붙여 넣으라고 물음
    NeedCode,
    Done {
        ok: bool,
        message: String,
    },
}

fn login_args(id: ServiceId) -> &'static [&'static str] {
    match id {
        ServiceId::Claude => &["auth", "login"],
        ServiceId::Codex => &["login"],
    }
}

/// 코드를 묻는 말인지(출력이 줄바꿈 없이 멈춰 있어도 본다)
fn asks_code(text: &str) -> bool {
    let low = text.to_lowercase();
    low.contains("paste") || low.contains("enter the code") || low.contains("authorization code")
}

fn first_url(text: &str) -> Option<String> {
    let start = text.find("https://")?;
    let url: String = text[start..]
        .chars()
        .take_while(|c| !c.is_whitespace() && !matches!(c, '"' | '\'' | '<' | '>' | ')'))
        .collect();
    (url.len() > "https://".len()).then_some(url)
}

/// 로그인 명령을 돌린다. 출력에서 주소·코드 질문을 찾아 알리고, 화면이 보낸 코드를 넘긴다. 성공하면 true.
pub async fn login(
    id: ServiceId,
    mut ctl: mpsc::Receiver<LoginCtl>,
    on: impl Fn(LoginEvent) + Send,
) -> bool {
    let s = engine::service(id);
    let done = |ok: bool, message: &str| {
        on(LoginEvent::Done {
            ok,
            message: message.into(),
        });
        ok
    };
    let Some(exe) = engine::executable(s.exe) else {
        return done(false, "먼저 설치해 주세요.");
    };
    let Ok(mut child) = engine::spawn_piped(&exe, login_args(id)) else {
        return done(false, "로그인을 시작하지 못했어요. 다시 눌러 주세요.");
    };
    let mut stdin = child.stdin.take();
    let (tx, mut out) = mpsc::channel::<String>(64);
    for mut r in [
        child
            .stdout
            .take()
            .map(|o| Box::new(o) as Box<dyn tokio::io::AsyncRead + Unpin + Send>),
        child
            .stderr
            .take()
            .map(|o| Box::new(o) as Box<dyn tokio::io::AsyncRead + Unpin + Send>),
    ]
    .into_iter()
    .flatten()
    {
        let tx = tx.clone();
        tokio::spawn(async move {
            let mut buf = [0u8; 4096];
            while let Ok(n) = r.read(&mut buf).await {
                if n == 0
                    || tx
                        .send(String::from_utf8_lossy(&buf[..n]).into_owned())
                        .await
                        .is_err()
                {
                    break;
                }
            }
        });
    }
    drop(tx);
    let (mut seen_url, mut asked, mut tail) = (false, false, String::new());
    let deadline = tokio::time::sleep(LIMIT);
    tokio::pin!(deadline);
    loop {
        tokio::select! {
            Some(chunk) = out.recv() => {
                tail.push_str(&chunk);
                if tail.len() > 4000 {
                    tail = tail[tail.len() - 2000..].to_string();
                }
                if !seen_url && let Some(url) = first_url(&tail) {
                    seen_url = true;
                    on(LoginEvent::Url { url });
                }
                if !asked && asks_code(&chunk) {
                    asked = true;
                    on(LoginEvent::NeedCode);
                }
            }
            Some(c) = ctl.recv() => match c {
                LoginCtl::Code(code) => {
                    let code = code.trim();
                    if code.is_empty() || code.len() > 2000 || code.chars().any(char::is_control) {
                        continue;
                    }
                    if let Some(w) = stdin.as_mut() {
                        let _ = w.write_all(format!("{code}\n").as_bytes()).await;
                        let _ = w.flush().await;
                    }
                }
                LoginCtl::Cancel => {
                    let _ = child.kill().await;
                    return done(false, "로그인을 취소했어요.");
                }
            },
            st = child.wait() => {
                let ok = st.is_ok_and(|s| s.success());
                return done(ok, if ok { "로그인했어요." } else { "로그인하지 못했어요. 다시 눌러 주세요." });
            }
            _ = &mut deadline => {
                let _ = child.kill().await;
                return done(false, "로그인이 너무 오래 걸려 멈췄어요. 다시 눌러 주세요.");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::net::TcpListener;

    /// 이 기기 안에서만 도는 가짜 배포처. (주소, 본문) 목록을 순서 상관없이 내준다.
    fn fake_dist(files: Vec<(String, Vec<u8>)>) -> String {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}/r", l.local_addr().unwrap());
        std::thread::spawn(move || {
            for mut s in l.incoming().flatten() {
                let mut req = [0u8; 2048];
                let n = s.read(&mut req).unwrap_or(0);
                let line = String::from_utf8_lossy(&req[..n]);
                let path = line.split_whitespace().nth(1).unwrap_or("").to_string();
                let body = files
                    .iter()
                    .find(|(p, _)| format!("/r{p}") == path)
                    .map(|(_, b)| b.clone());
                let (status, body) = match body {
                    Some(b) => ("200 OK", b),
                    None => ("404 Not Found", vec![]),
                };
                let _ = write!(
                    s,
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = s.write_all(&body);
            }
        });
        base
    }

    fn dist(bin: &[u8], sum_of: &[u8]) -> (String, PathBuf) {
        let platform = claude_platform().unwrap();
        let name = if cfg!(windows) {
            "claude.exe"
        } else {
            "claude"
        };
        let sum: String = Sha256::digest(sum_of)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let manifest = serde_json::json!({"platforms": {platform.clone(): {"binary": name, "checksum": sum, "size": bin.len()}}});
        let base = fake_dist(vec![
            ("/latest".into(), b"9.9.9\n".to_vec()),
            (
                "/9.9.9/manifest.json".into(),
                manifest.to_string().into_bytes(),
            ),
            (format!("/9.9.9/{platform}/{name}"), bin.to_vec()),
        ]);
        let dir = std::env::temp_dir().join(format!(
            "moru-install-{}-{}",
            std::process::id(),
            sum_of.len()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        (base, dir)
    }

    #[test]
    fn install_rejects_bad_download() {
        let (base, dir) = dist(
            b"#!/bin/sh\necho bad\n",
            b"#!/bin/sh\necho good, but other\n",
        );
        let err = fetch_claude(&base, &dir).unwrap_err();
        assert!(err.contains("확인값"), "{err}");
        let left = std::fs::read_dir(&dir).map(|d| d.count()).unwrap_or(0);
        assert_eq!(left, 0, "맞지 않는 파일은 남기지 않아요");
    }

    #[test]
    fn install_keeps_a_verified_download() {
        let bin = b"#!/bin/sh\necho ok\n";
        let (base, dir) = dist(bin, bin);
        let path = fetch_claude(&base, &dir).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), bin);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn manifest_must_name_the_claude_file() {
        let sum = "a".repeat(64);
        let bad = serde_json::json!({"platforms": {"darwin-arm64": {"binary": "../evil", "checksum": sum}}});
        assert!(parse_manifest(bad.to_string().as_bytes(), "darwin-arm64").is_err());
        assert!(parse_manifest(b"{}", "darwin-arm64").is_err());
        assert!(
            get("http://example.com/x", 10).is_err(),
            "https 가 아니면 받지 않아요"
        );
    }

    #[test]
    fn login_output_is_read() {
        assert!(asks_code("Paste code here if prompted > "));
        assert!(!asks_code("Opening browser to sign in…"));
        assert_eq!(
            first_url("Visit: https://claude.ai/oauth/authorize?code=true&x=1\n").as_deref(),
            Some("https://claude.ai/oauth/authorize?code=true&x=1")
        );
        assert_eq!(first_url("no link"), None);
    }
}
