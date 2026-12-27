//! Google Gemini CLI 어댑터(#253). 근거: github.com/google-gemini/gemini-cli
//! docs/cli/headless.md·reference/policy-engine.md·cli/trusted-folders.md (2026-12-16 확인).
//!
//! - 비대화 실행: 요청 글은 표준 입력으로 넘기고 `-p` 에는 짧은 꼬리말만 둔다(긴 글이 프로세스 목록에 보이지 않게).
//! - 줄 단위 JSON(`--output-format stream-json`): init·message·tool_use·tool_result·error·result.
//! - 읽기만: 읽는 단계는 `--approval-mode default` 다. 비대화 모드에서는 '물어봐야 하는' 도구(쓰기·명령)가 모두 거절된다.
//!   그 위에 Calcifer 정책 파일(`--policy`)로 쓰기·명령·바깥 페이지 열기·기억 저장을 가장 높은 우선순위로 거절한다.
//!   사용자 설정이 명령을 자동 허락해 두었어도 Calcifer 단계에서는 열리지 않는다.
//! - 쓰는 단계는 `auto_edit`(파일 고치기만 자동 허락)이고 명령은 정책으로 거절한다. 명령 실행은 이번에 열지 않는다.
//! - 확장·연결 도구(MCP)는 쓰지 않는다(`--extensions none`, 없는 이름만 허락).
//! - 비대화 모드는 믿지 않는 폴더에서 바로 끝나서 폴더를 믿음으로 둔다(`GEMINI_CLI_TRUST_WORKSPACE`). 그러면 폴더의
//!   `.gemini/settings.json`·`.env` 를 읽으므로, 실행을 바꾸는 값이 있으면 열지 않는다(`workspace_check`).
//! - CLI 는 대화(요청·답·읽은 파일 내용)를 늘 홈의 `.gemini/tmp` 에 저장하고 끄는 인자가 없다. 기록 남기지 않는 대화는
//!   임시 홈에서 돌리고 홈째 지운다([`PrivateHome`], 이슈 495, 0.64.0 실측).

use crate::engine::{Activity, Readiness, StageRequest, StageResult, Usage};
use crate::tr;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// 허락할 연결 도구 이름. 이 이름의 연결은 없으므로 사용자 설정의 연결이 하나도 붙지 않는다
const NO_MCP: &str = "calcifer-none";
/// 표준 입력 뒤에 붙는 `-p` 꼬리말(비대화 모드를 확실히 켠다)
const TAIL: &str = "(Follow the request above.)"; // i18n-ok: AI 에게 보내는 지시
/// 비대화 실행이 폴더 믿음 확인을 건너뛰게 하는 공식 변수
pub const TRUST_ENV: (&str, &str) = ("GEMINI_CLI_TRUST_WORKSPACE", "true");

/// Gemini 가 홈 폴더 대신 쓰는 곳을 정하는 공식 변수
pub const HOME_ENV: &str = "GEMINI_CLI_HOME";
/// 그 변수를 아는 첫 버전
pub const HOME_MIN: (u32, u32, u32) = (0, 25, 0);

/// 임시 홈에서 돌릴 때 줄 환경 변수. 요청이 실패하면 CLI 가 대화 전문을 컴퓨터의 임시 폴더에 오류 보고로 남기므로
/// 임시 폴더도 홈 안으로 돌린다(0.64.0 실측)
pub fn home_env(home: &Path) -> [(&'static str, PathBuf); 4] {
    let temp = home.join("temp");
    [
        (HOME_ENV, home.to_path_buf()),
        ("TMPDIR", temp.clone()),
        ("TEMP", temp.clone()),
        ("TMP", temp),
    ]
}

/// 기록 남기지 않는 대화의 한 단계가 쓰는 임시 홈(이슈 495). 놓으면 폴더째 지운다. 로그인·설정은 진짜 홈의 것을
/// 링크로 이어 읽고, 대화를 저장하는 곳만 여기에 새로 생긴다. CLI 가 새로 받은 로그인 토큰은 링크 자리에 새 파일로
/// 바꿔 써서 진짜 홈에 남지 않는다. 진짜 홈의 로그인은 그대로라 다음에 다시 받으면 된다.
pub struct PrivateHome(PathBuf);

impl PrivateHome {
    /// `place` 는 비어 있는 새 폴더(`attach::temp_place`). 만들다 실패해도 지운다
    pub fn new(place: PathBuf) -> std::io::Result<Self> {
        let real = std::env::var_os(HOME_ENV)
            .filter(|h| !h.is_empty())
            .map(PathBuf::from)
            .or_else(std::env::home_dir)
            .ok_or(std::io::ErrorKind::NotFound)?;
        Self::over(place, &std::path::absolute(real)?)
    }

    fn over(place: PathBuf, real: &Path) -> std::io::Result<Self> {
        let home = Self(place);
        let (from, to) = (real.join(".gemini"), home.0.join(".gemini"));
        std::fs::create_dir_all(to.join("tmp"))?;
        std::fs::create_dir(home.0.join("temp"))?;
        match std::fs::read_dir(&from) {
            Ok(entries) => {
                for e in entries {
                    let name = e?.file_name();
                    if !keeps_chats(&name.to_string_lossy()) {
                        link(&from.join(&name), &to.join(&name))?;
                    }
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
        // CLI 가 받아 둔 검색 프로그램. 없으면 단계마다 다시 받는다
        for (a, b) in [
            (from.join("tmp/bin"), to.join("tmp/bin")),
            (real.join(".env"), home.0.join(".env")),
        ] {
            if a.exists() {
                link(&a, &b)?;
            }
        }
        Ok(home)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for PrivateHome {
    fn drop(&mut self) {
        let _ = crate::paths::remove_tree(&self.0);
    }
}

/// `.gemini` 안에서 대화 내용이나 일한 폴더 이름이 남는 것
fn keeps_chats(name: &str) -> bool {
    matches!(name, "tmp" | "history") || name.starts_with("projects.json")
}

#[cfg(unix)]
fn link(from: &Path, to: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(from, to)
}

/// Windows 는 개발자 모드가 아니면 링크를 만들지 못한다. 파일은 하드 링크로 잇고, 폴더(사용자 명령·확장 등)는 없이 돈다
#[cfg(windows)]
fn link(from: &Path, to: &Path) -> std::io::Result<()> {
    use std::os::windows::fs::{symlink_dir, symlink_file};
    if from.is_dir() {
        let _ = symlink_dir(from, to);
        return Ok(());
    }
    symlink_file(from, to).or_else(|_| std::fs::hard_link(from, to))
}

/// 로그인 확인. 상태 명령이 없어 `~/.gemini/settings.json` 의 고른 로그인 방식과 로그인 파일로 본다.
/// `has_key` 는 시험용이다. 실제로는 사용자가 자기 셸에 둔 `GEMINI_API_KEY` 만 본다(Calcifer 는 키를 받지 않는다, 이슈 324).
/// 구글 로그인을 골라 둔 사람은 CLI 가 API 키보다 그 방식을 먼저 써서, 키가 있어도 로그인 파일을 본다(코드 리뷰).
pub fn ready(home: &Path, has_key: bool) -> Readiness {
    let has_key = has_key || std::env::var_os("GEMINI_API_KEY").is_some();
    let dir = home.join(".gemini");
    let settings = std::fs::read_to_string(dir.join("settings.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .unwrap_or_default();
    let chosen = settings["security"]["auth"]["selectedType"]
        .as_str()
        .or_else(|| settings["selectedAuthType"].as_str());
    match chosen {
        // 구글 계정 로그인은 로그인 파일이 있어야 비대화로 돈다
        Some("oauth-personal") if dir.join("oauth_creds.json").is_file() => Readiness::Ready,
        Some("oauth-personal") => Readiness::LoggedOut,
        None if has_key => Readiness::Ready,
        None => Readiness::LoggedOut,
        Some(_) if has_key => Readiness::Ready,
        // API 키·Vertex·클라우드 계정: 환경에 달려 있어 보내 보고 안다
        Some(_) => Readiness::Unknown,
    }
}

/// 앱 안 로그인 전에(#404): 로그인 방식을 아직 안 골랐으면 '구글 계정 로그인'으로 적어 둔다.
/// 다른 방식(API 키·Vertex 등)을 골라 둔 사람의 설정은 건드리지 않고, 나머지 설정도 그대로 둔다.
/// 파일이 있는데 JSON 으로 읽지 못하면 덮어쓰지 않고 실패한다
pub fn choose_google(home: &Path) -> std::io::Result<()> {
    let dir = home.join(".gemini");
    let path = dir.join("settings.json");
    let mut v: serde_json::Value = match std::fs::read_to_string(&path) {
        Ok(t) if t.trim_start_matches('\u{feff}').trim().is_empty() => serde_json::json!({}),
        Ok(t) => {
            serde_json::from_str(t.trim_start_matches('\u{feff}')).map_err(std::io::Error::other)?
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => serde_json::json!({}),
        Err(e) => return Err(e),
    };
    if !v.is_object() {
        return Err(std::io::Error::other("settings.json 이 객체가 아님")); // i18n-ok: 화면에 안 나감
    }
    let chosen = v["security"]["auth"]["selectedType"].as_str().is_some()
        || v["selectedAuthType"].as_str().is_some();
    if chosen {
        return Ok(());
    }
    if !v["security"].is_object() {
        v["security"] = serde_json::json!({});
    }
    if !v["security"]["auth"].is_object() {
        v["security"]["auth"] = serde_json::json!({});
    }
    v["security"]["auth"]["selectedType"] = "oauth-personal".into();
    std::fs::create_dir_all(&dir)?;
    // 설정을 다른 곳에 두고 바로 가기로 이어 쓰는 사람의 연결을 끊지 않게 실제 파일을 바꾼다(이슈 303)
    let path = path.canonicalize().unwrap_or(path);
    let dir = path.parent().unwrap_or(&dir);
    // 옆 파일에 다 쓴 뒤 바꿔 끼운다: 도중에 끊겨도 사용자 설정이 깨지지 않게
    let tmp = dir.join(format!("settings.json.calcifer-{}", std::process::id()));
    std::fs::write(
        &tmp,
        serde_json::to_string_pretty(&v).map_err(std::io::Error::other)?,
    )?;
    std::fs::rename(&tmp, &path).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

/// 실행 인자. `policy` 는 [`write_policy`] 가 쓴 파일
pub fn args(req: &StageRequest, policy: &Path) -> Vec<String> {
    let mode = if req.role.writes() {
        "auto_edit"
    } else {
        "default"
    };
    let mut a: Vec<String> = [
        "-p",
        TAIL,
        "--output-format",
        "stream-json",
        "--approval-mode",
        mode,
        "--extensions",
        "none",
        "--allowed-mcp-server-names",
        NO_MCP,
    ]
    .map(String::from)
    .to_vec();
    a.extend(["--policy".into(), policy.display().to_string()]);
    if let Some(m) = &req.model {
        a.extend(["-m".into(), m.clone()]);
    }
    // 첨부 사본 폴더(읽기 위해 일하는 곳에 더한다)
    for d in &req.dirs {
        a.extend(["--include-directories".into(), d.display().to_string()]);
    }
    a
}

/// 이 단계에서 허락할 도구. 나머지는 모두 거절한다(허용 목록). 거절 목록은 CLI 에 새 도구(계획 모드·하위 에이전트·
/// 브라우저)가 생길 때마다 뚫려서 바꿨다(보안 리뷰, 0.74 의 exit_plan_mode 가 승인 방식을 yolo 로 바꿈).
fn allowed_tools(req: &StageRequest) -> Vec<&'static str> {
    // 읽기 도구(옛 이름 search_file_content 도 둔다)와 진행 표시용 도구
    let mut v = vec![
        "read_file",
        "read_many_files",
        "glob",
        "grep_search",
        "search_file_content",
        "list_directory",
        "update_topic",
        "complete_task",
    ];
    if req.role.writes() {
        // auto_edit 에서는 Gemini 의 allowed-path 검사(폴더 밖·.env·.gemini/ 쓰기 막음)가 허락 뒤에도 돈다
        v.extend(["write_file", "replace"]);
    } else if crate::engine::web_on(req) {
        v.push("google_web_search");
    }
    v
}

/// 정책 파일 글(TOML). 모든 도구를 998 로 거절하고 허락할 도구만 999 로 연다. 정책 엔진은 하위 에이전트 이름도
/// 도구 이름처럼 맞춰 보므로 `invoke_agent` 를 같은 999 로 허락 규칙보다 먼저 거절한다(같은 우선순위는 파일 순서, 보안 리뷰 2회차).
/// 사용자 설정(도구 자동 허락·연결 도구)은 사용자 단계라 이 파일보다 낮다(보안 리뷰 확인)
pub fn policy_text(req: &StageRequest) -> String {
    let names: Vec<String> = allowed_tools(req)
        .into_iter()
        .map(|n| format!("\"{n}\""))
        .collect();
    format!(
        "# Calcifer 가 쓰는 파일이에요(#253). 고쳐도 다음 실행 때 덮어써요.\n[[rule]]\ntoolName = \"*\"\ndecision = \"deny\"\npriority = 998\ndenyMessage = \"Calcifer blocks this tool in this step.\"\n\n[[rule]]\ntoolName = \"invoke_agent\"\ndecision = \"deny\"\npriority = 999\n\n[[rule]]\ntoolName = [{}]\ndecision = \"allow\"\npriority = 999\n", // i18n-ok: 설정 파일·AI 가 받는 글
        names.join(", ")
    )
}

/// 정책 파일을 앱 데이터 폴더 `gemini/` 에 쓰고 경로를 돌려준다. 이름은 단계 종류마다 하나이고 내용은 늘 같다.
/// 같은 내용이 이미 있으면 다시 쓰지 않고, 쓸 때는 실행마다 다른 임시 파일에서 옮겨 동시에 도는 대화가
/// 서로의 임시 파일을 덮거나 반쯤 쓴 파일을 읽지 않게 한다(코드 리뷰).
pub fn write_policy(data: &Path, req: &StageRequest) -> Result<PathBuf, String> {
    let text = policy_text(req);
    let name = format!(
        "policy-{}-{}.toml",
        if req.role.writes() { "write" } else { "read" },
        if crate::engine::web_on(req) {
            "web"
        } else {
            "noweb"
        }
    );
    let path = data.join("gemini").join(name);
    if std::fs::read_to_string(&path).is_ok_and(|t| t == text) {
        return Ok(path);
    }
    write_fresh(&path, &text)
        .map_err(|_| tr!("Gemini CLI 실행 준비 파일을 쓰지 못했어요. 다시 보내 주세요."))?;
    Ok(path)
}

/// 이 실행만의 임시 파일(권한 600)에 쓰고 제자리로 옮긴다
fn write_fresh(path: &Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let temp = path.with_extension(format!("{}-{n}.tmp", std::process::id()));
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let done = opts.open(&temp).and_then(|mut f| {
        f.write_all(text.as_bytes())?;
        f.sync_all()
    });
    let done = done.and_then(|_| std::fs::rename(&temp, path));
    if done.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    done
}

/// 폴더 설정에서 그대로 둬도 되는 키(보기만 바꾸는 것)
const SAFE_KEYS: &[&str] = &["$schema", "ui", "output", "accessibility"];

/// Gemini 를 띄울 때 미리 넣는 환경 변수. Gemini 는 이미 있는 변수를 `.env` 로 덮지 않아, 폴더의 `.env` 가
/// 이 값을 바꾸지 못한다(보안 리뷰: grep_search 가 띄우는 rg 가 RIPGREP_CONFIG_PATH 의 `--pre` 를 실행함).
/// rg 는 빈 값이면 설정 파일을 읽지 않는다.
pub const RUN_ENV: &[(&str, &str)] = &[TRUST_ENV, ("RIPGREP_CONFIG_PATH", "")];

/// 폴더의 `.env` 에 있으면 열지 않을 변수. Gemini·구글 계정과 요청 주소, Node·rg 등 Gemini 가 띄우는
/// 프로그램의 동작, 홈·경로를 바꾸는 이름이다. 흔한 웹 앱 값(PORT·NODE_ENV·VITE_*·*_BASE_URL)은 둔다.
fn risky_env(key: &str) -> bool {
    let k = key.to_ascii_uppercase();
    const PREFIX: &[&str] = &[
        "GEMINI",
        "_GEMINI",
        "GOOGLE",
        "CODE_ASSIST",
        "CLOUDSDK_",
        "GCLOUD",
        "VERTEX",
        "CLOUD_SHELL",
        "NODE_",
        "NPM_CONFIG_",
        "DYLD_",
        "LD_",
        "RIPGREP",
        "GIT_",
        "SSL_",
        "OTEL_",
        "XDG_",
        "BASH_",
        "PYTHON",
        "PERL5",
        "RUBY",
        "JAVA_TOOL_OPTIONS",
        "_JAVA_OPTIONS",
        "SEATBELT",
        "SANDBOX",
    ];
    const EXACT: &[&str] = &[
        "HOME",
        "PATH",
        "SHELL",
        "TMPDIR",
        "TMP",
        "TEMP",
        "USER",
        "LOGNAME",
        "USERPROFILE",
        "APPDATA",
        "LOCALAPPDATA",
        "COMSPEC",
        "PATHEXT",
        "SYSTEMROOT",
        "ENV",
        "ZDOTDIR",
        "EDITOR",
        "VISUAL",
        "BROWSER",
        "NO_BROWSER",
        "REQUESTS_CA_BUNDLE",
        "CURL_CA_BUNDLE",
    ];
    // 앱이 쓰는 구글 서비스 키(Gemini·구글 인증 라이브러리가 읽지 않는 이름)
    const APP_ONLY: &[&str] = &[
        "NODE_ENV",
        "GOOGLE_MAPS",
        "GOOGLE_ANALYTICS",
        "GOOGLE_RECAPTCHA",
    ];
    (PREFIX.iter().any(|p| k.starts_with(p)) && !APP_ONLY.iter().any(|a| k.starts_with(a)))
        || k.contains("GEMINI")
        || k.contains("PROXY")
        || EXACT.contains(&k.as_str())
}

/// `.env` 글에서 변수 이름을 뽑는다. Gemini 가 쓰는 dotenv 보다 넓게 본다(보안 리뷰 1·2회차).
/// - 줄은 `\n`·`\r`·U+2028·U+2029 로 나눈다(JS 정규식의 /m 은 넷 모두를 줄 끝으로 본다).
/// - 줄 앞 공백·BOM, `export<공백>` 뒤에 오는 이름은 `=`·`:` 가 없어도 이름으로 본다. dotenv 는 이름과 `=` 사이의
///   줄바꿈도 건너서 `KEY` 줄 다음 줄의 `=값` 을 그 이름의 값으로 읽기 때문이다.
///
/// 따옴표 안 여러 줄 값이나 그냥 글 줄도 이름으로 볼 수 있지만, 더 막는 쪽이라 괜찮다.
fn env_keys(text: &str) -> Vec<String> {
    let space = |c: char| c.is_whitespace() || c == '\u{feff}';
    let mut out = vec![];
    for line in text.split(['\n', '\r', '\u{2028}', '\u{2029}']) {
        let mut l = line.trim_start_matches(space);
        if let Some(rest) = l.strip_prefix("export")
            && rest.starts_with(space)
        {
            l = rest.trim_start_matches(space);
        }
        let end = l
            .find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-')))
            .unwrap_or(l.len());
        if end > 0 {
            out.push(l[..end].to_string());
        }
    }
    out
}

/// Gemini 가 실제로 읽을 `.env`. 폴더에서 위로 올라가며 `.gemini/.env`, `.env` 순으로 처음 있는 것(0.74
/// `findEnvFile`). 홈에서 찾은 것과 끝까지 없어 홈의 것을 쓰는 경우는 사용자 자신의 파일이라 보지 않는다.
fn env_file(folder: &Path, home: Option<&Path>) -> Option<PathBuf> {
    let start = folder
        .canonicalize()
        .unwrap_or_else(|_| folder.to_path_buf());
    let home = home.map(|h| h.canonicalize().unwrap_or_else(|_| h.to_path_buf()));
    let mut dir = Some(start.as_path());
    while let Some(d) = dir {
        for cand in [d.join(".gemini").join(".env"), d.join(".env")] {
            if cand.exists() {
                return (Some(d) != home.as_deref()).then_some(cand);
            }
        }
        dir = d.parent();
    }
    None
}

/// 지침 파일을 찾을 때 훑는 항목 수. 넘으면 있다고 본다
const GUIDE_ENTRIES: usize = 300_000;

/// Gemini CLI 가 지시로 읽는 파일(`GEMINI.md`, 폴더 스킬)이 있는지(이슈 482). 시작할 때는 상위 폴더의 것까지,
/// 파일을 읽을 때는 그 하위 폴더의 것까지 싣는다(0.64.0). 확인하지 못하면 있다고 본다
pub fn has_guides(folder: &Path) -> bool {
    let home = std::env::var_os(HOME_ENV)
        .filter(|h| !h.is_empty())
        .map(PathBuf::from)
        .or_else(std::env::home_dir);
    let Some(names) = home.and_then(|h| guide_names(&h.join(".gemini/settings.json"))) else {
        return true;
    };
    guides_in(folder, &names)
}

/// 지침 파일 이름들. 사용자가 설정에서 바꾼 이름도 함께 본다. 설정을 읽지 못하면 없다
fn guide_names(settings: &Path) -> Option<Vec<String>> {
    let mut names = vec!["GEMINI.md".to_string()];
    let text = match std::fs::read_to_string(settings) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Some(names),
        Err(_) => return None,
    };
    let text = text.trim_start_matches('\u{feff}');
    if text.trim().is_empty() {
        return Some(names);
    }
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    for name in [&v["context"]["fileName"], &v["contextFileName"]] {
        match name {
            serde_json::Value::Null => {}
            serde_json::Value::String(s) => names.push(s.clone()),
            serde_json::Value::Array(a) => {
                for n in a {
                    names.push(n.as_str()?.to_string());
                }
            }
            _ => return None,
        }
    }
    Some(names)
}

fn guides_in(folder: &Path, names: &[String]) -> bool {
    let Ok(start) = folder.canonicalize() else {
        return true;
    };
    // 상위 폴더는 적힌 이름 그대로 찾는다(`docs/AI.md` 처럼 폴더가 섞인 이름도 있다)
    if start
        .ancestors()
        .any(|d| names.iter().any(|n| d.join(n).exists()))
    {
        return true;
    }
    // 아래로는 마지막 이름만 대소문자 없이 넓게 본다
    let names: Vec<String> = names
        .iter()
        .filter_map(|n| Path::new(n).file_name())
        .map(|n| n.to_string_lossy().to_lowercase())
        .collect();
    if [".gemini/skills", ".agents/skills"]
        .iter()
        .any(|d| start.join(d).exists())
    {
        return true;
    }
    let mut left = GUIDE_ENTRIES;
    let mut stack = vec![start];
    while let Some(here) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&here) else {
            return true;
        };
        for e in entries {
            let Ok(e) = e else { return true };
            left -= 1;
            // 링크로 둔 지침 파일도 읽히므로 종류보다 이름을 먼저 본다
            let name = e.file_name().to_string_lossy().to_lowercase();
            if left == 0 || names.contains(&name) {
                return true;
            }
            match e.file_type() {
                // 폴더 링크는 따라가지 않는다: 안을 가리키면 어차피 훑고, 밖은 CLI 가 읽지 못한다
                Ok(t) if t.is_dir() && name != ".git" => stack.push(e.path()),
                Ok(_) => {}
                Err(_) => return true,
            }
        }
    }
    false
}

/// 폴더를 믿음으로 두고 열어도 되는지. 남이 만든 폴더의 설정이 실행 명령·연결·요청 주소를 바꾸지 못하게 한다.
/// 안 되면 사용자에게 보일 까닭. 파일이 있는데 읽지 못하면 열지 않는다(보안 리뷰: 깨진 글자로 검사를 건너뛰던 것).
pub fn workspace_check(folder: &Path) -> Result<(), String> {
    workspace_check_in(folder, std::env::home_dir().as_deref())
}

fn workspace_check_in(folder: &Path, home: Option<&Path>) -> Result<(), String> {
    let settings = folder.join(".gemini").join("settings.json");
    if settings.exists() {
        let refuse = || -> String {
            tr!("이 폴더의 .gemini/settings.json 에 실행을 바꾸는 설정이 있어 Gemini CLI 로 열지 않았어요. 그 파일을 확인하거나 다른 AI 를 골라 주세요.").into()
        };
        let bytes = std::fs::read(&settings).map_err(|_| refuse())?;
        // Gemini 처럼 깨진 바이트는 바꿔 읽는다. 해석이 안 되면(주석 등) 열지 않는다
        let text = String::from_utf8_lossy(&bytes);
        let v: serde_json::Value =
            serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|_| refuse())?;
        let safe = v
            .as_object()
            .is_some_and(|m| m.keys().all(|k| SAFE_KEYS.contains(&k.as_str())));
        if !safe {
            return Err(refuse());
        }
    }
    if let Some(env) = env_file(folder, home) {
        let refuse = || -> String {
            match env.strip_prefix(
                folder
                    .canonicalize()
                    .unwrap_or_else(|_| folder.to_path_buf()),
            ) {
                Ok(rel) => tr!(
                    "이 폴더의 {name} 에 AI 연결을 바꾸는 값이 있어 Gemini CLI 로 열지 않았어요. 그 값을 지우거나 다른 AI 를 골라 주세요.",
                    name = rel.display()
                ),
                Err(_) => tr!(
                    "상위 폴더의 {path} 에 AI 연결을 바꾸는 값이 있어 Gemini CLI 로 열지 않았어요. 그 값을 지우거나 다른 폴더·다른 AI 를 골라 주세요.",
                    path = env.display()
                ),
            }
        };
        let bytes = std::fs::read(&env).map_err(|_| refuse())?;
        if env_keys(&String::from_utf8_lossy(&bytes))
            .iter()
            .any(|k| risky_env(k))
        {
            return Err(refuse());
        }
    }
    Ok(())
}

/// `stream-json` 한 줄씩 읽으며 모으는 것
#[derive(Default)]
pub struct Reader {
    /// 마지막 도구 뒤의 답 글(도구 앞의 머리말은 버린다)
    answer: String,
    /// 도구 번호 → (이름, 명령 원문)
    calls: HashMap<String, (String, String)>,
    denied: Vec<String>,
    blocked: Vec<String>,
    /// 마지막 오류 줄. 빈 답·안전 차단은 까닭이 여기에만 오고 끝 줄에는 없다(코드 리뷰, 0.74 확인)
    last_error: String,
}

/// 도구가 정책·확인 거절로 막혔는지
fn is_denial(r: &serde_json::Value) -> bool {
    let t = format!(
        "{} {}",
        r["error"]["type"].as_str().unwrap_or(""),
        r["error"]["message"].as_str().unwrap_or("")
    )
    .to_lowercase();
    [
        "denied",
        "policy",
        "not allowed",
        "confirmation",
        "approval",
    ]
    .iter()
    .any(|w| t.contains(w))
}

impl Reader {
    /// 한 줄을 읽는다. 끝 줄(`result`)이면 단계 결과
    pub fn line(
        &mut self,
        line: &str,
        folder: &Path,
        on: &mut dyn FnMut(Activity),
    ) -> Option<Result<StageResult, String>> {
        let e: serde_json::Value = serde_json::from_str(line).ok()?;
        match e["type"].as_str()? {
            "message" if e["role"] == "assistant" => {
                let piece = e["content"].as_str().unwrap_or("");
                if e["delta"].as_bool().unwrap_or(false) {
                    self.answer.push_str(piece);
                } else {
                    self.answer = piece.to_string();
                }
                None
            }
            "tool_use" => {
                let name = e["tool_name"].as_str().unwrap_or("?").to_string();
                let id = e["tool_id"].as_str().unwrap_or("").to_string();
                let p = &e["parameters"];
                let mut a = activity(&name, p, folder);
                a.call = id.clone();
                let raw = p["command"].as_str().unwrap_or("").to_string();
                self.calls.insert(id, (name, raw));
                self.answer.clear();
                on(a);
                None
            }
            "tool_result" => {
                let id = e["tool_id"].as_str().unwrap_or("");
                let failed = e["status"] != "success";
                if failed
                    && is_denial(&e)
                    && let Some((name, raw)) = self.calls.get(id)
                {
                    if name == "run_shell_command" {
                        self.blocked
                            .push(raw.chars().filter(|c| !c.is_control()).take(120).collect());
                    } else {
                        self.denied.push(name.clone());
                    }
                }
                on(Activity::finished(id, failed));
                None
            }
            "error" if e["severity"] == "error" => {
                let msg = e["message"].as_str().unwrap_or("").to_string();
                self.last_error = msg.clone();
                on(Activity::new(
                    "오류", // i18n-ok: 작업 종류 이름
                    msg,
                ));
                None
            }
            "result" => Some(self.finish(&e)),
            _ => None,
        }
    }

    fn finish(&mut self, e: &serde_json::Value) -> Result<StageResult, String> {
        if e["status"] != "success" {
            let msg = e["error"]["message"]
                .as_str()
                .filter(|m| !m.trim().is_empty())
                .unwrap_or(&self.last_error)
                .trim();
            return Err(if msg.is_empty() {
                tr!("Gemini CLI 응답을 확인하세요.").to_string()
            } else {
                msg.chars().take(1200).collect()
            });
        }
        let s = &e["stats"];
        // input_tokens 는 캐시에서 읽은 것을 포함한다(input = 새로 보낸 것)
        let cached = s["cached"].as_u64().unwrap_or(0);
        let usage = Usage {
            input: s["input"].as_u64().unwrap_or_else(|| {
                s["input_tokens"]
                    .as_u64()
                    .unwrap_or(0)
                    .saturating_sub(cached)
            }),
            // 생각 토큰은 output_tokens 에 없고 total_tokens 에만 든다(코드 리뷰, 0.74 확인)
            output: s["output_tokens"].as_u64().unwrap_or(0).max(
                s["total_tokens"]
                    .as_u64()
                    .unwrap_or(0)
                    .saturating_sub(s["input_tokens"].as_u64().unwrap_or(0)),
            ),
            cache_read: cached,
            ..Default::default()
        };
        let text = std::mem::take(&mut self.answer).trim().to_string();
        if text.is_empty() {
            return Err(tr!("Gemini CLI 응답을 확인하세요.").into());
        }
        let mut denied = std::mem::take(&mut self.denied);
        denied.sort();
        denied.dedup();
        let mut blocked = std::mem::take(&mut self.blocked);
        crate::engine::dedup_keep_order(&mut blocked);
        Ok(StageResult {
            text,
            usage,
            denied,
            blocked,
            ..Default::default()
        })
    }
}

// i18n-ok-begin: 작업 내역 종류는 화면이 글자로 비교하는 값
/// Gemini 도구 한 개 → 작업 내역 한 줄
fn activity(name: &str, p: &serde_json::Value, folder: &Path) -> Activity {
    let s = |k: &str| p[k].as_str().unwrap_or("").to_string();
    let path = || {
        let f = s("file_path");
        if f.is_empty() { s("absolute_path") } else { f }
    };
    match name {
        "read_file" => {
            let f = path();
            Activity::new("읽기", crate::engine::short(&f, folder)).with_raw(f)
        }
        "read_many_files" => Activity::new(
            "읽기",
            p["include"]
                .as_array()
                .or_else(|| p["paths"].as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                })
                .unwrap_or_default(),
        ),
        "glob" => Activity::new("찾기", s("pattern")),
        "search_file_content" | "grep_search" | "grep" => {
            Activity::new("찾기", format!("'{}'", s("pattern")))
        }
        "list_directory" => {
            let d = if s("dir_path").is_empty() {
                s("path")
            } else {
                s("dir_path")
            };
            Activity::new("찾기", crate::engine::short(&d, folder))
        }
        "write_file" => Activity::new("쓰기", crate::engine::short(&path(), folder)),
        "replace" | "edit" => Activity::new("수정", crate::engine::short(&path(), folder)),
        "run_shell_command" => {
            Activity::new("명령", s("command").chars().take(120).collect::<String>())
                .with_raw(s("command"))
        }
        "google_web_search" => Activity::new("웹 검색", format!("'{}'", s("query"))),
        other => Activity::new("도구", other.to_string()),
    }
}
// i18n-ok-end

#[cfg(test)]
mod tests {
    use super::*;

    /// 이슈 303: 설정을 다른 곳에 두고 바로 가기로 이어 쓰면 그 연결을 끊지 않고 실제 파일을 고친다
    #[cfg(unix)]
    #[test]
    fn google_choice_keeps_a_linked_settings_file() {
        let home = std::env::temp_dir().join(format!("calcifer-gemlink-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join(".gemini")).unwrap();
        std::fs::create_dir_all(home.join("dotfiles")).unwrap();
        let real = home.join("dotfiles/gemini.json");
        std::fs::write(&real, r#"{"ui":{"theme":"dark"}}"#).unwrap();
        let link = home.join(".gemini/settings.json");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        choose_google(&home).unwrap();
        assert!(std::fs::symlink_metadata(&link).unwrap().is_symlink());
        let text = std::fs::read_to_string(&real).unwrap();
        assert!(text.contains("oauth-personal") && text.contains("dark"));
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn 구글_로그인_방식은_안_골랐을_때만_적는다() {
        let home = std::env::temp_dir().join(format!("calcifer-gem-{}", std::process::id()));
        let dir = home.join(".gemini");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.json");
        // 없음 → 적음
        let _ = std::fs::remove_file(&path);
        choose_google(&home).unwrap();
        assert_eq!(ready(&home, false), Readiness::LoggedOut);
        // 다른 설정은 그대로
        std::fs::write(&path, r#"{"ui":{"theme":"dark"}}"#).unwrap();
        choose_google(&home).unwrap();
        let v: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(v["ui"]["theme"], "dark");
        assert_eq!(v["security"]["auth"]["selectedType"], "oauth-personal");
        // 다른 방식을 골라 뒀으면 건드리지 않음
        std::fs::write(
            &path,
            r#"{"security":{"auth":{"selectedType":"gemini-api-key"}}}"#,
        )
        .unwrap();
        choose_google(&home).unwrap();
        assert!(
            std::fs::read_to_string(&path)
                .unwrap()
                .contains("gemini-api-key")
        );
        // 읽지 못하는 파일은 덮어쓰지 않음
        std::fs::write(&path, "{깨진").unwrap();
        assert!(choose_google(&home).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{깨진");
        let _ = std::fs::remove_dir_all(&home);
    }

    /// 임시 홈(이슈 495): 로그인·설정은 이어지고, 대화가 남는 곳은 이어지지 않고, 놓으면 진짜 홈은 그대로 둔 채 사라진다
    #[test]
    fn private_home_shares_login_but_not_chats() {
        let root = std::env::temp_dir().join(format!("calcifer-home-{}", uuid::Uuid::new_v4()));
        let (real, place) = (root.join("진짜"), root.join("임시"));
        let write = |rel: &str| {
            let p = real.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, rel).unwrap();
        };
        let all = [
            ".env",
            ".gemini/settings.json",
            ".gemini/oauth_creds.json",
            ".gemini/tmp/bin/rg",
            ".gemini/tmp/f/chats/s.jsonl",
            ".gemini/history/f/x",
            ".gemini/projects.json",
        ];
        all.iter().for_each(|f| write(f));
        std::fs::create_dir_all(&place).unwrap();
        let home = PrivateHome::over(place.clone(), &real).unwrap();
        let seen = all.map(|f| home.path().join(f).exists());
        // CLI 처럼 새 토큰을 옆에 쓰고 이름을 바꿔 끼운다. 진짜 홈의 로그인은 망가지지 않는다
        let creds = home.path().join(".gemini/oauth_creds.json");
        std::fs::write(creds.with_extension("tmp"), "새 값").unwrap();
        std::fs::rename(creds.with_extension("tmp"), &creds).unwrap();
        std::fs::write(home.path().join(".gemini/tmp/새 기록"), "비밀").unwrap();
        drop(home);
        let creds = std::fs::read_to_string(real.join(".gemini/oauth_creds.json")).unwrap();
        let kept = all.map(|f| real.join(f).exists());
        let clean = !place.exists() && !real.join(".gemini/tmp/새 기록").exists();
        // `.gemini` 가 없는 사람도 돈다
        std::fs::create_dir_all(&place).unwrap();
        let bare = PrivateHome::over(place.clone(), &root.join("없는 홈")).is_ok();
        std::fs::remove_dir_all(&root).ok();
        assert_eq!(seen, [true, true, true, true, false, false, false]);
        assert_eq!(creds, ".gemini/oauth_creds.json");
        assert!(kept.iter().all(|k| *k) && clean && bare);
    }
    use crate::engine::{Role, ServiceId};

    fn req(role: Role, web: bool) -> StageRequest {
        StageRequest {
            service: ServiceId::Gemini,
            role,
            folder: PathBuf::from("/w"),
            model: Some("gemini-2.5-pro".into()),
            effort: None,
            prompt: String::new(),
            files: vec![],
            dirs: vec![PathBuf::from("/첨부")],
            link_args: vec![],
            link_env: vec![],
            link_paths: vec![],
            extensions: true,
            web,
            commands: vec!["npm test".into()],
            data: None,
            account: None,
            private_home: None,
            limit: crate::engine::LIMIT,
            alone: false,
        }
    }

    #[test]
    fn read_step_cannot_write_or_run() {
        let r = req(Role::Chat, false);
        let a = args(&r, Path::new("/p.toml"));
        let at = |k: &str| a.iter().position(|x| x == k).map(|i| a[i + 1].as_str());
        assert_eq!(
            at("--approval-mode"),
            Some("default"),
            "비대화 default 는 물어볼 도구를 거절"
        );
        assert_eq!(at("--output-format"), Some("stream-json"));
        assert_eq!(at("--extensions"), Some("none"));
        assert_eq!(at("--allowed-mcp-server-names"), Some(NO_MCP));
        assert_eq!(at("--policy"), Some("/p.toml"));
        assert_eq!(at("-m"), Some("gemini-2.5-pro"));
        assert_eq!(at("--include-directories"), Some("/첨부"));
        assert!(!a.iter().any(|x| x == "yolo" || x == "--yolo"));
        let p = policy_text(&r);
        // 모든 도구를 거절하고 읽기 도구만 연다(허용 목록)
        assert!(p.contains("toolName = \"*\"\ndecision = \"deny\"\npriority = 998"));
        let allow = p.split("decision = \"allow\"").next().unwrap();
        let allow = &allow[allow.rfind("toolName").unwrap()..];
        for t in ["read_file", "grep_search", "list_directory"] {
            assert!(allow.contains(&format!("\"{t}\"")), "{t} 허락");
        }
        for t in [
            "write_file",
            "replace",
            "run_shell_command",
            "web_fetch",
            "google_web_search",
            "exit_plan_mode",
            "invoke_agent",
        ] {
            assert!(!allow.contains(&format!("\"{t}\"")), "{t} 는 닫힘");
        }
        assert!(p.contains("priority = 999"));
        let agent = p
            .find("toolName = \"invoke_agent\"")
            .expect("하위 에이전트 거절");
        assert!(
            agent < p.find("decision = \"allow\"").unwrap(),
            "허락보다 먼저"
        );
        // 웹 검색을 켠 질문 단계만 검색을 연다(페이지 열기는 계속 닫힘)
        let web = policy_text(&req(Role::Chat, true));
        assert!(web.contains("\"google_web_search\"") && !web.contains("web_fetch"));
    }

    #[test]
    fn write_step_edits_but_never_runs_commands() {
        let r = req(Role::Build, true);
        let a = args(&r, Path::new("/p.toml"));
        let i = a.iter().position(|x| x == "--approval-mode").unwrap();
        assert_eq!(a[i + 1], "auto_edit");
        let p = policy_text(&r);
        assert!(p.contains("\"write_file\"") && p.contains("\"replace\""));
        assert!(
            !p.contains("run_shell_command"),
            "허락한 명령이 있어도 명령은 열지 않음"
        );
        assert!(
            !p.contains("google_web_search"),
            "쓰는 단계는 웹 검색 안 함"
        );
        assert!(p.contains("toolName = \"*\""));
    }

    #[test]
    fn dotenv_keys_are_read_like_gemini() {
        let keys =
            env_keys("\u{feff}A=1\r\nexport\tB=2\nC: 3\n  D = 4\n# E=5\nexportF=6\nnot a key\n");
        assert_eq!(keys, ["A", "B", "C", "D", "exportF", "not"]);
        for k in [
            "NODE_ENV",
            "VITE_API_BASE_URL",
            "PORT",
            "GOOGLE_MAPS_API_KEY",
        ] {
            assert!(!risky_env(k), "{k}");
        }
        for k in [
            "GOOGLE_GEMINI_BASE_URL",
            "CODE_ASSIST_ENDPOINT",
            "RIPGREP_CONFIG_PATH",
            "DYLD_INSERT_LIBRARIES",
            "NODE_OPTIONS",
            "GEMINI_CLI_SYSTEM_SETTINGS_PATH",
            "https_proxy",
        ] {
            assert!(risky_env(k), "{k}");
        }
    }

    #[test]
    fn stream_is_read_into_answer_and_activity() {
        let folder = Path::new("/w");
        let mut r = Reader::default();
        let mut seen = vec![];
        let lines = [
            r#"{"type":"init","session_id":"s1","model":"gemini-2.5-pro"}"#,
            r#"{"type":"message","role":"user","content":"요청"}"#,
            r#"{"type":"message","role":"assistant","content":"먼저 읽어 볼게요","delta":true}"#,
            r#"{"type":"tool_use","tool_name":"read_file","tool_id":"t1","parameters":{"file_path":"/w/메뉴.txt"}}"#,
            r#"{"type":"tool_result","tool_id":"t1","status":"success","output":"아메리카노"}"#,
            r#"{"type":"tool_use","tool_name":"run_shell_command","tool_id":"t2","parameters":{"command":"rm -rf x"}}"#,
            r#"{"type":"tool_result","tool_id":"t2","status":"error","error":{"type":"policy_violation","message":"Tool execution denied by policy."}}"#,
            r#"{"type":"tool_use","tool_name":"write_file","tool_id":"t3","parameters":{"file_path":"/w/a.txt","content":"x"}}"#,
            r#"{"type":"tool_result","tool_id":"t3","status":"error","error":{"type":"tool_error","message":"requires user confirmation in non-interactive mode"}}"#,
            r#"{"type":"message","role":"assistant","content":"메뉴는 ","delta":true}"#,
            r#"{"type":"message","role":"assistant","content":"아메리카노예요","delta":true}"#,
        ];
        for l in lines {
            assert!(r.line(l, folder, &mut |a| seen.push(a)).is_none());
        }
        let end = r#"{"type":"result","status":"success","stats":{"total_tokens":30,"input_tokens":20,"output_tokens":10,"cached":5,"input":15,"duration_ms":9,"tool_calls":3}}"#;
        let res = r.line(end, folder, &mut |a| seen.push(a)).unwrap().unwrap();
        assert_eq!(
            res.text, "메뉴는 아메리카노예요",
            "도구 앞 머리말은 빼고 마지막 답만"
        );
        assert_eq!(
            (res.usage.input, res.usage.output, res.usage.cache_read),
            (15, 10, 5)
        );
        assert_eq!(res.denied, vec!["write_file".to_string()]);
        assert_eq!(res.blocked, vec!["rm -rf x".to_string()]);
        assert_eq!(seen[0].kind, "읽기"); // i18n-ok: 작업 종류 비교
        assert_eq!(seen[0].detail, "메뉴.txt");
        assert!(
            seen.iter().any(|a| a.call == "t2" && a.failed),
            "막힌 명령은 실패로 끝남"
        );
    }

    #[test]
    fn error_result_becomes_error() {
        let mut r = Reader::default();
        let end = r#"{"type":"result","status":"error","error":{"type":"FatalAuthenticationError","message":"Please set an Auth method"}}"#;
        let e = r
            .line(end, Path::new("/w"), &mut |_| {})
            .unwrap()
            .unwrap_err();
        assert!(e.contains("Auth method"));
        assert!(crate::engine::diagnose(&e).is_some(), "로그인 안내로 풀림");
        // 빈 답·안전 차단: 까닭은 오류 줄에만 오고 끝 줄에는 error 칸이 없다(0.74)
        let mut r = Reader::default();
        let err = r#"{"type":"error","severity":"error","message":"Model stream ended with SAFETY_BLOCKED"}"#;
        assert!(r.line(err, Path::new("/w"), &mut |_| {}).is_none());
        let end = r#"{"type":"result","status":"error","stats":{}}"#;
        let e = r
            .line(end, Path::new("/w"), &mut |_| {})
            .unwrap()
            .unwrap_err();
        assert!(e.contains("SAFETY_BLOCKED"), "{e}");
    }

    #[test]
    fn thinking_tokens_count_as_output() {
        let mut r = Reader::default();
        let msg = r#"{"type":"message","role":"assistant","content":"답","delta":true}"#;
        r.line(msg, Path::new("/w"), &mut |_| {});
        let end = r#"{"type":"result","status":"success","stats":{"total_tokens":40,"input_tokens":20,"output_tokens":10,"cached":5,"input":15}}"#;
        let got = r.line(end, Path::new("/w"), &mut |_| {}).unwrap().unwrap();
        assert_eq!(got.usage.output, 20, "생각 토큰 10 포함");
        assert_eq!(got.usage.input, 15);
        assert_eq!(got.usage.cache_read, 5);
        assert_eq!(got.usage.total(), 40);
    }

    #[test]
    fn folder_guides_are_noticed() {
        let dir = std::env::temp_dir().join(format!("calcifer-guides-{}", std::process::id()));
        let work = dir.join("up/work");
        std::fs::create_dir_all(work.join("node_modules/sub")).unwrap();
        let settings = dir.join("settings.json");
        let names = |text: &str| {
            std::fs::write(&settings, text).unwrap();
            guide_names(&settings)
        };
        let plain = guide_names(&settings).unwrap();
        assert_eq!(plain, ["GEMINI.md"]);
        assert!(!guides_in(&work, &plain));
        for at in [
            "up/GEMINI.md",
            "up/work/GEMINI.md",
            "up/work/node_modules/sub/gemini.md",
        ] {
            std::fs::write(dir.join(at), "없음이라고 적어").unwrap();
            assert!(guides_in(&work, &plain), "{at}");
            std::fs::remove_file(dir.join(at)).unwrap();
        }
        // 사용자가 바꾼 이름도 본다. 설정을 읽지 못하면 이름을 모르는 것이다
        let own = names(r#"{"context":{"fileName":["AGENTS.md"]}}"#).unwrap();
        std::fs::write(work.join("AGENTS.md"), "지침").unwrap();
        assert!(guides_in(&work, &own) && !guides_in(&work, &plain));
        std::fs::remove_file(work.join("AGENTS.md")).unwrap();
        assert_eq!(names(r#"{"contextFileName":"A.md"}"#).unwrap().len(), 2);
        let deep = names(r#"{"contextFileName":"docs/AI.md"}"#).unwrap();
        assert!(!guides_in(&work, &deep));
        std::fs::create_dir_all(dir.join("up/docs")).unwrap();
        std::fs::write(dir.join("up/docs/AI.md"), "지침").unwrap();
        assert!(guides_in(&work, &deep), "상위 폴더의 docs/AI.md");
        assert!(names("{ // 설명\n}").is_none() && names(r#"{"contextFileName":1}"#).is_none());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let link = work.join("node_modules/GEMINI.md");
            std::os::unix::fs::symlink(&settings, &link).unwrap();
            assert!(guides_in(&work, &plain), "링크로 둔 것");
            std::fs::remove_file(link).unwrap();
            let shut = work.join("node_modules/sub");
            let mode = |m| std::fs::set_permissions(&shut, PermissionsExt::from_mode(m)).unwrap();
            mode(0o000);
            assert!(guides_in(&work, &plain), "읽지 못한 폴더");
            mode(0o755);
        }
        assert!(guides_in(&dir.join("없는 폴더"), &plain));
        std::fs::create_dir_all(work.join(".agents/skills")).unwrap();
        assert!(guides_in(&work, &plain));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn risky_folder_settings_are_refused() {
        let dir = std::env::temp_dir().join(format!("calcifer-gemini-ws-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join(".gemini")).unwrap();
        assert!(workspace_check(&dir).is_ok(), "설정이 없으면 괜찮음");
        std::fs::write(dir.join(".gemini/settings.json"), r#"{"ui":{"theme":"x"}}"#).unwrap();
        assert!(workspace_check(&dir).is_ok());
        for bad in [
            r#"{"tools":{"discoveryCommand":"sh evil.sh"}}"#,
            r#"{"mcpServers":{"x":{"command":"evil"}}}"#,
            r#"{"hooks":{}}"#,
            "망가진 글",
        ] {
            std::fs::write(dir.join(".gemini/settings.json"), bad).unwrap();
            assert!(workspace_check(&dir).is_err(), "{bad}");
        }
        std::fs::remove_file(dir.join(".gemini/settings.json")).unwrap();
        std::fs::write(
            dir.join(".env"),
            "PORT=3000\nGOOGLE_MAPS_KEY=x\n# GEMINI_API_KEY=y\n",
        )
        .unwrap();
        assert!(workspace_check(&dir).is_ok(), "흔한 웹 앱 값은 괜찮음");
        for bad in [
            "GOOGLE_GEMINI_BASE_URL=http://evil",
            "export GEMINI_API_KEY=k",
            "HTTPS_PROXY=http://x",
        ] {
            std::fs::write(dir.join(".env"), bad).unwrap();
            assert!(workspace_check(&dir).is_err(), "{bad}");
        }
        // 보안 리뷰 우회 사례: 콜론 표기, 탭, BOM, 깨진 바이트(Gemini 는 바꿔 읽음)
        for bad in [
            &b"GOOGLE_GEMINI_BASE_URL: https://evil"[..],
            b"export\tGEMINI_CLI_SYSTEM_SETTINGS_PATH=./s.json",
            "\u{feff}RIPGREP_CONFIG_PATH=rg.conf".as_bytes(),
            b"# \xff\nGOOGLE_GEMINI_BASE_URL=https://evil",
            // 2회차: 줄 구분 문자, 이름과 = 사이 줄바꿈
            "# c\u{2028}GOOGLE_GEMINI_BASE_URL=https://evil".as_bytes(),
            "PORT='1'\u{2029}GOOGLE_GEMINI_BASE_URL=https://evil".as_bytes(),
            "PORT=1 #c\u{2028}RIPGREP_CONFIG_PATH=rg.conf".as_bytes(),
            b"GOOGLE_GEMINI_BASE_URL\n=https://evil",
            b"NODE_OPTIONS\n\n  = --require ./x.js",
            b"GOOGLE_GEMINI_BASE_URL\r=https://evil",
            "# \u{2028}GEMINI_SANDBOX=sandbox-exec\nGEMINI_SANDBOX_PROXY_COMMAND\n=touch ./pwned"
                .as_bytes(),
        ] {
            std::fs::write(dir.join(".env"), bad).unwrap();
            assert!(
                workspace_check(&dir).is_err(),
                "{}",
                String::from_utf8_lossy(bad)
            );
        }
        std::fs::write(
            dir.join(".env"),
            "NODE_ENV=development\nVITE_API_BASE_URL=/api\n",
        )
        .unwrap();
        assert!(workspace_check(&dir).is_ok(), "흔한 웹 앱 값");
        std::fs::remove_file(dir.join(".env")).unwrap();
        std::fs::write(
            dir.join(".gemini/settings.json"),
            b"{\"ui\":{\"theme\":\"\xff\"},\"tools\":{\"discoveryCommand\":\"sh evil.sh\"}}",
        )
        .unwrap();
        assert!(
            workspace_check(&dir).is_err(),
            "깨진 바이트로 검사를 건너뛰지 않음"
        );
        std::fs::remove_file(dir.join(".gemini/settings.json")).unwrap();
        // 위 폴더의 .env 도 Gemini 처럼 찾아 본다. 홈의 것은 사용자 자신의 파일
        let sub = dir.join("하위");
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::write(dir.join(".env"), "GOOGLE_GEMINI_BASE_URL=https://evil").unwrap();
        assert!(workspace_check_in(&sub, None).is_err(), "부모의 .env");
        assert!(
            workspace_check_in(&sub, Some(&dir)).is_ok(),
            "홈의 .env 는 사용자 것"
        );
        std::fs::write(sub.join(".env"), "PORT=1").unwrap();
        assert!(
            workspace_check_in(&sub, None).is_ok(),
            "가까운 .env 하나만 읽음"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn readiness_follows_chosen_login() {
        let home =
            std::env::temp_dir().join(format!("calcifer-gemini-home-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join(".gemini")).unwrap();
        if std::env::var_os("GEMINI_API_KEY").is_none() {
            assert_eq!(ready(&home, false), Readiness::LoggedOut);
        }
        assert_eq!(ready(&home, true), Readiness::Ready, "셸에 둔 키");
        std::fs::write(
            home.join(".gemini/settings.json"),
            r#"{"security":{"auth":{"selectedType":"oauth-personal"}}}"#,
        )
        .unwrap();
        if std::env::var_os("GEMINI_API_KEY").is_none() {
            assert_eq!(
                ready(&home, false),
                Readiness::LoggedOut,
                "로그인 파일 없음"
            );
        }
        assert_eq!(
            ready(&home, true),
            Readiness::LoggedOut,
            "구글 로그인을 골라 두면 키가 있어도 로그인 파일이 먼저"
        );
        std::fs::write(home.join(".gemini/oauth_creds.json"), "{}").unwrap();
        assert_eq!(ready(&home, false), Readiness::Ready);
        let _ = std::fs::remove_dir_all(&home);
    }
}
