//! AI 프로그램 설치·로그인을 앱 안에서(이슈 124).
//! 사용자가 직접 깐 프로그램이 있으면 그것을 쓰고, 없을 때만 공식 배포처에서 받는다.
//! - Claude Code: 공식 배포처의 확인값 목록(manifest.json)으로 받은 파일의 크기·SHA-256 을 맞춘 뒤, 그 파일의 `install` 단계로 설치한다.
//! - Codex: 공식 설치 스크립트를 정해진 주소에서 받아 실행한다(스크립트가 받은 파일의 확인값을 맞춘다).
//! - Gemini CLI: Node.js 20 이상이 있으면 공식 npm 꾸러미를 이 사용자 폴더(~/.npm-global)에 깐다(이슈 404, 관리자 권한 없이).
//!   로그인은 CLI 가 묻는 '브라우저를 열까요'에 앱이 답하고, 로그인 파일이 생기면 끝낸다.
//!
//! 받는 곳·설치 방법: claude.ai/install.sh, github.com/openai/codex README (2026-12-15 확인)

use crate::engine::{self, ServiceId, SetupFail};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::mpsc;

const CLAUDE_DIST: &str = "https://downloads.claude.ai/claude-code-releases";
const CLAUDE_HOSTS: &[&str] = &["downloads.claude.ai"];
const CODEX_SCRIPT: &str = if cfg!(windows) {
    "https://chatgpt.com/codex/install.ps1"
} else {
    "https://chatgpt.com/codex/install.sh"
};
/// chatgpt.com 은 releases.openai.com 으로 넘긴다(2026-12-15 확인)
const CODEX_HOSTS: &[&str] = &["chatgpt.com", "releases.openai.com"];
/// 설치 단계·로그인을 기다리는 가장 긴 시간
const LIMIT: Duration = Duration::from_secs(600);
/// 받는 중에 이만큼 아무것도 안 오면 멈춘다(느린 회선은 끝까지 받는다)
const STALL: Duration = Duration::from_secs(60);
/// http 는 시험의 가짜 배포처(이 기기 안)만
const ALLOW_LOCAL: bool = cfg!(test);

pub(crate) fn bad_file() -> &'static str {
    crate::tr!(
        "받은 파일이 공식 파일과 달라서 안전을 위해 설치하지 않았어요. 잠시 뒤 다시 눌러 주세요."
    )
}
fn net() -> &'static str {
    crate::tr!("배포처에 연결하지 못했어요. 인터넷 연결을 확인한 뒤 다시 눌러 주세요.")
}
fn slow() -> &'static str {
    crate::tr!("받는 중에 응답이 끊겼어요. 인터넷 연결을 확인한 뒤 다시 눌러 주세요.")
}
/// 취소 여부를 글로 알아보는 기준(한국어). 보여 주는 글은 cancelled()
const CANCELLED: &str = "설치를 취소했어요."; // i18n-ok: Fail::from 이 비교하는 기준(번역은 cancelled())
fn cancelled() -> &'static str {
    crate::tr!("설치를 취소했어요.")
}
/// 설치 프로그램을 돌리는 단계 글. 이 단계부터는 끊으면 반쯤 설치된 채로 남아 취소하지 않는다
pub fn installing() -> String {
    crate::tr!("설치 중이에요").to_string()
}

/// 이 단계 글이 설치 단계인지(화면 '취소' 단추를 숨김). 언어를 바꾼 뒤에도 맞게 두 말 모두 본다
pub fn is_installing(step: &str) -> bool {
    const KO: &str = "설치 중이에요"; // i18n-ok: 언어와 상관없이 두 말 모두 비교
    step == KO || step == crate::i18n::english(KO)
}

fn manual() -> &'static str {
    crate::tr!("그래도 안 되면 '직접 설치하는 방법'을 따라 주세요.")
}

/// 설치·로그인이 실패한 까닭. message 는 다음 할 일, detail 은 '자세히'에 접어 둘 원문.
#[derive(Debug, Clone, PartialEq)]
pub struct Fail {
    pub message: String,
    pub detail: Option<String>,
    pub cancelled: bool,
}

impl From<&str> for Fail {
    fn from(m: &str) -> Self {
        Fail {
            message: m.into(),
            detail: None,
            cancelled: m == CANCELLED || m == crate::i18n::english(CANCELLED),
        }
    }
}

impl From<String> for Fail {
    fn from(m: String) -> Self {
        Fail::from(m.as_str())
    }
}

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

/// 버전은 숫자.숫자.숫자(뒤에 -영숫자 꼬리)만 받는다(보안 리뷰: `..` 같은 조각 막기).
pub(crate) fn version_ok(v: &str) -> bool {
    let (core, tail) = v.split_once('-').unwrap_or((v, ""));
    let parts: Vec<&str> = core.split('.').collect();
    parts.len() == 3
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
        && tail.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.')
        && !tail.contains("..")
}

/// 확인값 목록에서 이 컴퓨터 종류의 (파일 이름, SHA-256, 크기)를 꺼낸다.
/// 파일 이름은 claude·claude.exe 만 받는다(목록이 다른 경로를 가리키지 못하게).
pub fn parse_manifest(
    json: &[u8],
    platform: &str,
) -> Result<(String, String, Option<u64>), String> {
    let v: serde_json::Value = serde_json::from_slice(json).map_err(|_| {
        crate::tr!("배포처의 파일 목록을 읽지 못했어요. 잠시 뒤 다시 눌러 주세요.").to_string()
    })?;
    let p = &v["platforms"][platform];
    let sum = p["checksum"]
        .as_str()
        .unwrap_or_default()
        .to_ascii_lowercase();
    if sum.len() != 64 || !sum.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(crate::tr!(
            "이 컴퓨터 종류는 자동 설치를 할 수 없어요. {manual}",
            manual = manual()
        ));
    }
    let bin = p["binary"].as_str().unwrap_or("claude").to_string();
    if bin != "claude" && bin != "claude.exe" {
        return Err(
            crate::tr!("배포처의 파일 목록이 올바르지 않아요. 잠시 뒤 다시 눌러 주세요.").into(),
        );
    }
    Ok((bin, sum, p["size"].as_u64()))
}

pub fn checksum_ok(bytes: &[u8], sum: &str) -> bool {
    sha256(bytes) == sum
}

pub(crate) fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn host_of(url: &str) -> &str {
    let rest = url.split_once("://").map(|(_, r)| r).unwrap_or("");
    let auth = rest.split(['/', '?', '#']).next().unwrap_or("");
    let auth = auth.rsplit_once('@').map(|(_, h)| h).unwrap_or(auth);
    auth.split(':').next().unwrap_or("")
}

/// 받기. https 만, 넘겨진 마지막 주소도 허용 호스트여야 하고, 한도를 넘으면 잘라 쓰지 않고 멈춘다.
pub(crate) fn get(
    url: &str,
    hosts: &[&str],
    limit: u64,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(u64, Option<u64>),
) -> Result<Vec<u8>, String> {
    let local = ALLOW_LOCAL && url.starts_with("http://127.0.0.1:");
    if !(url.starts_with("https://") || local) {
        return Err(crate::tr!("공식 배포처 주소가 아니에요.").into());
    }
    let agent = ureq::AgentBuilder::new()
        .https_only(!local) // 넘김(리다이렉트)으로 http 에 가지 않게(보안 리뷰)
        .redirects(5)
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(STALL)
        .build();
    let resp = agent.get(url).call().map_err(|_| net().to_string())?;
    let host = host_of(resp.get_url());
    if !(local || hosts.contains(&host)) {
        return Err(crate::tr!("공식 배포처가 아닌 곳으로 넘겨져서 받지 않았어요.").into());
    }
    let total = resp
        .header("Content-Length")
        .and_then(|v| v.parse::<u64>().ok());
    if total.is_some_and(|t| t > limit) {
        return Err(
            crate::tr!("받을 파일이 예상보다 커서 멈췄어요. 잠시 뒤 다시 눌러 주세요.").into(),
        );
    }
    let mut r = resp.into_reader();
    let mut out = Vec::with_capacity(total.unwrap_or(0).min(limit) as usize);
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(cancelled().into());
        }
        let n = r.read(&mut buf).map_err(|_| slow().to_string())?;
        if n == 0 {
            break;
        }
        out.extend_from_slice(&buf[..n]);
        if out.len() as u64 > limit {
            return Err(crate::tr!(
                "받을 파일이 예상보다 커서 멈췄어요. 잠시 뒤 다시 눌러 주세요."
            )
            .into());
        }
        progress(out.len() as u64, total);
    }
    Ok(out)
}

/// 주소를 열어 넘겨진(리다이렉트) 마지막 주소만 돌려준다. 본문은 읽지 않는다.
/// https 만, 마지막 주소도 허용 호스트여야 한다(최신 릴리스 페이지에서 버전을 읽을 때, #414)
pub(crate) fn landing(url: &str, hosts: &[&str]) -> Result<String, String> {
    let local = ALLOW_LOCAL && url.starts_with("http://127.0.0.1:");
    if !(url.starts_with("https://") || local) {
        return Err(crate::tr!("공식 배포처 주소가 아니에요.").into());
    }
    let agent = ureq::AgentBuilder::new()
        .https_only(!local)
        .redirects(5)
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(STALL)
        .build();
    let resp = agent.get(url).call().map_err(|_| net().to_string())?;
    let at = resp.get_url().to_string();
    if !(local || hosts.contains(&host_of(&at))) {
        return Err(crate::tr!("공식 배포처가 아닌 곳으로 넘겨져서 받지 않았어요.").into());
    }
    Ok(at)
}

/// 받은 파일을 새 이름으로(이미 있으면 실패) 이 사용자만 읽게 저장한다. 같은 설치가 겹쳐도 서로 덮어쓰지 않는다.
pub(crate) fn save_new(
    dir: &Path,
    stem: &str,
    ext: &str,
    bytes: &[u8],
    exec: bool,
) -> Result<PathBuf, String> {
    use std::io::Write;
    std::fs::create_dir_all(dir)
        .map_err(|e| crate::tr!("내려받을 폴더를 만들지 못했어요: {e}", e))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700));
    }
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let path = dir.join(format!("{stem}-{}-{nanos}{ext}", std::process::id()));
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(if exec { 0o700 } else { 0o600 });
    }
    let _ = exec;
    let mut f = opts
        .open(&path)
        .map_err(|e| crate::tr!("받은 파일을 저장하지 못했어요: {e}", e))?;
    f.write_all(bytes).and_then(|_| f.sync_all()).map_err(|e| {
        let _ = std::fs::remove_file(&path);
        crate::tr!("받은 파일을 저장하지 못했어요: {e}", e)
    })?;
    Ok(path)
}

/// 앱이 설치 도중에 꺼져 남은 이 서비스의 받은 파일을 치운다(다른 서비스 설치가 쓰는 파일은 두고 — 2회차 리뷰).
/// prefix 로 시작하고 age 보다 오래된 파일만 지운다(설치 창이 쓰는 중일 수 있는 파일은 둔다)
pub(crate) fn sweep_older(dir: &Path, prefix: &str, age: Duration) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        let old = e
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|d| d > age);
        if old && e.file_name().to_string_lossy().starts_with(prefix) {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

pub(crate) fn sweep(dir: &Path, prefix: &str) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with(prefix) {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

/// Claude Code 실행 파일을 받아 크기·확인값을 맞추고 dir 에 둔다. 맞지 않으면 아무것도 남기지 않는다.
fn fetch_claude(
    base: &str,
    dir: &Path,
    cancel: &AtomicBool,
    step: &dyn Fn(String),
) -> Result<PathBuf, String> {
    let mut quiet = |_: u64, _: Option<u64>| {};
    let raw = get(
        &format!("{base}/latest"),
        CLAUDE_HOSTS,
        64,
        cancel,
        &mut quiet,
    )?;
    let version = String::from_utf8_lossy(&raw).trim().to_string();
    if !version_ok(&version) {
        return Err(crate::tr!(
            "배포처에서 올바른 버전을 받지 못했어요. 잠시 뒤 다시 눌러 주세요."
        )
        .into());
    }
    let platform = claude_platform().ok_or_else(|| {
        crate::tr!(
            "이 컴퓨터 종류는 아직 자동 설치를 지원하지 않아요. {manual}",
            manual = manual()
        )
    })?;
    let manifest = get(
        &format!("{base}/{version}/manifest.json"),
        CLAUDE_HOSTS,
        1 << 20,
        cancel,
        &mut quiet,
    )?;
    let (bin, sum, size) = parse_manifest(&manifest, &platform)?;
    let mut last = 0u64;
    let mut report = |got: u64, total: Option<u64>| {
        if let Some(t) = total.or(size).filter(|t| *t > 0) {
            let pct = got * 100 / t;
            if pct >= last + 5 || pct == 100 {
                last = pct;
                step(crate::tr!("받는 중이에요({pct}%)", pct));
            }
        }
    };
    step(crate::tr!("받는 중이에요").into());
    let bytes = get(
        &format!("{base}/{version}/{platform}/{bin}"),
        CLAUDE_HOSTS,
        size.unwrap_or(1 << 30),
        cancel,
        &mut report,
    )?;
    step(crate::tr!("받은 파일을 확인 중이에요").into());
    if size.is_some_and(|s| s != bytes.len() as u64) || !checksum_ok(&bytes, &sum) {
        return Err(bad_file().into());
    }
    let ext = if bin.ends_with(".exe") { ".exe" } else { "" };
    save_new(
        dir,
        &format!("claude-{version}-{platform}"),
        ext,
        &bytes,
        true,
    )
}

fn setup_fail(f: SetupFail) -> Fail {
    let (message, detail) = match f {
        SetupFail::Timeout => (
            crate::tr!(
                "설치가 너무 오래 걸려 멈췄어요. 다시 눌러 주세요. {manual}",
                manual = manual()
            ),
            None,
        ),
        SetupFail::Start(d) | SetupFail::Exit(d) => (
            crate::tr!(
                "설치하지 못했어요. 다시 눌러 보고, {manual}",
                manual = manual()
            ),
            Some(d).filter(|d| !d.is_empty()),
        ),
    };
    Fail {
        message,
        detail,
        cancelled: false,
    }
}

/// 설치한다. 이미 있으면(사용자가 깐 것 포함) 아무것도 하지 않는다. 받은 파일은 data/downloads 에 잠깐 두고 지운다.
/// step 은 지금 단계 문구, cancel 은 받는 동안만 본다(설치 단계 중간에 끊으면 반쯤 설치된 채로 남아서).
pub async fn install(
    id: ServiceId,
    data: &Path,
    cancel: std::sync::Arc<AtomicBool>,
    step: impl Fn(String) + Send + Sync + 'static,
) -> Result<String, Fail> {
    let s = engine::service(id);
    if engine::executable(s.exe).is_some() {
        return Ok(crate::tr!("{name} 가 이미 설치돼 있어요.", name = s.name));
    }
    let dir = data.join("downloads");
    // Gemini CLI 는 받는 파일이 없다. 동시에 도는 Codex 설치 파일을 지우지 않게 건너뛴다
    match id {
        ServiceId::Claude => sweep(&dir, "claude-"),
        ServiceId::Codex => sweep(&dir, "codex-install-"),
        ServiceId::Gemini => {}
    }
    let step = std::sync::Arc::new(step);
    match id {
        ServiceId::Gemini => {
            let (node, npm) = tokio::task::spawn_blocking(|| {
                (
                    crate::prereq::node_version(),
                    crate::prereq::npm_for_best_node(),
                )
            })
            .await
            .unwrap_or((None, None));
            if node.as_deref().map(crate::prereq::major).unwrap_or(0) < 20 {
                return Err(gemini_needs_node().into());
            }
            let Some(npm) = npm else {
                return Err(crate::tr!(
                    "Node.js 와 함께 깔리는 npm 을 찾지 못했어요. Node.js 를 공식 배포처(nodejs.org)에서 다시 설치해 주세요."
                )
                .into());
            };
            let home = std::env::home_dir().ok_or_else(|| {
                Fail::from(crate::tr!("설치를 시작하지 못했어요. 다시 눌러 주세요."))
            })?;
            let prefix = home.join(".npm-global");
            step(installing());
            let path = engine::path_with(&npm, &[]).to_string_lossy().into_owned();
            let _ = std::fs::create_dir_all(&dir);
            engine::run_setup(
                &npm,
                &[
                    "install".as_ref(),
                    "-g".as_ref(),
                    "--prefix".as_ref(),
                    prefix.as_os_str(),
                    "@google/gemini-cli".as_ref(),
                ],
                &[("PATH", path.as_str())],
                &dir,
                LIMIT,
            )
            .await
            .map_err(setup_fail)?;
        }
        ServiceId::Claude => {
            let (d, c, st) = (dir.clone(), cancel.clone(), step.clone());
            let bin = tokio::task::spawn_blocking(move || fetch_claude(CLAUDE_DIST, &d, &c, &*st))
                .await
                .map_err(|_| {
                    Fail::from(crate::tr!("설치를 시작하지 못했어요. 다시 눌러 주세요."))
                })??;
            if cancel.load(Ordering::Relaxed) {
                let _ = std::fs::remove_file(&bin);
                return Err(cancelled().into());
            }
            step(installing());
            let r = engine::run_setup(&bin, &["install".as_ref()], &[], &dir, LIMIT).await;
            let _ = std::fs::remove_file(&bin);
            r.map_err(setup_fail)?;
        }
        ServiceId::Codex => {
            step(crate::tr!("설치 프로그램을 받는 중이에요").into());
            let c = cancel.clone();
            let script = tokio::task::spawn_blocking(move || {
                get(CODEX_SCRIPT, CODEX_HOSTS, 1 << 20, &c, &mut |_, _| {})
            })
            .await
            .map_err(|_| Fail::from(crate::tr!("설치를 시작하지 못했어요. 다시 눌러 주세요.")))??;
            if !cfg!(windows) && !script.starts_with(b"#!") {
                return Err(crate::tr!(
                    "공식 설치 프로그램을 받지 못했어요. 잠시 뒤 다시 눌러 주세요."
                )
                .into());
            }
            if cancel.load(Ordering::Relaxed) {
                return Err(cancelled().into());
            }
            let ext = if cfg!(windows) { ".ps1" } else { ".sh" };
            let path = save_new(&dir, "codex-install", ext, &script, false)?;
            step(installing());
            // 공식 변수: 묻는 단계 없이 끝까지(코드 리뷰). 절대 경로로 셸을 부른다(보안 리뷰)
            let envs = [("CODEX_NON_INTERACTIVE", "1")];
            let r = if cfg!(windows) {
                let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
                let ps =
                    PathBuf::from(root).join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
                let mut args: Vec<&std::ffi::OsStr> = [
                    "-NoProfile",
                    "-NonInteractive",
                    "-ExecutionPolicy",
                    "Bypass",
                    "-File",
                ]
                .into_iter()
                .map(std::ffi::OsStr::new)
                .collect();
                args.push(path.as_os_str());
                engine::run_setup(&ps, &args, &envs, &dir, LIMIT).await
            } else {
                engine::run_setup(
                    Path::new("/bin/sh"),
                    &[path.as_os_str()],
                    &envs,
                    &dir,
                    LIMIT,
                )
                .await
            };
            let _ = std::fs::remove_file(&path);
            r.map_err(setup_fail)?;
        }
    }
    if engine::executable(s.exe).is_none() {
        return Err(crate::tr!(
            "설치는 끝났지만 {name} 를 찾지 못했어요. Calcifer 를 다시 열어 주세요.",
            name = s.name
        )
        .into());
    }
    Ok(crate::tr!("{name} 설치를 마쳤어요.", name = s.name))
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
    /// 브라우저 로그인 창 주소(다시 열기용)
    Url { url: String },
    /// 코드를 붙여 넣으라고 물음. again 이면 넣은 코드가 맞지 않아 다시 물은 것
    NeedCode { again: bool },
    /// 넣은 코드를 프로그램에 넘김(코드 칸을 닫는 때는 화면이 아니라 여기서 정한다 — 순서 뒤집힘 방지)
    CodeSent,
    Done {
        ok: bool,
        cancelled: bool,
        message: String,
        detail: Option<String>,
    },
}

/// 더한 계정을 지우기 전에 그 폴더로 로그아웃한다(#252). 맥 키체인 항목은 폴더를 지워도 남아서다.
/// 끝까지 했으면 true. 프로그램이 없거나 20초 안에 끝나지 않거나 실패하면 false(부르는 쪽이 알린다)
pub async fn logout(id: ServiceId, account: &Path) -> bool {
    let args: &[&str] = match id {
        ServiceId::Claude => &["auth", "logout"],
        ServiceId::Codex => &["logout"],
        ServiceId::Gemini => return true,
    };
    let Some(exe) = engine::executable(engine::service(id).exe) else {
        return false;
    };
    let Ok(mut child) = engine::spawn_piped(&exe, args, Some((id, account))) else {
        return false;
    };
    drop(child.stdin.take());
    match tokio::time::timeout(Duration::from_secs(20), child.wait()).await {
        Ok(Ok(st)) => st.success(),
        Ok(Err(_)) => false,
        Err(_) => {
            engine::stop(&mut child).await;
            false
        }
    }
}

fn login_args(id: ServiceId) -> &'static [&'static str] {
    match id {
        ServiceId::Claude => &["auth", "login"],
        ServiceId::Codex => &["login"],
        // 로그인 명령이 없다. login() 이 먼저 안내로 돌려보낸다
        ServiceId::Gemini => &[],
    }
}

/// Gemini CLI 는 Node.js 꾸러미로만 배포된다(#253). Node.js 가 없거나 낮으면 그것부터(화면에 'Node.js 설치하기', #404)
pub fn gemini_needs_node() -> &'static str {
    crate::tr!(
        "Gemini CLI 를 설치하려면 Node.js 20 이상이 필요해요. 위 'Node.js 설치하기'를 먼저 눌러 주세요."
    )
}

/// 로그인 주소로 알릴 호스트(보안 리뷰: CLI 가 먼저 찍는 다른 주소를 걸지 않게)
fn login_host_ok(id: ServiceId, host: &str) -> bool {
    let under = |d: &str| host == d || host.ends_with(&format!(".{d}"));
    match id {
        ServiceId::Claude => under("claude.ai") || under("claude.com") || under("anthropic.com"),
        ServiceId::Codex => under("openai.com") || under("chatgpt.com"),
        ServiceId::Gemini => false,
    }
}

/// 코드를 묻는 말인지
fn asks_code(text: &str) -> bool {
    let low = text.to_lowercase();
    low.contains("paste") || low.contains("enter the code") || low.contains("authorization code")
}

/// 끝난(뒤에 공백·줄바꿈이 붙은) https 주소만 꺼낸다. 덩어리 경계에서 잘린 주소를 확정하지 않게.
fn first_url(text: &str) -> Option<String> {
    let start = text.find("https://")?;
    let rest = &text[start..];
    let end = rest.find(|c: char| {
        c.is_whitespace() || c.is_control() || matches!(c, '"' | '\'' | '<' | '>' | ')')
    })?;
    let url = &rest[..end];
    (url.len() > "https://".len()).then(|| url.to_string())
}

/// 출력에 나온 끝난 주소 중 처음으로 서비스 호스트인 것(앞에 다른 주소가 있어도 지나친다 — 2회차 리뷰).
fn login_url(id: ServiceId, text: &str) -> Option<String> {
    let mut rest = text;
    while let Some(i) = rest.find("https://") {
        let url = first_url(&rest[i..])?;
        if login_host_ok(id, host_of(&url)) {
            return Some(url);
        }
        rest = &rest[i + url.len()..];
    }
    None
}

/// 최근 출력만 남긴다(글자 경계에서 자름: 여러 바이트 글자 중간을 자르면 패닉 — 코드·보안 리뷰).
fn keep_tail(tail: &mut String, max: usize) {
    if tail.len() > max * 2 {
        let mut cut = tail.len() - max;
        while !tail.is_char_boundary(cut) {
            cut += 1;
        }
        tail.drain(..cut);
    }
}

/// 코드로 받을 수 있는 글인지(화면도 같은 기준으로 먼저 막는다)
pub fn code_ok(code: &str) -> bool {
    let code = code.trim();
    !code.is_empty() && code.len() <= 2000 && !code.chars().any(char::is_control)
}

/// Gemini CLI 가 구글 로그인용으로 브라우저를 열지 묻는지. 다른 사이트(MCP 서버) 로그인 동의에는 답하지 않는다
fn google_consent(out: &str) -> bool {
    out.contains("[Y/n]")
        && out.contains("Opening authentication page")
        && !out.contains("MCP Server")
}

/// Gemini CLI 구글 로그인(#404). 상태 명령·로그인 명령이 없어서:
/// 1) 로그인 방식을 아직 안 골랐으면 '구글 계정'으로 적어 두고(다른 방식을 골라 뒀으면 건드리지 않음),
/// 2) 짧은 질문으로 CLI 를 띄워 '브라우저를 열까요?[Y/n]'에 Y 로 답한다(브라우저는 CLI 가 연다),
/// 3) 로그인 파일(oauth_creds.json)이 생기면 묶음째 끈다. 빈 폴더에서 띄워 질문이 나가지 않게 한다
async fn gemini_login(
    exe: &Path,
    mut ctl: mpsc::Receiver<LoginCtl>,
    done: impl Fn(bool, bool, &str, Option<String>) -> bool,
) -> bool {
    let Some(home) = std::env::home_dir() else {
        return done(
            false,
            false,
            crate::tr!("로그인을 시작하지 못했어요. 다시 눌러 주세요."),
            None,
        );
    };
    if crate::gemini::choose_google(&home).is_err() {
        return done(
            false,
            false,
            crate::tr!(
                "Gemini 설정 파일(~/.gemini/settings.json)을 읽지 못해 로그인을 시작하지 않았어요. 그 파일을 고친 뒤 다시 눌러 주세요."
            ),
            None,
        );
    }
    let creds = home.join(".gemini/oauth_creds.json");
    if creds.is_file() {
        return done(
            true,
            false,
            crate::tr!("로그인했어요. 이제 보내면 돼요."),
            None,
        );
    }
    // 빈 폴더에서 띄운다: 믿지 않는 폴더라 0.64 는 로그인 뒤 질문을 보내지 않고 멈추고,
    // 혹시 보내도 폴더 구조가 비어 있다(#404 보안 리뷰). 자기를 다시 띄우지 않게 한다
    let work = home.join(".gemini").join("calcifer-login");
    let _ = std::fs::remove_dir_all(&work);
    if std::fs::create_dir_all(&work).is_err() {
        return done(
            false,
            false,
            crate::tr!("로그인을 시작하지 못했어요. 다시 눌러 주세요."),
            None,
        );
    }
    let mut cmd = engine::command(exe);
    cmd.args(["-p", ".", "--extensions", "none"])
        .env("GEMINI_CLI_NO_RELAUNCH", "true")
        .current_dir(&work)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    let Ok(mut child) = engine::spawn(&mut cmd) else {
        return done(
            false,
            false,
            crate::tr!("로그인을 시작하지 못했어요. 다시 눌러 주세요."),
            None,
        );
    };
    let mut stdin = child.stdin.take();
    let (tx, mut out) = mpsc::channel::<String>(64);
    for r in [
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
        let mut r = r;
        tokio::spawn(async move {
            let mut buf = [0u8; 2048];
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
    let (mut tail, mut answered) = (String::new(), false);
    let mut poll = tokio::time::interval(Duration::from_millis(200));
    let deadline = tokio::time::sleep(LIMIT);
    tokio::pin!(deadline);
    loop {
        tokio::select! {
            Some(chunk) = out.recv() => {
                tail.push_str(&chunk);
                keep_tail(&mut tail, 4000);
                if !answered && google_consent(&tail) {
                    answered = true;
                    if let Some(w) = stdin.as_mut() {
                        let _ = w.write_all(b"Y\n").await;
                        let _ = w.flush().await;
                    }
                }
            }
            _ = poll.tick() => {
                if creds.is_file() {
                    engine::stop(&mut child).await;
                    return done(true, false, crate::tr!("로그인했어요. 이제 보내면 돼요."), None);
                }
            }
            Some(LoginCtl::Cancel) = ctl.recv() => {
                engine::stop(&mut child).await;
                return done(false, true, crate::tr!("로그인을 취소했어요."), None);
            }
            _ = child.wait() => {
                if creds.is_file() {
                    return done(true, false, crate::tr!("로그인했어요. 이제 보내면 돼요."), None);
                }
                let detail = Some(engine::last_line(&tail)).filter(|d| !d.is_empty() && !d.contains("https://"));
                return done(false, false, crate::tr!("로그인하지 못했어요. 브라우저에서 구글 계정 로그인을 끝까지 마쳤는지 보고 다시 눌러 주세요."), detail);
            }
            _ = &mut deadline => {
                engine::stop(&mut child).await;
                return done(false, false, crate::tr!("로그인이 너무 오래 걸려 멈췄어요. 다시 눌러 주세요."), None);
            }
        }
    }
}

/// 로그인 명령을 돌린다. 출력에서 주소·코드 질문을 찾아 알리고, 화면이 보낸 코드를 넘긴다. 성공하면 true.
/// `account` 는 더한 계정의 설정 폴더(#252). None 이면 기본 계정에 로그인한다
pub async fn login(
    id: ServiceId,
    account: Option<PathBuf>,
    mut ctl: mpsc::Receiver<LoginCtl>,
    on: impl Fn(LoginEvent) + Send,
) -> bool {
    let s = engine::service(id);
    let done = |ok: bool, cancelled: bool, message: &str, detail: Option<String>| {
        on(LoginEvent::Done {
            ok,
            cancelled,
            message: message.into(),
            detail,
        });
        ok
    };
    let Some(exe) = engine::executable(s.exe) else {
        return done(false, false, crate::tr!("먼저 설치해 주세요."), None);
    };
    if id == ServiceId::Gemini {
        return gemini_login(&exe, ctl, done).await;
    }
    let Ok(mut child) =
        engine::spawn_piped(&exe, login_args(id), account.as_deref().map(|d| (id, d)))
    else {
        return done(
            false,
            false,
            crate::tr!("로그인을 시작하지 못했어요. 다시 눌러 주세요."),
            None,
        );
    };
    let mut stdin = child.stdin.take();
    // 표준 출력·오류를 한 통로로 모은다. 두 통로가 다 닫히면 out.recv() 갈래는 None 이라 꺼진다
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
    // asked: 지금 코드 질문에 아직 답하지 않음. sent: 코드를 한 번이라도 넣음(그 뒤 다시 물으면 틀린 코드)
    let (mut url_sent, mut asked, mut sent, mut tail) = (false, false, false, String::new());
    // 질문을 찾는 곳: 마지막으로 코드를 넣은 뒤의 출력
    let mut since = 0usize;
    let deadline = tokio::time::sleep(LIMIT);
    tokio::pin!(deadline);
    loop {
        tokio::select! {
            // 1) 출력: 주소와 코드 질문을 찾는다
            Some(chunk) = out.recv() => {
                tail.push_str(&chunk);
                let before = tail.len();
                keep_tail(&mut tail, 4000);
                since = since.saturating_sub(before - tail.len());
                if !url_sent && let Some(url) = login_url(id, &tail) {
                    url_sent = true;
                    on(LoginEvent::Url { url });
                }
                let mut from = since.min(tail.len());
                while !tail.is_char_boundary(from) {
                    from -= 1;
                }
                if !asked && asks_code(&tail[from..]) {
                    asked = true;
                    on(LoginEvent::NeedCode { again: sent });
                }
            }
            // 2) 화면: 코드와 취소는 같은 통로라 보낸 순서대로 처리된다
            Some(c) = ctl.recv() => match c {
                LoginCtl::Code(code) => {
                    if !asked || !code_ok(&code) {
                        continue; // 묻지 않았을 때 들어온 코드는 받지 않는다(보안 리뷰)
                    }
                    if let Some(w) = stdin.as_mut() {
                        let _ = w.write_all(format!("{}\n", code.trim()).as_bytes()).await;
                        let _ = w.flush().await;
                    }
                    asked = false;
                    sent = true;
                    since = tail.len();
                    on(LoginEvent::CodeSent);
                }
                LoginCtl::Cancel => {
                    engine::stop(&mut child).await;
                    return done(false, true, crate::tr!("로그인을 취소했어요."), None);
                }
            },
            // 3) 끝남: 남은 출력보다 먼저 잡혀도 결과는 같다(빠지는 것은 주소·질문 알림뿐)
            st = child.wait() => {
                let ok = st.is_ok_and(|s| s.success());
                if ok {
                    return done(true, false, crate::tr!("로그인했어요. 이제 보내면 돼요."), None);
                }
                let detail = Some(engine::last_line(&tail)).filter(|d| !d.is_empty() && !d.contains("https://"));
                return done(false, false, crate::tr!("로그인하지 못했어요. 계정이 없으면 로그인 창에서 만들 수 있어요. 계속 안 되면 '직접 로그인하는 방법'을 봐 주세요."), detail);
            }
            // 4) 시간 초과
            _ = &mut deadline => {
                engine::stop(&mut child).await;
                return done(false, false, crate::tr!("로그인이 너무 오래 걸려 멈췄어요. 다시 눌러 주세요."), None);
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn installing_step_is_known_in_both_languages() {
        // 화면은 단계 글이 아니라 cancellable 을 본다. 언어를 바꾼 뒤에도 설치 단계를 알아본다(이슈 246)
        let en = crate::i18n::with_lang(crate::i18n::Lang::En, installing);
        assert_eq!(en, "Installing");
        assert!(is_installing(&en));
        assert!(is_installing("설치 중이에요"));
        assert!(!is_installing("받는 중이에요(45%)"));
    }
    use std::io::Write;
    use std::net::TcpListener;

    /// 이 기기 안에서만 도는 가짜 배포처. (경로, 상태, 머리, 본문) 목록을 순서 상관없이 내준다.
    pub(crate) fn fake_dist(files: Vec<(String, &'static str, String, Vec<u8>)>) -> String {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}/r", l.local_addr().unwrap());
        std::thread::spawn(move || {
            for mut s in l.incoming().flatten() {
                let mut req = [0u8; 2048];
                let n = s.read(&mut req).unwrap_or(0);
                let line = String::from_utf8_lossy(&req[..n]);
                let path = line.split_whitespace().nth(1).unwrap_or("").to_string();
                let hit = files.iter().find(|(p, ..)| format!("/r{p}") == path);
                let (status, head, body) = match hit {
                    Some((_, st, h, b)) => (*st, h.clone(), b.clone()),
                    None => ("404 Not Found", String::new(), vec![]),
                };
                let _ = write!(
                    s,
                    "HTTP/1.1 {status}\r\n{head}Content-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = s.write_all(&body);
            }
        });
        base
    }

    fn ok(p: &str, b: &[u8]) -> (String, &'static str, String, Vec<u8>) {
        (p.into(), "200 OK", String::new(), b.to_vec())
    }

    fn dist(bin: &[u8], sum_of: &[u8], tag: &str) -> (String, PathBuf) {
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
            ok("/latest", b"9.9.9\n"),
            ok("/9.9.9/manifest.json", manifest.to_string().as_bytes()),
            ok(&format!("/9.9.9/{platform}/{name}"), bin),
        ]);
        let dir =
            std::env::temp_dir().join(format!("calcifer-install-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        (base, dir)
    }

    fn no() -> AtomicBool {
        AtomicBool::new(false)
    }

    #[test]
    fn install_rejects_bad_download() {
        let (base, dir) = dist(
            b"#!/bin/sh\necho bad\n",
            b"#!/bin/sh\necho good, but other\n",
            "bad",
        );
        let err = fetch_claude(&base, &dir, &no(), &|_| {}).unwrap_err();
        assert!(err.contains("공식 파일과 달라서"), "{err}");
        let left = std::fs::read_dir(&dir).map(|d| d.count()).unwrap_or(0);
        assert_eq!(left, 0, "맞지 않는 파일은 남기지 않아요");
    }

    #[test]
    fn install_keeps_a_verified_download_under_a_fresh_name() {
        let bin = b"#!/bin/sh\necho ok\n";
        let (base, dir) = dist(bin, bin, "good");
        let steps = std::sync::Mutex::new(vec![]);
        let a = fetch_claude(&base, &dir, &no(), &|s| steps.lock().unwrap().push(s)).unwrap();
        let b = fetch_claude(&base, &dir, &no(), &|_| {}).unwrap();
        assert_ne!(a, b, "겹쳐 받아도 서로 덮어쓰지 않아요");
        assert_eq!(std::fs::read(&a).unwrap(), bin);
        assert!(steps.lock().unwrap().iter().any(|s| s.contains("확인 중")));
        sweep(&dir, "codex-install-");
        assert_eq!(
            std::fs::read_dir(&dir).unwrap().count(),
            2,
            "다른 서비스 파일은 두어요"
        );
        sweep(&dir, "claude-");
        assert_eq!(
            std::fs::read_dir(&dir).unwrap().count(),
            0,
            "남은 받은 파일은 치워요"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn download_stops_when_cancelled_or_too_big() {
        let (base, dir) = dist(b"#!/bin/sh\n", b"#!/bin/sh\n", "cancel");
        let yes = AtomicBool::new(true);
        assert_eq!(
            fetch_claude(&base, &dir, &yes, &|_| {}).unwrap_err(),
            CANCELLED
        );
        let big = fake_dist(vec![ok("/x", &[0u8; 100])]);
        let err = get(&format!("{big}/x"), &[], 10, &no(), &mut |_, _| {}).unwrap_err();
        assert!(err.contains("커서"), "넘친 내용을 잘라 쓰지 않아요: {err}");
    }

    #[test]
    fn final_address_host_is_checked() {
        let target = fake_dist(vec![ok("/x", b"script")]);
        let hop = fake_dist(vec![(
            "/go".into(),
            "302 Found",
            format!("Location: {target}/x\r\n"),
            vec![],
        )]);
        // 시험은 127.0.0.1 http 만 허용 — 넘김 뒤 호스트가 허용 목록 밖이면 거절하는지는 https 실주소 대신 호스트 검사로 본다
        assert_eq!(
            host_of("https://releases.openai.com/codex/install.sh"),
            "releases.openai.com"
        );
        assert_eq!(host_of("https://user@evil.example:443/x"), "evil.example");
        assert!(get(&format!("{hop}/go"), &[], 100, &no(), &mut |_, _| {}).is_ok());
        assert!(
            get(
                "http://example.com/x",
                &["example.com"],
                10,
                &no(),
                &mut |_, _| {}
            )
            .is_err()
        );
    }

    #[test]
    fn manifest_and_version_are_strict() {
        let sum = "a".repeat(64);
        let bad = serde_json::json!({"platforms": {"darwin-arm64": {"binary": "../evil", "checksum": sum}}});
        assert!(parse_manifest(bad.to_string().as_bytes(), "darwin-arm64").is_err());
        assert!(parse_manifest(b"{}", "darwin-arm64").is_err());
        assert!(version_ok("2.1.347") && version_ok("2.1.0-beta.1"));
        for v in ["..", "1..", "1.2", "1.2.3/..", "1.2.3-a..b", "a.b.c"] {
            assert!(!version_ok(v), "{v}");
        }
    }

    #[test]
    fn 구글_로그인_동의에만_y_로_답한다() {
        assert!(google_consent(
            "Opening authentication page in your browser. Do you want to continue? [Y/n]: "
        ));
        assert!(!google_consent(
            "Authentication required for MCP Server: 'x'\nOpening authentication page in your browser. Do you want to continue? [Y/n]: "
        ));
        assert!(!google_consent("Do you want to continue? [Y/n]: "));
        assert!(!google_consent(
            "Opening authentication page in your browser."
        ));
    }

    #[test]
    fn login_output_is_read() {
        assert!(asks_code("Paste code here if prompted > "));
        assert!(!asks_code("Opening browser to sign in"));
        assert_eq!(
            first_url("Visit: https://claude.ai/oauth/authorize?code=true&x=1\n").as_deref(),
            Some("https://claude.ai/oauth/authorize?code=true&x=1")
        );
        assert_eq!(
            first_url("https://claude.ai/oauth/auth"),
            None,
            "끝나지 않은 주소는 확정하지 않아요"
        );
        assert_eq!(
            first_url("https://claude.ai/a\u{1b}[0m\n").as_deref(),
            Some("https://claude.ai/a"),
            "색 코드는 주소에 넣지 않아요"
        );
        assert_eq!(
            login_url(
                ServiceId::Claude,
                "see https://docs.example.com/x then https://claude.ai/oauth?a=1\n"
            )
            .as_deref(),
            Some("https://claude.ai/oauth?a=1"),
            "앞의 다른 주소는 지나쳐요"
        );
        assert!(login_host_ok(ServiceId::Claude, "claude.ai"));
        assert!(login_host_ok(ServiceId::Codex, "auth.openai.com"));
        assert!(!login_host_ok(ServiceId::Claude, "evilclaude.ai"));
        assert!(!code_ok("a\tb") && !code_ok("  ") && code_ok(" abc "));
    }

    #[test]
    fn long_multibyte_output_is_trimmed_on_char_boundaries() {
        let mut t = "⠋".repeat(3000);
        keep_tail(&mut t, 2000);
        assert!(t.len() <= 4002 && t.chars().all(|c| c == '⠋'));
    }

    #[test]
    fn setup_failures_say_what_to_do_next() {
        let f = setup_fail(SetupFail::Exit("Error: EACCES".into()));
        assert!(f.message.contains("직접 설치하는 방법") && !f.message.contains("EACCES"));
        assert_eq!(f.detail.as_deref(), Some("Error: EACCES"));
        assert!(Fail::from(CANCELLED).cancelled);
    }
}
