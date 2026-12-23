//! 기능마다 미리 있어야 하는 프로그램을 앱 안에서 준비한다(이슈 404). 화면 안내가 "터미널을 열어…"로 끝나지 않게.
//! - Node.js: 공식 배포처(nodejs.org)의 LTS 설치 파일을 받아 확인값(SHASUMS256.txt)을 맞추고,
//!   설치 파일 서명(맥 Node.js Foundation, 윈도 OpenJS Foundation)까지 본 뒤 운영체제의 설치 창을 띄운다. 관리자 암호는 그 창이 묻는다.
//! - git(맥): 시스템의 개발 도구 설치 창(`xcode-select --install`)을 띄운다.
//! - GitHub 로그인: gh 의 브라우저 로그인(기기 코드)을 돌려 코드와 주소를 화면에 넘긴다. 코드는 화면에만 보인다.
//! - gh 가 없으면(이슈 414): GitHub 공식 릴리스의 zip 을 받아 확인값(checksums.txt)을 맞추고, 실행 파일 서명이
//!   GitHub(맥은 Developer ID 팀 VEKTX9H2N7, 윈도는 GitHub, Inc.)인지 본 뒤 `~/.local/bin` 에 둔다. 관리자 암호가 필요 없다.
//!   맥 설치 파일(.pkg)은 서명이 없어서(2026-12-21 v2.108.0 확인) zip 안의 서명된 실행 파일을 쓴다.
//! - Chrome: 있는지만 본다(설치는 공식 내려받기 페이지로 보낸다).
//!
//! 받는 곳·방법: nodejs.org/dist/index.json·SHASUMS256.txt, cli.github.com/manual/gh_auth_login,
//! github.com/cli/cli/releases/latest(→ /releases/tag/v<버전>)·gh_<버전>_checksums.txt (2026-12-21 확인)

use crate::engine;
use crate::install;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::AtomicBool;
use std::time::Duration;
use tokio::io::AsyncReadExt;
use tokio::sync::mpsc;

const NODE_DIST: &str = "https://nodejs.org/dist";
const NODE_HOSTS: &[&str] = &["nodejs.org"];
/// 맥 설치 파일에 붙어 있어야 하는 서명
const NODE_SIGNER: &str = "Developer ID Installer: Node.js Foundation (";
/// 윈도 설치 파일(msi)의 게시자. 맥과 달리 OpenJS Foundation 이다(2026-12-23 v26.15.1 확인, 이슈 416)
const NODE_PUBLISHER: &str = "OpenJS Foundation";
/// 윈도 gh.exe 의 게시자(2026-12-23 v2.108.0 확인)
const GH_PUBLISHER: &str = "GitHub, Inc.";
/// 받을 LTS 의 가장 낮은 큰 버전
const MIN_LTS: u32 = 20;

/// 최신 릴리스 페이지. 넘겨진 마지막 주소(/releases/tag/v2.108.0)에서 버전을 읽는다.
/// api.github.com 은 로그인 없이 IP 당 한 시간 60번이라 회사·학교처럼 IP 를 나눠 쓰는 곳에서 막히기 쉽다(#414 리뷰)
const GH_LATEST: &str = "https://github.com/cli/cli/releases/latest";
const GH_DOWNLOAD: &str = "https://github.com/cli/cli/releases/download";
/// 릴리스 파일은 github.com 에서 아래 저장소로 넘겨진다
const GH_HOSTS: &[&str] = &[
    "github.com",
    "release-assets.githubusercontent.com",
    "objects.githubusercontent.com",
];
/// 맥 gh 실행 파일이 맞춰야 하는 서명: 이름이 gh 이고, Apple 이 낸 Developer ID 인증서이고 GitHub 팀(VEKTX9H2N7)
const GH_REQUIREMENT: &str = "identifier \"gh\" and anchor apple generic and certificate 1[field.1.2.840.113635.100.6.2.6] exists and certificate leaf[field.1.2.840.113635.100.6.1.13] exists and certificate leaf[subject.OU] = \"VEKTX9H2N7\"";
const GH_NAME: &str = if cfg!(windows) { "gh.exe" } else { "gh" };
/// gh 실행 파일 크기 한도(지금 약 50MB)
const GH_EXE_LIMIT: u64 = 200 << 20;

/// `pkgutil --check-signature` 출력이 Apple 이 배포용으로 낸 Node.js Foundation 서명인지 줄 단위로 본다.
/// 앱이 받은 파일에는 격리 속성이 없어 Gatekeeper 가 보지 않으므로 이것이 출처 확인이다(#404 보안 리뷰)
pub fn signature_ok(out: &str) -> bool {
    let lines: Vec<&str> = out.lines().map(str::trim).collect();
    let status = lines.iter().any(|l| {
        *l == "Status: signed by a developer certificate issued by Apple for distribution"
    });
    let chain: Vec<&str> = lines
        .iter()
        .filter_map(|l| {
            let (n, rest) = l.split_once(". ")?;
            n.parse::<u32>().ok().map(|_| rest)
        })
        .collect();
    status
        && chain.first().is_some_and(|c| c.starts_with(NODE_SIGNER))
        && chain.last() == Some(&"Apple Root CA")
}
/// GitHub 기기 코드 로그인 주소(gh 가 알려 주는 것 중 이것만 연다)
const GH_DEVICE_URL: &str = "https://github.com/login/device";
/// 기기 코드는 15분 동안 쓸 수 있다
const GH_LIMIT: Duration = Duration::from_secs(15 * 60);

/// 화면이 보는 준비 상태
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Status {
    /// 찾은 Node.js 버전(v22.12.0). 없으면 None
    pub node: Option<String>,
    /// 큰 버전 숫자(없으면 0). Gemini CLI 는 20, 웹사이트 조작은 18 이상
    pub node_major: u32,
    pub chrome: bool,
    /// 이 컴퓨터에서 Node.js 설치 창을 띄울 수 있는지(맥·윈도)
    pub node_installable: bool,
    /// git 이 없을 때 앱이 설치 창을 띄울 수 있는지(맥)
    pub git_installable: bool,
    /// gh 가 없을 때 앱이 받아 둘 수 있는지(맥·윈도)
    pub gh_installable: bool,
}

pub fn status() -> Status {
    let node = node_version();
    Status {
        node_major: node.as_deref().map(major).unwrap_or(0),
        node,
        chrome: chrome(),
        node_installable: node_file("v22.0.0").is_some(),
        git_installable: cfg!(target_os = "macos"),
        gh_installable: gh_file("2.0.0").is_some(),
    }
}

/// 이 컴퓨터에서 가장 새 Node.js 버전(v22.12.0). 없으면 None
pub fn node_version() -> Option<String> {
    engine::best_node().map(|(_, v)| v)
}

/// 가장 새 Node.js 옆의 npm(그 Node 로 Gemini CLI 를 깔게). 없으면 찾는 순서의 첫 npm
pub fn npm_for_best_node() -> Option<PathBuf> {
    let beside = engine::best_node().and_then(|(node, _)| {
        let dir = node.parent()?.to_path_buf();
        ["npm", "npm.cmd"]
            .iter()
            .map(|n| dir.join(n))
            .find(|p| p.is_file())
    });
    beside.or_else(|| engine::executable("npm"))
}

/// "v22.12.0" → 22. 읽지 못하면 0
pub fn major(v: &str) -> u32 {
    v.trim()
        .trim_start_matches('v')
        .split('.')
        .next()
        .and_then(|m| m.parse().ok())
        .unwrap_or(0)
}

/// Chrome 이 깔려 있는지(웹사이트 대신 조작이 쓰는 브라우저)
pub fn chrome() -> bool {
    let mut places: Vec<PathBuf> = vec![];
    if cfg!(target_os = "macos") {
        places.push("/Applications/Google Chrome.app".into());
        if let Some(h) = std::env::home_dir() {
            places.push(h.join("Applications/Google Chrome.app"));
        }
    } else if cfg!(windows) {
        for var in ["PROGRAMFILES", "PROGRAMFILES(X86)", "LOCALAPPDATA"] {
            if let Some(d) = std::env::var_os(var) {
                places.push(PathBuf::from(d).join("Google/Chrome/Application/chrome.exe"));
            }
        }
    } else {
        return ["google-chrome", "google-chrome-stable"]
            .iter()
            .any(|n| engine::executable(n).is_some());
    }
    places.iter().any(|p| p.exists())
}

/// 맥에서 git 이 없을 때 시스템의 개발 도구 설치 창을 띄운다. 창은 운영체제가 띄우고 바로 돌아온다
pub fn start_git_install() -> Result<(), String> {
    if !cfg!(target_os = "macos") {
        return Err(crate::tr!(
            "이 컴퓨터에서는 설치 창을 띄울 수 없어요. git 내려받기 페이지에서 설치해 주세요."
        )
        .into());
    }
    engine::launch(Path::new("/usr/bin/xcode-select"), &["--install".as_ref()])
        .map_err(|_| crate::tr!("설치 창을 띄우지 못했어요. 다시 눌러 주세요.").into())
}

/// 이 컴퓨터에 맞는 Node.js 설치 파일 이름. 설치 창을 띄울 수 없는 운영체제면 None
pub fn node_file(version: &str) -> Option<String> {
    if cfg!(target_os = "macos") {
        return Some(format!("node-{version}.pkg"));
    }
    if cfg!(windows) {
        let arch = match std::env::consts::ARCH {
            "x86_64" => "x64",
            "aarch64" => "arm64",
            _ => return None,
        };
        return Some(format!("node-{version}-{arch}.msi"));
    }
    None
}

/// 배포처 목록(index.json)에서 가장 새 LTS 버전. 버전 꼴이 아니면 건너뛴다(보안 리뷰: 경로 조각 막기)
pub fn pick_lts(index: &str) -> Option<String> {
    let list: Vec<serde_json::Value> = serde_json::from_str(index).ok()?;
    list.iter().find_map(|e| {
        let v = e["version"].as_str()?;
        let lts = !matches!(
            e["lts"],
            serde_json::Value::Bool(false) | serde_json::Value::Null
        );
        // 큰 버전 하한: 배포 목록이 옛 버전을 가리켜도 내려가지 않는다(#404 보안 리뷰)
        (lts && v.starts_with('v') && install::version_ok(&v[1..]) && major(v) >= MIN_LTS)
            .then(|| v.to_string())
    })
}

/// SHASUMS256.txt 에서 그 파일의 확인값(소문자 64자)
pub fn sum_for(sums: &str, file: &str) -> Option<String> {
    sums.lines().find_map(|l| {
        let (sum, name) = l.split_once("  ")?;
        (name.trim() == file && sum.len() == 64 && sum.bytes().all(|b| b.is_ascii_hexdigit()))
            .then(|| sum.to_ascii_lowercase())
    })
}

/// Node.js LTS 를 받아 확인하고 설치 창을 띄운다. 오래 걸리니 블로킹 자리에서 부른다.
/// 받은 파일은 설치 창이 쓰는 동안 남겨 두고, 다음에 다시 누를 때 치운다
pub fn install_node(data: &Path, cancel: &AtomicBool) -> Result<String, String> {
    install_node_from(NODE_DIST, NODE_HOSTS, data, cancel, &|p| open_installer(p))
}

fn install_node_from(
    dist: &str,
    hosts: &[&str],
    data: &Path,
    cancel: &AtomicBool,
    open: &dyn Fn(&Path) -> Result<(), String>,
) -> Result<String, String> {
    let mut quiet = |_: u64, _: Option<u64>| {};
    let index = install::get(
        &format!("{dist}/index.json"),
        hosts,
        8 << 20,
        cancel,
        &mut quiet,
    )?;
    let version = pick_lts(&String::from_utf8_lossy(&index)).ok_or_else(|| {
        crate::tr!("배포처에서 올바른 버전을 받지 못했어요. 잠시 뒤 다시 눌러 주세요.").to_string()
    })?;
    let file = node_file(&version).ok_or_else(|| {
        crate::tr!(
            "이 컴퓨터에서는 설치 창을 띄울 수 없어요. Node.js 내려받기 페이지에서 설치해 주세요."
        )
        .to_string()
    })?;
    let sums = install::get(
        &format!("{dist}/{version}/SHASUMS256.txt"),
        hosts,
        1 << 20,
        cancel,
        &mut quiet,
    )?;
    let sum = sum_for(&String::from_utf8_lossy(&sums), &file)
        .ok_or_else(|| install::bad_file().to_string())?;
    let bytes = install::get(
        &format!("{dist}/{version}/{file}"),
        hosts,
        300 << 20,
        cancel,
        &mut quiet,
    )?;
    if !install::checksum_ok(&bytes, &sum) {
        return Err(install::bad_file().into());
    }
    let dir = data.join("downloads");
    // 설치 창이 아직 쓰고 있을 수 있는 최근 파일은 두고, 한 시간 넘은 것만 치운다
    install::sweep_older(&dir, "node-lts-", Duration::from_secs(3600));
    let ext = if file.ends_with(".msi") {
        ".msi"
    } else {
        ".pkg"
    };
    let path = install::save_new(&dir, "node-lts", ext, &bytes, false)?;
    if let Err(e) = open(&path) {
        let _ = std::fs::remove_file(&path);
        return Err(e);
    }
    Ok(crate::tr!(
        "Node.js {version} 설치 창을 띄웠어요. 설치 창에서 끝까지 진행한 뒤 '다시 확인'을 눌러 주세요.",
        version
    ))
}

/// 운영체제의 설치 창을 띄운다. 맥은 설치 파일 서명이 Node.js Foundation 인지 먼저 본다
fn open_installer(path: &Path) -> Result<(), String> {
    check_installer(path)?;
    let failed = || crate::tr!("설치 창을 띄우지 못했어요. 다시 눌러 주세요.").to_string();
    if cfg!(target_os = "macos") {
        engine::launch(Path::new("/usr/bin/open"), &[path.as_os_str()]).map_err(|_| failed())
    } else {
        let msiexec = system32().join("msiexec.exe");
        engine::launch(&msiexec, &["/i".as_ref(), path.as_os_str()]).map_err(|_| failed())
    }
}

/// 설치 파일이 Node.js 배포처의 서명인지 본다
fn check_installer(path: &Path) -> Result<(), String> {
    if !cfg!(target_os = "macos") {
        return check_publisher(path, NODE_PUBLISHER);
    }
    let out = engine::quick_output(
        Path::new("/usr/sbin/pkgutil"),
        &["--check-signature".as_ref(), path.as_os_str()],
    );
    match out {
        Some(o) if o.status.success() && signature_ok(&String::from_utf8_lossy(&o.stdout)) => {
            Ok(())
        }
        _ => Err(install::bad_file().into()),
    }
}

/// 윈도의 게시자 서명(Authenticode)이 `org` 의 것인지 본다. 확인하지 못해도 거절한다.
/// 경로는 환경 변수로 넘긴다: 명령 글에 넣으면 따옴표·대괄호가 든 경로가 명령으로 읽힌다
fn check_publisher(path: &Path, org: &str) -> Result<(), String> {
    const SCRIPT: &str = "$s = Get-AuthenticodeSignature -LiteralPath $env:CALCIFER_SIGNED_FILE; \"$($s.Status)\"; $s.SignerCertificate.Subject";
    let mut cmd = engine::std_command(system32().join("WindowsPowerShell/v1.0/powershell.exe"));
    cmd.args(["-NoProfile", "-NonInteractive", "-Command", SCRIPT])
        .env("CALCIFER_SIGNED_FILE", path)
        // 새 PowerShell(pwsh)에서 앱을 띄웠으면 그쪽 모듈 폴더가 섞여 서명 명령을 읽지 못한다
        .env_remove("PSModulePath");
    match engine::std_output_within(&mut cmd, Duration::from_secs(60)) {
        Ok(Some(o)) if signed_by(&String::from_utf8_lossy(&o.stdout), org) => Ok(()),
        _ => Err(install::bad_file().into()),
    }
}

fn system32() -> PathBuf {
    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    PathBuf::from(root).join("System32")
}

/// [`check_publisher`] 의 출력(첫 줄 상태, 다음 줄 인증서 이름)이 올바른 서명이고 조직(O)이 `org` 뿐인지.
/// CN 은 보지 않는다: 인증 기관이 확인해 주는 값은 조직 이름이다
pub fn signed_by(out: &str, org: &str) -> bool {
    let (status, name) = out.split_once('\n').unwrap_or((out, ""));
    let orgs: Vec<String> = name_parts(name)
        .into_iter()
        .filter_map(|(k, v)| (k == "O").then_some(v))
        .collect();
    status.trim() == "Valid" && !orgs.is_empty() && orgs.iter().all(|o| o == org)
}

/// 인증서 이름(`CN="GitHub, Inc.", O=…`)을 항목으로 나눈다. 따옴표 안의 구분자는 값이고 `""` 는 따옴표 한 글자다
fn name_parts(name: &str) -> Vec<(String, String)> {
    let mut parts = vec![String::new()];
    let mut quoted = false;
    for c in name.chars() {
        match c {
            ',' | ';' | '+' | '\r' | '\n' if !quoted => parts.push(String::new()),
            _ => {
                quoted ^= c == '"';
                parts.last_mut().unwrap().push(c);
            }
        }
    }
    parts
        .iter()
        .filter_map(|p| p.split_once('='))
        .map(|(k, v)| {
            let v = v.trim();
            let inner = v.strip_prefix('"').and_then(|v| v.strip_suffix('"'));
            let v = inner.map_or(v.to_string(), |v| v.replace("\"\"", "\""));
            (k.trim().to_string(), v)
        })
        .collect()
}

/// 최신 릴리스 주소(…/releases/tag/v2.108.0)에서 버전(2.108.0)을 읽는다. 숫자 세 마디 꼴이 아니면 None
pub fn gh_version(tag_url: &str) -> Option<String> {
    let (_, tag) = tag_url.split_once("/releases/tag/")?;
    let ver = tag.split(['?', '#']).next()?.strip_prefix('v')?;
    let parts: Vec<&str> = ver.split('.').collect();
    (parts.len() == 3
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.len() <= 6 && p.bytes().all(|b| b.is_ascii_digit())))
    .then(|| ver.to_string())
}

/// 이 컴퓨터에 맞는 gh zip 이름(gh_2.108.0_macOS_arm64.zip). 받아 둘 수 없는 운영체제면 None
pub fn gh_file(version: &str) -> Option<String> {
    let os = if cfg!(target_os = "macos") {
        "macOS"
    } else if cfg!(windows) {
        "windows"
    } else {
        return None;
    };
    let arch = match std::env::consts::ARCH {
        "aarch64" => "arm64",
        "x86_64" => "amd64",
        "x86" if cfg!(windows) => "386",
        _ => return None,
    };
    Some(format!("gh_{version}_{os}_{arch}.zip"))
}

/// gh 를 둘 곳: 내 폴더의 `.local/bin`(실행 파일 찾는 순서에 있다)
pub fn gh_dir() -> Option<PathBuf> {
    std::env::home_dir().map(|h| h.join(".local").join("bin"))
}

/// gh 를 받는 곳과 받은 파일을 확인하는 방법(시험은 가짜 배포처)
struct GhSource<'a> {
    latest: &'a str,
    download: &'a str,
    hosts: &'a [&'a str],
    check: &'a dyn Fn(&Path) -> Result<(), String>,
}

const GH: GhSource = GhSource {
    latest: GH_LATEST,
    download: GH_DOWNLOAD,
    hosts: GH_HOSTS,
    check: &check_gh_signature,
};

/// 앱이 둔 gh 하나. 파일이 이 확인값 그대로일 때만 앱이 둔 것으로 본다(사용자가 바꿔 놓았으면 건드리지 않게)
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct PlacedGh {
    version: String,
    sha256: String,
}

/// 새 gh 가 있을 때의 지금 버전과 새 버전
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct GhUpdate {
    now: String,
    latest: String,
}

/// 앱이 둔 gh 를 적어 두는 파일
fn gh_book(data: &Path) -> PathBuf {
    data.join("gh.json")
}

/// gh 를 받아 확인하고 내 폴더에 둔다. 오래 걸리니 블로킹 자리에서 부른다.
/// 그사이 다른 곳(다른 칸·터미널)에서 gh 가 생겼으면 받지 않고 준비됐다고 알린다
pub fn install_gh(data: &Path, cancel: &AtomicBool) -> Result<String, String> {
    if engine::executable("gh").is_some() {
        return Ok(crate::tr!(
            "GitHub 연결 프로그램(gh)이 이미 있어요. 이어서 GitHub 에 로그인해 주세요."
        )
        .to_string());
    }
    install_gh_from(&GH, &my_gh_dir()?, &gh_book(data), cancel)
}

/// 앱이 둔 gh 보다 새 버전이 있는지(이슈 417). 앱이 두지 않은 gh(brew 등)이면 배포처에 묻지도 않는다
pub fn gh_update(data: &Path) -> Result<Option<GhUpdate>, String> {
    gh_update_from(&GH, &my_gh_dir()?, &gh_book(data))
}

/// 앱이 둔 gh 를 새 버전으로 바꾼다. 받아서 확인하는 길은 [`install_gh`] 와 같다
pub fn update_gh(data: &Path, cancel: &AtomicBool) -> Result<String, String> {
    update_gh_from(&GH, &my_gh_dir()?, &gh_book(data), cancel)
}

fn my_gh_dir() -> Result<PathBuf, String> {
    gh_dir().ok_or_else(|| crate::tr!("내 폴더를 찾지 못했어요.").to_string())
}

fn install_gh_from(
    from: &GhSource,
    dir: &Path,
    book: &Path,
    cancel: &AtomicBool,
) -> Result<String, String> {
    let dest = dir.join(GH_NAME);
    if dest.symlink_metadata().is_ok() {
        return Err(gh_taken(&dest));
    }
    let version = latest_gh(from)?;
    let exe = fetch_gh(from, &version, cancel)?;
    let new = placed(&version, &exe);
    put_gh(from, dir, &exe, |tmp| {
        write_book(book, &[&new])?;
        // hard_link 는 이미 있으면 실패한다: 그사이 생긴 파일을 덮지 않는다
        std::fs::hard_link(tmp, &dest).map_err(|e| {
            if e.kind() == std::io::ErrorKind::AlreadyExists {
                gh_taken(&dest)
            } else {
                crate::tr!("파일을 쓰지 못했어요: {e}", e).to_string()
            }
        })
    })?;
    Ok(crate::tr!(
        "GitHub 연결 프로그램(gh) {version} 을 준비했어요. 이어서 GitHub 에 로그인해 주세요.",
        version
    ))
}

fn gh_update_from(from: &GhSource, dir: &Path, book: &Path) -> Result<Option<GhUpdate>, String> {
    let Some(old) = my_gh(&dir.join(GH_NAME), book) else {
        return Ok(None);
    };
    let latest = latest_gh(from)?;
    Ok(newer(&latest, &old.version).then_some(GhUpdate {
        now: old.version,
        latest,
    }))
}

fn update_gh_from(
    from: &GhSource,
    dir: &Path,
    book: &Path,
    cancel: &AtomicBool,
) -> Result<String, String> {
    let dest = dir.join(GH_NAME);
    let not_mine = || {
        crate::tr!(
            "앱이 받아 둔 gh 가 아니라서 바꾸지 않았어요. 설치한 방법으로 업데이트해 주세요."
        )
        .to_string()
    };
    let old = my_gh(&dest, book).ok_or_else(not_mine)?;
    let version = latest_gh(from)?;
    if !newer(&version, &old.version) {
        return Ok(crate::tr!("지금 쓰는 gh 가 가장 새 버전이에요.").to_string());
    }
    let exe = fetch_gh(from, &version, cancel)?;
    let new = placed(&version, &exe);
    put_gh(from, dir, &exe, |tmp| {
        // 받는 사이 사용자가 바꿔 놓았으면 그대로 둔다
        if my_gh(&dest, book).as_ref() != Some(&old) {
            return Err(not_mine());
        }
        // 바꾸기 전에 둘 다 적는다: 어느 쪽에서 꺼져도 남은 파일이 앱이 둔 것으로 남는다
        write_book(book, &[&new, &old])?;
        std::fs::rename(tmp, &dest).map_err(|e| {
            if e.kind() == std::io::ErrorKind::PermissionDenied {
                crate::tr!("gh 를 바꾸지 못했어요. gh 를 쓰는 일이 끝난 뒤 다시 눌러 주세요.")
                    .to_string()
            } else {
                crate::tr!("파일을 쓰지 못했어요: {e}", e).to_string()
            }
        })
    })?;
    Ok(crate::tr!("gh 를 {version} 으로 업데이트했어요.", version))
}

/// 최신 릴리스의 버전
fn latest_gh(from: &GhSource) -> Result<String, String> {
    gh_version(&install::landing(from.latest, from.hosts)?).ok_or_else(|| {
        crate::tr!("배포처에서 올바른 버전을 받지 못했어요. 잠시 뒤 다시 눌러 주세요.").to_string()
    })
}

/// 그 버전의 zip 을 받아 확인값을 맞추고 gh 실행 파일을 꺼낸다
fn fetch_gh(from: &GhSource, version: &str, cancel: &AtomicBool) -> Result<Vec<u8>, String> {
    let mut quiet = |_: u64, _: Option<u64>| {};
    let file = gh_file(version).ok_or_else(|| {
        crate::tr!("이 컴퓨터에서는 앱이 받아 둘 수 없어요. 설치 안내 페이지를 봐 주세요.")
            .to_string()
    })?;
    let at = format!("{}/v{version}", from.download);
    let sums = install::get(
        &format!("{at}/gh_{version}_checksums.txt"),
        from.hosts,
        1 << 20,
        cancel,
        &mut quiet,
    )?;
    let sum = sum_for(&String::from_utf8_lossy(&sums), &file)
        .ok_or_else(|| install::bad_file().to_string())?;
    let bytes = install::get(
        &format!("{at}/{file}"),
        from.hosts,
        200 << 20,
        cancel,
        &mut quiet,
    )?;
    if !install::checksum_ok(&bytes, &sum) {
        return Err(install::bad_file().into());
    }
    gh_from_zip(&bytes, &file, GH_NAME).ok_or_else(|| install::bad_file().to_string())
}

/// 같은 폴더에 새 이름으로 쓰고 서명을 본 뒤 `place` 가 제 이름으로 옮긴다(반쯤 쓴 파일이 gh 로 잡히지 않게).
/// 앱이 쓰다 꺼져 남은 임시 파일은 다음에 치운다
fn put_gh(
    from: &GhSource,
    dir: &Path,
    exe: &[u8],
    place: impl FnOnce(&Path) -> Result<(), String>,
) -> Result<(), String> {
    std::fs::create_dir_all(dir)
        .map_err(|e| crate::tr!("내려받을 폴더를 만들지 못했어요: {e}", e))?;
    install::sweep_older(dir, ".gh-new-", Duration::from_secs(3600));
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp = dir.join(format!(".gh-new-{}-{nanos}", std::process::id()));
    let done = write_exe(&tmp, exe)
        .map_err(|e| crate::tr!("파일을 쓰지 못했어요: {e}", e).to_string())
        .and_then(|_| (from.check)(&tmp))
        .and_then(|_| place(&tmp));
    let _ = std::fs::remove_file(&tmp);
    done
}

fn placed(version: &str, exe: &[u8]) -> PlacedGh {
    PlacedGh {
        version: version.into(),
        sha256: install::sha256(exe),
    }
}

fn write_book(book: &Path, items: &[&PlacedGh]) -> Result<(), String> {
    let text = serde_json::to_string(items).unwrap_or_default();
    crate::store::write_atomic(book, &text, true)
        .map_err(|e| crate::tr!("파일을 쓰지 못했어요: {e}", e).to_string())
}

/// 그 자리의 gh 가 앱이 둔 것이면 그 기록. 링크이거나 내용이 다르면(사용자가 둔 것) None
fn my_gh(dest: &Path, book: &Path) -> Option<PlacedGh> {
    let items: Vec<PlacedGh> = crate::store::read_json_or_keep(book)?;
    let meta = dest.symlink_metadata().ok()?;
    if !meta.is_file() || meta.len() > GH_EXE_LIMIT {
        return None;
    }
    let sum = install::sha256(&std::fs::read(dest).ok()?);
    items.into_iter().find(|p| p.sha256 == sum)
}

/// `a` 가 `b` 보다 새 버전인지. 숫자 세 마디가 아니면 아니다
fn newer(a: &str, b: &str) -> bool {
    let parts = |v: &str| -> Option<[u32; 3]> {
        let n: Vec<u32> = v
            .split('.')
            .map(|p| p.parse().ok())
            .collect::<Option<_>>()?;
        n.try_into().ok()
    };
    matches!((parts(a), parts(b)), (Some(a), Some(b)) if a > b)
}

/// 둘 자리에 이미 무언가 있을 때(망가진 gh·링크). 덮지 않는다
fn gh_taken(dest: &Path) -> String {
    crate::tr!(
        "'{path}' 에 이미 gh 파일이 있어요. 그 파일을 지우거나 고친 뒤 다시 눌러 주세요.",
        path = dest.display()
    )
}

/// zip 에서 gh 하나만 꺼낸다: 맥은 `<zip 이름>/bin/gh`, 윈도 zip 은 맨 위 폴더가 없어 `bin/gh.exe`(v2.108.0 확인). 없거나 한도를 넘으면 None
fn gh_from_zip(bytes: &[u8], file: &str, name: &str) -> Option<Vec<u8>> {
    use std::io::Read;
    let want = if cfg!(windows) {
        format!("bin/{name}")
    } else {
        format!("{}/bin/{name}", file.strip_suffix(".zip")?)
    };
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).ok()?;
    let entry = z.by_name(&want).ok()?;
    if !entry.is_file() || entry.size() > GH_EXE_LIMIT {
        return None;
    }
    let mut out = vec![];
    entry.take(GH_EXE_LIMIT + 1).read_to_end(&mut out).ok()?;
    (out.len() as u64 <= GH_EXE_LIMIT).then_some(out)
}

/// 새 파일로만 쓴다(있던 것을 따라가거나 덮지 않게). 유닉스는 실행 권한(755)
fn write_exe(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        o.mode(0o755);
    }
    let mut f = o.open(path)?;
    f.write_all(bytes)?;
    f.sync_all()
}

/// 맥은 실행 파일 서명이 GitHub 의 Developer ID 인지 `codesign` 으로, 윈도는 게시자가 GitHub 인지 본다
fn check_gh_signature(path: &Path) -> Result<(), String> {
    if !cfg!(target_os = "macos") {
        return check_publisher(path, GH_PUBLISHER);
    }
    let req = format!("-R={GH_REQUIREMENT}");
    let out = engine::quick_output(
        Path::new("/usr/bin/codesign"),
        &[
            "--verify".as_ref(),
            "--strict".as_ref(),
            req.as_ref(),
            path.as_os_str(),
        ],
    )
    .ok_or_else(|| install::bad_file().to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err(install::bad_file().into())
    }
}

/// GitHub 로그인 중에 화면에 알리는 것
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum GhEvent {
    /// 브라우저에 넣을 한 번 쓰는 코드와 그 주소
    Code { code: String, url: String },
    Done {
        ok: bool,
        cancelled: bool,
        message: String,
    },
}

/// `gh auth setup-git`: git 이 github.com 에 gh 로그인을 쓰게 한다(대화형 로그인이 묻고 하는 일). 실패해도 로그인은 된 것이라 넘어간다
async fn setup_git(gh: &Path) {
    let mut cmd = engine::command(gh);
    cmd.args(["auth", "setup-git", "--hostname", "github.com"]);
    let _ = engine::output_within(&mut cmd, Duration::from_secs(20)).await;
}

/// gh 출력에서 기기 코드(ABCD-1234)와 로그인 주소를 찾는다. 주소는 정해진 GitHub 주소만 받는다
pub fn device_code(text: &str) -> Option<(String, String)> {
    let at = text.find("one-time code: ")? + "one-time code: ".len();
    let code: String = text[at..].chars().take(9).collect();
    let b = code.as_bytes();
    let ok = b.len() == 9
        && b[4] == b'-'
        && b.iter()
            .enumerate()
            .all(|(i, c)| i == 4 || c.is_ascii_uppercase() || c.is_ascii_digit());
    (ok && text.contains(GH_DEVICE_URL)).then(|| (code, GH_DEVICE_URL.to_string()))
}

/// gh 브라우저 로그인을 돌린다. 화면이 코드를 보여 주고 주소를 열면, 사용자가 브라우저에서 코드를 넣는다.
/// cancel 로 무엇이든 오면 멈춘다. 성공하면 true
pub async fn gh_login(cancel: mpsc::Receiver<()>, on: impl Fn(GhEvent) + Send) -> bool {
    let done = |ok: bool, cancelled: bool, message: &str| {
        on(GhEvent::Done {
            ok,
            cancelled,
            message: message.into(),
        });
        ok
    };
    let Some(exe) = engine::executable("gh") else {
        return done(
            false,
            false,
            crate::tr!("GitHub 연결 프로그램(gh)을 먼저 설치해 주세요."),
        );
    };
    gh_login_with(&exe, cancel, on).await
}

/// [`gh_login`] 의 본체. 시험은 가짜 gh 를 넘긴다
async fn gh_login_with(
    exe: &Path,
    mut cancel: mpsc::Receiver<()>,
    on: impl Fn(GhEvent) + Send,
) -> bool {
    let done = |ok: bool, cancelled: bool, message: &str| {
        on(GhEvent::Done {
            ok,
            cancelled,
            message: message.into(),
        });
        ok
    };
    let mut cmd = engine::command(exe);
    cmd.args([
        "auth",
        "login",
        "--hostname",
        "github.com",
        "--web",
        "--git-protocol",
        "https",
        "--skip-ssh-key",
    ])
    .stdin(Stdio::piped())
    .stdout(Stdio::piped())
    .stderr(Stdio::piped());
    let Ok(mut child) = engine::spawn(&mut cmd) else {
        return done(
            false,
            false,
            crate::tr!("로그인을 시작하지 못했어요. 다시 눌러 주세요."),
        );
    };
    let _stdin = child.stdin.take(); // 닫지 않고 둔다(닫히면 묻는 줄에서 멈출 수 있음)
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
    let (mut tail, mut told) = (String::new(), false);
    let deadline = tokio::time::sleep(GH_LIMIT);
    tokio::pin!(deadline);
    loop {
        tokio::select! {
            Some(chunk) = out.recv() => {
                if tail.len() < 8000 {
                    tail.push_str(&chunk);
                }
                if !told && let Some((code, url)) = device_code(&tail) {
                    told = true;
                    on(GhEvent::Code { code, url });
                }
            }
            Some(()) = cancel.recv() => {
                engine::stop(&mut child).await;
                return done(false, true, crate::tr!("로그인을 취소했어요."));
            }
            st = child.wait() => {
                return if st.is_ok_and(|s| s.success()) {
                    // 비대화 로그인은 'git 에도 쓸까요'를 건너뛴다. 올리기·받기가 같은 로그인을 쓰게 git 에 잇는다(사용자 리뷰)
                    setup_git(exe).await;
                    done(true, false, crate::tr!("GitHub 에 로그인했어요."))
                } else {
                    done(false, false, crate::tr!("GitHub 로그인을 마치지 못했어요. 다시 눌러 주세요."))
                };
            }
            _ = &mut deadline => {
                engine::stop(&mut child).await;
                return done(false, false, crate::tr!("코드를 쓸 수 있는 시간(15분)이 지났어요. 다시 눌러 주세요."));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 가짜 gh: 받은 인자를 적고, auth login 이면 코드 안내를 내고 잠깐 뒤(또는 오래) 끝난다
    #[cfg(unix)]
    fn fake_gh(tag: &str, wait: &str) -> (PathBuf, PathBuf) {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("calcifer-gh-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let log = dir.join("args.log");
        let exe = dir.join("gh");
        std::fs::write(
            &exe,
            format!(
                "#!/bin/sh\necho \"$@\" >> '{}'\nif [ \"$2\" = login ]; then\n  echo '! First copy your one-time code: AB12-CD34' >&2\n  echo 'Open this URL to continue in your web browser: https://github.com/login/device' >&2\n  sleep {wait}\nfi\nexit 0\n",
                log.display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
        (exe, log)
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn gh_로그인_코드를_알리고_끝나면_git_에도_잇는다() {
        let (exe, log) = fake_gh("ok", "0.3");
        let (_tx, rx) = mpsc::channel(1);
        let evs = std::sync::Mutex::new(vec![]);
        let ok = gh_login_with(&exe, rx, |e| evs.lock().unwrap().push(e)).await;
        assert!(ok);
        let evs = evs.into_inner().unwrap();
        assert_eq!(
            evs[0],
            GhEvent::Code {
                code: "AB12-CD34".into(),
                url: GH_DEVICE_URL.into()
            }
        );
        assert!(matches!(evs.last(), Some(GhEvent::Done { ok: true, .. })));
        let args = std::fs::read_to_string(&log).unwrap();
        assert!(
            args.contains("auth login --hostname github.com --web"),
            "{args}"
        );
        assert!(
            args.contains("auth setup-git --hostname github.com"),
            "{args}"
        );
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn gh_로그인_취소하면_끝내고_취소로_알린다() {
        let (exe, log) = fake_gh("cancel", "30");
        let (tx, rx) = mpsc::channel(1);
        let evs = std::sync::Mutex::new(vec![]);
        let started = std::time::Instant::now();
        let run = gh_login_with(&exe, rx, |e| evs.lock().unwrap().push(e));
        // 코드가 화면에 나온 뒤에 취소한다(처음 띄우는 스크립트는 macOS 검사로 늦게 뜰 수 있음)
        let cancel = async {
            for _ in 0..200 {
                if evs
                    .lock()
                    .unwrap()
                    .iter()
                    .any(|e| matches!(e, GhEvent::Code { .. }))
                {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            let _ = tx.send(()).await;
        };
        let (ok, _) = tokio::join!(run, cancel);
        assert!(!ok, "{:?}", evs.lock().unwrap());
        assert!(
            started.elapsed() < Duration::from_secs(20),
            "sleep 30 을 기다리지 않음"
        );
        let evs = evs.into_inner().unwrap();
        assert!(matches!(
            evs.last(),
            Some(GhEvent::Done {
                cancelled: true,
                ..
            })
        ));
        assert!(matches!(evs[0], GhEvent::Code { .. }), "{evs:?}");
        let args = std::fs::read_to_string(&log).unwrap();
        assert!(!args.contains("setup-git"), "취소면 git 에 잇지 않음");
    }

    #[test]
    fn 큰_버전_읽기() {
        assert_eq!(major("v22.12.0"), 22);
        assert_eq!(major("v18.0.0\n"), 18);
        assert_eq!(major("node"), 0);
    }

    #[test]
    fn lts_고르기_버전_꼴이_아니면_건너뜀() {
        let idx = r#"[{"version":"v25.1.0","lts":false},{"version":"v24.../x","lts":"Krypton"},{"version":"v24.11.1","lts":"Krypton"},{"version":"v22.1.0","lts":"Jod"}]"#;
        assert_eq!(pick_lts(idx).as_deref(), Some("v24.11.1"));
        assert_eq!(pick_lts("[]"), None);
        // 옛 LTS 만 가리키면 고르지 않는다(버전 하한)
        let old =
            r#"[{"version":"v18.20.4","lts":"Hydrogen"},{"version":"v16.20.2","lts":"Gallium"}]"#;
        assert_eq!(pick_lts(old), None);
        assert_eq!(pick_lts("이상한 글"), None);
    }

    #[test]
    fn 서명은_배포용_인증서와_nodejs_foundation_과_apple_root_일_때만() {
        let good = "Package \"node.pkg\":\n   Status: signed by a developer certificate issued by Apple for distribution\n   Notarization: trusted by the Apple notary service\n   Signed with a trusted timestamp on: 2025-01-01\n   Certificate Chain:\n    1. Developer ID Installer: Node.js Foundation (HX7739G8FX)\n       Expires: 2027-01-01\n    2. Developer ID Certification Authority\n    3. Apple Root CA\n";
        assert!(signature_ok(good));
        // 자체 서명(Status 가 다름)
        assert!(!signature_ok(&good.replace(
            "issued by Apple for distribution",
            "not trusted by system"
        )));
        // 이름만 같은 다른 체인
        assert!(!signature_ok(
            &good.replace("3. Apple Root CA", "3. Fake Root")
        ));
        // 다른 서명자
        assert!(!signature_ok(
            &good.replace("Node.js Foundation", "Node.js Foundatio")
        ));
        assert!(!signature_ok(""));
    }

    /// 출력은 윈도 러너에서 실제로 받은 것(2026-12-23, gh 2.108.0·node 26.15.1)
    #[test]
    fn 윈도_서명은_올바르고_조직이_맞을_때만() {
        let gh = "Valid\r\nCN=\"GitHub, Inc.\", O=\"GitHub, Inc.\", L=San Francisco, S=California, C=US\r\n";
        assert!(signed_by(gh, GH_PUBLISHER));
        let node = "Valid\r\nCN=OpenJS Foundation, O=OpenJS Foundation, L=San Francisco, S=California, C=US\r\n";
        assert!(signed_by(node, NODE_PUBLISHER));
        assert!(!signed_by(node, GH_PUBLISHER), "다른 게시자");
        // 파일이 바뀌면 이름은 그대로고 상태만 다르다
        assert!(!signed_by(
            &gh.replace("Valid", "HashMismatch"),
            GH_PUBLISHER
        ));
        for bad in [
            "",
            "Valid",
            "UnknownError\r\n\r\n",
            "Valid\r\nCN=\"GitHub, Inc.\", C=US",
            "Valid\r\nCN=\"x, O=GitHub, Inc.\", O=Evil",
            "Valid\r\nCN=\"x\"\", O=\"\"GitHub, Inc.\"\"\", O=Evil",
            "Valid\r\nO=\"GitHub, Inc.\" + O=Evil",
            "Valid\r\nO=GitHub",
        ] {
            assert!(!signed_by(bad, GH_PUBLISHER), "{bad}");
        }
    }

    /// 윈도에서 실제 명령으로: 따옴표·대괄호·한글이 든 경로도 그대로 읽고, 서명이 없으면 거절한다
    #[cfg(windows)]
    #[test]
    fn 윈도_서명을_실제로_읽는다() {
        let d = gh_home("sig [1] it's 한글");
        std::fs::create_dir_all(&d).unwrap();
        let (signed, plain) = (d.join("a.exe"), d.join("b.exe"));
        std::fs::copy(system32().join("msiexec.exe"), &signed).unwrap();
        write_exe(&plain, b"x").unwrap();
        assert_eq!(check_publisher(&signed, "Microsoft Corporation"), Ok(()));
        assert!(check_publisher(&signed, GH_PUBLISHER).is_err());
        assert!(check_publisher(&plain, "Microsoft Corporation").is_err());
        assert!(check_publisher(&d.join("없음.exe"), "Microsoft Corporation").is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn 확인값_찾기() {
        let a = "a".repeat(64);
        let sums = format!(
            "{a}  node-v24.11.1.pkg\n{}  node-v24.11.1-x64.msi\nzz  node-v24.11.1.tar.gz\n",
            "b".repeat(64)
        );
        assert_eq!(sum_for(&sums, "node-v24.11.1.pkg"), Some(a));
        assert_eq!(
            sum_for(&sums, "node-v24.11.1.tar.gz"),
            None,
            "64자 16진수가 아니면 받지 않아요"
        );
        assert_eq!(sum_for(&sums, "없는.pkg"), None);
    }

    #[test]
    fn 기기_코드는_정해진_꼴과_github_주소일_때만() {
        let ok = "! First copy your one-time code: AB12-CD34\nOpen this URL to continue in your web browser: https://github.com/login/device\n";
        assert_eq!(
            device_code(ok),
            Some(("AB12-CD34".into(), GH_DEVICE_URL.into()))
        );
        assert_eq!(
            device_code("! First copy your one-time code: AB12-CD34\n"),
            None,
            "주소가 아직 안 나옴"
        );
        let other =
            "! First copy your one-time code: AB12-CD34\nOpen https://evil.example/login/device";
        assert_eq!(device_code(other), None, "다른 주소는 열지 않아요");
        assert_eq!(
            device_code("one-time code: ab12-cd34 https://github.com/login/device"),
            None
        );
    }

    #[test]
    fn gh_버전은_v_와_숫자_세_마디일_때만() {
        assert_eq!(
            gh_version("https://github.com/cli/cli/releases/tag/v2.108.0").as_deref(),
            Some("2.108.0")
        );
        for bad in [
            "https://github.com/cli/cli/releases/tag/2.108.0",
            "https://github.com/cli/cli/releases/tag/v2.108",
            "https://github.com/cli/cli/releases/tag/v2.108.0/../x",
            "https://github.com/cli/cli/releases/tag/v2..0",
            "https://github.com/cli/cli/releases/latest",
        ] {
            assert_eq!(gh_version(bad), None, "{bad}");
        }
    }

    /// gh 가짜 배포처: 최신 정보·확인값·zip. 돌려주는 것: 주소, zip 이름
    fn gh_dist(
        version: &str,
        zip_sum_of: Option<&[u8]>,
        entry: Option<&str>,
    ) -> Option<(String, String)> {
        use std::io::Write;
        let file = gh_file(version)?;
        let mut buf = std::io::Cursor::new(vec![]);
        {
            let mut z = zip::ZipWriter::new(&mut buf);
            // 실제 배포 파일과 같은 자리
            let real = if cfg!(windows) {
                "bin/gh.exe".to_string()
            } else {
                format!("{}/bin/gh", file.trim_end_matches(".zip"))
            };
            let path = entry.map_or(real, str::to_string);
            z.start_file(path, zip::write::SimpleFileOptions::default())
                .unwrap();
            z.write_all(format!("gh-{version}").as_bytes()).unwrap();
            z.start_file("LICENSE", zip::write::SimpleFileOptions::default())
                .unwrap();
            z.write_all(b"MIT").unwrap();
            z.finish().unwrap();
        }
        let bytes = buf.into_inner();
        let sum: String = {
            use sha2::{Digest, Sha256};
            Sha256::digest(zip_sum_of.unwrap_or(&bytes))
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect()
        };
        let ok = |p: String, b: Vec<u8>| (p, "200 OK", String::new(), b);
        let base = install::tests::fake_dist(vec![
            ok(
                format!("/releases/tag/v{version}"),
                b"<html>release</html>".to_vec(),
            ),
            ok(
                format!("/dl/v{version}/gh_{version}_checksums.txt"),
                format!("{sum}  {file}\n0000  gh_{version}_linux_amd64.tar.gz\n").into_bytes(),
            ),
            ok(format!("/dl/v{version}/{file}"), bytes),
        ]);
        Some((base, file))
    }

    fn gh_home(tag: &str) -> PathBuf {
        let d = std::env::current_dir()
            .unwrap()
            .join("target")
            .join("prereq-test")
            .join(format!("gh-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn gh_를_받아_확인하고_내_폴더에_둔다() {
        let Some((base, _)) = gh_dist("2.108.0", None, None) else {
            return; // 받아 둘 수 없는 운영체제
        };
        let dir = gh_home("ok").join(".local").join("bin");
        let checked = std::sync::Mutex::new(None::<PathBuf>);
        let r = with_dist(
            &base,
            "2.108.0",
            &|p| {
                *checked.lock().unwrap() = Some(p.to_path_buf());
                Ok(())
            },
            |from| install_gh_from(from, &dir, &dir.join("gh.json"), &AtomicBool::new(false)),
        );
        assert!(r.unwrap().contains("2.108.0"));
        let dest = dir.join(GH_NAME);
        assert_eq!(std::fs::read(&dest).unwrap(), b"gh-2.108.0");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&dest).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o755);
        }
        // 서명은 제 이름으로 옮기기 전 임시 파일에서 봤고, 임시 파일은 남지 않음
        let seen = checked.lock().unwrap().clone().unwrap();
        assert_ne!(seen, dest);
        assert!(!seen.exists());
        // 이미 있으면 덮지 않는다
        let again = with_dist(&base, "2.108.0", &|_| Ok(()), |from| {
            install_gh_from(from, &dir, &dir.join("gh.json"), &AtomicBool::new(false))
        });
        assert!(again.unwrap_err().contains("이미 gh 파일이 있어요"));
        let _ = std::fs::remove_dir_all(gh_home("ok"));
    }

    /// 가짜 배포처의 그 버전을 최신으로 놓고 부른다
    fn with_dist<T>(
        base: &str,
        version: &str,
        check: &dyn Fn(&Path) -> Result<(), String>,
        call: impl FnOnce(&GhSource) -> T,
    ) -> T {
        call(&GhSource {
            latest: &format!("{base}/releases/tag/v{version}"),
            download: &format!("{base}/dl"),
            hosts: &[],
            check,
        })
    }

    #[test]
    fn 앱이_둔_gh_만_새_버전으로_바꾼다() {
        let Some((old, _)) = gh_dist("2.99.0", None, None) else {
            return;
        };
        let (new, _) = gh_dist("2.110.0", None, None).unwrap();
        let home = gh_home("update");
        let (dir, book) = (home.join("bin"), home.join("data").join("gh.json"));
        let dest = dir.join(GH_NAME);
        let ok = |_: &Path| Ok(());
        let go = AtomicBool::new(false);
        let look = |base: &str, v: &str| {
            with_dist(base, v, &ok, |from| gh_update_from(from, &dir, &book)).unwrap()
        };
        assert_eq!(look(&new, "2.110.0"), None, "gh 가 없음");
        with_dist(&old, "2.99.0", &ok, |from| {
            install_gh_from(from, &dir, &book, &go)
        })
        .unwrap();
        assert_eq!(look(&old, "2.99.0"), None, "같은 버전");
        let found = GhUpdate {
            now: "2.99.0".into(),
            latest: "2.110.0".into(),
        };
        assert_eq!(look(&new, "2.110.0"), Some(found.clone()));

        // 서명이 어긋나면 옛 gh 를 그대로 둔다
        let bad = |_: &Path| Err(install::bad_file().to_string());
        let r = with_dist(&new, "2.110.0", &bad, |from| {
            update_gh_from(from, &dir, &book, &go)
        });
        assert_eq!(r.unwrap_err(), install::bad_file());
        assert_eq!(std::fs::read(&dest).unwrap(), b"gh-2.99.0");
        assert_eq!(look(&new, "2.110.0"), Some(found));

        // 받는 사이 사용자가 바꿔 놓으면 그대로 둔다
        let swap = |_: &Path| std::fs::write(&dest, b"mine").map_err(|e| e.to_string());
        let r = with_dist(&new, "2.110.0", &swap, |from| {
            update_gh_from(from, &dir, &book, &go)
        });
        assert!(r.unwrap_err().contains("앱이 받아 둔 gh 가 아니"));
        assert_eq!(std::fs::read(&dest).unwrap(), b"mine");
        // 앱이 두지 않은 gh: 있다고 알리지도, 바꾸지도 않는다
        assert_eq!(look(&new, "2.110.0"), None);
        let r = with_dist(&new, "2.110.0", &ok, |from| {
            update_gh_from(from, &dir, &book, &go)
        });
        assert!(r.is_err());

        std::fs::write(&dest, b"gh-2.99.0").unwrap();
        let r = with_dist(&new, "2.110.0", &ok, |from| {
            update_gh_from(from, &dir, &book, &go)
        });
        assert!(r.unwrap().contains("2.110.0"));
        assert_eq!(std::fs::read(&dest).unwrap(), b"gh-2.110.0");
        assert_eq!(
            look(&new, "2.110.0"),
            None,
            "바꾼 것도 앱이 둔 것이고 가장 새 버전"
        );
        assert_eq!(look(&old, "2.99.0"), None, "낮은 버전으로는 내리지 않음");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&dest).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o755);
            // 링크(brew 등)는 내용이 같아도 앱이 둔 것이 아니다
            let real = home.join("real");
            std::fs::rename(&dest, &real).unwrap();
            std::os::unix::fs::symlink(&real, &dest).unwrap();
            assert_eq!(my_gh(&dest, &book), None);
        }
        let left = std::fs::read_dir(&dir).unwrap().flatten().count();
        assert_eq!(left, 1, "임시 파일이 남지 않음");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn 새_버전은_숫자로_견준다() {
        assert!(newer("2.110.0", "2.99.0"));
        assert!(newer("3.0.0", "2.200.9"));
        assert!(!newer("2.108.0", "2.108.0"));
        assert!(!newer("2.107.9", "2.108.0"));
        assert!(!newer("2.110", "2.99.0"));
        assert!(!newer("", "2.99.0"));
    }

    #[test]
    fn gh_확인값_zip_서명이_어긋나면_두지_않는다() {
        let book = gh_home("bad-book").join("gh.json");
        let run = |base: &str, dir: &Path, check: &dyn Fn(&Path) -> Result<(), String>| {
            with_dist(base, "2.108.0", check, |from| {
                install_gh_from(from, dir, &book, &AtomicBool::new(false))
            })
        };
        // 확인값이 다름
        let Some((base, _)) = gh_dist("2.108.0", Some(b"other"), None) else {
            return;
        };
        let dir = gh_home("bad").join("bin");
        assert_eq!(
            run(&base, &dir, &|_| Ok(())).unwrap_err(),
            install::bad_file()
        );
        assert!(!dir.join(GH_NAME).exists());
        // zip 에 bin/gh 가 없음(다른 자리)
        let (base, _) = gh_dist("2.108.0", None, Some("evil/bin/gh")).unwrap();
        assert_eq!(
            run(&base, &dir, &|_| Ok(())).unwrap_err(),
            install::bad_file()
        );
        assert!(!dir.join(GH_NAME).exists());
        // 서명이 맞지 않음: 임시 파일까지 지운다
        let (base, _) = gh_dist("2.108.0", None, None).unwrap();
        let r = run(&base, &dir, &|_| Err(install::bad_file().into()));
        assert_eq!(r.unwrap_err(), install::bad_file());
        assert!(!dir.join(GH_NAME).exists());
        let left: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().collect();
        assert!(left.is_empty(), "{left:?}");
        let _ = std::fs::remove_dir_all(gh_home("bad"));
    }

    /// 맥: GitHub 서명이 아닌 실행 파일은 받지 않는다(Apple 시스템 파일·서명 없는 파일)
    #[cfg(target_os = "macos")]
    #[test]
    fn gh_서명은_github_developer_id_일_때만() {
        assert!(check_gh_signature(Path::new("/bin/ls")).is_err());
        let d = gh_home("sig");
        std::fs::create_dir_all(&d).unwrap();
        let plain = d.join("gh");
        write_exe(&plain, b"#!/bin/sh\necho hi\n").unwrap();
        assert!(check_gh_signature(&plain).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    /// 실제 배포처에서 받아 서명까지 본다(네트워크). 손으로만: CALCIFER_GH_REAL=폴더 cargo test -- --ignored gh_실제
    #[test]
    #[ignore]
    fn gh_실제_배포처에서_받아_서명_확인() {
        let Some(dir) = std::env::var_os("CALCIFER_GH_REAL") else {
            return;
        };
        let dir = PathBuf::from(dir);
        let r = install_gh_from(&GH, &dir, &dir.join("gh.json"), &AtomicBool::new(false));
        assert!(r.is_ok(), "{r:?}");
    }

    /// 위와 같고 Node.js 설치 파일(약 100MB). 설치 창은 띄우지 않는다: CALCIFER_NODE_REAL=폴더 cargo test -- --ignored node_실제
    #[test]
    #[ignore]
    fn node_실제_배포처에서_받아_서명_확인() {
        let Some(dir) = std::env::var_os("CALCIFER_NODE_REAL") else {
            return;
        };
        let never = AtomicBool::new(false);
        let r = install_node_from(NODE_DIST, NODE_HOSTS, Path::new(&dir), &never, &|p| {
            check_installer(p)
        });
        assert!(r.is_ok(), "{r:?}");
    }

    /// 가짜 배포처(이 기기 안)로 받기·확인값·설치 창 띄우기까지
    #[test]
    fn node_설치_파일을_확인하고_창을_띄움() {
        let Some(file) = node_file("v24.11.1") else {
            return; // 설치 창을 띄울 수 없는 운영체제
        };
        let body = b"pkg-bytes".to_vec();
        let sum: String = {
            use sha2::{Digest, Sha256};
            Sha256::digest(&body)
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect()
        };
        let index = r#"[{"version":"v24.11.1","lts":"Krypton"}]"#.to_string();
        let sums = format!("{sum}  {file}\n");
        let ok = |p: String, b: Vec<u8>| (p, "200 OK", String::new(), b);
        let base = install::tests::fake_dist(vec![
            ok("/index.json".into(), index.into_bytes()),
            ok("/v24.11.1/SHASUMS256.txt".into(), sums.into_bytes()),
            ok(format!("/v24.11.1/{file}"), body.clone()),
        ]);
        let data = std::env::temp_dir().join(format!("calcifer-node-{}", std::process::id()));
        let opened = std::sync::Mutex::new(None::<PathBuf>);
        let r = install_node_from(&base, &[], &data, &AtomicBool::new(false), &|p| {
            *opened.lock().unwrap() = Some(p.to_path_buf());
            Ok(())
        });
        assert!(r.unwrap().contains("v24.11.1"));
        let p = opened.lock().unwrap().clone().unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), body);
        let _ = std::fs::remove_dir_all(&data);
    }
}
