//! 프로세스 띄우기·끝내기와 실행 파일 찾기(이슈 430). 이 앱이 프로그램을 띄우는 길은 모두 여기를 지난다.
//!
//! 여기서 지키는 것: 하위 프로세스까지 묶어 끝낼 수 있게 띄우기(유닉스 프로세스 그룹, Windows 작업 개체), Windows 에서
//! 콘솔 창을 띄우지 않기, 시간 제한. 어떤 인자로 무엇을 허락할지는 부르는 쪽이 정한다.
//! 기다리는 함수가 둘씩 있다: 작업 스레드에서 막고 기다리는 것(`std`)과 비동기(`tokio`).

use std::ffi::{OsStr, OsString};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Output, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
/// 만들어 둔 명령의 형. 만드는 것은 아래 함수로만 한다
pub(crate) use tokio::process::Command;

#[cfg(windows)]
use super::job;
#[cfg(windows)]
const NO_WINDOW: u32 = 0x0800_0000; // CREATE_NO_WINDOW

// ---------- 실행 파일 찾기 ----------

/// 실행 파일을 찾는 폴더 순서. Finder 로 연 앱은 셸 설정의 PATH 를 받지 못해 흔한 설치 위치를 더 본다.
/// 온전한 경로만 쓴다: `.` 같은 상대 경로는 지금 폴더에 있는 남의 프로그램을 띄우고, 윈도에서 `/opt/…` 는 `C:\opt\…` 로
/// 풀리는데 그 자리는 이 컴퓨터의 다른 사용자도 만들 수 있다(보안 검사)
fn search_dirs(path: Option<&OsStr>, home: Option<&Path>) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = path
        .map(|p| std::env::split_paths(p).collect())
        .unwrap_or_default();
    if let Some(home) = home {
        for rel in [
            ".local/bin",
            ".npm-global/bin",
            ".volta/bin",
            ".local/share/fnm/aliases/default/bin",
            "Library/Application Support/fnm/aliases/default/bin",
            ".local/share/mise/shims",
            ".asdf/shims",
            ".nodenv/shims",
            ".bun/bin",
        ] {
            dirs.push(home.join(rel));
        }
        // 윈도의 npm --prefix 는 bin 없이 바로 아래에 둔다(Gemini CLI 앱 안 설치, #404)
        if cfg!(windows) {
            dirs.push(home.join(".npm-global"));
        }
        dirs.extend(nvm_dirs(&home.join(".nvm/versions/node")));
    }
    if cfg!(unix) {
        dirs.push("/opt/homebrew/bin".into());
        dirs.push("/usr/local/bin".into());
    }
    // 윈도 공식 Node.js 설치 위치(#404)
    if let Some(pf) = std::env::var_os("ProgramFiles") {
        dirs.push(PathBuf::from(pf).join("nodejs"));
    }
    dirs.retain(|d| d.is_absolute());
    dirs
}

/// 이 컴퓨터에서 찾는 폴더들
pub(super) fn here() -> Vec<PathBuf> {
    search_dirs(
        std::env::var_os("PATH").as_deref(),
        std::env::home_dir().as_deref(),
    )
}

/// nvm 에 깔린 Node 버전 폴더들. 새 버전이 먼저(숫자로 비교해 v20 이 v9 보다 앞, 이슈 418).
fn nvm_dirs(root: &Path) -> Vec<PathBuf> {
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

/// 이름 하나로 찾을 파일 이름. Windows 는 바로 띄울 수 있는 형식의 끝을 붙여 본다(이미 붙어 있으면 그대로)
fn exe_names(name: &str) -> Vec<String> {
    const ENDS: [&str; 4] = [".exe", ".cmd", ".bat", ".com"];
    let low = name.to_ascii_lowercase();
    if !cfg!(windows) || ENDS.iter().any(|e| low.ends_with(e)) {
        return vec![name.to_string()];
    }
    ENDS.iter().map(|e| format!("{name}{e}")).collect()
}

fn find_in(name: &str, dirs: &[PathBuf]) -> Option<PathBuf> {
    if name.is_empty() {
        return None;
    }
    let names = exe_names(name);
    // 경로가 든 이름은 그 자리만 본다
    if name.contains('/') || (cfg!(windows) && name.contains('\\')) {
        return names.into_iter().map(PathBuf::from).find(|p| is_exe(p));
    }
    dirs.iter()
        .find_map(|d| names.iter().map(|n| d.join(n)).find(|p| is_exe(p)))
}

/// 실행 파일 찾기. 찾는 순서는 [`search_dirs`]
pub fn executable(name: &str) -> Option<PathBuf> {
    find_in(name, &here())
}

/// 같은 이름의 실행 파일을 찾는 순서대로 모두(같은 파일은 한 번)
pub fn executables(name: &str) -> Vec<PathBuf> {
    let names = exe_names(name);
    let mut out: Vec<PathBuf> = vec![];
    for d in here() {
        for n in &names {
            let p = d.join(n);
            if is_exe(&p) {
                let real = std::fs::canonicalize(&p).unwrap_or_else(|_| p.clone());
                if !out
                    .iter()
                    .any(|o| std::fs::canonicalize(o).unwrap_or_else(|_| o.clone()) == real)
                {
                    out.push(p);
                }
            }
        }
    }
    out
}

/// "v22.12.0" → (22, 12, 0). 읽지 못하면 None
pub fn node_version_key(v: &str) -> Option<(u32, u32, u32)> {
    let mut it = v
        .trim()
        .trim_start_matches('v')
        .split('.')
        .map(|x| x.parse::<u32>().ok());
    Some((it.next()??, it.next()??, it.next().flatten().unwrap_or(0)))
}

/// 이 컴퓨터의 Node.js 중 가장 새 것(경로, "v22.12.0"). 옛 nvm·homebrew Node 가 먼저 잡혀
/// 새로 깐 공식 Node 를 못 보는 일을 막는다(#404 사용자 리뷰)
pub fn best_node() -> Option<(PathBuf, String)> {
    executables("node")
        .into_iter()
        .filter_map(|p| {
            let out = quick_output(&p, &["--version".as_ref()])?;
            let v = String::from_utf8_lossy(&out.stdout).trim().to_string();
            let key = node_version_key(&v).filter(|_| out.status.success())?;
            Some((key, p, v))
        })
        .max_by_key(|(k, ..)| *k)
        .map(|(_, p, v)| (p, v))
}

/// 앞이 `#!` 인 스크립트인지(처음 두 바이트만 읽는다)
fn is_script(p: &Path) -> bool {
    let mut head = [0u8; 2];
    std::fs::File::open(p)
        .and_then(|mut f| f.read_exact(&mut head))
        .is_ok()
        && &head == b"#!"
}

fn is_exe(p: &Path) -> bool {
    let Ok(meta) = std::fs::metadata(p) else {
        return false;
    };
    if !meta.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    true
}

/// 실행 파일이 있는 폴더를 PATH 앞에 둔 환경(node 로 도는 CLI 가 node 를 찾게).
/// 스크립트(`#!`)인데 옆에 node 가 없으면(앱이 ~/.npm-global 에 깐 Gemini CLI 등, #404) 가장 새 Node.js 폴더를 그다음에 둔다
pub(crate) fn path_with(exe: &Path, extra: &[PathBuf]) -> OsString {
    let mut dirs: Vec<PathBuf> = vec![];
    if let Some(d) = exe.parent() {
        dirs.push(d.to_path_buf());
        let has_node = exe_names("node").iter().any(|n| is_exe(&d.join(n)));
        if !has_node
            && is_script(exe)
            && let Some((node, _)) = best_node()
            && let Some(nd) = node.parent()
        {
            dirs.push(nd.to_path_buf());
        }
    }
    dirs.extend(extra.iter().cloned());
    if let Some(p) = std::env::var_os("PATH") {
        // 상대 경로(`.`)를 넘기면 CLI 가 대화 폴더에 든 남의 프로그램을 띄운다(보안 리뷰)
        dirs.extend(std::env::split_paths(&p).filter(|d| d.is_absolute()));
    }
    // 앱이 gh 를 받아 두는 곳(#414). Finder 로 연 앱의 PATH 에는 없어서 AI 대화의 셸이 gh 를 못 찾는다. 맨 뒤라 다른 것을 가리지 않는다
    if let Some(local) = std::env::home_dir().map(|h| h.join(".local").join("bin"))
        && local.is_dir()
        && !dirs.contains(&local)
    {
        dirs.push(local);
    }
    std::env::join_paths(dirs).unwrap_or_default()
}

// ---------- 띄우기 ----------

/// 묶음으로, 창 없이 띄울 명령. 표준 입력은 닫아 둔다(필요하면 부르는 쪽이 연다)
pub(crate) fn std_command(exe: impl AsRef<OsStr>) -> std::process::Command {
    let mut cmd = std::process::Command::new(exe);
    cmd.stdin(Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(NO_WINDOW);
    }
    cmd
}

/// [`std_command`] 의 비동기 판. 버려지면 우두머리 프로세스를 끝낸다
pub(crate) fn plain_command(exe: impl AsRef<OsStr>) -> Command {
    let mut cmd = Command::from(std_command(exe));
    cmd.kill_on_drop(true);
    cmd
}

/// AI CLI·gh 처럼 다른 프로그램을 찾아 부르는 실행 파일의 명령: PATH 까지 채운다
pub(crate) fn command(exe: &Path) -> Command {
    command_in(exe, path_with(exe, &[]))
}

/// `command` 와 같지만 PATH 를 받아 쓴다(PATH 를 만들 때 Node 를 찾느라 디스크를 보므로 두 번 만들지 않게, 이슈 303)
pub(crate) fn command_in(exe: &Path, path: OsString) -> Command {
    let mut cmd = plain_command(exe);
    cmd.env("PATH", path);
    cmd
}

/// 띄운다. Windows 는 이때 작업 개체에 넣으므로 `Command::spawn` 을 바로 부르지 않는다
pub(crate) fn spawn(cmd: &mut Command) -> std::io::Result<tokio::process::Child> {
    let child = cmd.spawn()?;
    #[cfg(windows)]
    if let (Some(pid), Some(h)) = (child.id(), child.raw_handle()) {
        job::adopt(pid, h);
    }
    Ok(child)
}

/// [`spawn`] 의 막고 기다리는 판
pub(crate) fn std_spawn(cmd: &mut std::process::Command) -> std::io::Result<std::process::Child> {
    let child = cmd.spawn()?;
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        job::adopt(child.id(), child.as_raw_handle());
    }
    Ok(child)
}

/// 운영체제의 설치 창을 띄운다(이슈 404: `xcode-select --install`, `open 파일.pkg`, `msiexec /i`).
/// 설치 창은 사용자가 보고 누르는 것이라 권한 인자가 없고, 앱과 상관없이 남아야 해서 묶지 않는다.
/// 끝나면 따로 거둬 좀비로 남지 않게 한다
pub fn launch(program: &Path, args: &[&OsStr]) -> std::io::Result<()> {
    let mut child = std::process::Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

// ---------- 끝날 때까지 기다리기 ----------
// 우두머리가 끝났는데 뒤에 남긴 하위 프로세스가 출력 파이프를 쥐고 있으면 읽기가 끝나지 않는다.
// 그때는 PIPE_WAIT 만 더 기다리고 받은 만큼 돌려준다. 남은 하위 프로세스는 일부러 둔 것(데몬)이라 끝내지 않는다.

const PIPE_WAIT: Duration = Duration::from_secs(2);

/// 띄우고 끝날 때까지 출력을 모은다. `limit` 을 넘기면 하위 프로세스까지 끝내고 None.
/// 출력은 따로 읽는다(파이프 크기를 넘어도 막히지 않게). `cmd` 는 [`std_command`] 로 만든다
pub(crate) fn std_output_within(
    cmd: &mut std::process::Command,
    limit: Duration,
) -> std::io::Result<Option<Output>> {
    let mut child = std_spawn(cmd.stdout(Stdio::piped()).stderr(Stdio::piped()))?;
    let out = Drain::of(child.stdout.take());
    let err = Drain::of(child.stderr.take());
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let until = Instant::now() + PIPE_WAIT;
                return Ok(Some(Output {
                    status,
                    stdout: out.take(until),
                    stderr: err.take(until),
                }));
            }
            Ok(None) if start.elapsed() < limit => std::thread::sleep(Duration::from_millis(15)),
            got => {
                kill_tree(child.id());
                let _ = child.kill();
                let _ = child.wait();
                return got.map(|_| None);
            }
        }
    }
}

/// 다른 스레드에서 파이프를 읽어 모은다
struct Drain {
    got: Arc<Mutex<Vec<u8>>>,
    /// 다 읽으면 보내는 쪽이 사라진다
    end: std::sync::mpsc::Receiver<()>,
}

impl Drain {
    fn of(pipe: Option<impl Read + Send + 'static>) -> Drain {
        let got = Arc::new(Mutex::new(vec![]));
        let (tx, end) = std::sync::mpsc::channel::<()>();
        let to = Arc::clone(&got);
        std::thread::spawn(move || {
            let _tx = tx;
            let mut buf = vec![0; 16 * 1024];
            let Some(mut p) = pipe else { return };
            while let Ok(n) = p.read(&mut buf)
                && n > 0
            {
                to.lock().unwrap().extend_from_slice(&buf[..n]);
            }
        });
        Drain { got, end }
    }

    /// 다 읽을 때까지, 늦어도 `until` 까지 기다려 받은 것
    fn take(self, until: Instant) -> Vec<u8> {
        let _ = self
            .end
            .recv_timeout(until.saturating_duration_since(Instant::now()));
        std::mem::take(&mut *self.got.lock().unwrap())
    }
}

/// 짧게 끝나는 확인 명령의 출력(이슈 404: `node --version`, `pkgutil --check-signature`).
/// 10초 안에 끝나지 않으면 끄고 None
pub fn quick_output(program: &Path, args: &[&OsStr]) -> Option<Output> {
    std_output_within(std_command(program).args(args), Duration::from_secs(10)).ok()?
}

/// 띄우고 끝날 때까지 출력을 모은다. `limit` 을 넘기면 하위 프로세스까지 끝내고 None(이슈 418).
/// `cmd` 는 [`command`]·[`plain_command`] 로 만든다. 표준 출력·오류는 여기서 연다
pub async fn output_within(cmd: &mut Command, limit: Duration) -> std::io::Result<Option<Output>> {
    collect(
        spawn(cmd.stdout(Stdio::piped()).stderr(Stdio::piped()))?,
        &[],
        limit,
    )
    .await
}

/// [`output_within`] 과 같고 `input` 을 표준 입력으로 준다
pub(crate) async fn output_with(
    cmd: &mut Command,
    input: &[u8],
    limit: Duration,
) -> std::io::Result<Option<Output>> {
    cmd.stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    collect(spawn(cmd)?, input, limit).await
}

async fn collect(
    mut child: tokio::process::Child,
    input: &[u8],
    limit: Duration,
) -> std::io::Result<Option<Output>> {
    async fn drain(pipe: Option<impl tokio::io::AsyncRead + Unpin>, to: &mut Vec<u8>) {
        if let Some(mut p) = pipe {
            while p.read_buf(to).await.is_ok_and(|n| n > 0) {}
        }
    }
    let stdin = child.stdin.take();
    let (so, se) = (child.stdout.take(), child.stderr.take());
    let (mut stdout, mut stderr) = (vec![], vec![]);
    let ended = {
        // 쓰면서 함께 읽는다: 다 쓰고 나서 읽으면 파이프보다 큰 입력·출력에서 서로 기다린다.
        // 받는 쪽이 먼저 끝난 쓰기 오류는 버린다
        let talk = async {
            tokio::join!(
                async {
                    if let Some(mut w) = stdin {
                        let _ = w.write_all(input).await;
                    }
                },
                drain(so, &mut stdout),
                drain(se, &mut stderr),
            );
        };
        tokio::pin!(talk);
        let mut talking = true;
        let wait = tokio::time::timeout(limit, async {
            loop {
                tokio::select! {
                    status = child.wait() => return status,
                    _ = &mut talk, if talking => talking = false,
                }
            }
        })
        .await;
        if wait.is_ok() && talking {
            let _ = tokio::time::timeout(PIPE_WAIT, talk).await;
        }
        wait
    };
    match ended {
        Ok(status) => Ok(Some(Output {
            status: status?,
            stdout,
            stderr,
        })),
        Err(_) => {
            stop(&mut child).await;
            Ok(None)
        }
    }
}

// ---------- 끝내기 ----------

/// 띄운 프로그램을 묶음째 끝내고 거둔다. 자기를 다시 띄우는 CLI(Gemini CLI)·윈도 .cmd 감싸개도 남지 않게(#404 리뷰)
pub async fn stop(child: &mut tokio::process::Child) {
    if let Some(pid) = child.id() {
        kill_tree(pid);
    }
    let _ = child.kill().await;
}

/// 마무리할 틈을 주지 않고 묶음째 바로 끝내고 거둔다. 하위 프로세스가 출력 파이프를 쥐고 남으면 읽기가 끝나지 않는다.
/// 아직 거두지 않은 프로세스라 번호가 다른 프로세스로 넘어가지 않았다
pub(crate) fn std_stop_now(child: &mut std::process::Child) {
    #[cfg(unix)]
    kill_group_now(child.id());
    #[cfg(windows)]
    kill_tree(child.id());
    let _ = child.kill();
    let _ = child.wait();
}

/// 프로세스 묶음에 바로 SIGKILL. 묶음이 이미 비었으면 아무 일도 없다(ESRCH).
/// 멤버가 하나라도 남아 있는 동안 묶음 번호는 다시 쓰이지 않아 엉뚱한 묶음에 가지 않는다.
#[cfg(unix)]
pub fn kill_group_now(pgid: u32) {
    if pgid != 0 {
        // 안전: process_group(0) 로 띄운 묶음 번호에 신호만 보낸다
        unsafe {
            libc::killpg(pgid as libc::pid_t, libc::SIGKILL);
        }
    }
}

/// 프로세스 묶음 끝내기.
pub fn kill_tree(pid: u32) {
    #[cfg(unix)]
    unsafe {
        // process_group(0) 로 띄워 pid 가 곧 그룹 번호다
        libc::killpg(pid as libc::pid_t, libc::SIGTERM);
        let p = pid;
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(3));
            libc::killpg(p as libc::pid_t, libc::SIGKILL);
        });
    }
    // 작업 개체가 없을 때만(만들지 못했거나, 다 끝나 이미 치웠거나) 번호로 끝낸다
    #[cfg(windows)]
    if !job::end(pid) {
        let _ = std_command("taskkill")
            .args(["/T", "/F", "/PID", &pid.to_string()])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("calcifer-proc-{name}-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn finds_programs_in_known_places() {
        let home = temp("home");
        let bin = home.join(".nvm/versions/node/v9.0.0/bin");
        let newer = home.join(".nvm/versions/node/v20.1.0/bin");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::create_dir_all(&newer).unwrap();
        let first = home.join("first");
        let path = std::env::join_paths([Path::new("."), Path::new("bin"), &first]).unwrap();
        let dirs = search_dirs(Some(&path), Some(&home));
        assert_eq!(
            dirs[..2],
            [first, home.join(".local/bin")],
            "상대 경로는 뺀다"
        );
        assert!(dirs.iter().all(|d| d.is_absolute()));
        let at = |p: &Path| dirs.iter().position(|d| d == p);
        assert!(at(&newer) < at(&bin), "새 버전이 먼저");
        assert_eq!(at(Path::new("/opt/homebrew/bin")).is_some(), cfg!(unix));
        let exe = newer.join(if cfg!(windows) {
            "fake-node.cmd"
        } else {
            "fake-node"
        });
        std::fs::write(&exe, "#!/bin/sh\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                find_in("fake-node", &dirs),
                None,
                "실행 권한이 없으면 아니다"
            );
            std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        assert_eq!(find_in("fake-node", &dirs), Some(exe.clone()));
        assert_eq!(find_in(&exe.to_string_lossy(), &[]), Some(exe));
        assert!(executable(if cfg!(windows) { "cmd" } else { "sh" }).is_some());
        assert_eq!(executable("없는-프로그램-calcifer"), None);
        assert_eq!(executable(""), None);
        std::fs::remove_dir_all(home).unwrap();
    }

    /// 이슈 430: 시간을 넘기거나 멈추면, 우두머리가 띄운 하위 프로세스까지 끝난다(막고 기다리는 판과 비동기 판 모두).
    /// 우두머리가 먼저 끝나고 하위 프로세스만 남은 때도 끝낸다
    #[test]
    fn stopping_reaches_descendants() {
        let dir = temp("tree");
        // 하위 프로세스가 파일을 계속 늘린다. 끝났으면 더 늘지 않는다
        let beat = |n: usize| dir.join(format!("beat{n}"));
        let looping = dir.join("loop.cmd");
        std::fs::write(
            &looping,
            "@for /L %%i in (1,1,200000) do @echo x>>\"%~1\"\r\n",
        )
        .unwrap();
        // `alone` 이면 우두머리는 하위 프로세스를 띄우고 바로 끝난다
        let program = |n: usize, alone: bool| {
            let (at, bat) = (beat(n), looping.clone().into_os_string());
            let text = |s: &str| OsString::from(s);
            if cfg!(windows) {
                let mut args = vec![text("/C")];
                args.extend(if alone {
                    vec![text("start"), text(""), text("/B"), bat, at.into()]
                } else {
                    vec![text("cmd"), text("/C"), bat, at.into()]
                });
                ("cmd", args)
            } else {
                let end = if alone { "" } else { " wait" };
                let line = format!(
                    "(while :; do echo x >> '{}'; sleep 0.05; done) &{end}",
                    at.display()
                );
                ("/bin/sh", vec![text("-c"), text(&line)])
            }
        };
        let len = |n: usize| std::fs::metadata(beat(n)).map_or(0, |m| m.len());
        let limit = Duration::from_millis(1500);

        let (exe, args) = program(0, false);
        let got = std_output_within(std_command(exe).args(args), limit).unwrap();
        assert!(got.is_none(), "시간을 넘기면 None");

        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let (exe, args) = program(1, false);
            let got = output_within(plain_command(exe).args(args), limit).await;
            assert!(got.unwrap().is_none());
            let (exe, args) = program(2, false);
            let got = output_with(plain_command(exe).args(args), b"x", limit).await;
            assert!(got.unwrap().is_none());
        });

        let quiet = |n, alone| {
            let (exe, args) = program(n, alone);
            let mut cmd = std_command(exe);
            cmd.args(args).stdout(Stdio::null()).stderr(Stdio::null());
            std_spawn(&mut cmd).unwrap()
        };
        let mut child = quiet(3, false);
        let mut leader = quiet(4, true);
        assert!(leader.wait().unwrap().success());
        std::thread::sleep(limit);
        std_stop_now(&mut child);
        let before = len(4);
        std::thread::sleep(Duration::from_millis(300));
        assert!(len(4) > before, "우두머리가 끝나도 하위 프로세스는 돈다");
        kill_tree(leader.id());

        std::thread::sleep(Duration::from_millis(500));
        let before: Vec<u64> = (0..5).map(len).collect();
        assert!(
            before.iter().all(|n| *n > 0),
            "하위 프로세스가 돌았다 {before:?}"
        );
        std::thread::sleep(Duration::from_millis(700));
        assert_eq!(before, (0..5).map(len).collect::<Vec<_>>());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// 보안 리뷰(이슈 430): 우두머리가 하위 프로세스를 남기고 끝나면 그것이 쥔 출력 파이프를 끝없이 기다리지 않는다
    #[cfg(unix)]
    #[test]
    fn a_left_behind_process_does_not_hold_the_answer() {
        let args = ["-c", "echo 답; sleep 30 & exit 3"];
        let limit = Duration::from_secs(20);
        let begun = Instant::now();
        let rt = tokio::runtime::Runtime::new().unwrap();
        let outs = [
            std_output_within(std_command("/bin/sh").args(args), limit),
            rt.block_on(output_within(plain_command("/bin/sh").args(args), limit)),
            rt.block_on(output_with(
                plain_command("/bin/sh").args(args),
                b"x",
                limit,
            )),
        ];
        assert!(begun.elapsed() < limit, "{:?}", begun.elapsed());
        for o in outs {
            let o = o.unwrap().unwrap();
            assert_eq!((o.status.code(), o.stdout), (Some(3), "답\n".into()));
        }
    }

    /// 파이프 크기를 넘는 출력·입력에서도 멈추지 않는다
    #[cfg(unix)]
    #[test]
    fn big_input_and_output_do_not_block() {
        let limit = Duration::from_secs(20);
        let big = "head -c 300000 /dev/zero";
        let out = std_output_within(std_command("/bin/sh").args(["-c", big]), limit);
        assert_eq!(out.unwrap().unwrap().stdout.len(), 300_000);
        let rt = tokio::runtime::Runtime::new().unwrap();
        let input = vec![b'a'; 300_000];
        let out = rt.block_on(output_with(&mut plain_command("/bin/cat"), &input, limit));
        assert_eq!(out.unwrap().unwrap().stdout, input);
    }
}
