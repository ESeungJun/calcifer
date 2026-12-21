//! 저장 기록(git)·검토 요청(PR) 읽기(이슈 111). 화면 오른쪽 패널이 비개발자도 보기 쉽게 보여 준다.
//! 기록 쓰기(시작·남기기·돌아가기·시도 갈래, 이슈 153)는 하위 모듈 `save` 에 있다.
//!
//! 이 파일은 읽기만 한다. 명령과 인자는 이 파일에 고정돼 있고, 밖에서 받는 값은 검사한 커밋 번호 하나뿐이다.
//! 남의 저장소 설정이 명령을 실행하지 못하게 core.fsmonitor 를 끄고 외부 diff·변환을 쓰지 않는다.
//! AI 가 같은 폴더에서 일하는 중이어도 잠금 파일을 만들지 않게 GIT_OPTIONAL_LOCKS=0 으로 돈다.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::engine::executable;

pub mod save;
pub mod sync;

/// 앱이 하지 않고 AI 에게 넘길 실패라는 표시(이슈 246). 화면은 오류 글을 글자로 비교하지 않고 이 표시를 본다.
/// 명령(src-tauri commands::GitErr)이 떼어 내고 `handoff: true` 로 바꿔 보낸다.
pub const HANDOFF: char = '\u{1e}';

/// 오류 글에 [`HANDOFF`] 표시를 붙인다
pub fn handoff(msg: String) -> String {
    format!("{HANDOFF}{msg}")
}

/// 저장 기록을 읽을 수 있는지.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GitState {
    /// 읽었다
    Ok,
    /// git 이 없다
    NoGit,
    /// 이 폴더는 git 저장소가 아니다
    NotRepo,
    /// 저장소지만 아직 저장 기록이 하나도 없다
    Empty,
    /// 폴더의 git 설정에 명령을 실행하는 항목(필터·diff·서명 등)이 있어 읽지 않았다
    Unsafe,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Commit {
    pub hash: String,
    pub short: String,
    pub subject: String,
    pub author: String,
    /// 유닉스 초
    pub at: i64,
    pub files: u32,
    pub insertions: u32,
    pub deletions: u32,
    /// 두 갈래를 합친 기록
    pub merge: bool,
    /// 원격(GitHub 등)에 올라갔는지. 원격 갈래가 없으면 false
    pub pushed: bool,
}

/// 바뀐 파일 하나. kind: added · modified · deleted · renamed · untracked
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Change {
    pub kind: &'static str,
    pub path: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Summary {
    pub state: GitState,
    /// 지금 갈래 이름. 갈래 밖(특정 기록을 꺼내 본 상태)이면 None
    pub branch: Option<String>,
    /// 연결된 원격 갈래(예: origin/main)
    pub upstream: Option<String>,
    /// 아직 올리지 않은 기록 수
    pub ahead: u32,
    /// 원격에만 있고 아직 받지 않은 기록 수
    pub behind: u32,
    /// 아직 저장하지 않은 변경
    pub changed: Vec<Change>,
    pub commits: Vec<Commit>,
    /// GitHub 저장소 웹 주소(https://github.com/주인/이름). 다른 곳이면 None
    pub web: Option<String>,
    /// 이 폴더의 갈래들(지금 갈래 포함, 이슈 153 시도 갈래)
    pub branches: Vec<Branch>,
    /// 올리고 받을 원격 이름(지금 갈래의 원격, 없으면 origin). 원격이 없으면 None(이슈 154)
    pub remote: Option<String>,
}

/// 갈래 하나.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Branch {
    pub name: String,
    pub current: bool,
    /// 지금 갈래에는 없고 이 갈래에만 있는 기록 수(합치지 않은 기록)
    pub only: u32,
}

impl Summary {
    fn empty(state: GitState) -> Self {
        Summary {
            state,
            branch: None,
            upstream: None,
            ahead: 0,
            behind: 0,
            changed: vec![],
            commits: vec![],
            web: None,
            branches: vec![],
            remote: None,
        }
    }
}

const LOG_LIMIT: usize = 30;
const CHANGED_LIMIT: usize = 200;

/// git 실행 파일. macOS 의 /usr/bin/git 은 개발 도구가 없으면 설치 창을 띄우는 껍데기라, 도구가 있을 때만 쓴다.
fn git_exe() -> Option<PathBuf> {
    let exe = executable("git")?;
    if cfg!(target_os = "macos") && exe == Path::new("/usr/bin/git") {
        let tools = Path::new("/Library/Developer/CommandLineTools/usr/bin/git").exists()
            || Path::new("/Applications/Xcode.app").exists();
        if !tools {
            return None;
        }
    }
    Some(exe)
}

/// 읽기 명령이 실행할 수 있는 설정 이름(앞부분). 폴더의 .git/config 는 남이 만든 것일 수 있다(보안 검토).
const RISKY_KEYS: &[&str] = &[
    "filter.",
    "diff.",
    "gpg.",
    "include.",
    "includeif.",
    "core.fsmonitor",
    "core.pager",
    "core.sshcommand",
    "core.askpass",
    "core.editor",
    // 폴더 밖을 작업 트리로 삼게 한다(보안 리뷰 2회차). core.hooksPath 는 읽기 명령에서 훅이 돌지 않아 막지 않는다(husky 저장소가 모두 막히던 오탐)
    "core.worktree",
    "core.attributesfile",
    "core.gitproxy",
    "credential.",
    "log.showsignature",
    "merge.",
    "pager.",
    "sequence.editor",
    "uploadpack.",
    // 폴더가 정한 프록시·인증서로 GitHub 로그인 정보가 새 나갈 수 있다(보안 리뷰, 이슈 154). 흔한 몇 개만 넘긴다(SAFE_HTTP)
    "http.",
    // git-lfs 가 폴더 설정의 프로그램을 실행할 수 있다(보안 리뷰)
    "lfs.",
    "remote.",
    "protocol.",
    "url.",
    // extensions 는 저장소 형식만 뜻하는 두 개만 넘긴다. partialClone 은 읽기 중에 원격에서 받아 오게 한다(보안 리뷰 2회차)
    "extensions.",
];

/// http 중 연결 방식만 바꾸고 주소·인증서·프록시는 건드리지 않는 것
const SAFE_HTTP: &[&str] = &[
    "http.postbuffer",
    "http.lowspeedlimit",
    "http.lowspeedtime",
    "http.version",
];

/// extensions 중 저장소 형식만 뜻해 아무것도 실행하거나 받아 오지 않는 것
const SAFE_EXTENSIONS: &[&str] = &["extensions.objectformat", "extensions.refstorage"];

/// remote.<이름>.<칸> 중 읽기 명령이 실행하거나 받아 오지 않는 칸. promisor 는 막는다: GIT_NO_LAZY_FETCH 는 git 2.44 부터라 그보다 오래된 git 에서는 읽는 중에 원격에서 받아 온다
const SAFE_REMOTE_FIELDS: &[&str] = &[
    ".url",
    ".fetch",
    ".pushurl",
    ".gh-resolved",
    ".tagopt",
    ".prune",
];

/// 이 앱 밖(사용자 환경)에서 물려받으면 엉뚱한 저장소·설정을 읽게 하는 변수. git·gh 를 부를 때 지운다
const INHERITED_GIT_ENV: &[&str] = &[
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_OBJECT_DIRECTORY",
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_CONFIG_PARAMETERS",
    "GIT_CONFIG_COUNT",
    "GIT_SSH_COMMAND",
    "GIT_SSH",
    "GIT_EXTERNAL_DIFF",
    "GIT_ATTR_SOURCE",
    // 쓰기가 생겨서 엉뚱한 저장소에 쓰게 하는 것도 지운다(보안 리뷰)
    "GIT_COMMON_DIR",
    "GIT_NAMESPACE",
    "GIT_ALLOW_PROTOCOL",
];

/// 저장소 폴더가 넣을 수 있는 설정(local·worktree 범위. system·global·unknown(개발 도구 기본값)·command(이 앱의 -c)는 사용자 기기 것)에 명령을 실행할 수 있는 항목이 있는지.
/// 설정 목록 읽기는 아무것도 실행하지 않는다. 목록을 못 읽으면 위험한 쪽으로 본다(보안 검토).
/// remote.<이름>.url 은 흔하고 읽기 명령이 실행하지 않으니 넘긴다(uploadpack·receivepack 등 다른 remote 칸은 막는다).
fn risky_config(exe: &Path, folder: &Path) -> bool {
    let Some(list) = git_text(
        exe,
        folder,
        &[
            "config",
            "--list",
            "--show-scope",
            "--name-only",
            "--no-includes",
        ],
    ) else {
        return true;
    };
    if risky_listing(&list) {
        return true;
    }
    // gh 가 남기는 remote.*.gh-resolved 는 'base' 일 때만 넘긴다. 주인/이름이면 gh 가 다른 저장소를 대상으로 돈다(보안 리뷰)
    let gh = git_text(
        exe,
        folder,
        &[
            "config",
            "--local",
            "--get-regexp",
            r"^remote\..*\.gh-resolved$",
        ],
    )
    .unwrap_or_default();
    gh.lines()
        .any(|l| l.split_whitespace().nth(1) != Some("base"))
}

/// `scope<TAB>name` 줄 목록에서 저장소 쪽 설정만 본다.
fn risky_listing(list: &str) -> bool {
    list.lines().any(|line| {
        let (scope, key) = line.split_once('\t').unwrap_or(("local", line));
        matches!(scope, "local" | "worktree") && risky_key(&key.to_ascii_lowercase())
    })
}

fn risky_key(k: &str) -> bool {
    if k.starts_with("remote.") {
        return !SAFE_REMOTE_FIELDS.iter().any(|f| k.ends_with(f));
    }
    if SAFE_EXTENSIONS.contains(&k) || SAFE_HTTP.contains(&k) {
        return false;
    }
    RISKY_KEYS.iter().any(|r| k.starts_with(r))
}

/// 고정 인자로 git 을 돌려 표준 출력을 돌려준다. 실패하면 None.
const GIT_TIMEOUT: Duration = Duration::from_secs(10);
/// 쓰기(기록 남기기 등)는 큰 폴더에서 오래 걸릴 수 있어 더 기다린다
const WRITE_TIMEOUT: Duration = Duration::from_secs(60);
/// 훅을 찾지 못하게 가리키는 곳. 남의 폴더 훅(.git/hooks·core.hooksPath)이 기록을 남길 때 돌지 않게 한다(이슈 153)
const NO_HOOKS: &str = if cfg!(windows) { "NUL" } else { "/dev/null" };

fn git(exe: &Path, folder: &Path, args: &[&str]) -> Option<Vec<u8>> {
    run_git(exe, folder, args, false)
}

/// git 한 번. write 면 훅·서명·자동 정리를 끈다(명령줄 -c 가 폴더 설정보다 앞선다).
fn run_git(exe: &Path, folder: &Path, args: &[&str], write: bool) -> Option<Vec<u8>> {
    let mode = if write { Mode::Write } else { Mode::Read };
    run_git_mode(exe, folder, args, mode).ok()
}

/// git 을 부르는 방식. Net 은 쓰기에 더해 원격과 주고받는다(올리기·받기, 이슈 154)
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Read,
    Write,
    Net,
}

/// 원격과 주고받는 일은 큰 저장소에서 오래 걸린다
const NET_TIMEOUT: Duration = Duration::from_secs(180);

/// git 한 번. 실패하면 오류 글(끝 600자)을 돌려준다. 시간을 넘기면 "timeout".
fn run_git_mode(exe: &Path, folder: &Path, args: &[&str], mode: Mode) -> Result<Vec<u8>, String> {
    let mut cmd = Command::new(exe);
    // 물려받은 git 환경 변수를 먼저 지운다. 아래에서 정하는 값(GIT_ALLOW_PROTOCOL)이 지워지지 않게 순서를 지킨다
    for k in INHERITED_GIT_ENV {
        cmd.env_remove(k);
    }
    if mode == Mode::Net {
        // https·ssh 만 쓴다. ext:: 는 명령을 실행하고, 이 컴퓨터의 다른 폴더(file)는 그 폴더 훅이 돈다.
        // 환경 변수가 모든 범위의 설정(전역 protocol.file.allow 포함)을 이긴다(보안 리뷰)
        cmd.env(
            "GIT_ALLOW_PROTOCOL",
            if cfg!(test) {
                "https:ssh:file"
            } else {
                "https:ssh"
            },
        );
    }
    if mode != Mode::Read {
        let hooks = format!("core.hooksPath={NO_HOOKS}");
        for c in [
            hooks.as_str(),
            "commit.gpgSign=false",
            "tag.gpgSign=false",
            "merge.verifySignatures=false",
            "gc.auto=0",
            "maintenance.auto=false",
            // 하위 저장소(submodule)로 내려가지 않는다. 그쪽 설정은 검사하지 않았다(자동 보안 검사, 이슈 153)
            "submodule.recurse=false",
            "fetch.recurseSubmodules=false",
            "push.recurseSubmodules=no",
            // .git 안을 가리키는 별칭 경로(GIT~1 등)가 든 기록을 펼치지 않는다(보안 리뷰)
            "core.protectNTFS=true",
            "core.protectHFS=true",
        ] {
            cmd.args(["-c", c]);
        }
    }
    cmd.args([
        "--no-pager",
        "-c",
        "core.fsmonitor=false",
        "-c",
        "core.quotepath=false",
        // 서명 확인 프로그램을 부르지 않는다(보안 검토)
        "-c",
        "log.showSignature=false",
        // 하위 저장소(submodule)로 내려가지 않는다. 그쪽 설정은 검사하지 않았기 때문(보안 검토)
        "-c",
        "diff.ignoreSubmodules=all",
        "-c",
        "status.submoduleSummary=false",
    ])
    .args(args)
    .current_dir(folder)
    .env("GIT_TERMINAL_PROMPT", "0")
    .env("GIT_OPTIONAL_LOCKS", "0")
    .env("GIT_PAGER", "cat")
    // 부분 복제 저장소에서 읽는 중에 원격으로 받아 오지 않게(git 2.44+, 보안 리뷰 2회차)
    .env("GIT_NO_LAZY_FETCH", "1")
    .stdin(Stdio::null())
    .stdout(Stdio::piped())
    .stderr(Stdio::piped());
    // 묶음으로 띄워 시간을 넘기면 git 이 띄운 원격 도우미(ssh·git-remote-https)까지 끝낸다.
    // 출시본은 콘솔이 없는 앱이라 윈도에서 창이 번쩍이지 않게 한다(이슈 418)
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let mut out = cmd.spawn().map_err(|e| e.to_string())?;
    // 아주 큰 폴더에서 git 이 오래 걸려도 패널이 멈추지 않게 시간 제한을 둔다
    let read_all = |pipe: Option<Box<dyn std::io::Read + Send>>| {
        std::thread::spawn(move || {
            let mut buf = vec![];
            if let Some(mut p) = pipe {
                let _ = p.read_to_end(&mut buf);
            }
            buf
        })
    };
    let out_reader = read_all(out.stdout.take().map(|p| Box::new(p) as _));
    let err_reader = read_all(out.stderr.take().map(|p| Box::new(p) as _));
    let mut child = out;
    let limit = match mode {
        Mode::Read => GIT_TIMEOUT,
        Mode::Write => WRITE_TIMEOUT,
        Mode::Net => NET_TIMEOUT,
    };
    let start = std::time::Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) if start.elapsed() < limit => std::thread::sleep(Duration::from_millis(15)),
            _ => {
                crate::engine::kill_tree(child.id());
                let _ = child.kill();
                let _ = child.wait();
                return Err("timeout".into());
            }
        }
    };
    let buf = out_reader.join().unwrap_or_default();
    let err = err_reader.join().unwrap_or_default();
    if status.success() {
        return Ok(buf);
    }
    let err = String::from_utf8_lossy(&err);
    let tail: String = err
        .trim()
        .chars()
        .rev()
        .take(600)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    Err(tail)
}

fn git_text(exe: &Path, folder: &Path, args: &[&str]) -> Option<String> {
    git(exe, folder, args).map(|b| String::from_utf8_lossy(&b).trim().to_string())
}

/// 폴더의 저장 기록 요약.
pub fn summary(folder: &Path) -> Summary {
    let Some(exe) = git_exe() else {
        return Summary::empty(GitState::NoGit);
    };
    if git_text(&exe, folder, &["rev-parse", "--is-inside-work-tree"]).as_deref() != Some("true") {
        return Summary::empty(GitState::NotRepo);
    }
    if risky_config(&exe, folder) {
        return Summary::empty(GitState::Unsafe);
    }
    let mut s = Summary::empty(GitState::Ok);
    s.branch = git_text(&exe, folder, &["symbolic-ref", "--short", "-q", "HEAD"])
        .filter(|b| !b.is_empty());
    s.changed = git(
        &exe,
        folder,
        &[
            "status",
            "--porcelain=v1",
            "-z",
            "--untracked-files=normal",
            "--ignore-submodules=all",
        ],
    )
    .map(|b| parse_status(&b))
    .unwrap_or_default();
    s.remote = sync::remote_name(&exe, folder, s.branch.as_deref());
    // 화면 주소도 실제로 올리고 받는 원격 기준으로(보안 리뷰)
    s.web = s
        .remote
        .as_deref()
        .and_then(|r| git_text(&exe, folder, &["remote", "get-url", "--", r]))
        .and_then(|u| github_web(&u));
    if git_text(&exe, folder, &["rev-parse", "-q", "--verify", "HEAD"]).is_none() {
        s.state = GitState::Empty;
        return s;
    }
    s.upstream = git_text(
        &exe,
        folder,
        &["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{u}"],
    )
    .filter(|u| !u.is_empty());
    let mut unpushed: Vec<String> = vec![];
    if s.upstream.is_some() {
        if let Some(c) = git_text(
            &exe,
            folder,
            &["rev-list", "--left-right", "--count", "HEAD...@{u}"],
        ) {
            let mut it = c.split_whitespace().map(|n| n.parse().unwrap_or(0));
            s.ahead = it.next().unwrap_or(0);
            s.behind = it.next().unwrap_or(0);
        }
        if s.ahead > 0 {
            unpushed = git_text(&exe, folder, &["rev-list", "@{u}..HEAD"])
                .map(|t| t.lines().map(str::to_string).collect())
                .unwrap_or_default();
        }
    }
    let limit = format!("-n{LOG_LIMIT}");
    let fmt = "--format=%x1e%H%x1f%h%x1f%s%x1f%an%x1f%at%x1f%P";
    if let Some(b) = git(
        &exe,
        folder,
        &[
            "log",
            &limit,
            fmt,
            "--shortstat",
            // 합친 기록도 첫 갈래와 비교한 통계를 낸다(펼친 파일 목록과 맞추기)
            "--diff-merges=first-parent",
            "--no-ext-diff",
            "--no-textconv",
        ],
    ) {
        s.commits = parse_log(
            &String::from_utf8_lossy(&b),
            s.upstream.is_some(),
            &unpushed,
        );
    }
    s.branches = branches(&exe, folder, s.branch.as_deref());
    s
}

const BRANCH_LIMIT: usize = 30;

/// 갈래 목록. 지금 갈래가 맨 앞, 나머지는 최근에 기록한 순서.
fn branches(exe: &Path, folder: &Path, current: Option<&str>) -> Vec<Branch> {
    let Some(list) = git_text(
        exe,
        folder,
        &[
            "for-each-ref",
            "--sort=-committerdate",
            "--format=%(refname:short)",
            "refs/heads",
        ],
    ) else {
        return vec![];
    };
    let mut out: Vec<Branch> = list
        .lines()
        .filter(|n| !n.is_empty())
        .take(BRANCH_LIMIT)
        .map(|name| {
            let is_current = Some(name) == current;
            let only = if is_current {
                0
            } else {
                let range = format!("HEAD..refs/heads/{name}");
                git_text(exe, folder, &["rev-list", "--count", &range, "--"])
                    .and_then(|n| n.parse().ok())
                    .unwrap_or(0)
            };
            Branch {
                name: name.to_string(),
                current: is_current,
                only,
            }
        })
        .collect();
    out.sort_by_key(|b| !b.current);
    out
}

/// `git status --porcelain=v1 -z` 를 바꾼 파일 목록으로.
fn parse_status(raw: &[u8]) -> Vec<Change> {
    let text = String::from_utf8_lossy(raw);
    let mut parts = text.split('\0').filter(|p| !p.is_empty());
    let mut out = vec![];
    while let Some(entry) = parts.next() {
        // 앞 세 바이트("XY ")는 ASCII 다. 글자 경계와 상관없이 바이트로 자른다(한글 이름에서 패닉 나던 것, 2회차 리뷰)
        let b = entry.as_bytes();
        if b.len() < 4 || b[2] != b' ' {
            continue;
        }
        let (x, y) = (b[0], b[1]);
        let Some(path) = entry.get(3..) else {
            continue;
        };
        let kind = match (x, y) {
            (b'?', _) => "untracked",
            (b'R', _) | (_, b'R') | (b'C', _) => "renamed",
            (b'A', _) => "added",
            (b'D', _) | (_, b'D') => "deleted",
            _ => "modified",
        };
        // 작업 트리 쪽 이름 바꿈(Y='R')에도 원래 이름이 뒤에 붙는다
        if matches!(x, b'R' | b'C') || matches!(y, b'R' | b'C') {
            parts.next(); // 원래 이름
        }
        if out.len() < CHANGED_LIMIT {
            out.push(Change {
                kind,
                path: path.to_string(),
            });
        }
    }
    out
}

fn parse_log(text: &str, has_upstream: bool, unpushed: &[String]) -> Vec<Commit> {
    let num = |s: &str, word: &str| -> u32 {
        s.split(',')
            .find(|p| p.contains(word))
            .and_then(|p| p.split_whitespace().next())
            .and_then(|n| n.parse().ok())
            .unwrap_or(0)
    };
    text.split('\x1e')
        .filter(|r| !r.trim().is_empty())
        .filter_map(|rec| {
            let mut lines = rec.lines();
            let head = lines.next()?;
            let f: Vec<&str> = head.split('\x1f').collect();
            // 커밋 제목·작성자에 구분 문자를 넣어 가짜 기록을 끼우지 못하게 칸 수와 모양을 본다(보안 리뷰 2회차)
            if f.len() != 6
                || !full_hash(f[0])
                || !f[0].starts_with(f[1])
                || f[4].parse::<i64>().is_err()
            {
                return None;
            }
            if !f[5].split_whitespace().all(full_hash) {
                return None;
            }
            let stat = lines
                .map(str::trim)
                .find(|l| l.contains("changed"))
                .unwrap_or("");
            let hash = f[0].to_string();
            Some(Commit {
                pushed: has_upstream && !unpushed.contains(&hash),
                short: f[1].to_string(),
                subject: f[2].to_string(),
                author: f[3].to_string(),
                at: f[4].parse().unwrap_or(0),
                merge: f[5].split_whitespace().count() > 1,
                files: num(stat, "file"),
                insertions: num(stat, "insertion"),
                deletions: num(stat, "deletion"),
                hash,
            })
        })
        .collect()
}

/// 원격 주소가 GitHub 이면 웹 주소로. 주소에 든 아이디·토큰은 버린다.
pub(super) fn github_web(url: &str) -> Option<String> {
    let rest = url
        .strip_prefix("git@github.com:")
        .or_else(|| url.strip_prefix("ssh://git@github.com/"))
        .or_else(|| {
            // 호스트 칸(첫 '/' 앞)에서만 로그인 정보를 떼고, 호스트는 github.com 이어야 한다.
            // 경로에 '@' 를 넣어 다른 서버를 GitHub 처럼 보이게 하는 주소를 막는다(자동 보안 검사)
            // 호스트 칸은 '/'·'?'·'#'·'\\' 중 처음 나온 곳에서 끝난다(git·curl 과 같게). 그 글자가 '/' 가 아니면 거절한다
            let u = url.strip_prefix("https://")?;
            let end = u.find(['/', '?', '#', '\\'])?;
            if !u[end..].starts_with('/') {
                return None;
            }
            let (host, path) = (&u[..end], &u[end + 1..]);
            if host.chars().any(char::is_whitespace) {
                return None;
            }
            let host = host.rsplit_once('@').map(|(_, h)| h).unwrap_or(host);
            (host.eq_ignore_ascii_case("github.com") || host.eq_ignore_ascii_case("www.github.com"))
                .then_some(path)
        })?;
    if rest.contains(['@', '?', '#', '\\']) {
        return None;
    }
    let rest = rest.trim_end_matches('/').trim_end_matches(".git");
    let (owner, name) = rest.split_once('/')?;
    let ok = |s: &str| {
        !s.is_empty()
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
    };
    (ok(owner) && ok(name) && !name.contains('/'))
        .then(|| format!("https://github.com/{owner}/{name}"))
}

fn unsafe_msg() -> &'static str {
    crate::tr!("이 폴더의 git 설정에 명령을 실행하는 항목이 있어 안전을 위해 읽지 않았어요.")
}

/// 커밋 번호인지(7~40자리 16진수). 밖에서 받는 값은 이것만 git 인자로 쓴다.
pub fn valid_hash(h: &str) -> bool {
    (7..=64).contains(&h.len()) && h.bytes().all(|b| b.is_ascii_hexdigit())
}

/// 줄이지 않은 커밋 번호(SHA-1 40자리, SHA-256 64자리)
fn full_hash(h: &str) -> bool {
    matches!(h.len(), 40 | 64) && h.bytes().all(|b| b.is_ascii_hexdigit())
}

/// 저장 기록 하나에서 바뀐 파일. 합친 기록은 첫 갈래와 비교한다.
pub fn commit_files(folder: &Path, hash: &str) -> Result<Vec<Change>, String> {
    if !valid_hash(hash) {
        return Err(crate::tr!("저장 기록 번호가 올바르지 않아요.").into());
    }
    let exe = git_exe().ok_or(crate::tr!("git 이 없어요."))?;
    if risky_config(&exe, folder) {
        return Err(unsafe_msg().into());
    }
    let raw = git(
        &exe,
        folder,
        &[
            "show",
            "--no-ext-diff",
            "--no-textconv",
            "--format=",
            "--name-status",
            "-M",
            "--diff-merges=first-parent",
            "-z",
            hash,
            "--",
        ],
    )
    .ok_or(crate::tr!("이 저장 기록을 읽지 못했어요."))?;
    Ok(parse_name_status(&raw))
}

fn parse_name_status(raw: &[u8]) -> Vec<Change> {
    let text = String::from_utf8_lossy(raw);
    let mut parts = text.split('\0').filter(|p| !p.is_empty());
    let mut out = vec![];
    while let Some(code) = parts.next() {
        let kind = match code.as_bytes().first() {
            Some(b'A') => "added",
            Some(b'D') => "deleted",
            Some(b'R') | Some(b'C') => {
                parts.next(); // 원래 이름
                "renamed"
            }
            _ => "modified",
        };
        let Some(path) = parts.next() else { break };
        out.push(Change {
            kind,
            path: path.to_string(),
        });
    }
    out
}

/// 검토 요청(PR)을 읽을 수 있는지.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PrState {
    Ok,
    /// GitHub 명령줄 도구(gh)가 없다
    NoGh,
    /// gh 에 로그인하지 않았다
    LoggedOut,
    /// GitHub 에 연결된 저장소가 아니다
    NoRemote,
    /// 폴더 git 설정에 명령을 실행하는 항목이 있어 읽지 않았다
    Unsafe,
    /// GitHub 이 제때 답하지 않았다
    Timeout,
    Error,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct Pr {
    pub number: u64,
    pub title: String,
    /// OPEN · MERGED · CLOSED
    pub state: String,
    #[serde(rename(deserialize = "isDraft"))]
    pub draft: bool,
    pub author: String,
    #[serde(rename(deserialize = "updatedAt"))]
    pub updated_at: String,
    pub url: String,
    #[serde(rename(deserialize = "headRefName"))]
    pub head: String,
    #[serde(rename(deserialize = "baseRefName"))]
    pub base: String,
    /// 요청 갈래의 맨 끝 기록. 합칠 때 이 기록일 때만 합친다(검사를 본 뒤 새 기록이 올라오면 막음, 이슈 154)
    pub head_oid: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Prs {
    pub state: PrState,
    pub items: Vec<Pr>,
    /// Error 일 때 이유 한 줄
    pub detail: Option<String>,
}

/// gh 가 주는 author 는 {"login": ..} 꼴이라 먼저 이 모양으로 받는다.
#[derive(Deserialize)]
struct RawPr {
    number: u64,
    title: String,
    state: String,
    #[serde(rename = "isDraft", default)]
    draft: bool,
    author: Option<RawAuthor>,
    #[serde(rename = "updatedAt", default)]
    updated_at: String,
    url: String,
    #[serde(rename = "headRefName", default)]
    head: String,
    #[serde(rename = "baseRefName", default)]
    base: String,
    #[serde(rename = "headRefOid", default)]
    head_oid: String,
}

#[derive(Deserialize)]
struct RawAuthor {
    login: String,
}

fn parse_prs(json: &str) -> Result<Vec<Pr>, String> {
    let raw: Vec<RawPr> = serde_json::from_str(json).map_err(|e| e.to_string())?;
    Ok(raw
        .into_iter()
        // 브라우저로 여는 주소라 https 만 받는다
        .filter(|p| p.url.starts_with("https://"))
        .map(|p| Pr {
            number: p.number,
            title: p.title,
            state: p.state,
            draft: p.draft,
            author: p.author.map(|a| a.login).unwrap_or_default(),
            updated_at: p.updated_at,
            url: p.url,
            head: p.head,
            base: p.base,
            head_oid: p.head_oid,
        })
        .collect())
}

/// gh 오류 글을 상태로.
fn classify_gh_error(stderr: &str) -> (PrState, Option<String>) {
    let low = stderr.to_lowercase();
    if low.contains("auth login") || low.contains("not logged") {
        (PrState::LoggedOut, None)
    } else if low.contains("remote") || low.contains("not a git repository") {
        (PrState::NoRemote, None)
    } else {
        let line = stderr
            .lines()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("")
            .trim();
        (PrState::Error, Some(line.chars().take(160).collect()))
    }
}

/// gh 로 목록을 읽는다(검토 요청·이슈 공통). 실패하면 상태와 이유 한 줄. 네트워크를 쓰므로 15초에서 끊는다.
async fn gh_list(folder: &Path, args: &[&str]) -> Result<String, (PrState, Option<String>)> {
    let Some(exe) = executable("gh") else {
        return Err((PrState::NoGh, None));
    };
    // git 이 없으면 설정 검사를 할 수 없으니 gh 도 부르지 않는다(보안 리뷰 2회차)
    if git_exe().is_none() {
        return Err((PrState::NoGh, None));
    }
    // gh 도 안에서 git 을 부르니 같은 기준으로 막는다
    let dir = folder.to_path_buf();
    let risky =
        tokio::task::spawn_blocking(move || git_exe().is_some_and(|g| risky_config(&g, &dir)))
            .await
            .unwrap_or(true);
    if risky {
        return Err((PrState::Unsafe, Some(unsafe_msg().into())));
    }
    let mut cmd = gh_cmd(&exe, folder);
    cmd.args(args);
    // 시간을 넘기면 gh 가 띄운 git·ssh 까지 끝낸다(이슈 418)
    let out = match crate::engine::output_within(&mut cmd, Duration::from_secs(15)).await {
        Ok(None) => return Err((PrState::Timeout, None)),
        Err(e) => return Err((PrState::Error, Some(e.to_string()))),
        Ok(Some(o)) => o,
    };
    if !out.status.success() {
        return Err(classify_gh_error(&String::from_utf8_lossy(&out.stderr)));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// 최근 검토 요청 20개(열림·합쳐짐·닫힘).
pub async fn prs(folder: &Path) -> Prs {
    let fail = |(state, detail)| Prs {
        state,
        items: vec![],
        detail,
    };
    let args = [
        "pr",
        "list",
        "--state",
        "all",
        "--limit",
        "20",
        "--json",
        "number,title,state,isDraft,author,updatedAt,url,headRefName,baseRefName,headRefOid",
    ];
    let json = match gh_list(folder, &args).await {
        Ok(j) => j,
        Err(e) => return fail(e),
    };
    match parse_prs(&json) {
        Ok(items) => Prs {
            state: PrState::Ok,
            items,
            detail: None,
        },
        Err(e) => fail((PrState::Error, Some(e))),
    }
}

/// 열린 이슈 하나(진행 상황 칸, 이슈 112). 읽기만 한다.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Issue {
    pub number: u64,
    pub title: String,
    pub url: String,
    pub labels: Vec<String>,
    pub updated_at: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Issues {
    pub state: PrState,
    pub items: Vec<Issue>,
    pub detail: Option<String>,
}

#[derive(Deserialize)]
struct RawIssue {
    number: u64,
    title: String,
    url: String,
    #[serde(default)]
    labels: Vec<RawLabel>,
    #[serde(rename = "updatedAt", default)]
    updated_at: String,
}

#[derive(Deserialize)]
struct RawLabel {
    name: String,
}

fn parse_issues(json: &str) -> Result<Vec<Issue>, String> {
    let raw: Vec<RawIssue> = serde_json::from_str(json).map_err(|e| e.to_string())?;
    Ok(raw
        .into_iter()
        .filter(|i| i.url.starts_with("https://"))
        .map(|i| Issue {
            number: i.number,
            title: i.title,
            url: i.url,
            labels: i.labels.into_iter().map(|l| l.name).collect(),
            updated_at: i.updated_at,
        })
        .collect())
}

/// 열린 이슈 최근 20개.
pub async fn issues(folder: &Path) -> Issues {
    let fail = |(state, detail)| Issues {
        state,
        items: vec![],
        detail,
    };
    let args = [
        "issue",
        "list",
        "--state",
        "open",
        "--limit",
        "20",
        "--json",
        "number,title,url,labels,updatedAt",
    ];
    let json = match gh_list(folder, &args).await {
        Ok(j) => j,
        Err(e) => return fail(e),
    };
    match parse_issues(&json) {
        Ok(items) => Issues {
            state: PrState::Ok,
            items,
            detail: None,
        },
        Err(e) => fail((PrState::Error, Some(e))),
    }
}

/// gh 를 부를 준비: 묻지 않게, 이 앱 밖 git 변수는 지우고, Finder 로 연 앱에서도 git 을 찾게.
fn gh_cmd(exe: &Path, folder: &Path) -> tokio::process::Command {
    let mut cmd = tokio::process::Command::new(exe);
    cmd.current_dir(folder)
        .env("GH_PROMPT_DISABLED", "1")
        .env("GH_NO_UPDATE_NOTIFIER", "1")
        .env("NO_COLOR", "1")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_NO_LAZY_FETCH", "1")
        .stdin(Stdio::null())
        .kill_on_drop(true);
    #[cfg(unix)]
    cmd.process_group(0);
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW(이슈 418)
    for k in INHERITED_GIT_ENV {
        cmd.env_remove(k);
    }
    if let Some(g) = git_exe().and_then(|g| g.parent().map(Path::to_path_buf)) {
        // Finder 로 연 앱에서도 gh 가 git 을 찾게
        let mut dirs = vec![g];
        if let Some(p) = std::env::var_os("PATH") {
            dirs.extend(std::env::split_paths(&p));
        }
        cmd.env("PATH", std::env::join_paths(dirs).unwrap_or_default());
    }
    cmd
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_issues_keeps_https_and_labels() {
        let json = r#"[{"number":3,"title":"메뉴판","url":"https://github.com/a/b/issues/3","labels":[{"name":"P1"}],"updatedAt":"2026-12-16T00:00:00Z"},
            {"number":4,"title":"나쁜 주소","url":"javascript:alert(1)","labels":[]}]"#;
        let items = parse_issues(json).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(
            (items[0].number, items[0].labels.clone()),
            (3, vec!["P1".to_string()])
        );
        assert!(parse_issues("아님").is_err());
    }

    fn sh(dir: &Path, args: &[&str]) {
        let ok = Command::new("git")
            .args(args)
            .current_dir(dir)
            .env("GIT_AUTHOR_NAME", "가나")
            .env("GIT_AUTHOR_EMAIL", "a@example.com")
            .env("GIT_COMMITTER_NAME", "가나")
            .env("GIT_COMMITTER_EMAIL", "a@example.com")
            .output()
            .unwrap()
            .status
            .success();
        assert!(ok, "git {args:?}");
    }

    fn temp(name: &str) -> PathBuf {
        let d = std::env::current_dir()
            .unwrap()
            .join("target")
            .join("gitview-test")
            .join(format!("{name}-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn not_a_repo_says_so() {
        if git_exe().is_none() {
            return;
        }
        // 저장소 안에서 시험이 돌면 상위 저장소를 찾으므로, 저장소 밖 폴더를 만든다
        let d = std::env::temp_dir().join(format!("calcifer-gitview-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        let s = summary(&d);
        std::fs::remove_dir_all(&d).ok();
        assert_eq!(s.state, GitState::NotRepo);
    }

    #[test]
    fn reads_commits_changes_and_files() {
        if git_exe().is_none() {
            return;
        }
        let d = temp("repo");
        sh(&d, &["init", "-q", "-b", "main"]);
        let s = summary(&d);
        assert_eq!(s.state, GitState::Empty);
        assert_eq!(s.branch.as_deref(), Some("main"));

        std::fs::write(d.join("메뉴.txt"), "라테\n").unwrap();
        sh(&d, &["add", "."]);
        sh(&d, &["commit", "-q", "-m", "처음 저장"]);
        std::fs::write(d.join("메뉴.txt"), "라테\n모카\n").unwrap();
        std::fs::write(d.join("새.txt"), "x").unwrap();
        sh(&d, &["add", "메뉴.txt", "새.txt"]);
        sh(&d, &["commit", "-q", "-m", "메뉴 더하기"]);
        std::fs::write(d.join("안올림.txt"), "y").unwrap();

        let s = summary(&d);
        assert_eq!(s.state, GitState::Ok);
        assert_eq!(s.commits.len(), 2);
        let top = &s.commits[0];
        assert_eq!(top.subject, "메뉴 더하기");
        assert_eq!(top.author, "가나");
        assert_eq!(top.files, 2);
        assert_eq!(top.insertions, 2);
        assert!(!top.pushed, "원격 갈래가 없으면 올라가지 않은 것으로 본다");
        assert_eq!(
            s.changed,
            vec![Change {
                kind: "untracked",
                path: "안올림.txt".into()
            }]
        );

        let files = commit_files(&d, &top.hash).unwrap();
        assert_eq!(files.len(), 2);
        assert!(files.contains(&Change {
            kind: "added",
            path: "새.txt".into()
        }));
        assert!(files.contains(&Change {
            kind: "modified",
            path: "메뉴.txt".into()
        }));
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn refuses_repo_with_command_running_config() {
        if git_exe().is_none() {
            return;
        }
        let d = temp("risky");
        sh(&d, &["init", "-q", "-b", "main"]);
        std::fs::write(d.join("a.txt"), "x").unwrap();
        sh(&d, &["add", "."]);
        sh(&d, &["commit", "-q", "-m", "처음"]);
        sh(
            &d,
            &["remote", "add", "origin", "https://github.com/a/b.git"],
        );
        assert_eq!(summary(&d).state, GitState::Ok, "원격 주소만 있으면 읽는다");
        sh(&d, &["config", "filter.evil.clean", "touch hit"]);
        assert_eq!(summary(&d).state, GitState::Unsafe);
        assert!(commit_files(&d, "0000000").is_err());
        assert!(!d.join("hit").exists());
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn listing_checks_every_repo_scope() {
        assert!(risky_listing("worktree\tfilter.x.clean"));
        assert!(risky_listing("local\textensions.worktreeconfig"));
        assert!(
            !risky_listing("command\tcore.fsmonitor"),
            "이 앱이 -c 로 넘긴 값"
        );
        assert!(!risky_listing(
            "global\tfilter.lfs.clean\nsystem\tcredential.helper\nlocal\tremote.origin.url"
        ));
    }

    #[test]
    fn risky_keys() {
        assert!(risky_key("filter.lfs.clean"));
        assert!(risky_key("diff.x.textconv"));
        assert!(risky_key("core.fsmonitor"));
        assert!(risky_key("includeif.gitdir:/x.path"));
        assert!(risky_key("remote.origin.uploadpack"));
        assert!(!risky_key("remote.origin.url"));
        assert!(!risky_key("remote.origin.fetch"));
        assert!(!risky_key("branch.main.remote"));
        assert!(!risky_key("core.bare"));
        // 보안 리뷰 2회차: 빠져 있던 것과 오탐
        assert!(risky_key("extensions.partialclone"));
        assert!(risky_key("core.worktree"));
        assert!(!risky_key("extensions.objectformat"));
        assert!(!risky_key("core.hookspath"));
        assert!(!risky_key("remote.origin.gh-resolved"));
        assert!(
            risky_key("remote.origin.promisor"),
            "오래된 git 은 GIT_NO_LAZY_FETCH 를 모른다"
        );
    }

    #[test]
    fn log_rejects_injected_records() {
        let h = "a".repeat(40);
        let good = format!(
            "\x1e{h}\x1faaaaaaa\x1f제목\x1f나\x1f100\x1f{p}\n 1 file changed, 2 insertions(+)\n",
            p = "b".repeat(40)
        );
        assert_eq!(parse_log(&good, false, &[]).len(), 1);
        // 제목에 구분 문자를 넣어 경로 같은 번호를 가진 가짜 기록을 끼우려는 경우
        let evil = format!(
            "\x1e{h}\x1faaaaaaa\x1freal\x1e../../../evil\x1fshort\x1fFAKE\x1fauth\x1f0\x1fp\x1f나\x1f100\x1f\n"
        );
        let got = parse_log(&evil, false, &[]);
        assert!(got.iter().all(|c| full_hash(&c.hash)), "{got:?}");
        assert!(got.is_empty());
    }

    #[test]
    fn rejects_non_hash_input() {
        assert!(!valid_hash("--output=/x"));
        assert!(!valid_hash("HEAD"));
        assert!(!valid_hash("abc"));
        assert!(valid_hash("0d0ce1b"));
        assert!(commit_files(Path::new("."), "--all").is_err());
    }

    #[test]
    fn status_and_name_status_parse() {
        // 작업 트리 쪽 이름 바꿈(" R")과 한글 원래 이름: 패닉 없이 원래 이름을 건너뛴다
        let st = parse_status(" R 새파일ab.txt\0ab가나.txt\0".as_bytes());
        assert_eq!(st.len(), 1);
        assert_eq!(
            (st[0].kind, st[0].path.as_str()),
            ("renamed", "새파일ab.txt")
        );
        assert!(parse_status("가나\0".as_bytes()).is_empty());
        let st =
            parse_status(b" M a.txt\0R  new.txt\0old.txt\0?? n.txt\0D  gone.txt\0A  add.txt\0");
        let kinds: Vec<_> = st.iter().map(|c| (c.kind, c.path.as_str())).collect();
        assert_eq!(
            kinds,
            vec![
                ("modified", "a.txt"),
                ("renamed", "new.txt"),
                ("untracked", "n.txt"),
                ("deleted", "gone.txt"),
                ("added", "add.txt")
            ]
        );
        let ns = parse_name_status(b"M\0a.txt\0R100\0old.txt\0new.txt\0D\0x.txt\0");
        let kinds: Vec<_> = ns.iter().map(|c| (c.kind, c.path.as_str())).collect();
        assert_eq!(
            kinds,
            vec![
                ("modified", "a.txt"),
                ("renamed", "new.txt"),
                ("deleted", "x.txt")
            ]
        );
    }

    #[test]
    fn github_web_strips_credentials() {
        assert_eq!(
            github_web("git@github.com:a/b.git").as_deref(),
            Some("https://github.com/a/b")
        );
        assert_eq!(
            github_web("https://user:tok@github.com/a/b.git").as_deref(),
            Some("https://github.com/a/b")
        );
        assert_eq!(github_web("https://gitlab.com/a/b"), None);
        assert_eq!(github_web("https://github.com/a/b/c"), None);
        assert_eq!(github_web("https://github.com/a/<x>"), None);
        // 경로에 '@' 를 넣어 다른 서버를 GitHub 처럼 보이게 하는 주소
        assert_eq!(github_web("https://evil.example/x@github.com/a/b"), None);
        assert_eq!(github_web("https://github.com.evil.example/a/b"), None);
        assert_eq!(github_web("https://github.com/a/b?x=@evil"), None);
        assert_eq!(github_web("https://evil.example?@github.com/a/b"), None);
        assert_eq!(github_web("https://evil.example#@github.com/a/b"), None);
        assert_eq!(github_web("https://evil.example\\@github.com/a/b"), None);
    }

    /// 원격 방식 제한(GIT_ALLOW_PROTOCOL)이 물려받은 환경 변수 지우기에 지워지지 않는다.
    /// 지워지면 명령줄·전역 설정의 protocol.*.allow 가 다시 통한다(보안 리뷰 2회차).
    #[test]
    fn net_mode_keeps_protocol_limit() {
        let Some(exe) = git_exe() else { return };
        let dir = std::env::current_dir().unwrap();
        let err = run_git_mode(
            &exe,
            &dir,
            &["-c", "protocol.ext.allow=always", "ls-remote", "ext::true"],
            Mode::Net,
        )
        .unwrap_err();
        assert!(err.contains("not allowed"), "{err}");
    }

    #[test]
    fn gh_output_and_errors() {
        let json = r#"[{"number":7,"title":"기능","state":"MERGED","isDraft":false,"author":{"login":"me"},
            "updatedAt":"2026-12-14T01:00:00Z","url":"https://github.com/a/b/pull/7","headRefName":"feat/x","baseRefName":"main"},
            {"number":8,"title":"나쁜 주소","state":"OPEN","isDraft":true,"author":null,"updatedAt":"","url":"file:///etc","headRefName":"","baseRefName":""}]"#;
        let prs = parse_prs(json).unwrap();
        assert_eq!(prs.len(), 1, "https 가 아닌 주소는 버린다");
        assert_eq!(prs[0].author, "me");
        assert_eq!(
            classify_gh_error("To get started with GitHub CLI, please run:  gh auth login").0,
            PrState::LoggedOut
        );
        assert_eq!(
            classify_gh_error("none of the git remotes configured for this repository point to a known GitHub host").0,
            PrState::NoRemote
        );
        assert_eq!(classify_gh_error("HTTP 502").0, PrState::Error);
    }
}
