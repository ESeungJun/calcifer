//! 앱 조작 도우미(이슈 297): 맥 권한(손쉬운 사용·자동화)을 Calcifer 본체가 아니라
//! 따로 번들 ID 를 가진 도우미 앱(`Calcifer Desktop.app`)에 붙인다.
//!
//! - 맥 권한은 책임 프로세스에 붙는다. AI CLI 가 띄운 자식은 모두 Calcifer.app 이 책임 프로세스라,
//!   실제 조작은 LaunchServices 로 띄운 도우미 앱(스스로 책임 프로세스)이 한다.
//! - 같은 실행 파일이 두 가지로 돈다.
//!   - 중계(`--desktop-mcp <번들 ID 목록>`): AI CLI 가 띄운다. 도우미 앱에 소켓으로 붙어 MCP 를 그대로 넘긴다.
//!   - 서버(`--serve`, LaunchServices 로 뜸): 연결한 쪽이 같은 실행 파일인지 보고, 허락 목록(인자 ∩ 설정)으로 조작한다.
//! - 단계 등록은 본체만 한다: 건너편 프로세스의 코드 서명이 도우미와 같은 팀의 본체여야 한다(이슈 320, `codesign`).
//! - 개발 빌드는 앱 묶음 밖이면 중계 없이 그 자리에서 서버로 돈다. 권한은 개발 도구에 붙는다. 출시 빌드는 돌지 않는다.

use std::path::{Path, PathBuf};

/// 본체 묶음 안 도우미 앱 이름(Contents/Helpers 아래)
pub const HELPER_APP: &str = "Calcifer Desktop.app";
/// 도우미 실행 파일 이름
pub const HELPER_EXE: &str = "calcifer-desktop";
/// LaunchServices 로 뜬 도우미 앱에 주는 인자
pub const SERVE: &str = "--serve";
/// 중계가 처음 보내는 한 줄(허락할 번들 ID 목록 JSON)의 최대 길이
const HANDSHAKE_MAX: usize = 8 * 1024;
/// 등록 하나를 두는 가장 긴 시간. 단계 하나가 가장 오래 도는 시간(`engine::LIMIT`)보다 조금 길다:
/// 단계가 끝났는데 본체가 연결을 놓지 못해도 표가 계속 쓰이지 않게(이슈 320)
#[cfg(target_os = "macos")]
const STAGE_MAX: std::time::Duration =
    std::time::Duration::from_secs(crate::engine::LIMIT.as_secs() + 60);
/// 등록할 때 도우미가 되묻는 값의 길이
#[cfg(target_os = "macos")]
const NONCE_LEN: usize = 32;

/// `exe` 가 `X.app/Contents/MacOS/` 안에 있으면 `X.app`
pub fn bundle_of(exe: &Path) -> Option<PathBuf> {
    let macos = exe.parent()?;
    let contents = macos.parent()?;
    let app = contents.parent()?;
    (macos.file_name()? == "MacOS"
        && contents.file_name()? == "Contents"
        && app.extension()? == "app")
        .then(|| app.to_path_buf())
}

/// 본체 실행 파일에서 본 도우미 실행 파일 자리.
/// 앱 묶음이면 `Contents/Helpers/Calcifer Desktop.app` 안, 개발 버전이면 같은 폴더
pub fn helper_path(main_exe: &Path) -> Option<PathBuf> {
    match bundle_of(main_exe) {
        Some(app) => Some(
            app.join("Contents/Helpers")
                .join(HELPER_APP)
                .join("Contents/MacOS")
                .join(HELPER_EXE),
        ),
        None => Some(main_exe.parent()?.join(HELPER_EXE)),
    }
}

/// 있는 도우미 실행 파일. 없으면(빌드에 빠짐) 조작 연결을 만들지 않는다
pub fn helper(main_exe: &Path) -> Option<PathBuf> {
    helper_path(main_exe).filter(|p| p.is_file())
}

/// 도우미 앱이 쓰는 소켓 자리. 사용자 전용 임시 폴더에 앱 자리·판마다 다른 이름
/// (개발·출시본이 섞이지 않고, 앱 안 업데이트 뒤 떠 있던 옛 도우미에 새 중계가 붙지 않게).
/// 유닉스 소켓 경로 제한(104바이트) 안에 들게 짧게 한다
pub fn socket_path(app: &Path, tmp: &Path) -> PathBuf {
    socket_for(app, tmp, env!("CARGO_PKG_VERSION"))
}

fn socket_for(app: &Path, tmp: &Path, version: &str) -> PathBuf {
    use sha2::Digest;
    let mut h = sha2::Sha256::new();
    h.update(app.to_string_lossy().as_bytes());
    h.update(b"\0");
    h.update(version.as_bytes());
    let short: String = h
        .finalize()
        .iter()
        .take(4)
        .map(|b| format!("{b:02x}"))
        .collect();
    tmp.join(format!("calcifer-desktop-{short}.sock"))
}

/// 연결이 처음 보낸 한 줄
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Hello {
    /// 중계: 허락할 번들 ID 목록(JSON 글)과, 쓰기 단계면 단계 표(이슈 310)
    Relay { apps: String, stage: Option<String> },
    /// 본체: 확인받은 단계 등록(이슈 310). 연결이 열려 있는 동안만 유효하다
    Register { stage: String, apps: Vec<String> },
}

/// 처음 보낸 한 줄을 읽는다. 중계는 번들 ID 목록(`[...]`)이나 `{"apps":[...],"stage":"표"}`,
/// 본체는 `{"register":"표","apps":[...]}`. 그 밖의 꼴은 거절
pub fn handshake(line: &str) -> Option<Hello> {
    let line = line.trim_end_matches(['\r', '\n']);
    if line.len() > HANDSHAKE_MAX {
        return None;
    }
    let v: serde_json::Value = serde_json::from_str(line).ok()?;
    if v.is_array() {
        serde_json::from_value::<Vec<String>>(v).ok()?;
        return Some(Hello::Relay {
            apps: line.to_string(),
            stage: None,
        });
    }
    let apps: Vec<String> = serde_json::from_value(v.get("apps")?.clone()).ok()?;
    let token = |k: &str| {
        v.get(k)
            .and_then(|t| t.as_str())
            .filter(|t| crate::desktop::stage_ok(t))
            .map(str::to_string)
    };
    if v.get("register").is_some() {
        return Some(Hello::Register {
            stage: token("register")?,
            apps,
        });
    }
    // 표 꼴이 틀리면 질문 단계로 보지 않고 거절한다(틀린 표로 읽기만이라도 얻지 못하게)
    let stage = match v.get("stage") {
        None => None,
        Some(_) => Some(token("stage")?),
    };
    Some(Hello::Relay {
        apps: serde_json::to_string(&apps).ok()?,
        stage,
    })
}

/// 지금 등록된 확인 단계: 단계 표 → 그 단계에서 조작할 번들 ID(이슈 310)
/// 값의 앞 숫자는 등록 번호다: 같은 표를 다음 단계가 다시 등록하면 덮어쓰고, 앞 등록은 자기 번호일 때만 지운다
pub type Stages =
    std::sync::Arc<std::sync::Mutex<std::collections::HashMap<String, (u64, Vec<String>)>>>;

/// 도우미 앱 묶음에서 본 본체 실행 파일 폴더(`Calcifer.app/Contents/MacOS`). 도우미가 `Contents/Helpers` 안에 있을 때만
pub fn host_dir(helper_app: &Path) -> Option<PathBuf> {
    let helpers = helper_app.parent()?;
    (helpers.file_name()? == "Helpers").then(|| helpers.parent().map(|c| c.join("MacOS")))?
}

/// 이 도우미 앱의 본체. 팀 서명이 있는 도우미는 서명이 맞는 Calcifer.app 안에 있을 때만 돈다:
/// 묶음을 복사해 본체 실행 파일만 바꾼 것에서는 뜨지 않는다(이슈 320)
#[cfg(target_os = "macos")]
fn host_of(helper_app: &Path, rule: crate::codesign::Rule) -> Result<Option<Host>, String> {
    let dir = host_dir(helper_app);
    if rule != crate::codesign::Rule::Unsigned {
        // Calcifer.app/Contents/MacOS → Calcifer.app
        let app = dir.as_deref().and_then(|d| d.parent()?.parent());
        if !app.is_some_and(|a| rule.allows_bundle(a)) {
            return Err(outside_bundle());
        }
    }
    Ok(dir.map(|dir| Host { dir, rule }))
}

/// 사용자 전용 임시 폴더(맥은 `_CS_DARWIN_USER_TEMP_DIR`, 0700).
/// 못 찾으면 여러 사용자가 같이 쓰는 /tmp 로 넘어가지 않고 오류(다른 사용자가 소켓을 먼저 잡지 못하게)
#[cfg(target_os = "macos")]
fn user_tmp() -> Result<PathBuf, String> {
    use std::os::unix::ffi::OsStringExt;
    let mut buf = vec![0u8; 1024];
    // SAFETY: buf 길이를 그대로 넘기고, 돌려준 길이(끝의 0 포함)만큼만 읽는다
    let n = unsafe {
        libc::confstr(
            libc::_CS_DARWIN_USER_TEMP_DIR,
            buf.as_mut_ptr() as *mut libc::c_char,
            buf.len(),
        )
    };
    if n == 0 || n > buf.len() {
        return Err(crate::tr!("사용자 임시 폴더를 찾지 못했어요.").into());
    }
    buf.truncate(n - 1);
    Ok(PathBuf::from(std::ffi::OsString::from_vec(buf)))
}

/// 소켓 건너편 프로세스의 실행 파일(정규화한 경로)
#[cfg(target_os = "macos")]
pub fn peer_exe(stream: &std::os::unix::net::UnixStream) -> Option<PathBuf> {
    use std::os::fd::AsRawFd;
    use std::os::unix::ffi::OsStringExt;
    let mut pid: libc::pid_t = 0;
    let mut len = std::mem::size_of::<libc::pid_t>() as libc::socklen_t;
    // SAFETY: pid 자리와 그 크기를 넘긴다
    let r = unsafe {
        libc::getsockopt(
            stream.as_raw_fd(),
            libc::SOL_LOCAL,
            libc::LOCAL_PEERPID,
            &mut pid as *mut libc::pid_t as *mut libc::c_void,
            &mut len,
        )
    };
    if r != 0 || pid <= 0 {
        return None;
    }
    let mut buf = vec![0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
    // SAFETY: buf 길이를 그대로 넘기고, 돌려준 길이만큼만 읽는다
    let n =
        unsafe { libc::proc_pidpath(pid, buf.as_mut_ptr() as *mut libc::c_void, buf.len() as u32) };
    if n <= 0 {
        return None;
    }
    buf.truncate(n as usize);
    PathBuf::from(std::ffi::OsString::from_vec(buf))
        .canonicalize()
        .ok()
}

/// 중계: AI CLI 의 표준 입출력을 도우미 앱 소켓으로 넘긴다. 도우미가 안 떠 있으면 LaunchServices 로 띄운다.
/// 소켓 건너편이 자기와 같은 실행 파일(도우미 서버)인지 보고서야 허락 목록·MCP 를 보낸다(소켓을 선점한 다른 프로그램에 넘기지 않게).
/// 도우미에 붙지 못하면 끝내지 않고 그 자리에서 MCP 에 답해, 도구를 부를 때마다 이유를 오류 결과로 돌려준다(이슈 311)
pub fn relay(arg: &str, stage: Option<&str>) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        use std::io::{BufRead, Write};
        // 설정 언어를 맞춘다(안내 문구가 설정 언어로 나가게). 허락 판정은 서버가 따로 읽는다
        let saved = crate::desktop::load_saved();
        let exe = std::env::current_exe()
            .and_then(|e| e.canonicalize())
            .map_err(|e| e.to_string())?;
        let Some(app) = bundle_of(&exe) else {
            if !serves_in_place(cfg!(debug_assertions)) {
                return Err(outside_bundle());
            }
            crate::desktop::serve_stdio(arg, &saved);
            return Ok(());
        };
        // 잇는 쪽은 다른 스레드에서 읽으므로 잠금(StdinLock) 대신 Stdin 을 감싼다
        let stdin = || {
            std::io::BufReader::new(std::io::stdin())
                .lines()
                .map_while(Result::ok)
        };
        let mut stream = match connect(&app, &exe) {
            Ok(s) => s,
            Err(reason) => {
                eprintln!("{reason}");
                answer_down(&reason, arg, &saved, stdin(), std::io::stdout());
                return Ok(());
            }
        };
        // 허락 목록을 보내지 못했거나 서버가 답 없이 끊었으면(허락 목록 꼴이 틀림, 끝나는 중) 그동안의 요청을 여기서 답한다
        // 쓰기 단계면 단계 표를 함께 보낸다(이슈 310). 표가 없으면 예전 꼴(목록만) 그대로
        // 목록 꼴이 틀리면 빈 목록으로 바꾸지 않고 그대로 보내 서버가 거절하게 한다
        let hello = match (stage, serde_json::from_str::<Vec<String>>(arg)) {
            (Some(t), Ok(apps)) => serde_json::json!({ "apps": apps, "stage": t }).to_string(),
            _ => arg.to_string(),
        };
        let replay: Option<Box<dyn Iterator<Item = String>>> =
            if writeln!(stream, "{hello}").is_err() {
                Some(Box::new(stdin()))
            } else {
                forward(stream, stdin(), &mut std::io::stdout())?
                    .map(|r| Box::new(r) as Box<dyn Iterator<Item = String>>)
            };
        if let Some(replay) = replay {
            let reason =
                crate::tr!("앱 조작 도우미가 연결을 받지 않았어요. 잠시 뒤 다시 해 주세요.")
                    .to_string();
            eprintln!("{reason}");
            answer_down(&reason, arg, &saved, replay, std::io::stdout());
        }
        Ok(())
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (arg, stage);
        Ok(())
    }
}

/// 앱 묶음 밖에서 그 자리 조작 서버로 돌아도 되는지: 개발 빌드만.
/// 출시 빌드는 실행 파일만 꺼내 띄워도 조작하지 않는다(이슈 320)
#[cfg(target_os = "macos")]
fn serves_in_place(debug_build: bool) -> bool {
    debug_build
}

#[cfg(target_os = "macos")]
fn outside_bundle() -> String {
    crate::tr!("앱 조작 도우미는 Calcifer 앱 안에서만 돌아요.").into()
}

/// 본체가 쥐고 있는 단계 등록(이슈 310). 놓으면(단계가 끝나거나 본체가 죽으면) 연결이 끊겨 도우미가 등록을 지운다
pub struct Registration {
    #[cfg(unix)]
    _stream: std::os::unix::net::UnixStream,
}

/// 확인받은 단계를 도우미에 등록한다. `main_exe` 는 본체 실행 파일.
/// 개발 버전(앱 묶음 밖)은 도우미 서버가 없어 등록하지 않는다(None). 도우미에 붙지 못하면 오류
pub fn register(
    main_exe: &Path,
    stage: &str,
    apps: &[String],
) -> Result<Option<Registration>, String> {
    #[cfg(target_os = "macos")]
    {
        let Some(helper) = helper(main_exe).and_then(|h| h.canonicalize().ok()) else {
            return Ok(None);
        };
        let Some(app) = bundle_of(&helper) else {
            return Ok(None);
        };
        let mut stream = connect(&app, &helper)?;
        if !enroll(&mut stream, stage, apps) {
            return Err(crate::tr!("앱 조작 도우미가 확인 단계를 받지 않았어요.").into());
        }
        Ok(Some(Registration { _stream: stream }))
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (main_exe, stage, apps);
        Ok(None)
    }
}

/// 등록 줄을 보내고, 도우미가 되물은 값을 그대로 돌려준다(`confirm`). 도우미가 받아들였으면 참
#[cfg(target_os = "macos")]
fn enroll(stream: &mut std::os::unix::net::UnixStream, stage: &str, apps: &[String]) -> bool {
    use std::io::{Read, Write};
    let line = serde_json::json!({ "register": stage, "apps": apps });
    let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(5)));
    let mut nonce = [0u8; NONCE_LEN];
    let mut answer = [0u8; 3];
    let done = writeln!(stream, "{line}")
        .and_then(|_| stream.read_exact(&mut nonce))
        .and_then(|_| stream.write_all(&nonce))
        // 서명 확인은 처음 한 번 디스크의 묶음을 읽느라 더 걸릴 수 있다
        .and_then(|_| stream.set_read_timeout(Some(std::time::Duration::from_secs(20))))
        .and_then(|_| stream.read_exact(&mut answer));
    done.is_ok() && &answer == b"ok\n"
}

/// 도우미 앱 소켓에 붙는다. 안 떠 있으면 띄우고 기다린다. 건너편이 같은 실행 파일이 아니면 오류
#[cfg(target_os = "macos")]
fn connect(app: &Path, exe: &Path) -> Result<std::os::unix::net::UnixStream, String> {
    use std::os::unix::net::UnixStream;
    use std::time::{Duration, Instant};
    let sock = socket_path(app, &user_tmp()?);
    let stream = match UnixStream::connect(&sock) {
        Ok(s) => s,
        Err(_) => {
            // 처음 띄울 때는 Gatekeeper 검사로 느릴 수 있어 30초까지 기다린다.
            // 떠 있던 도우미가 막 끝나는 중이면 open 이 새로 띄우지 않으므로 3초마다 다시 부른다
            let start = Instant::now();
            let mut opened: Option<Instant> = None;
            loop {
                if opened.is_none_or(|t| t.elapsed() >= Duration::from_secs(3)) {
                    crate::engine::open_helper_app(app, &[SERVE]);
                    opened = Some(Instant::now());
                }
                std::thread::sleep(Duration::from_millis(100));
                if let Ok(s) = UnixStream::connect(&sock) {
                    break s;
                }
                if start.elapsed() > Duration::from_secs(30) {
                    return Err(
                        crate::tr!("앱 조작 도우미(Calcifer Desktop)를 띄우지 못했어요.").into(),
                    );
                }
            }
        }
    };
    if peer_exe(&stream).as_deref() != Some(exe) {
        return Err(
            crate::tr!("앱 조작 도우미가 아닌 프로그램이 응답해서 연결하지 않았어요.").into(),
        );
    }
    Ok(stream)
}

/// 서버가 답하지 않고 끊었을 때 중계가 다시 답할 요청: 이미 보낸 것, 그 뒤 들어오는 것 차례
#[cfg(target_os = "macos")]
type Replay = std::iter::Chain<std::vec::IntoIter<String>, std::sync::mpsc::IntoIter<String>>;

/// 붙은 소켓과 표준 입출력을 잇는다. 서버가 한 바이트도 답하지 않고 끊으면, 그동안 보낸 요청과
/// 앞으로 들어올 요청을 차례로 돌려준다(중계가 그 자리에서 답하게). 서버가 답했으면 None
#[cfg(target_os = "macos")]
fn forward(
    stream: std::os::unix::net::UnixStream,
    input: impl Iterator<Item = String> + Send + 'static,
    out: &mut impl std::io::Write,
) -> Result<Option<Replay>, String> {
    use std::io::{Read, Write};
    use std::sync::{Arc, Mutex, mpsc};
    #[derive(Default)]
    struct State {
        /// 서버가 한 번이라도 답했다
        answered: bool,
        /// 서버가 답하지 않고 끊었다: 이제부터 들어오는 요청은 중계가 답한다
        failed: bool,
        /// 서버가 답하기 전에 보낸 요청(끊기면 중계가 다시 답한다)
        pending: Vec<String>,
    }
    let state = Arc::new(Mutex::new(State::default()));
    let (tx, rx) = mpsc::channel::<String>();
    let mut up = stream.try_clone().map_err(|e| e.to_string())?;
    {
        let state = state.clone();
        std::thread::spawn(move || {
            for line in input {
                // 상태를 보고 남기는 일은 한 번에 한다: 끊긴 뒤 들어온 줄이 어디에도 안 남는 틈이 없게
                let Ok(mut s) = state.lock() else { break };
                if s.failed {
                    drop(s);
                    if tx.send(line).is_err() {
                        break;
                    }
                    continue;
                }
                if !s.answered {
                    s.pending.push(line.clone());
                }
                drop(s);
                // 쓰기가 실패해도 계속 읽는다: 끊긴 것이면 다음 줄부터 중계가 답한다
                let _ = writeln!(up, "{line}");
            }
            let _ = up.shutdown(std::net::Shutdown::Write);
        });
    }
    let mut down = stream;
    let mut buf = [0u8; 8192];
    let mut answered = false;
    loop {
        let n = match down.read(&mut buf) {
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) if !answered => 0,
            Err(e) => return Err(e.to_string()),
        };
        if n == 0 {
            break;
        }
        if !answered {
            answered = true;
            if let Ok(mut s) = state.lock() {
                s.answered = true;
                s.pending.clear();
            }
        }
        out.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        let _ = out.flush();
    }
    if answered {
        return Ok(None);
    }
    let pending = match state.lock() {
        Ok(mut s) => {
            s.failed = true;
            std::mem::take(&mut s.pending)
        }
        Err(_) => vec![],
    };
    Ok(Some(pending.into_iter().chain(rx)))
}

/// 도우미에 붙지 못했을 때 그 자리에서 답하는 조작 쪽: 무엇을 하든 이유를 오류로 돌려준다(이슈 311)
struct Down(String);

impl crate::desktop::Backend for Down {
    fn running(&mut self) -> Result<Vec<(String, String, String)>, String> {
        Err(self.0.clone())
    }
    fn look(&mut self, _: &str, _: usize) -> Result<crate::desktop::Screen, String> {
        Err(self.0.clone())
    }
    fn press(&mut self, _: &str, _: &str, _: &crate::desktop::Element) -> Result<(), String> {
        Err(self.0.clone())
    }
    fn type_text(&mut self, _: &str, _: &str) -> Result<(), String> {
        Err(self.0.clone())
    }
    fn key(&mut self, _: &str, _: &crate::desktop::Key) -> Result<(), String> {
        Err(self.0.clone())
    }
}

/// 도우미에 붙지 못한 채 MCP 에 답한다: 연결·도구 목록은 그대로 주고, 도구를 부르면 `reason` 을 오류 결과로 돌려준다.
/// AI 가 "도구 서버가 닫힘"만 보고 같은 시도를 되풀이하지 않고 사용자에게 이유를 말하게(이슈 311)
pub fn answer_down(
    reason: &str,
    arg: &str,
    saved: &[crate::desktop::App],
    input: impl IntoIterator<Item = String>,
    output: impl std::io::Write,
) {
    crate::desktop::Server::new(
        crate::desktop::allowed_of(arg, saved),
        Down(reason.to_string()),
    )
    .later(saved)
    .serve_lines(input, output);
}

/// 연결 하나를 맡는다. 첫 줄로 누구인지 가른다.
/// - 중계: 건너편이 `me` 와 같은 실행 파일이어야 한다. 허락 목록은 이 컴퓨터 설정에도 있는 앱만 쓰고(#102),
///   누르기·입력과 '읽기도 확인 받기' 앱 읽기는 그 연결의 단계 표가 `stages` 에 있을 때만 한다(이슈 310)
/// - 본체의 단계 등록: 건너편이 `host` 폴더 바로 아래 실행 파일이고 서명도 본체여야 한다(`confirm`).
///   연결이 끊기거나 `STAGE_MAX` 가 지나면 등록을 지운다
#[cfg(target_os = "macos")]
pub fn handle<B: crate::desktop::Backend>(
    stream: std::os::unix::net::UnixStream,
    peer: Option<PathBuf>,
    me: &Path,
    host: Option<&Host>,
    backend: B,
    saved: &[crate::desktop::App],
    stages: &Stages,
) {
    use std::io::{BufRead, BufReader, Read, Write};
    // 중계(같은 실행 파일)도 본체 폴더의 프로그램도 아니면 첫 줄을 읽기 전에 끊는다
    let from_me = peer.as_deref() == Some(me);
    let from_host = match (&peer, host) {
        (Some(p), Some(h)) => p.parent() == Some(h.dir.as_path()),
        _ => false,
    };
    if !from_me && !from_host {
        return;
    }
    let Ok(read) = stream.try_clone() else { return };
    // 첫 줄은 5초만 기다린다: 연결만 하고 아무것도 보내지 않는 쪽이 스레드를 붙잡지 못하게
    let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(5)));
    let mut reader = BufReader::new(read);
    let mut first = String::new();
    // 첫 줄이 너무 길면 읽기를 멈춘다(take)
    if (&mut reader)
        .take(HANDSHAKE_MAX as u64 + 2)
        .read_line(&mut first)
        .is_err()
    {
        return;
    }
    let _ = stream.set_read_timeout(None);
    match handshake(&first) {
        Some(Hello::Relay { apps, stage }) => {
            if !from_me {
                return;
            }
            let allowed = crate::desktop::allowed_of(&apps, saved);
            let stages = stages.clone();
            crate::desktop::Server::new(allowed, backend)
                .later(saved)
                .gated(Box::new(move || {
                    let token = stage.as_ref()?;
                    stages.lock().ok()?.get(token).map(|(_, apps)| apps.clone())
                }))
                .serve(reader, stream);
        }
        Some(Hello::Register { stage, apps }) => {
            // 본체만 등록한다: 건너편 실행 파일이 본체 실행 파일 폴더 바로 아래이고 서명도 본체여야 한다
            let Some(host) = host.filter(|_| from_host) else {
                return;
            };
            if !confirm(&stream, &mut reader, &host.rule) {
                eprintln!("stage registration refused");
                return;
            }
            // 같은 요청의 다음 쓰는 단계는 같은 표로 다시 등록한다. 앞 등록이 아직 안 지워졌어도 덮어쓴다
            static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
            let mine = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            {
                let Ok(mut map) = stages.lock() else { return };
                map.insert(stage.clone(), (mine, apps));
            }
            let mut out = stream;
            let _ = writeln!(out, "ok");
            hold(&out, STAGE_MAX);
            if let Ok(mut map) = stages.lock()
                && map.get(&stage).is_some_and(|(id, _)| *id == mine)
            {
                map.remove(&stage);
            }
        }
        None => {}
    }
}

/// 도우미가 본체로 받아들이는 쪽
#[cfg(target_os = "macos")]
#[derive(Clone)]
pub struct Host {
    /// 본체 실행 파일 폴더(`Calcifer.app/Contents/MacOS`)
    dir: PathBuf,
    /// 본체가 지켜야 하는 서명
    rule: crate::codesign::Rule,
}

/// 등록 줄을 보낸 프로세스가 지금도 그 자리에 있는 본체인지(이슈 320).
///
/// 소켓은 하위 프로세스에 물려주거나, 줄을 써 둔 채 본체로 `exec` 할 수 있다. 그래서 새로 만든 값을 되묻고,
/// 묻기 전과 답을 받은 뒤의 audit token 이 같은지 본다. 커널은 소켓을 마지막으로 쓴 프로세스를 알려 준다.
/// - 줄을 쓰고 본체로 갈아탄 프로세스: 본체는 이 값을 모르니 답이 오지 않는다
/// - 그 소켓을 함께 쥔 다른 프로세스가 대신 답함: 답한 뒤의 표가 달라진다
/// - 답한 뒤 본체 쪽에서 다른 글(기록 등)이 섞여 표가 본체로 돌아옴: 답 뒤에 남은 글이 있으면 거절한다
#[cfg(target_os = "macos")]
fn confirm(
    stream: &std::os::unix::net::UnixStream,
    reader: &mut std::io::BufReader<std::os::unix::net::UnixStream>,
    rule: &crate::codesign::Rule,
) -> bool {
    use crate::codesign::Token;
    use std::io::{Read, Write};
    let Some(before) = Token::peer(stream) else {
        return false;
    };
    // 등록 줄 뒤에 미리 써 둔 글이 있으면 되묻지 않는다
    if !reader.buffer().is_empty() {
        return false;
    }
    let nonce = uuid::Uuid::new_v4().simple().to_string();
    let mut answer = [0u8; NONCE_LEN];
    let mut out = stream;
    let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(5)));
    let answered = out
        .write_all(nonce.as_bytes())
        .and_then(|_| reader.read_exact(&mut answer));
    let _ = stream.set_read_timeout(None);
    if answered.is_err() || answer != nonce.as_bytes() {
        return false;
    }
    let after = Token::peer(stream);
    // 이 순서를 지킨다: 표를 읽은 뒤에 남은 글을 본다(그 사이 섞인 글도 걸리게)
    after == Some(before) && reader.buffer().is_empty() && quiet(stream) && rule.allows(&before)
}

/// 연결이 살아 있고 아직 읽지 않은 글이 없는지
#[cfg(target_os = "macos")]
fn quiet(stream: &std::os::unix::net::UnixStream) -> bool {
    use std::os::fd::AsRawFd;
    let mut one = 0u8;
    // SAFETY: 한 바이트 자리와 그 크기를 넘긴다. 읽은 것은 소켓에 남는다(MSG_PEEK)
    let n = unsafe {
        libc::recv(
            stream.as_raw_fd(),
            &mut one as *mut u8 as *mut libc::c_void,
            1,
            libc::MSG_PEEK | libc::MSG_DONTWAIT,
        )
    };
    n < 0 && std::io::Error::last_os_error().kind() == std::io::ErrorKind::WouldBlock
}

/// 본체가 연결을 닫거나 죽을 때까지, 길어도 `max` 까지 기다린다
#[cfg(target_os = "macos")]
fn hold(stream: &std::os::unix::net::UnixStream, max: std::time::Duration) {
    use std::io::Read;
    let end = std::time::Instant::now() + max;
    let mut sink = [0u8; 64];
    let mut from = stream;
    loop {
        let left = end.saturating_duration_since(std::time::Instant::now());
        if left.is_zero() || stream.set_read_timeout(Some(left)).is_err() {
            return;
        }
        match from.read(&mut sink) {
            Ok(n) if n > 0 => {}
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            _ => return,
        }
    }
}

/// 서버: LaunchServices 로 뜬 도우미 앱. 소켓을 열고 연결마다 스레드로 처리한다.
/// - 팀 서명이 있는 도우미는 자기를 감싼 Calcifer.app 의 서명도 본체일 때만 돈다(이슈 320)
/// - launchd 아래에서만 돈다: 다른 프로그램의 자식으로 뜨면 권한이 그 부모에 붙고 권한 창도 부모 이름으로 뜬다
/// - 잠금 파일로 하나만 돈다. 소켓 파일은 자기가 묶은 것일 때만 지운다
/// - 소켓 파일이 사라지거나 바뀌면 끝난다(다음 중계가 새로 띄우게). 10분 동안 연결이 없어도 끝난다
pub fn serve() -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        use std::os::fd::AsRawFd;
        use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
        use std::os::unix::net::UnixListener;
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::sync::{Arc, Mutex};
        use std::time::{Duration, Instant};
        // SAFETY: 인자 없는 시스템 호출
        if unsafe { libc::getppid() } != 1 {
            return Err(crate::tr!("앱 조작 도우미는 Calcifer 가 띄울 때만 돌아요.").into());
        }
        let me = std::env::current_exe()
            .and_then(|e| e.canonicalize())
            .map_err(|e| e.to_string())?;
        let app = bundle_of(&me).ok_or_else(outside_bundle)?;
        let host = host_of(&app, crate::codesign::Rule::of_self()?)?;
        let sock = socket_path(&app, &user_tmp()?);
        let lock = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .mode(0o600)
            .open(sock.with_extension("lock"))
            .map_err(|e| e.to_string())?;
        // SAFETY: 열어 둔 파일의 fd. 잠금은 이 프로세스가 끝날 때 풀린다
        if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
            return Ok(()); // 다른 도우미가 돌고 있다
        }
        let _ = std::fs::remove_file(&sock); // 잠금을 쥐었으니 남은 파일은 끝난 도우미의 것
        let listener = UnixListener::bind(&sock).map_err(|e| e.to_string())?;
        let _ = std::fs::set_permissions(&sock, std::fs::Permissions::from_mode(0o600));
        let ino = std::fs::metadata(&sock)
            .map(|m| m.ino())
            .map_err(|e| e.to_string())?;
        let ours = move |p: &Path| {
            std::fs::metadata(p)
                .map(|m| m.ino() == ino)
                .unwrap_or(false)
        };
        let active = Arc::new(AtomicUsize::new(0));
        let last = Arc::new(Mutex::new(Instant::now()));
        let stages = Stages::default();
        {
            let (active, last, sock) = (active.clone(), last.clone(), sock.clone());
            std::thread::spawn(move || {
                let _lock = lock;
                loop {
                    std::thread::sleep(Duration::from_secs(10));
                    if !ours(&sock) {
                        std::process::exit(0);
                    }
                    let idle = last.lock().map(|t| t.elapsed()).unwrap_or_default();
                    if active.load(Ordering::SeqCst) == 0 && idle > Duration::from_secs(600) {
                        // 새 연결을 먼저 막고, 막 들어온 연결이 끝나기를 기다린 뒤 끝낸다
                        let _ = std::fs::remove_file(&sock);
                        std::thread::sleep(Duration::from_secs(2));
                        while active.load(Ordering::SeqCst) > 0 {
                            std::thread::sleep(Duration::from_secs(1));
                        }
                        std::process::exit(0);
                    }
                }
            });
        }
        for stream in listener.incoming().flatten() {
            active.fetch_add(1, Ordering::SeqCst);
            let peer = peer_exe(&stream);
            let (me, active, last) = (me.clone(), active.clone(), last.clone());
            let (host, stages) = (host.clone(), stages.clone());
            std::thread::spawn(move || {
                handle(
                    stream,
                    peer,
                    &me,
                    host.as_ref(),
                    crate::desktop::Mac,
                    &crate::desktop::load_saved(),
                    &stages,
                );
                if let Ok(mut t) = last.lock() {
                    *t = Instant::now();
                }
                active.fetch_sub(1, Ordering::SeqCst);
            });
        }
        Ok(())
    }
    #[cfg(not(target_os = "macos"))]
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(target_os = "macos")]
    use std::io::Write;

    #[test]
    fn helper_sits_inside_the_bundle_or_next_to_the_dev_build() {
        let main = Path::new("/Applications/Calcifer.app/Contents/MacOS/calcifer-app");
        assert_eq!(
            bundle_of(main).unwrap(),
            Path::new("/Applications/Calcifer.app")
        );
        assert_eq!(
            helper_path(main).unwrap(),
            Path::new(
                "/Applications/Calcifer.app/Contents/Helpers/Calcifer Desktop.app/Contents/MacOS/calcifer-desktop"
            )
        );
        // 도우미 자신도 자기 묶음을 안다(소켓 이름이 중계·서버에서 같게)
        let h = helper_path(main).unwrap();
        assert_eq!(
            bundle_of(&h).unwrap(),
            Path::new("/Applications/Calcifer.app/Contents/Helpers/Calcifer Desktop.app")
        );
        // 개발 버전은 같은 폴더
        let dev = Path::new("/w/target/debug/calcifer-app");
        assert!(bundle_of(dev).is_none());
        assert_eq!(
            helper_path(dev).unwrap(),
            Path::new("/w/target/debug/calcifer-desktop")
        );
        // MacOS 폴더라도 .app 묶음이 아니면 개발 버전으로 본다
        assert!(bundle_of(Path::new("/x/Contents/MacOS/a")).is_none());
        // 없는 도우미는 쓰지 않는다
        assert!(helper(Path::new("/없는/곳/calcifer-app")).is_none());
    }

    #[test]
    fn app_control_connection_runs_the_helper() {
        // 조작 연결은 본체가 아니라 도우미 실행 파일을 띄워요(이슈 297)
        if !crate::desktop::supported() {
            return;
        }
        let main = Path::new("/Applications/Calcifer.app/Contents/MacOS/calcifer-app");
        let memo = crate::desktop::App {
            name: "메모".into(),
            bundle: "com.apple.Notes".into(),
            read_ask: false,
        };
        let c = crate::desktop::connection(&[memo], &helper_path(main).unwrap(), true).unwrap();
        assert!(
            c.command
                .ends_with("Calcifer Desktop.app/Contents/MacOS/calcifer-desktop")
        );
        assert!(!c.command.contains("MacOS/calcifer-app"));
        assert_eq!(c.args[0], crate::desktop::FLAG);
    }

    #[test]
    fn socket_name_differs_per_version() {
        // 앱 안 업데이트 뒤 떠 있던 옛 도우미에 새 중계가 붙지 않게
        let tmp = Path::new("/t");
        let app = Path::new("/Applications/Calcifer.app/Contents/Helpers/Calcifer Desktop.app");
        assert_ne!(socket_for(app, tmp, "2.0.0"), socket_for(app, tmp, "2.0.1"));
        assert_eq!(
            socket_path(app, tmp),
            socket_for(app, tmp, env!("CARGO_PKG_VERSION"))
        );
    }

    #[test]
    fn socket_name_is_short_and_differs_per_app() {
        let tmp = Path::new("/var/folders/ab/cdefghijklmnopqrstuvwxyz012345/T");
        let a = socket_path(
            Path::new("/Applications/Calcifer.app/Contents/Helpers/Calcifer Desktop.app"),
            tmp,
        );
        let b = socket_path(
            Path::new("/Users/x/Downloads/Calcifer.app/Contents/Helpers/Calcifer Desktop.app"),
            tmp,
        );
        assert_ne!(a, b);
        assert!(a.to_string_lossy().len() < 104);
        assert_eq!(a.parent().unwrap(), tmp);
    }

    #[test]
    fn handshake_takes_only_a_bundle_list() {
        assert_eq!(
            handshake("[\"com.apple.Notes\"]\n"),
            Some(Hello::Relay {
                apps: r#"["com.apple.Notes"]"#.into(),
                stage: None
            })
        );
        assert!(handshake("{\"method\":\"initialize\"}\n").is_none());
        assert!(handshake("not json").is_none());
        let long = format!("[\"{}\"]", "a".repeat(HANDSHAKE_MAX));
        assert!(handshake(&long).is_none());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn helper_serves_only_its_own_relay_and_only_allowed_apps() {
        use std::io::Read;
        use std::os::unix::net::UnixStream;
        // 같은 실행 파일(이 시험 프로그램)이 붙으면 건너편 경로가 자기 자신과 같다
        let me = std::env::current_exe().unwrap().canonicalize().unwrap();
        let (a, b) = UnixStream::pair().unwrap();
        assert_eq!(peer_exe(&a).as_deref(), Some(me.as_path()));
        let memo = crate::desktop::App {
            name: "메모".into(),
            bundle: "com.apple.Notes".into(),
            read_ask: false,
        };
        let me2 = me.clone();
        let t = std::thread::spawn(move || {
            handle(b, Some(me2), &me, None, NoOs, &[memo], &Stages::default());
        });
        let mut c = a;
        writeln!(c, r#"["com.apple.Notes","com.apple.mail"]"#).unwrap();
        writeln!(c, r#"{{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{{"name":"desktop_look","arguments":{{"app":"Mail"}}}}}}"#).unwrap();
        c.shutdown(std::net::Shutdown::Write).unwrap();
        let mut out = String::new();
        c.read_to_string(&mut out).unwrap();
        t.join().unwrap();
        // 인자에 있어도 설정에 없는 Mail 은 거절
        assert!(out.contains("isError"), "{out}");

        // 다른 실행 파일이 붙으면 아무것도 하지 않고 끊는다
        let (a, b) = UnixStream::pair().unwrap();
        let t = std::thread::spawn(move || {
            handle(
                b,
                Some(PathBuf::from("/다른/프로그램")),
                Path::new("/나"),
                None,
                NoOs,
                &[],
                &Stages::default(),
            );
        });
        let mut c = a;
        let _ = writeln!(c, r#"["com.apple.Notes"]"#);
        let _ = c.shutdown(std::net::Shutdown::Write);
        let mut out = String::new();
        let _ = c.read_to_string(&mut out);
        t.join().unwrap();
        assert!(out.is_empty());
    }

    /// 도우미 없이 답한 줄들을 요청 번호 순서대로 읽는다
    fn down_replies(reason: &str, lines: &[&str]) -> Vec<serde_json::Value> {
        let memo = crate::desktop::App {
            name: "메모".into(),
            bundle: "com.apple.Notes".into(),
            read_ask: false,
        };
        let mut out = Vec::new();
        answer_down(
            reason,
            r#"["com.apple.Notes"]"#,
            &[memo],
            lines.iter().map(|l| l.to_string()),
            &mut out,
        );
        String::from_utf8(out)
            .unwrap()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }

    const INIT: &str = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}"#;
    const LIST: &str = r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#;
    const APPS: &str = r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"desktop_apps","arguments":{}}}"#;
    const LOOK: &str = r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"desktop_look","arguments":{"app":"메모"}}}"#;

    #[test]
    fn tool_calls_return_the_reason_when_the_helper_is_missing() {
        // 도우미 없을 때 도구 호출은 이유를 돌려줌(이슈 311): 연결·목록은 되고, 도구는 이유를 담은 오류 결과
        let reason = "앱 조작 도우미(Calcifer Desktop)를 띄우지 못했어요.";
        let r = down_replies(reason, &[INIT, LIST, APPS, LOOK]);
        assert_eq!(r.len(), 4);
        assert!(
            r[0].pointer("/result/protocolVersion").is_some(),
            "{}",
            r[0]
        );
        assert_eq!(
            r[1].pointer("/result/tools")
                .unwrap()
                .as_array()
                .unwrap()
                .len(),
            5
        );
        for call in &r[2..] {
            assert_eq!(
                call.pointer("/result/isError"),
                Some(&serde_json::json!(true)),
                "{call}"
            );
            assert_eq!(call.pointer("/result/content/0/text").unwrap(), reason);
        }
    }

    #[test]
    fn helper_failure_reason_follows_english_setting() {
        // 영어 설정이면 이유가 영어로 나가요(이슈 311)
        let r = crate::i18n::with_lang(crate::i18n::Lang::En, || {
            let reason =
                crate::tr!("앱 조작 도우미(Calcifer Desktop)를 띄우지 못했어요.").to_string();
            down_replies(&reason, &[APPS])
        });
        assert_eq!(
            r[0].pointer("/result/content/0/text").unwrap(),
            "Couldn't start the app control helper (Calcifer Desktop)."
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn requests_sent_before_the_helper_hung_up_are_answered_again() {
        // 서버가 한 줄도 답하지 않고 끊으면, 이미 보낸 initialize 와 그 뒤 요청을 중계가 돌려받아 답한다(이슈 311)
        use std::io::BufRead;
        use std::os::unix::net::UnixStream;
        let (relay_end, server_end) = UnixStream::pair().unwrap();
        let server = std::thread::spawn(move || {
            // 첫 요청을 받은 뒤 답하지 않고 끊는다
            let mut first = String::new();
            std::io::BufReader::new(&server_end)
                .read_line(&mut first)
                .unwrap();
            first
        });
        let (tx, rx) = std::sync::mpsc::channel::<String>();
        tx.send(INIT.to_string()).unwrap();
        let mut out = Vec::new();
        let replay = forward(relay_end, rx.into_iter(), &mut out)
            .unwrap()
            .expect("답이 없었으니 돌려받음");
        assert_eq!(server.join().unwrap().trim_end(), INIT);
        assert!(out.is_empty());
        tx.send(APPS.to_string()).unwrap();
        drop(tx);
        let got: Vec<String> = replay.collect();
        assert_eq!(got, vec![INIT.to_string(), APPS.to_string()]);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn answered_relay_passes_replies_through() {
        // 서버가 답하면 그대로 넘기고 돌려받을 요청은 없다
        use std::io::{BufRead, Write as _};
        use std::os::unix::net::UnixStream;
        let (relay_end, server_end) = UnixStream::pair().unwrap();
        let server = std::thread::spawn(move || {
            let mut r = std::io::BufReader::new(server_end.try_clone().unwrap());
            let mut first = String::new();
            r.read_line(&mut first).unwrap();
            let mut w = server_end;
            writeln!(w, r#"{{"jsonrpc":"2.0","id":1,"result":{{}}}}"#).unwrap();
        });
        let mut out = Vec::new();
        let replay = forward(relay_end, vec![INIT.to_string()].into_iter(), &mut out).unwrap();
        server.join().unwrap();
        assert!(replay.is_none());
        assert_eq!(
            String::from_utf8(out).unwrap().trim_end(),
            r#"{"jsonrpc":"2.0","id":1,"result":{}}"#
        );
    }

    #[test]
    fn first_line_tells_relay_from_stage_registration() {
        let t = "a".repeat(64);
        assert_eq!(
            handshake(&format!(r#"{{"apps":["com.apple.Notes"],"stage":"{t}"}}"#)),
            Some(Hello::Relay {
                apps: r#"["com.apple.Notes"]"#.into(),
                stage: Some(t.clone())
            })
        );
        assert_eq!(
            handshake(&format!(
                r#"{{"register":"{t}","apps":["com.apple.Notes"]}}"#
            )),
            Some(Hello::Register {
                stage: t,
                apps: vec!["com.apple.Notes".into()]
            })
        );
        // 표 꼴이 틀리면 질문 단계로 낮춰 받지 않고 거절한다
        assert!(handshake(r#"{"apps":[],"stage":"짧음"}"#).is_none());
        assert!(handshake(r#"{"register":"x","apps":[]}"#).is_none());
        assert_eq!(
            host_dir(Path::new(
                "/Applications/Calcifer.app/Contents/Helpers/Calcifer Desktop.app"
            )),
            Some(PathBuf::from("/Applications/Calcifer.app/Contents/MacOS"))
        );
        assert!(host_dir(Path::new("/tmp/Calcifer Desktop.app")).is_none());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn stage_registration_from_another_program_is_refused() {
        // 다른 실행 파일의 단계 등록 거절(이슈 310): 본체 폴더의 실행 파일만 등록하고, 연결이 끊기면 등록이 풀린다
        use std::io::Read;
        use std::os::unix::net::UnixStream;
        let me = std::env::current_exe().unwrap().canonicalize().unwrap();
        let stages = Stages::default();
        let token = "b".repeat(64);
        let hello = format!(r#"{{"register":"{token}","apps":["com.apple.Notes"]}}"#);
        let run = |host: Option<PathBuf>, stages: &Stages| {
            let (a, b) = UnixStream::pair().unwrap();
            let (me, stages) = (me.clone(), stages.clone());
            let peer = peer_exe(&a);
            let t = std::thread::spawn(move || {
                let host = host.map(|dir| Host {
                    dir,
                    rule: crate::codesign::Rule::Unsigned,
                });
                handle(b, peer, &me, host.as_ref(), NoOs, &[], &stages);
            });
            (a, t)
        };
        // 본체 폴더가 아닌 곳의 실행 파일: 답 없이 끊고 등록하지 않는다
        let (mut c, t) = run(
            Some(PathBuf::from("/Applications/Calcifer.app/Contents/MacOS")),
            &stages,
        );
        writeln!(c, "{hello}").unwrap();
        let mut out = String::new();
        let _ = c.read_to_string(&mut out);
        t.join().unwrap();
        assert!(out.is_empty() && stages.lock().unwrap().is_empty());
        // 본체 폴더를 모르면(도우미가 Helpers 밖) 아무도 등록하지 못한다
        let (mut c, t) = run(None, &stages);
        writeln!(c, "{hello}").unwrap();
        let _ = c.read_to_string(&mut out);
        t.join().unwrap();
        assert!(stages.lock().unwrap().is_empty());
        // 본체 폴더의 실행 파일(여기서는 이 시험 프로그램의 폴더): 등록되고, 연결을 닫으면 풀린다
        let (mut c, t) = run(me.parent().map(Path::to_path_buf), &stages);
        let notes = ["com.apple.Notes".to_string()];
        assert!(enroll(&mut c, &token, &notes));
        assert_eq!(
            stages.lock().unwrap().get(&token).map(|(_, a)| a.clone()),
            Some(vec!["com.apple.Notes".to_string()])
        );
        // 같은 요청의 다음 쓰는 단계가 같은 표로 다시 등록해도, 앞 등록이 풀리면서 새 등록을 지우지 않는다
        let (mut c2, t2) = run(me.parent().map(Path::to_path_buf), &stages);
        assert!(enroll(&mut c2, &token, &notes));
        drop(c);
        t.join().unwrap();
        assert!(stages.lock().unwrap().contains_key(&token));
        drop(c2);
        t2.join().unwrap();
        assert!(stages.lock().unwrap().is_empty());
    }

    /// `/bin/sh` 가 소켓(표준 입출력)으로 등록을 시도한다. 본체 폴더는 `/bin`, 서명은 보지 않는 것으로 두어
    /// 되묻는 절차만으로 갈리는지 본다. 도우미가 돌려준 글과 등록이 있었는지를 돌려준다
    #[cfg(target_os = "macos")]
    fn enroll_from_sh(script: &str) -> bool {
        use std::os::unix::net::UnixStream;
        let (ours, theirs) = UnixStream::pair().unwrap();
        let fd =
            || std::process::Stdio::from(std::os::fd::OwnedFd::from(theirs.try_clone().unwrap()));
        let mut cmd = crate::engine::std_command("/bin/sh");
        cmd.args(["-c", script])
            .env(
                "LINE",
                format!(r#"{{"register":"{}","apps":[]}}"#, "c".repeat(64)),
            )
            .stdin(fd())
            .stdout(fd());
        let mut child = crate::engine::std_spawn(&mut cmd).unwrap();
        // 소켓 사본은 하위 프로세스에만 남긴다
        drop(cmd);
        drop(theirs);
        // 스크립트가 줄을 쓰고 갈아탈 때까지
        std::thread::sleep(std::time::Duration::from_millis(700));
        let host = Host {
            dir: "/bin".into(),
            rule: crate::codesign::Rule::Unsigned,
        };
        let stages = Stages::default();
        let (seen, stream) = (stages.clone(), ours.try_clone().unwrap());
        let peer = Some(PathBuf::from("/bin/sleep"));
        let t = std::thread::spawn(move || {
            handle(
                stream,
                peer,
                Path::new("/나"),
                Some(&host),
                NoOs,
                &[],
                &stages,
            );
        });
        let start = std::time::Instant::now();
        let mut got = false;
        while !t.is_finished() && !got && start.elapsed().as_secs() < 10 {
            got = !seen.lock().unwrap().is_empty();
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let _ = child.kill();
        let _ = child.wait();
        let _ = ours.shutdown(std::net::Shutdown::Both);
        t.join().unwrap();
        got
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn registration_needs_the_same_live_process_to_answer() {
        // 이슈 320. 경우마다 되물은 값을 몇 초 기다리므로 함께 돌린다
        let cases = [
            // 정상: 줄을 보낸 프로세스가 되물은 값을 돌려준다(sh 의 read·printf 는 내장이라 같은 프로세스)
            (
                true,
                r#"printf '%s\n' "$LINE"; IFS= read -r -n 32 N; printf %s "$N"; sleep 9"#,
            ),
            // 줄을 써 두고 본체로 exec: 본체는 되물은 값을 모른다
            (false, r#"printf '%s\n' "$LINE"; exec /bin/sleep 9"#),
            // 본체로 exec 한 뒤 소켓을 함께 쥔 다른 프로세스가 대신 답함
            (
                false,
                r#"printf '%s\n' "$LINE"; exec 3<&0; (sleep 1.2; IFS= read -r -n 32 N <&3; printf %s "$N"; sleep 9) & exec /bin/sleep 9"#,
            ),
            // 답 뒤에 다른 글이 붙음
            (
                false,
                r#"printf '%s\n' "$LINE"; IFS= read -r -n 32 N; printf '%sx' "$N"; sleep 9"#,
            ),
            // 되묻기 전에 글을 미리 써 둠
            (
                false,
                r#"printf '%s\nx' "$LINE"; IFS= read -r -n 32 N; printf %s "$N"; sleep 9"#,
            ),
        ];
        std::thread::scope(|scope| {
            let runs =
                cases.map(|(want, script)| (want, script, scope.spawn(|| enroll_from_sh(script))));
            for (want, script, run) in runs {
                assert_eq!(run.join().unwrap(), want, "{script}");
            }
        });
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn leftover_or_closed_connection_is_not_quiet() {
        let (a, mut b) = std::os::unix::net::UnixStream::pair().unwrap();
        assert!(quiet(&a));
        b.write_all(b"x").unwrap();
        assert!(!quiet(&a));
        let (a, b) = std::os::unix::net::UnixStream::pair().unwrap();
        drop(b);
        assert!(!quiet(&a));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn registration_ends_after_the_longest_stage() {
        use std::time::{Duration, Instant};
        assert!(STAGE_MAX > crate::engine::LIMIT);
        let (a, _b) = std::os::unix::net::UnixStream::pair().unwrap();
        let start = Instant::now();
        hold(&a, Duration::from_millis(200));
        assert!((200..3000).contains(&(start.elapsed().as_millis() as u64)));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn helper_runs_only_inside_the_signed_app() {
        use crate::codesign::Rule;
        // 출시 빌드 실행 파일은 묶음 밖에서 조작 서버로 돌지 않는다(이슈 320)
        assert!(!serves_in_place(false));
        assert!(serves_in_place(true));
        let inside = Path::new("/Applications/Calcifer.app/Contents/Helpers/Calcifer Desktop.app");
        let team = Rule::Team("ABCDE12345".into());
        // 팀 서명이 있는 도우미는 본체 서명을 못 보면(없음·다름·Helpers 밖) 뜨지 않는다
        assert!(
            host_of(
                Path::new("/없는/Calcifer.app/Contents/Helpers/Calcifer Desktop.app"),
                team.clone()
            )
            .is_err()
        );
        assert!(host_of(Path::new("/tmp/Calcifer Desktop.app"), team).is_err());
        // 임시 서명 빌드는 경로만 본다
        assert!(host_of(inside, Rule::Unsigned).unwrap().is_some());
        assert!(
            host_of(Path::new("/tmp/Calcifer Desktop.app"), Rule::Unsigned)
                .unwrap()
                .is_none()
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn relay_writes_only_while_its_stage_is_registered() {
        // 중계가 보낸 단계 표가 등록돼 있을 때만 누르기가 판정을 지나간다(지나가면 가짜 운영체제의 "no" 가 온다)
        use std::io::Read;
        use std::os::unix::net::UnixStream;
        let me = std::env::current_exe().unwrap().canonicalize().unwrap();
        let memo = crate::desktop::App {
            name: "메모".into(),
            bundle: "com.apple.Notes".into(),
            read_ask: false,
        };
        let token = "c".repeat(64);
        let key = r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"desktop_key","arguments":{"app":"메모","key":"enter"}}}"#;
        let ask = |stages: &Stages| {
            let (a, b) = UnixStream::pair().unwrap();
            let (me2, stages, memo) = (me.clone(), stages.clone(), memo.clone());
            let peer = peer_exe(&a);
            let t = std::thread::spawn(move || {
                handle(b, peer, &me2, None, Running, &[memo], &stages);
            });
            let mut c = a;
            writeln!(c, r#"{{"apps":["com.apple.Notes"],"stage":"{token}"}}"#).unwrap();
            writeln!(c, "{key}").unwrap();
            c.shutdown(std::net::Shutdown::Write).unwrap();
            let mut out = String::new();
            c.read_to_string(&mut out).unwrap();
            t.join().unwrap();
            out
        };
        let stages = Stages::default();
        assert!(ask(&stages).contains("계획을 확인받은 단계에서만"));
        stages
            .lock()
            .unwrap()
            .insert(token.clone(), (0, vec!["com.apple.Notes".into()]));
        let out = ask(&stages);
        assert!(
            !out.contains("계획을 확인받은 단계에서만") && out.contains("\"no\""),
            "{out}"
        );
    }

    /// 메모가 켜져 있고 키를 누르면 "no" 로 실패하는 가짜
    #[cfg(target_os = "macos")]
    struct Running;
    #[cfg(target_os = "macos")]
    impl crate::desktop::Backend for Running {
        fn running(&mut self) -> Result<Vec<(String, String, String)>, String> {
            Ok(vec![(
                "Notes".into(),
                "메모".into(),
                "com.apple.Notes".into(),
            )])
        }
        fn look(&mut self, _: &str, _: usize) -> Result<crate::desktop::Screen, String> {
            Err("no".into())
        }
        fn press(&mut self, _: &str, _: &str, _: &crate::desktop::Element) -> Result<(), String> {
            Err("no".into())
        }
        fn type_text(&mut self, _: &str, _: &str) -> Result<(), String> {
            Err("no".into())
        }
        fn key(&mut self, _: &str, _: &crate::desktop::Key) -> Result<(), String> {
            Err("no".into())
        }
    }

    /// 운영체제를 부르면 실패하는 가짜(시험에서 실제 앱을 건드리지 않게)
    #[cfg(target_os = "macos")]
    struct NoOs;
    #[cfg(target_os = "macos")]
    impl crate::desktop::Backend for NoOs {
        fn running(&mut self) -> Result<Vec<(String, String, String)>, String> {
            Ok(vec![])
        }
        fn look(&mut self, _: &str, _: usize) -> Result<crate::desktop::Screen, String> {
            Err("no".into())
        }
        fn press(&mut self, _: &str, _: &str, _: &crate::desktop::Element) -> Result<(), String> {
            Err("no".into())
        }
        fn type_text(&mut self, _: &str, _: &str) -> Result<(), String> {
            Err("no".into())
        }
        fn key(&mut self, _: &str, _: &crate::desktop::Key) -> Result<(), String> {
            Err("no".into())
        }
    }
}
