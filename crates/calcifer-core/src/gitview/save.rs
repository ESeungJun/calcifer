//! 기록 쓰기(이슈 153): 기록 시작, 지금 상태를 기록으로 남기기, 지난 기록 상태로 돌아가기, 시도 갈래.
//!
//! - 화면은 커밋을 '기록', 브랜치를 '갈래'라고 부른다(이슈 111 결정).
//! - 명령과 인자는 여기 고정돼 있다. 밖에서 받는 값은 검사한 기록 번호·갈래 이름·기록 설명뿐이고,
//!   설명은 `-m` 의 값으로만 넘겨 옵션으로 읽히지 않는다.
//! - 쓰기 명령은 훅·서명·자동 정리와 하위 저장소(submodule)로 내려가기를 끈다(`run_git` write). 폴더 설정에 명령을 실행하는 항목이 있으면 하지 않는다.
//! - 대화 폴더가 저장소 맨 위일 때만 쓴다. 상위 폴더의 저장소를 이 대화에서 통째로 바꾸지 않게 한다.
//! - 되돌릴 수 있게: 돌아가기는 지난 상태를 새 기록으로 남기고(기록을 지우지 않음), 합치기가 부딪히면 그만두고 원래대로 둔다.
//! - AI 가 같은 폴더에서 일하는 중인지는 엔진(`run::Calcifer::folder_job`)이 본다.

use crate::spot::{Root, Spot};
use std::path::{Path, PathBuf};

use super::{
    Change, git_exe, git_text, parse_name_status, risky_config, run_git, unsafe_msg, valid_hash,
};

/// 기록을 시작할 때 처음부터 빼 두는 것(.gitignore 가 없을 때만 만든다). 비밀 값·설치 폴더가 기록에 들어가지 않게.
const DEFAULT_IGNORE_LIST: &str =
    ".env\n.env.*\n*.pem\n*.key\nnode_modules/\n.venv/\n__pycache__/\n.DS_Store\nThumbs.db\n";

fn default_ignore() -> String {
    format!(
        "{}\n{DEFAULT_IGNORE_LIST}",
        crate::tr!(
            "# Calcifer 가 기록을 시작하며 만든 목록이에요. 여기 적은 것은 기록에 남기지 않아요."
        )
    )
}
/// 기록을 시작할 때 이보다 파일이 많으면 하지 않는다(홈 폴더처럼 넓은 곳을 통째로 기록하지 않게)
const START_LIMIT: usize = 5000;
const MESSAGE_LIMIT: usize = 200;
const NAME_LIMIT: usize = 40;

fn not_top() -> &'static str {
    crate::tr!(
        "이 폴더는 더 큰 저장 기록(상위 폴더) 안에 있어요. 상위 폴더를 연 대화에서 해 주세요."
    )
}

fn dirty() -> &'static str {
    crate::tr!("기록에 안 남긴 변경이 있어요. 먼저 기록을 남긴 뒤 다시 해 주세요.")
}

fn wgit(exe: &Path, folder: &Path, args: &[&str]) -> Option<Vec<u8>> {
    run_git(exe, folder, args, true)
}

fn ok(exe: &Path, folder: &Path, args: &[&str]) -> bool {
    wgit(exe, folder, args).is_some()
}

/// 쓰기 전에: git 이 있고, 이 폴더가 저장소 맨 위이고, 설정이 안전한지.
pub(super) fn ready(folder: &Path) -> Result<PathBuf, String> {
    let exe = git_exe().ok_or(crate::tr!(
        "git 이 없어요. 저장 기록 칸의 안내대로 설치해 주세요."
    ))?;
    if git_text(&exe, folder, &["rev-parse", "--is-inside-work-tree"]).as_deref() != Some("true") {
        return Err(crate::tr!("이 폴더는 아직 기록을 남기지 않고 있어요.").into());
    }
    let top = git_text(&exe, folder, &["rev-parse", "--show-toplevel"]).ok_or(not_top())?;
    if !same(Path::new(&top), folder) {
        return Err(not_top().into());
    }
    if !own_repo(&exe, folder) {
        return Err(crate::tr!(
            "이 폴더의 기록이 폴더 밖 저장소를 가리키고 있어 안전을 위해 바꾸지 않았어요."
        )
        .into());
    }
    if risky_config(&exe, folder) {
        return Err(unsafe_msg().into());
    }
    Ok(exe)
}

/// 기록 저장소가 이 폴더 것인지. .git 파일(gitdir:)·링크·commondir 로 남의 저장소를 가리키면
/// 그 저장소에 기록을 남기고 올리게 된다(보안 리뷰, 이슈 154). 연결된 작업 폴더(worktree)는
/// 그 저장소가 이 폴더를 되가리킬 때만 받는다. 남의 저장소에는 그 되가리킴을 만들어 둘 수 없다.
fn own_repo(exe: &Path, folder: &Path) -> bool {
    let dot = folder.join(".git");
    let Ok(meta) = std::fs::symlink_metadata(&dot) else {
        return false;
    };
    let canon = |p: &str| Path::new(p).canonicalize().ok();
    let Some(git_dir) =
        git_text(exe, folder, &["rev-parse", "--absolute-git-dir"]).and_then(|p| canon(&p))
    else {
        return false;
    };
    if meta.is_dir() {
        let common = git_text(
            exe,
            folder,
            &["rev-parse", "--path-format=absolute", "--git-common-dir"],
        )
        .and_then(|p| canon(&p));
        return dot.canonicalize().ok().as_ref() == Some(&git_dir)
            && common.as_ref() == Some(&git_dir);
    }
    if meta.is_file() {
        // 진짜 연결된 작업 폴더는 정보가 원래 저장소의 worktrees/ 아래에 있다. 폴더 안에 가짜 정보를 만들고
        // commondir 로 남의 저장소를 가리키는 길을 막는다(자동 보안 검사)
        let common = git_text(
            exe,
            folder,
            &["rev-parse", "--path-format=absolute", "--git-common-dir"],
        )
        .and_then(|p| canon(&p));
        let under_worktrees = match (&common, git_dir.parent()) {
            (Some(c), Some(parent)) => {
                parent.canonicalize().ok() == c.join("worktrees").canonicalize().ok()
            }
            _ => false,
        };
        let back = std::fs::read_to_string(git_dir.join("gitdir")).unwrap_or_default();
        return under_worktrees
            && canon(back.trim()).is_some()
            && canon(back.trim()) == dot.canonicalize().ok();
    }
    false
}

fn same(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

fn changed_count(exe: &Path, folder: &Path) -> Option<usize> {
    let raw = run_git(
        exe,
        folder,
        &[
            "status",
            "--porcelain=v1",
            "-z",
            "--untracked-files=all",
            "--ignore-submodules=all",
        ],
        false,
    )?;
    // 이름을 바꾼 파일을 하나로 센다(코드 리뷰)
    Some(super::parse_status(&raw).len())
}

/// 경로 비교용: 한글 자모 조합(NFC)과 대소문자를 맞춘다. macOS·Windows 는 둘 다 같은 파일로 보므로
/// 어느 기기에서든 넓게(겹친다고) 본다(자동 보안 검사).
fn fold(path: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    path.nfc().collect::<String>().to_lowercase()
}

/// 작업 폴더를 range 의 상태로 바꾸기 전에: 기록에서 빼 둔(무시된) 파일·폴더가 덮이거나 지워지는지.
/// git 은 무시된 파일을 버려도 되는 것으로 보고 말없이 덮는다. 그렇게 사라진 파일은 어디에도 남지 않는다(코드 리뷰).
pub(super) fn ignored_guard(exe: &Path, folder: &Path, diff: &[&str]) -> Result<(), String> {
    let ignored = run_git(
        exe,
        folder,
        &[
            "ls-files",
            "-z",
            "--others",
            "--ignored",
            "--exclude-standard",
            "--directory",
        ],
        false,
    )
    .ok_or(crate::tr!("지금 상태를 읽지 못했어요."))?;
    let ignored: Vec<String> = ignored
        .split(|b| *b == 0)
        .filter(|p| !p.is_empty())
        .map(|p| fold(String::from_utf8_lossy(p).trim_end_matches('/')))
        .collect();
    if ignored.is_empty() {
        return Ok(());
    }
    let mut args = vec![
        "diff",
        "--no-ext-diff",
        "--no-textconv",
        "--no-renames",
        "--name-only",
        "-z",
    ];
    args.extend_from_slice(diff);
    args.push("--");
    let changed =
        run_git(exe, folder, &args, false).ok_or(crate::tr!("바뀔 파일을 읽지 못했어요."))?;
    let mut hit: Vec<String> = vec![];
    for c in changed.split(|b| *b == 0).filter(|p| !p.is_empty()) {
        let c = fold(&String::from_utf8_lossy(c));
        for ig in &ignored {
            let overlap = c == ig.as_str()
                || c.starts_with(&format!("{ig}/"))
                || ig.starts_with(&format!("{c}/"));
            if overlap && !hit.contains(ig) {
                hit.push(ig.clone());
            }
        }
    }
    if hit.is_empty() {
        return Ok(());
    }
    let names = hit.iter().take(3).cloned().collect::<Vec<_>>().join(", ");
    let more = if hit.len() > 3 {
        let n = hit.len() - 3;
        crate::tr!(" 외 {n}개", n)
    } else {
        String::new()
    };
    Err(crate::tr!(
        "기록에서 빼 둔 파일이 덮이거나 지워질 수 있어서 하지 않았어요: {names}{more}. 그 파일을 다른 곳에 옮겨 둔 뒤 다시 해 주세요.",
        names,
        more
    ))
}

pub(super) fn clean(exe: &Path, folder: &Path) -> Result<(), String> {
    match changed_count(exe, folder) {
        Some(0) => Ok(()),
        Some(_) => Err(dirty().into()),
        None => Err(crate::tr!("지금 상태를 읽지 못했어요.").into()),
    }
}

pub(super) fn current_branch(exe: &Path, folder: &Path) -> Option<String> {
    git_text(exe, folder, &["symbolic-ref", "--short", "-q", "HEAD"]).filter(|b| !b.is_empty())
}

pub(super) fn on_branch(exe: &Path, folder: &Path) -> Result<String, String> {
    current_branch(exe, folder).ok_or_else(|| {
        crate::tr!("지난 기록 하나를 꺼내 보는 중이라 하지 않았어요. 브랜치로 돌아간 뒤 해 주세요.")
            .into()
    })
}

/// 이 컴퓨터에 기록할 이름이 정해져 있지 않으면 대신 쓸 이름(설정에 저장하지 않고 이번 명령에만).
fn who(exe: &Path, folder: &Path) -> Vec<String> {
    let set = |k: &str| git_text(exe, folder, &["config", k]).is_some_and(|v| !v.is_empty());
    if set("user.name") && set("user.email") {
        return vec![];
    }
    let user: String = std::env::var("USER")
        .or_else(|_| std::env::var("USERNAME"))
        .unwrap_or_default()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || "-_.".contains(*c))
        .take(40)
        .collect();
    let user = if user.is_empty() {
        "calcifer".to_string()
    } else {
        user
    };
    vec![
        "-c".into(),
        format!("user.name={user}"),
        "-c".into(),
        format!("user.email={user}@calcifer.local"),
    ]
}

fn commit(exe: &Path, folder: &Path, message: &str, allow_empty: bool) -> bool {
    let mut args = who(exe, folder);
    args.extend(["commit", "-q", "--no-verify", "-m", message].map(String::from));
    if allow_empty {
        args.push("--allow-empty".into());
    }
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    ok(exe, folder, &refs)
}

fn short(exe: &Path, folder: &Path) -> String {
    git_text(exe, folder, &["rev-parse", "--short", "HEAD"]).unwrap_or_default()
}

/// 기록 설명: 한 줄로 접고 길이를 자른다. 비면 바뀐 파일 수로.
pub fn tidy_message(message: &str, files: usize) -> String {
    let one = message.split_whitespace().collect::<Vec<_>>().join(" ");
    let cut: String = one.chars().take(MESSAGE_LIMIT).collect();
    if cut.is_empty() {
        crate::tr!("파일 {n}개 바꿈", n = files)
    } else {
        cut
    }
}

/// 새 갈래 이름 다듬기와 검사. 띄어쓰기는 '-' 로 바꾸고, 글자·숫자·'-'·'_'·'.'·'/' 만 받는다.
pub fn tidy_name(name: &str) -> Result<String, String> {
    let n = name.split_whitespace().collect::<Vec<_>>().join("-");
    let bad = crate::tr!("브랜치 이름은 글자·숫자·'-'·'_' 로 40자까지 써 주세요.");
    if n.is_empty() || n.chars().count() > NAME_LIMIT {
        return Err(bad.into());
    }
    let chars_ok = n.chars().all(|c| c.is_alphanumeric() || "-_./".contains(c));
    let shape_ok = !n.starts_with(['-', '.', '/'])
        && !n.ends_with(['/', '.'])
        && !n.contains("..")
        && !n.contains("//")
        && !n.ends_with(".lock")
        && n != "HEAD";
    if chars_ok && shape_ok {
        Ok(n)
    } else {
        Err(bad.into())
    }
}

fn has_branch(exe: &Path, folder: &Path, name: &str) -> bool {
    let r = format!("refs/heads/{name}");
    git_text(exe, folder, &["show-ref", "--verify", "-q", &r]).is_some()
}

/// 이미 있는 갈래 이름인지 검사해 돌려준다(목록에서 고른 이름만 받는다).
/// 도구·AI 가 만든 긴 이름이나 '.' 이 든 이름도 받는다. 글자·길이 제한은 새로 만들 때만 쓴다(코드 리뷰).
fn existing(exe: &Path, folder: &Path, name: &str) -> Result<String, String> {
    let shape = !name.is_empty() && !name.starts_with('-') && name.len() <= 250;
    if !shape
        || git_text(exe, folder, &["check-ref-format", "--branch", name]).as_deref() != Some(name)
        || !has_branch(exe, folder, name)
    {
        return Err(crate::tr!("그 브랜치를 찾지 못했어요. 다시 불러온 뒤 골라 주세요.").into());
    }
    Ok(name.to_string())
}

/// 기록 시작: 저장소를 만들고 지금 파일을 첫 기록으로 남긴다.
pub fn start(folder: &Path) -> Result<String, String> {
    let exe = git_exe().ok_or(crate::tr!(
        "git 이 없어요. 저장 기록 칸의 안내대로 설치해 주세요."
    ))?;
    if git_text(&exe, folder, &["rev-parse", "--is-inside-work-tree"]).as_deref() == Some("true") {
        return Err(crate::tr!("이미 기록을 남기고 있는 폴더예요.").into());
    }
    let real = folder
        .canonicalize()
        .map_err(|_| crate::tr!("폴더를 찾지 못했어요."))?;
    let home = std::env::home_dir().and_then(|h| h.canonicalize().ok());
    if real.parent().is_none() || Some(&real) == home.as_ref() {
        return Err(crate::tr!("홈 폴더나 디스크 맨 위는 기록을 시작하지 않아요. 일하는 폴더를 따로 만들어 열어 주세요.").into());
    }
    let dot_git = real.join(".git");
    // 가리키는 곳이 없는 링크도 있는 것으로 본다(exists 는 false 라 폴더 밖에 저장소를 만들게 된다, 보안 리뷰)
    if std::fs::symlink_metadata(&dot_git).is_ok() {
        return Err(crate::tr!("이 폴더의 .git 이 망가져 있어 시작하지 않았어요.").into());
    }
    let root = Root::open(&real).map_err(|e| e.to_string())?;
    if !ok(&exe, &real, &["init", "-q"]) {
        return Err(crate::tr!("기록을 시작하지 못했어요.").into());
    }
    let _ = wgit(&exe, &real, &["symbolic-ref", "HEAD", "refs/heads/main"]);
    // 비밀 값·설치 폴더는 이 폴더의 .gitignore 와 상관없이 늘 뺀다(.gitignore 가 이미 있어도, 코드 리뷰)
    // git 이 만든 파일이라도 그사이 링크로 바뀌었을 수 있어 연 폴더 기준으로 읽고 쓰고 지운다(이슈 502)
    let at = |path: &Path| Spot::new(&root, path);
    let info = dot_git.join("info");
    let old = at(&info.join("exclude")).and_then(|p| p.read());
    let old = String::from_utf8(old.unwrap_or_default()).unwrap_or_default();
    let text = format!("{old}\n{}", default_ignore());
    let dirs = [".git".into(), "info".into()];
    if crate::office::put_file(&root, &dirs, "exclude".as_ref(), text.as_bytes()).is_err() {
        let _ = at(&dot_git).and_then(|p| p.remove_tree());
        return Err(crate::tr!("기록을 시작하지 못했어요.").into());
    }
    let ignore = real.join(".gitignore");
    // 새로 만들 때만 쓴다. create_new 는 링크를 따라가지 않는다(보안 리뷰)
    let made_ignore = at(&ignore)
        .and_then(|p| p.write_new(default_ignore().as_bytes()))
        .is_ok();
    // 지금 만든 것만 치운다(실패하거나 너무 넓을 때)
    let undo = |why: String| -> Result<String, String> {
        let _ = at(&dot_git).and_then(|p| p.remove_tree());
        if made_ignore {
            let _ = at(&ignore).and_then(|p| p.remove_file());
        }
        Err(why)
    };
    let count = run_git(
        &exe,
        &real,
        &["ls-files", "--others", "--exclude-standard", "-z"],
        false,
    )
    .map(|b| b.split(|c| *c == 0).filter(|p| !p.is_empty()).count());
    let Some(count) = count else {
        return undo(crate::tr!("폴더의 파일을 읽지 못했어요.").into());
    };
    if count > START_LIMIT {
        return undo(crate::tr!(
            "파일이 너무 많아요({count}개). 일하는 폴더만 따로 열어 기록을 시작해 주세요.",
            count
        ));
    }
    if !ok(&exe, &real, &["add", "-A"]) || !commit(&exe, &real, crate::tr!("기록 시작"), true) {
        return undo(crate::tr!("첫 기록을 남기지 못했어요.").into());
    }
    Ok(crate::tr!(
        "기록을 시작했어요. 지금 파일 {n}개를 첫 기록으로 남겼어요.",
        n = count
    ))
}

/// 지금 상태를 기록으로 남긴다. 설명이 비면 바뀐 파일 수로.
pub fn record(folder: &Path, message: &str) -> Result<String, String> {
    let exe = ready(folder)?;
    on_branch(&exe, folder)?;
    let n = changed_count(&exe, folder).ok_or(crate::tr!("지금 상태를 읽지 못했어요."))?;
    if n == 0 {
        return Err(crate::tr!("기록에 남길 변경이 없어요.").into());
    }
    let msg = tidy_message(message, n);
    if !ok(&exe, folder, &["add", "-A"]) || !commit(&exe, folder, &msg, false) {
        return Err(crate::tr!("기록을 남기지 못했어요.").into());
    }
    let hash = short(&exe, folder);
    Ok(crate::tr!("기록을 남겼어요({hash}). 파일 {n}개.", hash, n))
}

fn resolve(exe: &Path, folder: &Path, hash: &str) -> Result<String, String> {
    if !valid_hash(hash) {
        return Err(crate::tr!("기록 번호가 올바르지 않아요.").into());
    }
    let spec = format!("{hash}^{{commit}}");
    git_text(exe, folder, &["rev-parse", "--verify", "-q", &spec])
        .filter(|h| valid_hash(h))
        .ok_or_else(|| crate::tr!("그 기록을 찾지 못했어요.").into())
}

/// 그 기록 상태로 돌아가면 바뀌는 파일. added 는 돌아가면 생기는 파일, deleted 는 사라지는 파일.
pub fn restore_preview(folder: &Path, hash: &str) -> Result<Vec<Change>, String> {
    let exe = ready(folder)?;
    let full = resolve(&exe, folder, hash)?;
    let raw = run_git(
        &exe,
        folder,
        &[
            "diff",
            "--no-ext-diff",
            "--no-textconv",
            "--no-renames",
            "--name-status",
            "-z",
            "HEAD",
            &full,
            "--",
        ],
        false,
    )
    .ok_or(crate::tr!("바뀔 파일을 읽지 못했어요."))?;
    Ok(parse_name_status(&raw))
}

/// 그 기록 상태로 돌아간다. 지금까지의 기록은 지우지 않고, 그때 상태를 새 기록으로 남긴다.
pub fn restore(folder: &Path, hash: &str) -> Result<String, String> {
    let exe = ready(folder)?;
    on_branch(&exe, folder)?;
    clean(&exe, folder)?;
    let full = resolve(&exe, folder, hash)?;
    if restore_preview(folder, &full)?.is_empty() {
        return Err(crate::tr!("지금과 같은 상태라 돌아갈 것이 없어요.").into());
    }
    let subject =
        git_text(&exe, folder, &["log", "-1", "--format=%s", &full, "--"]).unwrap_or_default();
    let subject: String = subject.chars().take(60).collect();
    let short_hash: String = full.chars().take(7).collect();
    ignored_guard(&exe, folder, &["HEAD", &full])?;
    // 작업 폴더와 기록 준비 칸을 그 기록 그대로 바꾼다. 그 기록에 없는 파일은 지운다(기록에 남은 파일만)
    if !ok(&exe, folder, &["read-tree", "--reset", "-u", &full]) {
        return Err(
            if ok(&exe, folder, &["read-tree", "--reset", "-u", "HEAD"]) {
                crate::tr!("그때 상태로 바꾸지 못했어요. 아무것도 바꾸지 않았어요.").into()
            } else {
                crate::tr!("그때 상태로 바꾸다 멈췄어요. 폴더 일부가 바뀌었을 수 있어요. 저장 기록 칸을 다시 불러와 확인해 주세요.").to_string()
            },
        );
    }
    let msg = crate::tr!(
        "돌아가기: {short_hash} ({subject}) 상태로",
        short_hash,
        subject
    );
    if !commit(&exe, folder, &msg, false) {
        let _ = wgit(&exe, folder, &["read-tree", "--reset", "-u", "HEAD"]);
        return Err(crate::tr!("돌아간 상태를 기록하지 못해 원래대로 두었어요.").into());
    }
    Ok(crate::tr!(
        "'{subject}' 때 상태로 돌아갔어요. 지금까지의 기록은 그대로 있어요.",
        subject
    ))
}

/// 새 시도 갈래를 만들고 그리로 옮긴다. 기록에 안 남긴 변경은 새 갈래로 따라간다.
pub fn new_try(folder: &Path, name: &str) -> Result<String, String> {
    let exe = ready(folder)?;
    let from = on_branch(&exe, folder)?;
    if git_text(&exe, folder, &["rev-parse", "-q", "--verify", "HEAD"]).is_none() {
        return Err(crate::tr!("먼저 기록을 하나 남긴 뒤 시도를 시작해 주세요.").into());
    }
    let n = tidy_name(name)?;
    if git_text(&exe, folder, &["check-ref-format", "--branch", &n]).is_none() {
        return Err(crate::tr!("브랜치 이름은 글자·숫자·'-'·'_' 로 40자까지 써 주세요.").into());
    }
    if has_branch(&exe, folder, &n) {
        return Err(crate::tr!(
            "'{n}' 브랜치가 이미 있어요. 다른 이름을 써 주세요.",
            n
        ));
    }
    if !ok(&exe, folder, &["checkout", "-q", "-b", &n]) {
        return Err(crate::tr!("시도를 시작하지 못했어요.").into());
    }
    Ok(crate::tr!(
        "'{n}' 시도를 시작했어요. '{from}' 브랜치는 그대로예요.",
        n,
        from
    ))
}

/// 다른 갈래로 옮긴다. 기록에 안 남긴 변경이 있으면 하지 않는다(섞이지 않게).
pub fn switch(folder: &Path, name: &str) -> Result<String, String> {
    let exe = ready(folder)?;
    let n = existing(&exe, folder, name)?;
    if current_branch(&exe, folder).as_deref() == Some(n.as_str()) {
        return Err(crate::tr!("이미 그 브랜치예요.").into());
    }
    clean(&exe, folder)?;
    let target = format!("refs/heads/{n}");
    ignored_guard(&exe, folder, &["HEAD", &target])?;
    if !ok(&exe, folder, &["checkout", "-q", &n, "--"]) {
        return Err(crate::tr!("브랜치를 바꾸지 못했어요.").into());
    }
    Ok(crate::tr!(
        "'{n}' 브랜치로 옮겼어요. 폴더 파일이 그 브랜치 상태로 바뀌었어요.",
        n
    ))
}

/// 시도 갈래를 지금 갈래에 합친다. 서로 부딪히면 그만두고 원래대로 둔다.
pub fn merge(folder: &Path, name: &str) -> Result<String, String> {
    let exe = ready(folder)?;
    let into = on_branch(&exe, folder)?;
    let n = existing(&exe, folder, name)?;
    if n == into {
        return Err(crate::tr!("지금 브랜치는 자기 자신에 합칠 수 없어요.").into());
    }
    clean(&exe, folder)?;
    let range = format!("HEAD..refs/heads/{n}");
    let only: u32 = git_text(&exe, folder, &["rev-list", "--count", &range, "--"])
        .and_then(|c| c.parse().ok())
        .unwrap_or(0);
    if only == 0 {
        return Err(crate::tr!("합칠 기록이 없어요. 이미 다 들어와 있어요.").into());
    }
    let msg = crate::tr!("'{n}' 시도를 합침", n);
    let target = format!("refs/heads/{n}");
    let both = format!("HEAD...{target}");
    ignored_guard(&exe, folder, &[&both])?;
    let mut args = who(&exe, folder);
    args.extend(
        [
            "merge",
            "-q",
            "--no-ff",
            "--no-edit",
            "--no-verify",
            "-m",
            &msg,
            &target,
        ]
        .map(String::from),
    );
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    if !ok(&exe, folder, &refs) {
        // 부딪혀서 멈췄는지(MERGE_HEAD 가 남음), 다른 이유(시간 초과·잠금)인지 나눠 알린다(코드 리뷰)
        let conflict =
            git_text(&exe, folder, &["rev-parse", "-q", "--verify", "MERGE_HEAD"]).is_some();
        let _ = wgit(&exe, folder, &["merge", "--abort"]);
        if !conflict {
            return Err(crate::tr!(
                "합치지 못하고 멈췄어요. 저장 기록 칸을 다시 불러와 확인해 주세요."
            )
            .into());
        }
        return Err(super::handoff(crate::tr!(
            "두 브랜치가 같은 곳을 서로 다르게 바꿔서 합치지 못했어요. 아무것도 바꾸지 않았어요. AI 에게 \"'{n}' 브랜치를 '{into}' 에 합쳐 줘\"라고 하면 하나씩 맞춰 줘요.",
            n,
            into
        )));
    }
    Ok(crate::tr!(
        "'{name}' 시도의 기록 {n}개를 '{into}' 브랜치에 합쳤어요.",
        name = n,
        n = only,
        into
    ))
}

/// 시도 갈래를 지운다. 지금 갈래는 지우지 않는다.
pub fn drop(folder: &Path, name: &str) -> Result<String, String> {
    let exe = ready(folder)?;
    let n = existing(&exe, folder, name)?;
    if current_branch(&exe, folder).as_deref() == Some(n.as_str()) {
        return Err(crate::tr!(
            "지금 쓰는 브랜치는 지울 수 없어요. 다른 브랜치로 옮긴 뒤 지워 주세요."
        )
        .into());
    }
    if !ok(&exe, folder, &["branch", "-q", "-D", &n]) {
        return Err(crate::tr!("브랜치를 지우지 못했어요.").into());
    }
    Ok(crate::tr!("'{n}' 브랜치를 지웠어요.", n))
}

#[cfg(test)]
mod tests {
    use super::super::summary;
    use super::*;

    fn temp(name: &str) -> PathBuf {
        // 이 저장소 안에서 만들면 상위 저장소를 찾으므로 저장소 밖에 만든다
        let d = std::env::temp_dir().join(format!("calcifer-save-{name}-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        d.canonicalize().unwrap()
    }

    fn write(d: &Path, f: &str, t: &str) {
        std::fs::write(d.join(f), t).unwrap();
    }

    #[test]
    fn names_and_messages_are_tidied() {
        assert_eq!(tidy_name("새 메뉴 시험").unwrap(), "새-메뉴-시험");
        assert_eq!(tidy_name("try_1/색").unwrap(), "try_1/색");
        for bad in [
            "",
            "-x",
            ".x",
            "a..b",
            "a/",
            "x.lock",
            "HEAD",
            "a;rm",
            "a~1",
            "a:b",
            &"가".repeat(41),
        ] {
            assert!(tidy_name(bad).is_err(), "{bad}");
        }
        assert_eq!(tidy_message("  메뉴\n가격 고침 ", 2), "메뉴 가격 고침");
        assert_eq!(tidy_message("", 3), "파일 3개 바꿈");
        assert_eq!(
            tidy_message(&"가".repeat(300), 1).chars().count(),
            MESSAGE_LIMIT
        );
    }

    #[test]
    fn start_record_restore_and_try() {
        if git_exe().is_none() {
            return;
        }
        let d = temp("flow");
        write(&d, "메뉴.txt", "라테\n");
        write(&d, ".env", "KEY=비밀\n");
        let said = start(&d).unwrap();
        assert!(said.contains("첫 기록"), "{said}");
        assert!(start(&d).is_err(), "두 번 시작하지 않는다");
        let s = summary(&d);
        assert_eq!(s.branch.as_deref(), Some("main"));
        assert_eq!(s.commits.len(), 1);
        assert!(
            s.changed.is_empty(),
            ".env 는 빼고 나머지는 모두 첫 기록에 들어간다: {:?}",
            s.changed
        );
        let tracked = git_text(&git_exe().unwrap(), &d, &["ls-files"]).unwrap();
        assert!(!tracked.contains(".env"), "{tracked}");

        assert!(record(&d, "").is_err(), "바뀐 것이 없으면 남기지 않는다");
        write(&d, "메뉴.txt", "라테\n모카\n");
        write(&d, "새.txt", "x");
        record(&d, "모카 더하기").unwrap();
        let s = summary(&d);
        assert_eq!(s.commits[0].subject, "모카 더하기");
        let first = s.commits[1].hash.clone();

        // 돌아가기: 미리보기 → 기록에 안 남긴 변경이 있으면 막음 → 돌아가면 새 기록이 생기고 파일이 그때로
        let pre = restore_preview(&d, &first).unwrap();
        assert!(
            pre.iter()
                .any(|c| c.path == "새.txt" && c.kind == "deleted"),
            "{pre:?}"
        );
        write(&d, "임시.txt", "y");
        assert_eq!(restore(&d, &first).unwrap_err(), dirty());
        std::fs::remove_file(d.join("임시.txt")).unwrap();
        restore(&d, &first).unwrap();
        assert_eq!(
            std::fs::read_to_string(d.join("메뉴.txt")).unwrap(),
            "라테\n"
        );
        assert!(!d.join("새.txt").exists());
        let s = summary(&d);
        assert_eq!(s.commits.len(), 3, "지난 기록은 지우지 않는다");
        assert!(s.commits[0].subject.starts_with("돌아가기: "));
        assert!(restore(&d, &first).is_err(), "같은 상태면 돌아갈 것이 없다");

        // 시도 갈래: 만들기 → 기록 → 원래 갈래로 → 합치기 → 지우기
        new_try(&d, "새 메뉴").unwrap();
        write(&d, "메뉴.txt", "라테\n녹차\n");
        record(&d, "녹차").unwrap();
        let s = summary(&d);
        assert_eq!(s.branch.as_deref(), Some("새-메뉴"));
        assert!(s.branches.iter().any(|b| b.name == "main" && !b.current));
        switch(&d, "main").unwrap();
        assert_eq!(
            std::fs::read_to_string(d.join("메뉴.txt")).unwrap(),
            "라테\n"
        );
        let s = summary(&d);
        assert_eq!(
            s.branches
                .iter()
                .find(|b| b.name == "새-메뉴")
                .unwrap()
                .only,
            1
        );
        assert!(drop(&d, "main").is_err(), "지금 갈래는 못 지운다");
        merge(&d, "새-메뉴").unwrap();
        assert_eq!(
            std::fs::read_to_string(d.join("메뉴.txt")).unwrap(),
            "라테\n녹차\n"
        );
        assert!(
            merge(&d, "새-메뉴").is_err(),
            "합칠 것이 없으면 하지 않는다"
        );
        drop(&d, "새-메뉴").unwrap();
        assert!(switch(&d, "없는갈래").is_err());
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn ignored_files_are_never_overwritten_and_tool_branches_work() {
        if git_exe().is_none() {
            return;
        }
        let d = temp("ignored");
        // .gitignore 가 이미 있어도 .env 는 빠진다
        write(&d, ".gitignore", "dist/\n");
        write(&d, ".env", "KEY=첫\n");
        write(&d, "a.txt", "1\n");
        start(&d).unwrap();
        let exe = git_exe().unwrap();
        assert!(!git_text(&exe, &d, &["ls-files"]).unwrap().contains(".env"));
        // 'cache' 가 파일이던 기록으로 돌아가면 지금 무시된 cache/ 폴더가 지워진다 → 막는다
        write(&d, "cache", "파일");
        record(&d, "cache 파일").unwrap();
        let with_file = summary(&d).commits[0].hash.clone();
        std::fs::remove_file(d.join("cache")).unwrap();
        write(&d, ".gitignore", "dist/\ncache/\n");
        record(&d, "cache 를 폴더로").unwrap();
        std::fs::create_dir_all(d.join("cache")).unwrap();
        write(&d.join("cache"), "data.db", "소중함");
        let err = restore(&d, &with_file).unwrap_err();
        assert!(err.contains("cache"), "{err}");
        assert!(d.join("cache/data.db").exists());
        // 도구가 만든 '.' 이 든 긴 갈래도 옮기고 지울 수 있다
        let long = format!("release-1.2/{}", "x".repeat(50));
        assert!(git_text(&exe, &d, &["branch", &long]).is_some());
        switch(&d, &long).unwrap();
        switch(&d, "main").unwrap();
        drop(&d, &long).unwrap();
        assert!(tidy_name("v1.2").is_ok());
        assert_eq!(
            fold("Cache/한글"),
            fold("cache/\u{1112}\u{1161}\u{11ab}\u{1100}\u{1173}\u{11af}"),
            "대소문자·자모 조합이 달라도 같은 경로"
        );
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn foreign_git_dirs_are_refused() {
        if git_exe().is_none() {
            return;
        }
        let victim = temp("victim");
        write(&victim, "a.txt", "1\n");
        start(&victim).unwrap();
        let before = summary(&victim).commits.len();
        // .git 파일이 폴더 밖 저장소를 가리키면 기록을 남기지 않는다
        let evil = temp("evil");
        write(
            &evil,
            ".git",
            &format!("gitdir: {}\n", victim.join(".git").display()),
        );
        write(&evil, "p.txt", "x");
        assert!(record(&evil, "남의 저장소에").is_err());
        // 폴더 안에 가짜 작업 폴더 정보를 만들고 commondir 로 남의 저장소를 가리켜도 막는다
        let fake = evil.join("fake");
        std::fs::create_dir_all(&fake).unwrap();
        write(
            &fake,
            "commondir",
            &format!("{}\n", victim.join(".git").display()),
        );
        write(&fake, "HEAD", "ref: refs/heads/main\n");
        write(
            &fake,
            "gitdir",
            &format!("{}\n", evil.join(".git").display()),
        );
        write(&evil, ".git", &format!("gitdir: {}\n", fake.display()));
        assert!(record(&evil, "가짜 작업 폴더로").is_err());
        // 진짜 연결된 작업 폴더는 쓸 수 있다
        let linked = victim.with_extension("linked");
        let exe = git_exe().unwrap();
        assert!(
            git_text(
                &exe,
                &victim,
                &[
                    "worktree",
                    "add",
                    "-q",
                    "-b",
                    "곁",
                    linked.to_str().unwrap()
                ]
            )
            .is_some()
        );
        write(&linked, "b.txt", "2\n");
        record(&linked, "곁에서").unwrap();
        std::fs::remove_dir_all(&linked).ok();
        assert_eq!(summary(&victim).commits.len(), before);
        // 가리키는 곳이 없는 .git 링크는 따라가지 않는다
        #[cfg(unix)]
        {
            let lonely = temp("lonely");
            let outside = lonely.with_extension("outside");
            std::os::unix::fs::symlink(&outside, lonely.join(".git")).unwrap();
            assert!(start(&lonely).is_err());
            assert!(!outside.exists());
            std::fs::remove_dir_all(&lonely).ok();
        }
        std::fs::remove_dir_all(&victim).ok();
        std::fs::remove_dir_all(&evil).ok();
    }

    #[test]
    fn conflicting_merge_is_abandoned() {
        if git_exe().is_none() {
            return;
        }
        let d = temp("conflict");
        write(&d, "a.txt", "1\n");
        start(&d).unwrap();
        new_try(&d, "b").unwrap();
        write(&d, "a.txt", "2\n");
        record(&d, "둘").unwrap();
        switch(&d, "main").unwrap();
        write(&d, "a.txt", "3\n");
        record(&d, "셋").unwrap();
        let err = merge(&d, "b").unwrap_err();
        assert!(err.contains("합치지 못했어요"), "{err}");
        assert_eq!(
            std::fs::read_to_string(d.join("a.txt")).unwrap(),
            "3\n",
            "원래대로 둔다"
        );
        assert!(summary(&d).changed.is_empty());
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn hooks_do_not_run_and_parent_repo_is_refused() {
        if git_exe().is_none() {
            return;
        }
        let d = temp("hooks");
        write(&d, "a.txt", "1\n");
        start(&d).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let hook = d.join(".git/hooks/pre-commit");
            std::fs::write(&hook, "#!/bin/sh\ntouch ran.txt\nexit 1\n").unwrap();
            std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
            write(&d, "a.txt", "2\n");
            record(&d, "훅 시험").unwrap();
            assert!(!d.join("ran.txt").exists(), "남의 폴더 훅은 돌지 않는다");
        }
        std::fs::create_dir_all(d.join("sub")).unwrap();
        write(&d.join("sub"), "b.txt", "x");
        assert_eq!(record(&d.join("sub"), "").unwrap_err(), not_top());
        std::fs::remove_dir_all(&d).ok();
    }
}
