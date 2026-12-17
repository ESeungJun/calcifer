//! 앱 조작 도우미(이슈 297): 맥 권한(손쉬운 사용·자동화)을 Calcifer 본체가 아니라
//! 따로 번들 ID 를 가진 도우미 앱(`Calcifer Desktop.app`)에 붙인다.
//!
//! - 맥 권한은 책임 프로세스에 붙는다. AI CLI 가 띄운 자식은 모두 Calcifer.app 이 책임 프로세스라,
//!   실제 조작은 LaunchServices 로 띄운 도우미 앱(스스로 책임 프로세스)이 한다.
//! - 같은 실행 파일이 두 가지로 돈다.
//!   - 중계(`--desktop-mcp <번들 ID 목록>`): AI CLI 가 띄운다. 도우미 앱에 소켓으로 붙어 MCP 를 그대로 넘긴다.
//!   - 서버(`--serve`, LaunchServices 로 뜸): 연결한 쪽이 같은 실행 파일인지 보고, 허락 목록(인자 ∩ 설정)으로 조작한다.
//! - 개발 버전(앱 묶음 밖)은 중계 없이 그 자리에서 서버로 돈다. 권한은 개발 도구에 붙는다.

use std::path::{Path, PathBuf};

/// 본체 묶음 안 도우미 앱 이름(Contents/Helpers 아래)
pub const HELPER_APP: &str = "Calcifer Desktop.app";
/// 도우미 실행 파일 이름
pub const HELPER_EXE: &str = "calcifer-desktop";
/// LaunchServices 로 뜬 도우미 앱에 주는 인자
pub const SERVE: &str = "--serve";
/// 중계가 처음 보내는 한 줄(허락할 번들 ID 목록 JSON)의 최대 길이
const HANDSHAKE_MAX: usize = 8 * 1024;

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

/// 도우미 앱이 쓰는 소켓 자리. 사용자 전용 임시 폴더에 앱 자리마다 다른 이름(개발·출시본이 섞이지 않게).
/// 유닉스 소켓 경로 제한(104바이트) 안에 들게 짧게 한다
pub fn socket_path(app: &Path, tmp: &Path) -> PathBuf {
    use sha2::Digest;
    let h = sha2::Sha256::digest(app.to_string_lossy().as_bytes());
    let short: String = h.iter().take(4).map(|b| format!("{b:02x}")).collect();
    tmp.join(format!("calcifer-desktop-{short}.sock"))
}

/// 중계가 처음 보낸 한 줄을 허락 목록 인자로 받는다. 번들 ID 목록 JSON 이 아니면 거절
pub fn handshake(line: &str) -> Option<String> {
    let line = line.trim_end_matches(['\r', '\n']);
    if line.len() > HANDSHAKE_MAX {
        return None;
    }
    serde_json::from_str::<Vec<String>>(line).ok()?;
    Some(line.to_string())
}

/// 사용자 전용 임시 폴더(맥은 `_CS_DARWIN_USER_TEMP_DIR`, 0700)
#[cfg(target_os = "macos")]
fn user_tmp() -> PathBuf {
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
        return std::env::temp_dir();
    }
    buf.truncate(n - 1);
    PathBuf::from(std::ffi::OsString::from_vec(buf))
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

/// 중계: AI CLI 의 표준 입출력을 도우미 앱 소켓으로 넘긴다. 도우미가 안 떠 있으면 LaunchServices 로 띄운다
pub fn relay(arg: &str) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        use std::io::Write;
        use std::os::unix::net::UnixStream;
        let exe = std::env::current_exe()
            .and_then(|e| e.canonicalize())
            .map_err(|e| e.to_string())?;
        let Some(app) = bundle_of(&exe) else {
            // 개발 버전: 그 자리에서 서버로 돈다
            crate::desktop::serve_stdio(arg, &crate::desktop::load_saved());
            return Ok(());
        };
        let sock = socket_path(&app, &user_tmp());
        let mut stream = match UnixStream::connect(&sock) {
            Ok(s) => s,
            Err(_) => {
                let ok = crate::engine::open_helper_app(&app, &[SERVE]);
                let mut got = None;
                if ok {
                    for _ in 0..100 {
                        std::thread::sleep(std::time::Duration::from_millis(100));
                        if let Ok(s) = UnixStream::connect(&sock) {
                            got = Some(s);
                            break;
                        }
                    }
                }
                got.ok_or_else(|| {
                    crate::tr!("앱 조작 도우미(Calcifer Desktop)를 띄우지 못했어요.")
                })?
            }
        };
        writeln!(stream, "{arg}").map_err(|e| e.to_string())?;
        let mut up = stream.try_clone().map_err(|e| e.to_string())?;
        std::thread::spawn(move || {
            let _ = std::io::copy(&mut std::io::stdin().lock(), &mut up);
            let _ = up.shutdown(std::net::Shutdown::Write);
        });
        let mut out = std::io::stdout();
        std::io::copy(&mut stream, &mut out).map_err(|e| e.to_string())?;
        let _ = out.flush();
        Ok(())
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = arg;
        Ok(())
    }
}

/// 연결 하나를 맡는다: 건너편이 `me` 와 같은 실행 파일이어야 하고, 첫 줄(허락 목록)을 받은 뒤 MCP 를 처리한다.
/// 허락 목록은 이 컴퓨터 설정(`load`)에도 있는 앱만 쓴다(#102)
#[cfg(unix)]
pub fn handle<B: crate::desktop::Backend>(
    stream: std::os::unix::net::UnixStream,
    peer: Option<PathBuf>,
    me: &Path,
    backend: B,
    saved: &[crate::desktop::App],
) {
    use std::io::{BufRead, BufReader, Read};
    if peer.as_deref() != Some(me) {
        return;
    }
    let Ok(read) = stream.try_clone() else { return };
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
    let Some(arg) = handshake(&first) else { return };
    let allowed = crate::desktop::allowed_of(&arg, saved);
    crate::desktop::Server::new(allowed, backend)
        .later(saved)
        .serve(reader, stream);
}

/// 서버: LaunchServices 로 뜬 도우미 앱. 소켓을 열고 연결마다 스레드로 처리한다. 10분 동안 연결이 없으면 끝난다
pub fn serve() -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        use std::os::unix::fs::PermissionsExt;
        use std::os::unix::net::{UnixListener, UnixStream};
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::sync::{Arc, Mutex};
        use std::time::{Duration, Instant};
        let me = std::env::current_exe()
            .and_then(|e| e.canonicalize())
            .map_err(|e| e.to_string())?;
        let app = bundle_of(&me)
            .ok_or_else(|| crate::tr!("앱 조작 도우미는 Calcifer 앱 안에서만 돌아요."))?;
        let sock = socket_path(&app, &user_tmp());
        if UnixStream::connect(&sock).is_ok() {
            return Ok(()); // 이미 다른 도우미가 듣고 있다
        }
        let _ = std::fs::remove_file(&sock);
        let listener = UnixListener::bind(&sock).map_err(|e| e.to_string())?;
        let _ = std::fs::set_permissions(&sock, std::fs::Permissions::from_mode(0o600));
        let active = Arc::new(AtomicUsize::new(0));
        let last = Arc::new(Mutex::new(Instant::now()));
        {
            let (active, last, sock) = (active.clone(), last.clone(), sock.clone());
            std::thread::spawn(move || {
                loop {
                    std::thread::sleep(Duration::from_secs(30));
                    let idle = last.lock().map(|t| t.elapsed()).unwrap_or_default();
                    if active.load(Ordering::SeqCst) == 0 && idle > Duration::from_secs(600) {
                        let _ = std::fs::remove_file(&sock);
                        std::process::exit(0);
                    }
                }
            });
        }
        for stream in listener.incoming().flatten() {
            let peer = peer_exe(&stream);
            let (me, active, last) = (me.clone(), active.clone(), last.clone());
            active.fetch_add(1, Ordering::SeqCst);
            std::thread::spawn(move || {
                handle(
                    stream,
                    peer,
                    &me,
                    crate::desktop::Mac,
                    &crate::desktop::load_saved(),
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
            handshake("[\"com.apple.Notes\"]\n").as_deref(),
            Some(r#"["com.apple.Notes"]"#)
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
            handle(b, Some(me2), &me, NoOs, &[memo]);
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
                NoOs,
                &[],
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
