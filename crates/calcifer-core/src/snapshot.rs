//! 변경 전 폴더 사본: 보관(`take`) → 비교(`Snapshot::diff`) → 되돌리기(`Snapshot::restore`). 1.x `snapshot.py` 를 옮겼다.
//! 화면과 AI 를 모른다(설계서 S1).
//!
//! - 사본은 앱 데이터 폴더(`<기록 폴더>/snapshots/<id>/`) 아래에 두고, 사용자 폴더에는 아무것도 만들지 않는다.
//! - `<id>/files/` 에 사본을, `<id>/manifest.json` 에 경로 → `[sha256, 크기, 수정 시각(ns)]` 을 둔다.
//!   예전 사본은 경로 → sha256 문자열이라 둘 다 읽는다(1.x 와 같은 모양이라 서로 읽을 수 있다).
//! - 되돌릴 때 AI 가 새로 만든 파일은 지우지 않고 사본 폴더의 `undone/<시각>/` 으로 옮긴다.
//! - 파일 하나의 전후 줄 비교는 `compare`(이슈 206).

mod compare;
pub use compare::{FileDiff, Line};

use crate::spot::{Kind, Root, Spot};
use serde::Serialize;
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fmt;
use std::fs;
use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};
use std::time::UNIX_EPOCH;

/// 사본·비교·되돌리기에서 빼는 폴더. 크고 다시 만들 수 있거나(의존성) 따로 기록을 가진 것(.git).
/// build·dist 같은 이름은 비개발자 문서 폴더에도 흔해서 빼지 않는다.
pub const SKIP_DIRS: &[&str] = &[
    ".git",
    ".hg",
    ".svn",
    "node_modules",
    ".venv",
    "venv",
    "__pycache__",
    ".idea",
    ".gradle",
    // 함께 쓰는 폴더의 팀원 파일·잠금(이슈 248): 되돌릴 때 다른 사람의 파일을 옛것으로 덮지 않게
    crate::team::DIR,
];
/// 사본·비교에서 빼는 파일(운영체제가 알아서 만드는 것).
pub const SKIP_FILES: &[&str] = &[".DS_Store", "Thumbs.db"];
/// 이보다 큰 폴더는 사본을 만들지 않는다(200MB).
pub const MAX_BYTES: u64 = 200 * 1024 * 1024;
/// 파일이 이보다 많은 폴더는 사본을 만들지 않는다.
pub const MAX_FILES: usize = 5000;

/// 사본을 만들지 못한 까닭. `Display` 는 확인 창에 그대로 보일 글이다.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SnapError {
    /// 폴더가 한도보다 커서 사본을 만들지 않았다. 안의 글은 "파일이 5,001개예요" 꼴.
    TooBig(String),
    /// 사본을 뜨는 중에 중지했다. 만들던 사본은 지웠다.
    Cancelled,
    /// 읽기·쓰기에 실패했다. 만들던 사본은 지웠다.
    Io(String),
}

impl fmt::Display for SnapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SnapError::TooBig(why) => f.write_str(&crate::tr!(
                "{why}. 너무 커서 이번 변경은 되돌릴 수 없어요.",
                why = why
            )),
            SnapError::Cancelled => f.write_str(crate::tr!("사본을 뜨는 중에 멈췄어요.")),
            SnapError::Io(why) => f.write_str(&crate::tr!(
                "변경 전 사본을 만들지 못해 이번 변경은 되돌릴 수 없어요. ({why})",
                why = why
            )),
        }
    }
}

impl std::error::Error for SnapError {}

impl From<io::Error> for SnapError {
    fn from(e: io::Error) -> Self {
        SnapError::Io(e.to_string())
    }
}

/// 비교 대상 파일의 상대 경로(`/` 로 이음, 정렬). 제외 폴더 안과 링크는 보지 않는다.
/// 폴더를 읽지 못하면 빈 목록. 사본·비교는 읽기 실패를 오류로 돌려받는 `walk` 를 쓴다.
pub fn files(folder: &Path) -> Vec<String> {
    walk(folder).map(|w| w.0).unwrap_or_default()
}

/// `files` 와 같지만 읽지 못한 폴더가 있으면 오류. UTF-8 이 아닌 이름은 manifest(JSON)에 담을 수 없어 뺀다.
/// 훑는 사이 사라진 파일·폴더(다른 앱의 임시 파일 등)는 빼고, 뺀 것이 있었는지를 함께 돌려준다(이슈 303).
fn walk(folder: &Path) -> io::Result<(Vec<String>, bool)> {
    let mut missed = false;
    let mut found = Vec::new();
    let mut stack = vec![(folder.to_path_buf(), String::new())];
    while let Some((here, prefix)) = stack.pop() {
        let entries = match fs::read_dir(&here) {
            Err(e) if e.kind() == io::ErrorKind::NotFound && !prefix.is_empty() => {
                missed = true;
                continue;
            }
            r => r?,
        };
        for entry in entries {
            let entry = entry?;
            let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            // 링크를 따라가지 않는다
            let kind = match entry.file_type() {
                Err(e) if e.kind() == io::ErrorKind::NotFound => {
                    missed = true;
                    continue;
                }
                r => r?,
            };
            if kind.is_symlink() {
                continue;
            }
            let rel = if prefix.is_empty() {
                name.clone()
            } else {
                format!("{prefix}/{name}")
            };
            if kind.is_dir() {
                if !SKIP_DIRS.contains(&name.as_str()) {
                    stack.push((entry.path(), rel));
                }
            } else if kind.is_file() && !SKIP_FILES.contains(&name.as_str()) {
                found.push(rel);
            }
        }
    }
    found.sort();
    Ok((found, missed))
}

/// 그사이 사라졌는지. 읽기 오류가 사라진 탓인지 다른 문제(권한·디스크)인지 가른다
fn vanished(path: &Path) -> bool {
    fs::symlink_metadata(path).is_err_and(|e| e.kind() == io::ErrorKind::NotFound)
}

/// 파일 내용의 sha256(16진수).
fn digest(path: &Path) -> io::Result<String> {
    let mut file = fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

/// 수정 시각(1970 기준 나노초). 1.x `st_mtime_ns` 와 같은 값.
fn mtime_ns(meta: &fs::Metadata) -> io::Result<i64> {
    let time = meta.modified()?;
    Ok(match time.duration_since(UNIX_EPOCH) {
        Ok(d) => i64::try_from(d.as_nanos()).unwrap_or(i64::MAX),
        Err(e) => -i64::try_from(e.duration().as_nanos()).unwrap_or(i64::MAX),
    })
}

/// 빈 폴더만 안쪽부터 지운다. 파일이 하나라도 남으면 거짓.
fn clear_empty(dir: &Path) -> bool {
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            if entry.file_type().is_ok_and(|t| t.is_dir()) {
                clear_empty(&entry.path());
            }
        }
    }
    match fs::remove_dir(dir) {
        Ok(()) => true,
        Err(e) => e.kind() == io::ErrorKind::NotFound,
    }
}

/// 되돌리기가 폴더에 한 일 하나. 실패하면 거꾸로 풀어 되돌리기 전으로 돌린다(이슈 420).
enum Step {
    /// `from` 을 `to`(undone) 로 옮겼다
    Moved {
        from: PathBuf,
        to: PathBuf,
    },
    /// 사본을 복사해 넣었다(쓰다 만 것 포함)
    Copied(PathBuf),
    MadeDir(PathBuf),
    RemovedDir(PathBuf, fs::Permissions),
}

/// 한 일을 뒤에서부터 푼다. 하나가 안 풀려도 나머지는 계속 풀고, 못 푼 것이 있으면 거짓.
fn roll_back(steps: Vec<Step>, root: &Root, place: &Root) -> bool {
    let at = |path: &Path| Spot::new(root, path);
    let mut clean = true;
    for step in steps.into_iter().rev() {
        let done = match step {
            Step::Moved { from, to } => {
                Spot::new(place, &to).and_then(|to| to.move_to(&at(&from)?))
            }
            Step::Copied(path) => match at(&path).and_then(|p| p.remove_file()) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            },
            Step::MadeDir(path) => at(&path).and_then(|p| p.remove_dir()),
            Step::RemovedDir(path, mode) => at(&path).and_then(|p| {
                p.create_dir()?;
                p.set_mode(&mode)
            }),
        };
        clean &= done.is_ok();
    }
    clean
}

/// `.`·`..` 를 글자로 정리한 절대 경로.
fn lexical(path: &Path) -> PathBuf {
    let abs = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map(|d| d.join(path))
            .unwrap_or_else(|_| path.to_path_buf())
    };
    let mut out = PathBuf::new();
    for part in abs.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}

/// 1.x `Path.resolve()`(strict 아님): 있는 앞부분까지는 링크를 풀고, 없는 뒷부분은 글자 그대로 붙인다.
pub(crate) fn resolve(path: &Path) -> PathBuf {
    let abs = lexical(path);
    let mut rest = Vec::new();
    let mut here = abs.as_path();
    loop {
        if let Ok(real) = here.canonicalize() {
            let mut out = real;
            for part in rest.iter().rev() {
                out.push(part);
            }
            return out;
        }
        match (here.parent(), here.file_name()) {
            (Some(parent), Some(name)) => {
                rest.push(name.to_os_string());
                here = parent;
            }
            _ => return abs,
        }
    }
}

/// 사본과 지금 폴더의 차이. 변경 요약 카드·파일 패널에 보낸다.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Changes {
    pub added: Vec<String>,
    pub modified: Vec<String>,
    pub removed: Vec<String>,
}

impl Changes {
    pub fn is_empty(&self) -> bool {
        self.added.is_empty() && self.modified.is_empty() && self.removed.is_empty()
    }

    fn total(&self) -> usize {
        self.added.len() + self.modified.len() + self.removed.len()
    }

    /// 변경 요약 카드에 보일 글. 첫 줄은 개수, 그 아래 12줄까지 파일 이름.
    pub fn summary(&self) -> String {
        /// 개수를 받아 문장 조각을 만드는 함수
        type Phrase = fn(usize) -> String;
        if self.is_empty() {
            return crate::tr!("바뀐 파일이 없어요.").into();
        }
        // 문장 조각(이어 붙이는 꼴·끝맺는 꼴)을 개수까지 한 문장으로 만든다
        let kinds: [(usize, Phrase, Phrase); 3] = [
            (
                self.added.len(),
                |n: usize| crate::tr!("{n}개를 만들고", n),
                |n: usize| crate::tr!("{n}개를 만들었어요.", n),
            ),
            (
                self.modified.len(),
                |n: usize| crate::tr!("{n}개를 수정하고", n),
                |n: usize| crate::tr!("{n}개를 수정했어요.", n),
            ),
            (
                self.removed.len(),
                |n: usize| crate::tr!("{n}개를 지우고", n),
                |n: usize| crate::tr!("{n}개를 지웠어요.", n),
            ),
        ];
        let parts: Vec<(String, String)> = kinds
            .into_iter()
            .filter(|(n, _, _)| *n > 0)
            .map(|(n, link, end)| (link(n), end(n)))
            .collect();
        let last = parts.len() - 1;
        let head = parts
            .iter()
            .enumerate()
            .map(|(i, (link, end))| if i == last { end.clone() } else { link.clone() })
            .collect::<Vec<_>>()
            .join(", ");
        let lines: Vec<String> = self
            .added
            .iter()
            .map(|p| crate::tr!("새 파일  {p}", p))
            .chain(
                self.modified
                    .iter()
                    .map(|p| crate::tr!("바뀐 파일  {p}", p)),
            )
            .chain(self.removed.iter().map(|p| crate::tr!("지운 파일  {p}", p)))
            .collect();
        let more = if lines.len() > 12 {
            let n = lines.len() - 12;
            crate::tr!("\n외 {n}개", n)
        } else {
            String::new()
        };
        let shown = lines
            .iter()
            .take(12)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n");
        crate::tr!("파일 {head}\n{shown}{more}", head, shown, more)
    }
}

/// manifest 한 줄. 새 모양은 `[해시, 크기, 수정 시각]`, 옛 모양은 해시 문자열.
#[derive(Debug)]
struct Entry {
    hash: Option<String>,
    stamp: Option<(u64, i64)>,
}

impl Entry {
    fn read(value: &Value) -> Entry {
        match value {
            Value::String(h) => Entry {
                hash: Some(h.clone()),
                stamp: None,
            },
            Value::Array(items) => {
                let hash = items.first().and_then(Value::as_str).map(str::to_owned);
                let size = items.get(1).and_then(Value::as_u64);
                let mtime = items.get(2).and_then(Value::as_i64);
                Entry {
                    hash,
                    stamp: size.zip(mtime),
                }
            }
            _ => Entry {
                hash: None,
                stamp: None,
            },
        }
    }
}

/// 폴더 하나의 변경 전 사본. `folder` 는 실제 경로다(대화가 처음 정한 것, 이슈 502). `place` 아래에 `files/`(사본)와 `manifest.json` 을 둔다.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub folder: PathBuf,
    pub place: PathBuf,
}

impl Snapshot {
    pub fn new(folder: impl Into<PathBuf>, place: impl Into<PathBuf>) -> Self {
        Snapshot {
            folder: folder.into(),
            place: place.into(),
        }
    }

    pub fn exists(&self) -> bool {
        self.place.join("manifest.json").is_file()
    }

    /// manifest 를 적힌 순서대로 읽는다(지운 파일 목록의 순서가 1.x 와 같게).
    fn manifest(&self) -> io::Result<Vec<(String, Entry)>> {
        let text = fs::read_to_string(self.place.join("manifest.json"))?;
        let map: Map<String, Value> = serde_json::from_str(&text)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        Ok(map
            .iter()
            .map(|(k, v)| (k.clone(), Entry::read(v)))
            .collect())
    }

    /// 사본에 든 파일 경로(되돌리기로 살릴 수 있는 것). 지우기 전에 확인하는 데 쓴다(이슈 140)
    pub fn known(&self) -> io::Result<HashSet<String>> {
        Ok(self.manifest()?.into_iter().map(|(k, _)| k).collect())
    }

    /// 사본 때와 지금 폴더를 비교한다.
    pub fn diff(&self) -> io::Result<Changes> {
        let before = self.manifest()?;
        Root::open(&self.folder)?; // 다른 곳을 가리키게 됐으면 견주지 않는다
        let (now, _) = walk(&self.folder)?;
        let known: std::collections::HashMap<&str, &Entry> =
            before.iter().map(|(k, v)| (k.as_str(), v)).collect();
        let mut changes = Changes::default();
        for path in &now {
            match known.get(path.as_str()) {
                None => changes.added.push(path.clone()),
                Some(entry) if self.changed(path, entry)? => changes.modified.push(path.clone()),
                Some(_) => {}
            }
        }
        let present: HashSet<&str> = now.iter().map(String::as_str).collect();
        changes.removed = before
            .iter()
            .filter(|(k, _)| !present.contains(k.as_str()))
            .map(|(k, _)| k.clone())
            .collect();
        Ok(changes)
    }

    /// 크기·수정 시각이 사본 때와 같으면 해시를 건너뛴다(큰 폴더에서 비교를 빠르게).
    fn changed(&self, rel: &str, entry: &Entry) -> io::Result<bool> {
        let path = self.folder.join(rel);
        let meta = fs::metadata(&path)?;
        if entry.stamp == Some((meta.len(), mtime_ns(&meta)?)) {
            return Ok(false);
        }
        Ok(match &entry.hash {
            Some(hash) => digest(&path)? != *hash,
            None => true,
        })
    }

    /// 폴더를 사본 시점으로 돌린다. 바꾼 파일 수를 돌려준다. `only`(상대 경로 모음)를 주면 그 파일만.
    ///
    /// 지금 상태는 지우거나 덮어쓰지 않는다. 새 파일·고친 파일의 지금 내용, 길을 막는 링크·폴더는
    /// 먼저 `undone/<시각>/` 으로 옮기고(되돌리기를 다시 되돌릴 수 있게), 그다음 사본을 복사한다.
    /// 쓰는 경로는 링크를 따라가지 않고 폴더 안인지 확인한다.
    /// 도중에 실패하면 한 일을 거꾸로 풀어 되돌리기 전 상태로 두고 오류를 돌려준다(이슈 420).
    /// 그동안은 옮긴 곳 옆에 표시([`REVERTING`])를 둔다. 도중에 앱이 꺼지면 다음에 켤 때 [`recover_all`] 이 푼다(이슈 495).
    pub fn restore(&self, only: Option<&[String]>) -> io::Result<usize> {
        // 끝날 때까지 처음 연 폴더에서만 일한다. 도중에 작업 폴더가 링크로 바뀌어도 폴더 밖을 건드리지 않는다(이슈 502)
        let root = Root::open(&self.folder)?;
        let mut changes = self.diff()?;
        if let Some(only) = only {
            let keep: HashSet<&str> = only.iter().map(String::as_str).collect();
            for group in [
                &mut changes.added,
                &mut changes.modified,
                &mut changes.removed,
            ] {
                group.retain(|p| keep.contains(p.as_str()));
            }
        }
        let undone = self.undone_place();
        let mark = undone.with_extension(REVERTING);
        fs::create_dir_all(self.place.join("undone"))?;
        let place = Root::trusted(&self.place)?;
        let temp = temp_name();
        fs::write(&mark, mark_text(&self.folder, &temp, true))?;
        let mut steps = Vec::new();
        let Err(e) = self.apply((&root, &place), &changes, &undone, &temp, &mut steps) else {
            // 표시를 못 지우면 비워서라도, 끝난 되돌리기를 다음에 켤 때 뒤집지 않게 한다
            if fs::remove_file(&mark).is_err() {
                let _ = fs::write(&mark, "");
            }
            return Ok(changes.total());
        };
        // 다 풀었으면 옮긴 곳에는 빈 폴더만 남는다. 파일이 남았으면 하나뿐인 내용일 수 있어 지우지 않고 알린다
        if roll_back(steps, &root, &place) && clear_empty(&undone) {
            let _ = fs::remove_file(&mark);
            return Err(e);
        }
        let _ = fs::rename(&mark, undone.with_extension(KEPT));
        let place = undone.display();
        Err(io::Error::other(crate::tr!(
            "{e}. 일부 파일은 제자리에 돌려놓지 못해 여기에 남겨 뒀어요: {place}",
            e,
            place
        )))
    }

    /// `restore` 의 본문. 폴더에 손댈 때마다 `steps` 에 적어, 실패하면 부르는 쪽이 푼다.
    fn apply(
        &self,
        (root, place): (&Root, &Root),
        changes: &Changes,
        undone: &Path,
        temp: &str,
        steps: &mut Vec<Step>,
    ) -> io::Result<()> {
        let real = self.folder.canonicalize()?;
        let stash = |path: &Path, steps: &mut Vec<Step>| -> io::Result<()> {
            let rel = path.strip_prefix(&self.folder).map_err(io::Error::other)?;
            let mut target = undone.join(rel);
            fs::create_dir_all(undone)?;
            // 상위 폴더는 권한까지 같게 만든다. 꺼진 뒤 폴더째 제자리로 돌아갈 수 있다
            let above: Vec<&Path> = rel.ancestors().skip(1).collect();
            for dir in above
                .into_iter()
                .rev()
                .filter(|d| !d.as_os_str().is_empty())
            {
                let made = undone.join(dir);
                if fs::symlink_metadata(&made).is_err() {
                    // 앞서 옮겨 둔 것이 밖을 가리키는 링크일 수 있다(이슈 500)
                    let made = Spot::new(place, &made)?;
                    made.create_dir()?;
                    #[cfg(unix)]
                    if let Ok(meta) = fs::metadata(self.folder.join(dir)) {
                        use std::os::unix::fs::PermissionsExt;
                        let mode = meta.permissions().mode() | 0o700;
                        let _ = made.set_mode(&fs::Permissions::from_mode(mode));
                    }
                }
            }
            // 안의 파일을 먼저 옮겨 같은 이름의 폴더가 이미 있으면 옆 이름을 쓴다
            let mut n = 2;
            while fs::symlink_metadata(&target).is_ok() {
                // 이름이 달라져 제자리를 모르니, 도중에 꺼지면 저절로 풀지 않고 남겨 두게 한다
                let mark = mark_text(&self.folder, temp, false);
                fs::write(undone.with_extension(REVERTING), mark)?;
                let mut name = path.file_name().unwrap_or_default().to_os_string();
                name.push(format!("-{n}"));
                target.set_file_name(name);
                n += 1;
            }
            Spot::new(root, path)?.move_to(&Spot::new(place, &target)?)?;
            steps.push(Step::Moved {
                from: path.to_path_buf(),
                to: target,
            });
            Ok(())
        };
        // rel 의 부모 폴더를 실제 폴더로 만들고, 그 길에 있는 링크·파일은 옮긴다
        let clear_way = |rel: &str, steps: &mut Vec<Step>| -> io::Result<PathBuf> {
            let outside = || io::Error::other(crate::tr!("폴더 밖 경로라 건너뛰어요: {rel}", rel));
            let parts: Vec<Component> = Path::new(rel).components().collect();
            if parts.is_empty() || parts.iter().any(|c| !matches!(c, Component::Normal(_))) {
                return Err(outside());
            }
            let mut here = self.folder.clone();
            for part in &parts[..parts.len() - 1] {
                here.push(part);
                let meta = fs::symlink_metadata(&here);
                if meta
                    .as_ref()
                    .is_ok_and(|m| m.file_type().is_symlink() || !m.is_dir())
                {
                    stash(&here, steps)?;
                }
                if !here.is_dir() {
                    Spot::new(root, &here)?.create_dir()?;
                    steps.push(Step::MadeDir(here.clone()));
                }
            }
            let target = self.folder.join(rel);
            if fs::symlink_metadata(&target).is_ok() {
                stash(&target, steps)?;
            }
            let parent = target.parent().map(resolve).ok_or_else(outside)?;
            if !parent.starts_with(&real) {
                return Err(outside());
            }
            Ok(target)
        };

        for rel in changes.added.iter().chain(&changes.modified) {
            let path = self.folder.join(rel);
            if fs::symlink_metadata(&path).is_ok_and(|m| !m.file_type().is_symlink()) {
                stash(&path, steps)?;
            }
        }
        // 새 파일을 옮기고 남은 빈 폴더 정리(파일이 폴더로 바뀐 경우 대비)
        for rel in &changes.added {
            let mut here = self.folder.join(rel).parent().map(Path::to_path_buf);
            while let Some(dir) = here {
                let real_dir = fs::symlink_metadata(&dir).is_ok_and(|m| m.is_dir());
                let empty = real_dir && fs::read_dir(&dir).is_ok_and(|mut d| d.next().is_none());
                if dir == self.folder || !empty {
                    break;
                }
                let mode = fs::metadata(&dir)?.permissions();
                Spot::new(root, &dir)?.remove_dir()?;
                steps.push(Step::RemovedDir(dir.clone(), mode));
                here = dir.parent().map(Path::to_path_buf);
            }
        }
        let temp = Spot::new(root, &self.folder.join(temp))?;
        for rel in changes.modified.iter().chain(&changes.removed) {
            let target = clear_way(rel, steps)?;
            steps.push(Step::Copied(target.clone())); // 쓰다 만 파일도 치우게 먼저 적는다
            let copy = self.place.join("files").join(rel);
            copy_whole(&Spot::trusted(&copy)?, &temp, &Spot::new(root, &target)?)?;
        }
        Ok(())
    }

    /// 이번 되돌리기에서 옮길 곳. 같은 초에 두 번 되돌려도 앞서 옮긴 것을 덮어쓰지 않게 이름을 바꾼다.
    fn undone_place(&self) -> PathBuf {
        let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
        let base = self.place.join("undone");
        let mut place = base.join(&stamp);
        let mut n = 2;
        while fs::symlink_metadata(&place).is_ok()
            || [REVERTING, KEPT]
                .iter()
                .any(|x| fs::symlink_metadata(place.with_extension(x)).is_ok())
        {
            place = base.join(format!("{stamp}-{n}"));
            n += 1;
        }
        place
    }

    /// 사본을 지운다. 실패해도 조용히 넘어간다. 되돌리다 만 사본은 남긴다.
    pub fn discard(&self) {
        let _ = remove_place(&self.place);
    }
}

/// 되돌리는 동안 `undone/<시각>.reverting` 으로 두는 표시(내용은 원래 폴더 경로). 앱을 켤 때 남아 있으면 되돌리다가
/// 꺼진 것이라 [`recover_all`] 이 한 번 푼다(이슈 495)
const REVERTING: &str = "reverting";
/// 제자리에 돌려놓지 못한 파일이 `undone/<시각>/` 에 있다는 표시. 저절로 옮기지도, 사본과 함께 지우지도 않는다.
/// 한 번 못 푼 것을 다시 풀면 그 뒤에 성공한 되돌리기를 뒤집을 수 있다
const KEPT: &str = "kept";

/// 표시 `ext` 가 붙은, 되돌리기가 옮긴 곳들
fn stashes(place: &Path, ext: &str) -> Vec<PathBuf> {
    let entries = fs::read_dir(place.join("undone"));
    let paths = entries.into_iter().flatten().flatten().map(|e| e.path());
    paths
        .filter(|p| p.extension().is_some_and(|x| x == ext))
        .map(|p| p.with_extension(""))
        .collect()
}

/// 표시의 내용: 원래 폴더, 폴더에 넣을 사본을 다 쓸 때까지 쓰는 임시 이름(꺼진 뒤 찾아 지우려고), 저절로 풀어도 되는지
fn mark_text(folder: &Path, temp: &str, auto: bool) -> String {
    serde_json::json!([folder.to_str(), temp, auto]).to_string()
}

/// 작업 폴더에 남이 미리 만들어 둔 링크를 따라 폴더 밖에 쓰지 않게, 짐작할 수 없는 이름을 쓴다
fn temp_name() -> String {
    format!(".calcifer-{}.tmp", uuid::Uuid::new_v4().simple())
}

/// 임시 이름에 다 쓴 뒤 이름을 바꿔 끼운다. 도중에 꺼져도 잘린 파일이 제자리에 남지 않는다
fn copy_whole(src: &Spot, temp: &Spot, to: &Spot) -> io::Result<()> {
    if temp.exists() {
        return Err(io::ErrorKind::AlreadyExists.into()); // 우리가 만든 것이 아니니 지우지도 않는다
    }
    let done = src.copy_file(temp).and_then(|()| temp.rename(to));
    done.or_else(|_| {
        // 원본의 잠금이 따라와 이름을 바꿀 수 없는 때(Finder '잠금')
        drop_temp(temp);
        src.copy_file(to)
    })
}

/// 되돌리다 남은 임시 파일을 치운다. 사본의 잠금이 따라왔을 수 있어 풀고 지운다
fn drop_temp(temp: &Spot) {
    let _ = temp.unlock();
    let _ = temp.remove_file();
}

/// 파일이 하나도 없는지. Finder·탐색기가 만드는 파일은 세지 않는다
fn hollow(dir: &Path) -> bool {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) => return e.kind() == io::ErrorKind::NotFound,
    };
    entries.into_iter().all(|e| {
        e.is_ok_and(|e| match e.file_type() {
            Ok(t) if t.is_dir() => hollow(&e.path()),
            Ok(_) => SKIP_FILES.contains(&&*e.file_name().to_string_lossy()),
            Err(_) => false,
        })
    })
}

fn remove_place(place: &Path) -> io::Result<()> {
    let busy = !stashes(place, REVERTING).is_empty();
    if busy || stashes(place, KEPT).iter().any(|s| !hollow(s)) {
        return Err(io::ErrorKind::ResourceBusy.into());
    }
    crate::paths::remove_tree(place)
}

/// 앱을 켤 때 한 번: `base` 아래 사본 가운데 도중에 꺼진 되돌리기를 풀어 옮겨 둔 파일을 제자리에 돌려놓는다(이슈 495).
/// 제자리에 두지 못한 파일이 남은 폴더들을 돌려준다.
pub fn recover_all(base: &Path) -> Vec<PathBuf> {
    let places = fs::read_dir(base).into_iter().flatten().flatten();
    let mut left = vec![];
    for place in places.map(|e| e.path()) {
        for stash in stashes(&place, REVERTING) {
            let mark = stash.with_extension(REVERTING);
            let text = fs::read_to_string(&mark).unwrap_or_default();
            if let Ok((folder, temp, auto)) = serde_json::from_str::<(PathBuf, String, bool)>(&text)
                && let Ok(root) = Root::open(&folder)
            {
                if temp.starts_with(".calcifer-")
                    && !temp.contains(['/', '\\'])
                    && let Ok(temp) = Spot::new(&root, &folder.join(temp))
                {
                    drop_temp(&temp);
                }
                // 옮긴 파일이 없으면 옮겨 둔 폴더도 없다
                if auto && let Ok(held) = Root::trusted(&stash) {
                    put_back(&held, &root, &place.join("files"), Path::new(""));
                }
            }
            let _ = fs::rename(&mark, stash.with_extension(KEPT));
        }
        for stash in stashes(&place, KEPT) {
            if hollow(&stash) {
                let _ = fs::remove_file(stash.with_extension(KEPT));
            } else {
                left.push(stash);
            }
        }
    }
    left
}

/// 옮겨 둔 `stash/rel` 을 `folder/rel` 자리로. 그 자리에 있는 것이 되돌리기가 넣은 사본(`files/rel`)일 때만 치우고,
/// 아니면 그대로 둔다. 링크는 따라가지 않는다
fn put_back(stash: &Root, root: &Root, files: &Path, rel: &Path) {
    let (from, to) = (stash.path().join(rel), root.path().join(rel));
    let Ok(a) = fs::symlink_metadata(&from) else {
        return;
    };
    let back = |clear: bool| -> io::Result<()> {
        let spot = Spot::new(root, &to)?;
        if clear {
            if digest(&to)? != digest(&files.join(rel))? {
                return Ok(());
            }
            spot.remove_file()?;
        }
        Spot::new(stash, &from)?.move_to(&spot)
    };
    match fs::symlink_metadata(&to) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            let _ = back(false);
        }
        Ok(b) if a.is_dir() && b.is_dir() => {
            for e in fs::read_dir(&from).into_iter().flatten().flatten() {
                put_back(stash, root, files, &rel.join(e.file_name()));
            }
        }
        Ok(b) if b.is_file() => {
            let _ = back(true);
        }
        _ => {}
    }
}

/// `base` 아래 사본 중 `keep`(사본 폴더 경로들)에 없는 것을 지운다. 앱을 켤 때 남은 사본을 정리한다. 지운 수.
pub fn prune(base: &Path, keep: &[PathBuf]) -> usize {
    let Ok(entries) = fs::read_dir(base) else {
        return 0;
    };
    let keep: HashSet<PathBuf> = keep.iter().map(|k| resolve(k)).collect();
    let mut gone = 0;
    for entry in entries.flatten() {
        let place = entry.path();
        if place.is_dir() && !keep.contains(&resolve(&place)) && remove_place(&place).is_ok() {
            gone += 1;
        }
    }
    gone
}

/// 두 폴더가 같거나 한쪽이 다른 쪽 안에 있으면 참. 한쪽의 변경이 다른 쪽 사본을 낡게 만든다.
pub fn same_place(a: &Path, b: &Path) -> bool {
    let (a, b) = (resolve(a), resolve(b));
    a.starts_with(&b) || b.starts_with(&a)
}

/// 1,234 꼴로 세 자리마다 쉼표.
fn commas(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

/// `folder` 의 사본을 `base/<새 id>/` 에 만든다. 한도를 넘으면 `TooBig`, 중간에 `cancelled()` 가 참이면
/// `Cancelled`. 둘 다(그리고 읽기·쓰기 실패도) 아무것도 남기지 않는다.
pub fn take(
    folder: &Path,
    base: &Path,
    cancelled: &dyn Fn() -> bool,
) -> Result<Snapshot, SnapError> {
    take_within(folder, base, cancelled, MAX_FILES, MAX_BYTES, None)
}

/// `take` 와 같되, 앞 사본(`prev`)에서 크기·수정 시각이 같은 파일은 복사하지 않고 하드 링크로 나눠 쓴다(이슈 210).
/// 사본 파일은 만든 뒤 고치지 않고(되돌리기는 사본에서 폴더로 복사한다) 지울 때 폴더째 지우므로 나눠 써도 안전하다.
/// 링크를 못 만드는 곳(다른 디스크·링크 없는 파일 시스템)이면 그 파일만 복사한다.
pub fn take_after(
    folder: &Path,
    base: &Path,
    cancelled: &dyn Fn() -> bool,
    prev: Option<&Snapshot>,
) -> Result<Snapshot, SnapError> {
    take_within(folder, base, cancelled, MAX_FILES, MAX_BYTES, prev)
}

/// 사본을 뜨는 사이 사라진 파일이 있을 때 다시 훑는 횟수
const ROUNDS: u32 = 4;

fn take_within(
    folder: &Path,
    base: &Path,
    cancelled: &dyn Fn() -> bool,
    max_files: usize,
    max_bytes: u64,
    prev: Option<&Snapshot>,
) -> Result<Snapshot, SnapError> {
    let root = Root::open(folder)?;
    // 앞 사본의 경로 → (sha256, 크기·시각). 읽지 못하면 모두 복사한다
    let before: std::collections::HashMap<String, (String, (u64, i64))> = prev
        .and_then(|s| s.manifest().ok())
        .unwrap_or_default()
        .into_iter()
        .filter_map(|(k, e)| Some((k, (e.hash?, e.stamp?))))
        .collect();
    let small_enough = |names: &[String]| -> Result<(), SnapError> {
        if names.len() > max_files {
            return Err(SnapError::TooBig({
                let n = commas(names.len() as u64);
                crate::tr!("파일이 {n}개예요", n)
            }));
        }
        let mut size = 0u64;
        for p in names {
            size += match fs::metadata(folder.join(p)) {
                Ok(m) => m.len(),
                Err(_) if vanished(&folder.join(p)) => 0,
                Err(e) => return Err(e.into()),
            };
        }
        if size > max_bytes {
            return Err(SnapError::TooBig({
                let n = commas(size / (1024 * 1024));
                crate::tr!("폴더가 {n}MB예요", n)
            }));
        }
        Ok(())
    };
    let (mut names, mut missed) = walk(folder)?;
    small_enough(&names)?;
    let snap = Snapshot::new(folder, base.join(uuid::Uuid::new_v4().simple().to_string()));
    let result = (|| -> Result<(), SnapError> {
        fs::create_dir_all(&snap.place)?; // 빈 폴더여도 manifest 를 쓸 자리가 있어야 한다
        let mut manifest = Map::new();
        let mut rounds = 0;
        loop {
            for p in names
                .iter()
                .filter(|p| !manifest.contains_key(*p))
                .cloned()
                .collect::<Vec<_>>()
            {
                let p = &p;
                if cancelled() {
                    return Err(SnapError::Cancelled);
                }
                let source = folder.join(p);
                let target = snap.place.join("files").join(p);
                if let Some(parent) = target.parent() {
                    fs::create_dir_all(parent)?;
                }
                // 사본 파일은 만든 뒤 고치지 않는다. 대소문자만 다른 두 이름이 한 자리로 겹치면(폴더는 가리고 사본 자리는 가리지 않을 때)
                // 이미 있는 자리가 앞 사본과 하드 링크일 수 있으니, 덮어쓰지 않고 링크를 끊은 뒤 새로 만든다(#211 보안 리뷰).
                if fs::symlink_metadata(&target).is_ok() {
                    fs::remove_file(&target)?;
                }
                let meta = match fs::metadata(&source) {
                    Err(_) if vanished(&source) => {
                        missed = true;
                        continue;
                    }
                    r => r?,
                };
                let stamp = (meta.len(), mtime_ns(&meta)?);
                let linked = match (prev, before.get(p)) {
                    (Some(old), Some((hash, was))) if *was == stamp => {
                        fs::hard_link(old.place.join("files").join(p), &target)
                            .is_ok()
                            .then(|| hash.clone())
                    }
                    _ => None,
                };
                let hash = match linked {
                    Some(h) => h,
                    None => {
                        // 훑은 뒤 링크로 바뀌었으면 따라가지 않고 다시 훑는다: 폴더 밖 내용이 사본에 들어온다(이슈 500)
                        let spot = Spot::new(&root, &source);
                        let copied = spot.as_ref().map_err(|e| e.kind().into());
                        let copied = copied.and_then(|s| s.copy_file(&Spot::trusted(&target)?));
                        if let Err(e) = copied {
                            let there = spot.is_ok_and(|s| s.kind().is_ok_and(|k| k == Kind::File));
                            if !there {
                                // 복사하다 사라졌다: 반쯤 쓴 사본을 남기지 않는다
                                let _ = fs::remove_file(&target);
                                missed = true;
                                continue;
                            }
                            return Err(e.into());
                        }
                        digest(&target)?
                    }
                };
                manifest.insert(p.clone(), serde_json::json!([hash, stamp.0, stamp.1]));
            }
            // 빠진 것이 있으면 다시 훑는다. '지우고 다시 쓰기'로 저장 중이었거나 폴더 이름이 바뀐 것이면 돌아와 있다.
            // 빠진 채로 두면 되돌릴 때 AI 가 만든 새 파일로 보고 폴더에서 빼낸다(이슈 303 리뷰)
            if !missed {
                break;
            }
            (names, missed) = walk(folder)?;
            if !missed && names.iter().all(|p| manifest.contains_key(p)) {
                break;
            }
            rounds += 1;
            if rounds == ROUNDS {
                return Err(SnapError::Io(
                    crate::tr!("폴더 안의 파일이 계속 바뀌고 있어요").into(),
                ));
            }
            small_enough(&names)?;
        }
        let text = serde_json::to_string(&manifest).map_err(|e| SnapError::Io(e.to_string()))?;
        crate::store::write_atomic(&snap.place.join("manifest.json"), &text, false)?;
        Ok(())
    })();
    match result {
        Ok(()) => Ok(snap),
        Err(e) => {
            snap.discard();
            Err(e)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    /// 시험마다 따로 쓰는 임시 폴더. 끝나면(실패해도) 지운다.
    struct Temp(PathBuf);

    /// 이슈 303: 사본을 뜨는 사이 파일이 사라져도 나머지로 사본을 만든다
    #[test]
    fn a_file_vanishing_midway_is_skipped() {
        let tmp = Temp::new("vanish");
        let folder = tmp.0.join("가게");
        fs::create_dir_all(&folder).unwrap();
        for n in ["a.txt", "b.txt", "c.txt"] {
            fs::write(folder.join(n), n).unwrap();
        }
        let gone = folder.join("b.txt");
        let stop = || {
            let _ = fs::remove_file(&gone);
            false
        };
        let snap = take_after(&folder, &tmp.0.join("사본"), &stop, None).unwrap();
        let names: Vec<String> = snap
            .manifest()
            .unwrap()
            .into_iter()
            .map(|(k, _)| k)
            .collect();
        assert_eq!(names.len(), 2, "{names:?}");
        assert!(!names.contains(&"b.txt".to_string()));
        assert!(snap.diff().unwrap().removed.is_empty());
    }
    /// 이슈 303 리뷰: 잠깐 사라졌다 돌아온 파일('지우고 다시 쓰기' 저장)과 이름이 바뀐 폴더도 사본에 든다.
    /// 빠지면 되돌릴 때 새로 생긴 파일로 보고 폴더에서 빼낸다
    #[test]
    fn a_file_that_comes_back_is_kept() {
        let tmp = Temp::new("comeback");
        let folder = tmp.0.join("가게");
        fs::create_dir_all(folder.join("옛이름")).unwrap();
        for n in ["a.txt", "b.txt", "c.txt", "옛이름/d.txt"] {
            fs::write(folder.join(n), n).unwrap();
        }
        let calls = Cell::new(0);
        let stop = || {
            match calls.replace(calls.get() + 1) {
                0 => {
                    fs::remove_file(folder.join("b.txt")).unwrap();
                    fs::rename(folder.join("옛이름"), folder.join("새이름")).unwrap();
                }
                2 => fs::write(folder.join("b.txt"), "다시 씀").unwrap(),
                _ => {}
            }
            false
        };
        let snap = take_after(&folder, &tmp.0.join("사본"), &stop, None).unwrap();
        let d = snap.diff().unwrap();
        assert!(d.added.is_empty() && d.removed.is_empty(), "{:?}", d.added);
        assert_eq!(snap.manifest().unwrap().len(), 4);
    }

    /// 새 파일이 끝없이 생겼다 사라지면 불완전한 사본을 정상으로 넘기지 않는다
    #[test]
    fn a_folder_that_never_settles_is_an_error() {
        let tmp = Temp::new("unsettled");
        let folder = tmp.0.join("가게");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("0"), "").unwrap();
        let n = Cell::new(0);
        let stop = || {
            fs::remove_file(folder.join(n.get().to_string())).unwrap();
            n.set(n.get() + 1);
            fs::write(folder.join(n.get().to_string()), "").unwrap();
            false
        };
        let base = tmp.0.join("사본");
        assert!(matches!(
            take_after(&folder, &base, &stop, None),
            Err(SnapError::Io(_))
        ));
        assert_eq!(fs::read_dir(&base).unwrap().count(), 0);
    }

    impl Temp {
        fn new(name: &str) -> Temp {
            let dir = std::env::temp_dir()
                .canonicalize()
                .unwrap()
                .join(format!("calcifer-snapshot-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Temp(dir)
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn write(path: &Path, text: &str) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, text).unwrap();
    }

    fn read(path: &Path) -> String {
        fs::read_to_string(path).unwrap()
    }

    /// 1.x 시험과 같은 시작 폴더: 가게/menu.txt, old.txt, sub/a.txt.
    fn setup(name: &str) -> (Temp, PathBuf, PathBuf) {
        let tmp = Temp::new(name);
        let folder = tmp.0.join("가게");
        let base = tmp.0.join("data").join("snapshots");
        write(&folder.join("menu.txt"), "김밥");
        write(&folder.join("old.txt"), "지울 것");
        write(&folder.join("sub").join("a.txt"), "그대로");
        (tmp, folder, base)
    }

    fn never() -> bool {
        false
    }

    /// `root` 아래에서 이름이 `name` 인 파일을 모두 찾는다.
    fn find_named(root: &Path, name: &str) -> Vec<PathBuf> {
        let mut out = Vec::new();
        let mut stack = vec![root.to_path_buf()];
        while let Some(here) = stack.pop() {
            let Ok(entries) = fs::read_dir(&here) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                } else if entry.file_name() == name {
                    out.push(path);
                }
            }
        }
        out.sort();
        out
    }

    /// 앞 사본과 같은 파일은 하드 링크로 나눠 쓰고, 바뀐 파일만 새로 복사해요(이슈 210).
    #[test]
    fn links_unchanged_files_to_the_previous_copy() {
        let (_tmp, folder, base) = setup("share-unchanged");
        let first = take(&folder, &base, &never).unwrap();
        // 시각이 같은 초 안에서 바뀌어도 크기가 달라 새 파일로 본다
        write(&folder.join("menu.txt"), "김밥 3000원");
        let second = take_after(&folder, &base, &never, Some(&first)).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            let ino = |s: &Snapshot, rel: &str| {
                fs::metadata(s.place.join("files").join(rel)).unwrap().ino()
            };
            assert_eq!(
                ino(&first, "sub/a.txt"),
                ino(&second, "sub/a.txt"),
                "안 바뀐 파일은 나눠 써요"
            );
            assert_ne!(
                ino(&first, "menu.txt"),
                ino(&second, "menu.txt"),
                "바뀐 파일은 새로 복사해요"
            );
        }
        assert_eq!(
            read(&second.place.join("files").join("menu.txt")),
            "김밥 3000원"
        );
        assert_eq!(
            read(&second.place.join("files").join("sub").join("a.txt")),
            "그대로"
        );
        // 앞 사본을 지워도 뒤 사본은 그대로 되돌릴 수 있어요
        first.discard();
        write(&folder.join("sub").join("a.txt"), "바뀜");
        fs::remove_file(folder.join("old.txt")).unwrap();
        second.restore(None).unwrap();
        assert_eq!(read(&folder.join("sub").join("a.txt")), "그대로");
        assert_eq!(read(&folder.join("old.txt")), "지울 것");
        assert!(second.diff().unwrap().is_empty());
    }

    #[test]
    fn diff_and_restore() {
        // 만든·고친·지운 파일을 나누고, 되돌리면 폴더가 사본 시점과 같아진다
        let (_tmp, folder, base) = setup("diff");
        let snap = take(&folder, &base, &never).unwrap();
        write(&folder.join("menu.txt"), "김밥, 라면");
        fs::remove_file(folder.join("old.txt")).unwrap();
        write(&folder.join("new").join("index.html"), "<h1>메뉴</h1>");
        let changes = snap.diff().unwrap();
        assert_eq!(changes.added, ["new/index.html"]);
        assert_eq!(changes.modified, ["menu.txt"]);
        assert_eq!(changes.removed, ["old.txt"]);
        assert!(
            changes
                .summary()
                .starts_with("파일 1개를 만들고, 1개를 수정하고, 1개를 지웠어요.")
        );
        assert!(changes.summary().contains("바뀐 파일  menu.txt"));
        assert_eq!(snap.restore(None).unwrap(), 3);
        assert_eq!(read(&folder.join("menu.txt")), "김밥");
        assert_eq!(read(&folder.join("old.txt")), "지울 것");
        assert!(!folder.join("new").join("index.html").exists());
        let moved = find_named(&snap.place.join("undone"), "index.html");
        assert_eq!(
            moved.len(),
            1,
            "새 파일은 지우지 않고 undone/<시각>/ 으로 옮긴다"
        );
        let rel = moved[0].strip_prefix(snap.place.join("undone")).unwrap();
        assert_eq!(
            rel.components().skip(1).collect::<PathBuf>(),
            Path::new("new/index.html")
        );
        assert!(
            !folder.join("new").exists(),
            "새 파일을 옮기고 남은 빈 폴더는 정리한다"
        );
        assert!(snap.diff().unwrap().is_empty());
    }

    #[test]
    fn summary_texts() {
        let one = Changes {
            added: vec!["a.txt".into()],
            ..Default::default()
        };
        assert!(
            one.summary()
                .starts_with("파일 1개를 만들었어요.\n새 파일  a.txt")
        );
        assert_eq!(Changes::default().summary(), "바뀐 파일이 없어요.");
        let many = Changes {
            removed: (0..15).map(|i| format!("{i}.txt")).collect(),
            ..Default::default()
        };
        let text = many.summary();
        assert!(text.starts_with("파일 15개를 지웠어요.\n지운 파일  0.txt"));
        assert!(text.ends_with("\n외 3개"));
        assert_eq!(text.lines().count(), 1 + 12 + 1);
    }

    #[test]
    fn changes_serialize_for_screen() {
        let c = Changes {
            added: vec!["a".into()],
            modified: vec![],
            removed: vec!["b".into()],
        };
        assert_eq!(
            serde_json::to_string(&c).unwrap(),
            r#"{"added":["a"],"modified":[],"removed":["b"]}"#
        );
    }

    #[test]
    fn nothing_in_user_folder() {
        // 사본은 앱 데이터 폴더에만 생기고 사용자 폴더에는 아무것도 더하지 않는다
        let (_tmp, folder, base) = setup("clean");
        let before = files(&folder);
        let snap = take(&folder, &base, &never).unwrap();
        assert_eq!(files(&folder), before);
        assert!(snap.place.starts_with(&base));
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 3);
    }

    #[test]
    fn skip_dirs() {
        // 제외: .git·node_modules 안은 사본·비교·되돌리기에서 뺀다
        let (_tmp, folder, base) = setup("skip");
        write(&folder.join(".git").join("HEAD"), "ref");
        write(&folder.join(".DS_Store"), "x");
        let snap = take(&folder, &base, &never).unwrap();
        write(&folder.join("node_modules").join("x.js"), "1");
        write(&folder.join(".git").join("HEAD"), "바뀜");
        assert!(snap.diff().unwrap().is_empty());
        let manifest = snap.manifest().unwrap();
        assert!(
            manifest
                .iter()
                .all(|(k, _)| k != ".git/HEAD" && k != ".DS_Store")
        );
    }

    #[test]
    fn limit() {
        // 한도: 파일 수나 크기가 넘으면 TooBig 이고 보관 폴더에 아무것도 남기지 않는다
        let (_tmp, folder, base) = setup("limit");
        let err = take_within(&folder, &base, &never, 2, MAX_BYTES, None).unwrap_err();
        assert_eq!(err, SnapError::TooBig("파일이 3개예요".into()));
        assert_eq!(
            err.to_string(),
            "파일이 3개예요. 너무 커서 이번 변경은 되돌릴 수 없어요."
        );
        assert!(matches!(
            take_within(&folder, &base, &never, MAX_FILES, 3, None),
            Err(SnapError::TooBig(_))
        ));
        assert!(!base.exists() || fs::read_dir(&base).unwrap().next().is_none());
        assert_eq!(commas(1_234_567), "1,234,567");
        assert_eq!(commas(999), "999");
    }

    #[test]
    fn restore_keeps_current_content() {
        // 고친 파일의 지금 내용(사본 뒤 사용자가 쓴 것 포함)은 덮어쓰지 않고 undone/ 에 남긴다
        let (_tmp, folder, base) = setup("keep");
        let snap = take(&folder, &base, &never).unwrap();
        write(&folder.join("menu.txt"), "사용자가 나중에 쓴 것");
        snap.restore(None).unwrap();
        let kept: Vec<String> = find_named(&snap.place.join("undone"), "menu.txt")
            .iter()
            .map(|p| read(p))
            .collect();
        assert_eq!(kept, ["사용자가 나중에 쓴 것"]);
        assert_eq!(read(&folder.join("menu.txt")), "김밥");
    }

    #[cfg(unix)]
    #[test]
    fn restore_does_not_follow_links() {
        // 링크: 파일·폴더가 밖을 가리키는 링크로 바뀌어도 되돌리기가 폴더 밖에 쓰지 않는다
        use std::os::unix::fs::symlink;
        let (tmp, folder, base) = setup("links");
        let outside = tmp.0.join("밖");
        let victim = outside.join("victim.txt");
        write(&victim, "소중한 것");
        let snap = take(&folder, &base, &never).unwrap();
        fs::remove_file(folder.join("old.txt")).unwrap();
        symlink(&victim, folder.join("old.txt")).unwrap();
        fs::remove_dir_all(folder.join("sub")).unwrap();
        symlink(&outside, folder.join("sub")).unwrap();
        snap.restore(None).unwrap();
        assert_eq!(read(&victim), "소중한 것");
        assert!(!outside.join("a.txt").exists());
        assert!(
            !fs::symlink_metadata(folder.join("old.txt"))
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert_eq!(read(&folder.join("old.txt")), "지울 것");
        assert_eq!(read(&folder.join("sub").join("a.txt")), "그대로");
    }

    #[test]
    fn file_became_folder() {
        // 파일이 같은 이름의 폴더로 바뀌어도 원래 자리에 파일로 돌아온다
        let (_tmp, folder, base) = setup("became");
        let snap = take(&folder, &base, &never).unwrap();
        fs::remove_file(folder.join("old.txt")).unwrap();
        write(&folder.join("old.txt").join("x.md"), "새 것");
        snap.restore(None).unwrap();
        assert!(folder.join("old.txt").is_file());
        assert_eq!(read(&folder.join("old.txt")), "지울 것");
    }

    #[test]
    fn restore_twice_keeps_both() {
        // 되돌리기를 같은 초에 두 번 해도 앞서 옮긴 것을 덮어쓰지 않는다
        let (_tmp, folder, base) = setup("twice");
        let snap = take(&folder, &base, &never).unwrap();
        write(&folder.join("n.txt"), "1");
        snap.restore(None).unwrap();
        write(&folder.join("n.txt"), "2");
        snap.restore(None).unwrap();
        let mut found: Vec<String> = find_named(&snap.place.join("undone"), "n.txt")
            .iter()
            .map(|p| read(p))
            .collect();
        found.sort();
        assert_eq!(found, ["1", "2"]);
    }

    /// 되돌리다가 앱이 꺼진 사본에는 하나뿐인 사용자 파일이 있을 수 있다(이슈 495)
    #[test]
    fn unfinished_revert_is_never_deleted() {
        let (_tmp, folder, base) = setup("unfinished");
        let menu = folder.join("menu.txt");
        fs::write(&menu, "처음").unwrap();
        let snap = take(&folder, &base, &never).unwrap();
        fs::write(&menu, "나중").unwrap();
        // 파일을 옮긴 순간 꺼진 상태
        let stash = snap.place.join("undone").join("1");
        let crash = || {
            fs::create_dir_all(&stash).unwrap();
            let mark = stash.with_extension(REVERTING);
            fs::write(mark, mark_text(&folder, ".calcifer-1.tmp", true)).unwrap();
            fs::rename(&menu, stash.join("menu.txt")).unwrap();
        };
        crash();
        assert_eq!(prune(&base, &[]), 0);
        snap.discard();
        assert!(stash.join("menu.txt").exists());
        // 다시 켜면 제자리로 온다. 사본까지 넣은 뒤 꺼졌어도 같다
        for copied in [false, true] {
            if copied {
                crash();
                write(&menu, "처음");
            }
            write(&folder.join(".calcifer-1.tmp"), "쓰다 만 사본");
            assert!(recover_all(&base).is_empty());
            assert_eq!(read(&menu), "나중");
            assert!(!folder.join(".calcifer-1.tmp").exists());
        }
        // 그사이 다른 내용이 생겼으면 덮지 않고 어디 있는지 알린다
        crash();
        write(&menu, "그사이");
        assert_eq!(recover_all(&base), std::slice::from_ref(&stash));
        assert_eq!(read(&menu), "그사이");
        // 그 뒤에 되돌리기가 성공했거나 사용자가 지웠으면 다시 켜도 뒤집지 않는다
        assert_eq!(snap.restore(None).unwrap(), 1);
        assert_eq!(recover_all(&base).len(), 1);
        assert_eq!(read(&menu), "처음");
        fs::remove_file(&menu).unwrap();
        assert_eq!(recover_all(&base).len(), 1);
        assert!(!menu.exists());
        assert_eq!(prune(&base, &[]), 0);
        // 꺼내 가면 끝난다. Finder 가 만든 파일은 세지 않는다
        fs::remove_file(stash.join("menu.txt")).unwrap();
        write(&stash.join(".DS_Store"), "x");
        assert!(recover_all(&base).is_empty());
        assert_eq!(prune(&base, &[]), 1);
    }

    /// 작업 폴더에 심어 둔 링크를 따라 폴더 밖 파일을 덮거나 지우지 않는다(보안 검사, 이슈 495)
    #[cfg(unix)]
    #[test]
    fn planted_link_is_not_written_through() {
        let (tmp, folder, base) = setup("planted");
        let (src, out) = (tmp.0.join("src.txt"), tmp.0.join("밖.txt"));
        write(&src, "사본");
        write(&out, "밖의 내용");
        let link = folder.join("link");
        std::os::unix::fs::symlink(&out, &link).unwrap();
        let there = folder.join("새 자리.txt");
        assert!(copy_whole(&spot(&tmp, &src), &spot(&tmp, &link), &spot(&tmp, &there)).is_err());
        assert!(spot(&tmp, &src).copy_file(&spot(&tmp, &link)).is_err());
        assert!(link.is_symlink() && !there.exists());
        assert_eq!(read(&out), "밖의 내용");
        assert_ne!(temp_name(), temp_name());
        // 표시가 가리키는 임시 이름이 폴더 밖이면 지우지 않는다
        let stash = base.join("p").join("undone").join("1");
        fs::create_dir_all(&stash).unwrap();
        let mark = mark_text(&folder, ".calcifer-/../../밖.txt", true);
        fs::write(stash.with_extension(REVERTING), mark).unwrap();
        recover_all(&base);
        assert_eq!(read(&out), "밖의 내용");
    }

    fn spot(tmp: &Temp, path: &Path) -> Spot {
        Spot::new(&Root::open(&tmp.0).unwrap(), path).unwrap()
    }

    /// 자리를 정한 뒤 하위 폴더가 밖을 가리키는 링크로 바뀌어도 밖의 파일을 덮거나 옮기거나 지우지 않는다(이슈 500)
    #[cfg(unix)]
    #[test]
    fn swapped_folder_does_not_lead_outside() {
        let (tmp, folder, _base) = setup("swapped");
        let (sub, out) = (folder.join("바뀔 곳"), tmp.0.join("밖"));
        for name in ["a.txt", "b.txt", "in/c.txt", "del/d.txt"] {
            write(&sub.join(name), "안");
            write(&out.join(name), "밖");
        }
        write(&tmp.0.join("copy.txt"), "사본");
        let at = |name: &str| Spot::new(&Root::open(&folder).unwrap(), &sub.join(name)).unwrap();
        let (a, b, inner, new) = (at("a.txt"), at("b.txt"), at("in"), at("new.txt"));
        let del = at("del");
        let before = picture(&out);
        fs::rename(&sub, folder.join("비켜 둔 곳")).unwrap();
        std::os::unix::fs::symlink(&out, &sub).unwrap();
        let (copy, temp) = (spot(&tmp, &tmp.0.join("copy.txt")), folder.join("t.tmp"));
        copy_whole(
            &copy,
            &Spot::new(&Root::open(&folder).unwrap(), &temp).unwrap(),
            &a,
        )
        .unwrap();
        b.move_to(&spot(&tmp, &tmp.0.join("moved.txt"))).unwrap();
        inner.move_by_copy(&spot(&tmp, &tmp.0.join("in2"))).unwrap();
        copy.copy_file(&new).unwrap();
        del.remove_tree().unwrap();
        assert_eq!(picture(&out), before, "밖은 그대로");
        assert_eq!(read(&tmp.0.join("moved.txt")), "안");
        assert_eq!(read(&tmp.0.join("in2").join("c.txt")), "안");
        let kept = ["a.txt = 사본", "new.txt = 사본"];
        assert_eq!(picture(&folder.join("비켜 둔 곳")), kept);
        // 이미 바뀐 뒤에는 자리를 정하지 못한다
        assert!(Spot::new(&Root::open(&folder).unwrap(), &sub.join("a.txt")).is_err());
        assert!(
            Spot::new(
                &Root::open(&folder).unwrap(),
                &folder.join("..").join("copy.txt")
            )
            .is_err()
        );
    }

    /// 보통 파일이던 자리가 링크나 FIFO 로 바뀌면 읽지도 복사하지도 않는다(이슈 500)
    #[cfg(unix)]
    #[test]
    fn swapped_file_is_not_read() {
        let tmp = Temp::new("swapped-file");
        write(&tmp.0.join("비밀.txt"), "밖의 내용");
        let link = tmp.0.join("a.txt");
        std::os::unix::fs::symlink("비밀.txt", &link).unwrap();
        let pipe = tmp.0.join("b.txt");
        let name = std::ffi::CString::new(pipe.to_str().unwrap()).unwrap();
        // SAFETY: name 은 이 호출 동안 살아 있는, 0 으로 끝나는 글이다
        assert_eq!(unsafe { libc::mkfifo(name.as_ptr(), 0o600) }, 0);
        let to = tmp.0.join("copy.txt");
        for from in [&link, &pipe] {
            assert!(spot(&tmp, from).read().is_err());
            assert!(spot(&tmp, from).copy_file(&spot(&tmp, &to)).is_err());
        }
        assert!(!to.exists());
    }

    /// 잠근 파일(Finder '잠금')도 되돌리고, 잠금이 따라온 임시 파일을 남기지 않는다(이슈 500)
    #[cfg(target_os = "macos")]
    #[test]
    fn locked_file_comes_back_without_leftovers() {
        use std::os::macos::fs::MetadataExt;
        let (tmp, folder, base) = setup("locked");
        let file = folder.join("old.txt");
        let lock = || {
            let name = std::ffi::CString::new(file.to_str().unwrap()).unwrap();
            // SAFETY: name 은 이 호출 동안 살아 있는, 0 으로 끝나는 글이다
            assert_eq!(
                unsafe { libc::chflags(name.as_ptr(), libc::UF_IMMUTABLE) },
                0
            );
        };
        lock();
        let snap = take(&folder, &base, &never).unwrap();
        spot(&tmp, &file).unlock().unwrap();
        write(&file, "바꾼 내용");
        snap.restore(None).unwrap();
        assert_eq!(read(&file), "지울 것");
        assert_ne!(
            fs::metadata(&file).unwrap().st_flags() & libc::UF_IMMUTABLE,
            0
        );
        let left = picture(&folder)
            .into_iter()
            .filter(|l| l.contains(".calcifer-"));
        assert_eq!(left.count(), 0);
        spot(&tmp, &file).unlock().unwrap();
        crate::paths::unlock_tree(&base);
    }

    /// 다른 디스크로 옮길 때 쓰는 복사도 내용·링크·권한·시각을 지킨다(이슈 500)
    #[cfg(unix)]
    #[test]
    fn move_by_copy_keeps_everything() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = Temp::new("by-copy");
        let (from, to) = (tmp.0.join("from"), tmp.0.join("to"));
        write(&from.join("in").join("run.sh"), "내용");
        let mode = fs::Permissions::from_mode(0o750);
        fs::set_permissions(from.join("in").join("run.sh"), mode).unwrap();
        std::os::unix::fs::symlink("in/run.sh", from.join("link")).unwrap();
        let old = fs::metadata(from.join("in").join("run.sh")).unwrap();
        spot(&tmp, &from).move_by_copy(&spot(&tmp, &to)).unwrap();
        assert!(!from.exists());
        assert_eq!(
            fs::read_link(to.join("link")).unwrap(),
            Path::new("in/run.sh")
        );
        // 받는 자리에 그사이 남의 파일이 생겼으면 덮지도 지우지도 않는다
        let (mine, other) = (tmp.0.join("mine.txt"), tmp.0.join("other.txt"));
        write(&mine, "내 것");
        write(&other, "남의 것");
        spot(&tmp, &mine)
            .move_by_copy(&spot(&tmp, &other))
            .unwrap_err();
        assert_eq!(
            (read(&mine), read(&other)),
            ("내 것".into(), "남의 것".into())
        );
        let new = fs::metadata(to.join("in").join("run.sh")).unwrap();
        assert_eq!(read(&to.join("link")), "내용");
        assert_eq!(new.permissions().mode() & 0o777, 0o750);
        assert_eq!(new.modified().unwrap(), old.modified().unwrap());
    }

    /// 되돌리기를 끝까지 한 뒤 표시만 되살린다: 표시를 지우기 직전에 꺼진 상태
    fn crash_at_end(snap: &Snapshot) {
        snap.restore(None).unwrap();
        let undone = snap.place.join("undone");
        let stash = fs::read_dir(undone).unwrap().next().unwrap().unwrap();
        let mark = stash.path().with_extension(REVERTING);
        fs::write(mark, mark_text(&snap.folder, &temp_name(), true)).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn recovered_folder_keeps_its_mode() {
        use std::os::unix::fs::PermissionsExt;
        let (_tmp, folder, base) = setup("mode");
        let snap = take(&folder, &base, &never).unwrap();
        let made = folder.join("secret");
        write(&made.join("x.txt"), "새것");
        fs::set_permissions(&made, fs::Permissions::from_mode(0o700)).unwrap();
        crash_at_end(&snap);
        assert!(!made.exists());
        assert!(recover_all(&base).is_empty());
        assert_eq!(read(&made.join("x.txt")), "새것");
        let mode = fs::metadata(&made).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700);
    }

    /// 옮길 이름이 겹쳐 `foo-2` 로 옮긴 폴더가 사용자의 `foo-2` 를 밀어내지 않는다
    #[test]
    fn renamed_stash_is_not_put_back() {
        let (_tmp, folder, base) = setup("renamed");
        write(&folder.join("foo"), "원본");
        write(&folder.join("foo-2"), "사용자 파일");
        let snap = take(&folder, &base, &never).unwrap();
        fs::remove_file(folder.join("foo")).unwrap();
        write(&folder.join("foo").join("bar"), "AI");
        write(&folder.join("foo").join(".DS_Store"), "x");
        // 표시를 지우지 못한 채 꺼진 것처럼: 되돌리는 동안 표시가 비었는지 본다
        let undone = snap.undone_place();
        fs::create_dir_all(snap.place.join("undone")).unwrap();
        let mark = undone.with_extension(REVERTING);
        fs::write(&mark, mark_text(&folder, "x", true)).unwrap();
        let changes = snap.diff().unwrap();
        let place = Root::trusted(&snap.place).unwrap();
        let root = Root::open(&folder).unwrap();
        snap.apply((&root, &place), &changes, &undone, "x", &mut vec![])
            .unwrap();
        assert_eq!(recover_all(&base), [undone]);
        assert_eq!(read(&folder.join("foo-2")), "사용자 파일");
        assert_eq!(read(&folder.join("foo")), "원본");
    }

    #[test]
    fn prune_and_same_place() {
        let (_tmp, folder, base) = setup("prune");
        let keep = take(&folder, &base, &never).unwrap();
        let drop = take(&folder, &base, &never).unwrap();
        assert_eq!(prune(&base, std::slice::from_ref(&keep.place)), 1);
        assert!(keep.exists());
        assert!(!drop.exists());
        assert_eq!(prune(&folder.join("없음"), &[]), 0);
        assert!(same_place(&folder, &folder.join("sub")));
        assert!(same_place(
            Path::new(&format!("{}/", folder.display())),
            &folder
        ));
        assert!(same_place(&folder.join("sub").join(".."), &folder));
        assert!(!same_place(&folder, &base));
        assert!(!same_place(&folder, &folder.with_file_name("가게2")));
    }

    #[test]
    fn fast_diff_skips_hash_when_stamp_same() {
        // 빠른 비교: 크기·수정 시각이 같으면 해시하지 않는다. 같은 길이로 내용을 바꾸고 시각을 되돌리면
        // 바뀐 줄 모른다(해시를 건너뛰었다는 뜻). 크기가 달라지면 바로 바뀐 것으로 본다.
        let (_tmp, folder, base) = setup("fast");
        let snap = take(&folder, &base, &never).unwrap();
        let menu = folder.join("menu.txt");
        let stamp = fs::metadata(&menu).unwrap().modified().unwrap();
        write(&menu, "라면");
        fs::File::options()
            .write(true)
            .open(&menu)
            .unwrap()
            .set_modified(stamp)
            .unwrap();
        assert!(snap.diff().unwrap().is_empty());
        write(&menu, "김밥, 라면");
        assert_eq!(snap.diff().unwrap().modified, ["menu.txt"]);
    }

    #[test]
    fn old_manifest() {
        // 옛 형식(경로 → 해시 문자열) 사본도 비교·되돌리기가 된다
        let (_tmp, folder, base) = setup("old");
        let snap = take(&folder, &base, &never).unwrap();
        let text = read(&snap.place.join("manifest.json"));
        let map: Map<String, Value> = serde_json::from_str(&text).unwrap();
        let old: Map<String, Value> = map.into_iter().map(|(k, v)| (k, v[0].clone())).collect();
        fs::write(
            snap.place.join("manifest.json"),
            serde_json::to_string(&old).unwrap(),
        )
        .unwrap();
        write(&folder.join("menu.txt"), "바뀜");
        assert_eq!(snap.diff().unwrap().modified, ["menu.txt"]);
        snap.restore(None).unwrap();
        assert_eq!(read(&folder.join("menu.txt")), "김밥");
    }

    #[test]
    fn manifest_shape_matches_1x() {
        // manifest: 경로 → [sha256, 크기, 수정 시각(ns)], 정렬된 순서
        let (_tmp, folder, base) = setup("shape");
        let snap = take(&folder, &base, &never).unwrap();
        let map: Map<String, Value> =
            serde_json::from_str(&read(&snap.place.join("manifest.json"))).unwrap();
        assert_eq!(
            map.keys().collect::<Vec<_>>(),
            ["menu.txt", "old.txt", "sub/a.txt"]
        );
        let entry = map["menu.txt"].as_array().unwrap();
        assert_eq!(entry[0], digest(&folder.join("menu.txt")).unwrap());
        assert_eq!(entry[0].as_str().unwrap().len(), 64);
        assert_eq!(entry[1], "김밥".len() as u64);
        let meta = fs::metadata(folder.join("menu.txt")).unwrap();
        assert_eq!(entry[2].as_i64().unwrap(), mtime_ns(&meta).unwrap());
    }

    #[test]
    fn cancel_take() {
        // 중지: 사본을 뜨는 중 중지하면 Cancelled 이고 만들던 사본은 남지 않는다
        let (_tmp, folder, base) = setup("cancel");
        let calls = Cell::new(0);
        let stop = || {
            calls.set(calls.get() + 1);
            calls.get() > 1
        };
        assert_eq!(take(&folder, &base, &stop), Err(SnapError::Cancelled));
        assert!(fs::read_dir(&base).unwrap().next().is_none());
    }

    #[test]
    fn unreadable_folder_is_io_error() {
        let tmp = Temp::new("missing");
        let err = take(&tmp.0.join("없음"), &tmp.0.join("snaps"), &never).unwrap_err();
        assert!(matches!(err, SnapError::Io(_)));
        assert!(err.to_string().starts_with("변경 전 사본을 만들지 못해"));
        assert!(!tmp.0.join("snaps").exists());
    }

    #[test]
    fn empty_folder() {
        // 빈 폴더(기획서가 권하는 시작 상태)도 사본을 만들고, 새 파일을 되돌릴 수 있다
        let tmp = Temp::new("empty");
        let empty = tmp.0.join("빈폴더");
        fs::create_dir_all(&empty).unwrap();
        let snap = take(&empty, &tmp.0.join("snaps"), &never).unwrap();
        assert!(snap.exists());
        write(&empty.join("index.html"), "메뉴");
        assert_eq!(snap.diff().unwrap().added, ["index.html"]);
        snap.restore(None).unwrap();
        assert_eq!(fs::read_dir(&empty).unwrap().count(), 0);
    }

    #[test]
    fn restore_only_picked() {
        // 골라 되돌리기: 고른 파일만 사본 시점으로 돌아가고, 나머지 변경은 그대로 남는다
        let tmp = Temp::new("only");
        let folder = tmp.0.join("골라");
        for name in ["a.txt", "b.txt", "c.txt"] {
            write(&folder.join(name), "1");
        }
        let snap = take(&folder, &tmp.0.join("snaps"), &never).unwrap();
        write(&folder.join("a.txt"), "2");
        write(&folder.join("b.txt"), "2");
        fs::remove_file(folder.join("c.txt")).unwrap();
        write(&folder.join("new.txt"), "새");
        let picked = ["a.txt".to_string(), "c.txt".into(), "new.txt".into()];
        assert_eq!(snap.restore(Some(&picked)).unwrap(), 3);
        assert_eq!(read(&folder.join("a.txt")), "1");
        assert_eq!(read(&folder.join("c.txt")), "1");
        assert!(!folder.join("new.txt").exists());
        assert_eq!(read(&folder.join("b.txt")), "2");
        let left = snap.diff().unwrap();
        assert_eq!(
            left,
            Changes {
                modified: vec!["b.txt".into()],
                ..Default::default()
            }
        );
        assert_eq!(snap.restore(Some(&[])).unwrap(), 0);
    }

    /// 폴더 안 모든 것(빈 폴더·링크 포함)의 모습. 되돌리기 앞뒤가 같은지 볼 때 쓴다
    fn picture(folder: &Path) -> Vec<String> {
        let mut out = Vec::new();
        let mut stack = vec![folder.to_path_buf()];
        while let Some(here) = stack.pop() {
            for entry in fs::read_dir(&here).unwrap() {
                let path = entry.unwrap().path();
                let rel = path.strip_prefix(folder).unwrap().display().to_string();
                let meta = fs::symlink_metadata(&path).unwrap();
                if meta.file_type().is_symlink() {
                    out.push(format!(
                        "{rel} -> {}",
                        fs::read_link(&path).unwrap().display()
                    ));
                } else if meta.is_dir() {
                    out.push(format!("{rel}/"));
                    stack.push(path);
                } else {
                    out.push(format!("{rel} = {}", read(&path)));
                }
            }
        }
        out.sort();
        out
    }

    /// 도중에 한 파일이 실패하면 새 파일·고친 파일·지운 빈 폴더까지 되돌리기 전과 같아요(이슈 420).
    #[test]
    fn failed_restore_leaves_folder_as_it_was() {
        let (_tmp, folder, base) = setup("fail-copy");
        write(&folder.join("z").join("last.txt"), "마지막");
        let snap = take(&folder, &base, &never).unwrap();
        write(&folder.join("menu.txt"), "고침");
        write(&folder.join("new").join("deep").join("b.txt"), "새 것");
        fs::remove_file(folder.join("old.txt")).unwrap();
        write(&folder.join("old.txt").join("x.md"), "파일이 폴더로");
        fs::remove_dir_all(folder.join("z")).unwrap();
        // 맨 뒤에 복사할 파일의 사본만 없애 실패를 끼워 넣는다
        let lost = snap.place.join("files").join("z").join("last.txt");
        fs::remove_file(&lost).unwrap();
        let before = picture(&folder);
        snap.restore(None).unwrap_err();
        assert_eq!(picture(&folder), before);
        assert_eq!(find_named(&snap.place.join("undone"), "menu.txt").len(), 0);
        // 막던 것이 풀리면 다시 되돌릴 수 있다
        write(&lost, "마지막");
        snap.restore(None).unwrap();
        assert!(snap.diff().unwrap().is_empty());
        assert_eq!(read(&folder.join("old.txt")), "지울 것");
    }

    /// 옮기지 못하는 파일(잠김·권한)이 있어도 앞에서 옮긴 것과 길을 막던 링크가 제자리로 돌아와요(이슈 420).
    #[cfg(unix)]
    #[test]
    fn failed_move_puts_files_and_links_back() {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let (tmp, folder, base) = setup("fail-move");
        let snap = take(&folder, &base, &never).unwrap();
        let outside = tmp.0.join("밖");
        fs::create_dir_all(&outside).unwrap();
        write(&folder.join("a-new.txt"), "새 것");
        fs::remove_file(folder.join("old.txt")).unwrap();
        symlink(&outside, folder.join("old.txt")).unwrap();
        write(&folder.join("sub").join("a.txt"), "고침 고침");
        let before = picture(&folder);
        let sub = folder.join("sub");
        fs::set_permissions(&sub, fs::Permissions::from_mode(0o555)).unwrap();
        let result = snap.restore(None);
        fs::set_permissions(&sub, fs::Permissions::from_mode(0o755)).unwrap();
        result.unwrap_err();
        assert_eq!(picture(&folder), before);
        // 링크를 옮긴 뒤에 실패한 경우
        fs::remove_file(snap.place.join("files").join("sub").join("a.txt")).unwrap();
        snap.restore(None).unwrap_err();
        assert_eq!(picture(&folder), before);
    }

    /// 다른 디스크에서 지우다 만 폴더는 복사본에서 빠진 것만 채우고, 남아 있던 것은 덮지 않아요(이슈 420).
    #[test]
    fn fill_back_only_adds_missing() {
        let tmp = Temp::new("fill-back");
        let (copy, left) = (tmp.0.join("copy"), tmp.0.join("left"));
        for name in ["a.txt", "in/b.txt"] {
            write(&copy.join(name), "복사본");
        }
        write(&left.join("a.txt"), "원본");
        spot(&tmp, &copy).fill(&spot(&tmp, &left)).unwrap();
        assert_eq!(picture(&left), ["a.txt = 원본", "in/", "in/b.txt = 복사본"]);
    }

    /// 파일이 있던 자리에 생긴 폴더 안에 사본에서 빼는 폴더가 있어도 되돌려요(이슈 420).
    #[test]
    fn folder_in_the_way_with_skipped_dir() {
        let (_tmp, folder, base) = setup("in-the-way");
        let snap = take(&folder, &base, &never).unwrap();
        fs::remove_file(folder.join("old.txt")).unwrap();
        write(&folder.join("old.txt").join("x.md"), "새 것");
        write(
            &folder.join("old.txt").join("node_modules").join("m.js"),
            "m",
        );
        snap.restore(None).unwrap();
        assert_eq!(read(&folder.join("old.txt")), "지울 것");
        assert_eq!(find_named(&snap.place.join("undone"), "m.js").len(), 1);
    }

    #[cfg(unix)]
    #[test]
    fn fill_back_does_not_follow_links() {
        let tmp = Temp::new("fill-link");
        let (copy, left, out) = (tmp.0.join("copy"), tmp.0.join("left"), tmp.0.join("밖"));
        write(&copy.join("in").join("b.txt"), "복사본");
        fs::create_dir_all(&left).unwrap();
        fs::create_dir_all(&out).unwrap();
        std::os::unix::fs::symlink(&out, left.join("in")).unwrap();
        spot(&tmp, &copy).fill(&spot(&tmp, &left)).unwrap_err();
        assert!(!out.join("b.txt").exists());
    }

    /// 제자리로 못 돌려놓은 것이 있으면 거짓을 돌려주고, 나머지는 끝까지 풀어요(이슈 420).
    #[test]
    fn roll_back_goes_on_after_a_miss() {
        let tmp = Temp::new("roll-back");
        let (a, b) = (tmp.0.join("a.txt"), tmp.0.join("b.txt"));
        write(&b, "옮긴 것");
        let moved = |from: &Path, to: &Path| Step::Moved {
            from: from.into(),
            to: to.into(),
        };
        let root = Root::open(&tmp.0).unwrap();
        assert!(!roll_back(
            vec![moved(&a, &b), moved(&b, &tmp.0.join("없음"))],
            &root,
            &root
        ));
        assert_eq!(read(&a), "옮긴 것");
        // 제자리에 그사이 다른 파일이 생겼으면 덮지 않고 옮긴 곳에 남긴다
        write(&b, "그사이 생긴 것");
        assert!(!roll_back(vec![moved(&b, &a)], &root, &root));
        assert_eq!(
            (read(&a), read(&b)),
            ("옮긴 것".into(), "그사이 생긴 것".into())
        );
        // 옮긴 곳에 파일이 남아 있으면 지우지 않는다
        let undone = tmp.0.join("undone");
        fs::create_dir_all(undone.join("빈 폴더")).unwrap();
        write(&undone.join("in").join("c.txt"), "하나뿐");
        assert!(!clear_empty(&undone));
        assert_eq!(picture(&undone), ["in/", "in/c.txt = 하나뿐"]);
        fs::remove_file(undone.join("in").join("c.txt")).unwrap();
        assert!(clear_empty(&undone) && !undone.exists());
    }

    #[test]
    fn restore_refuses_paths_outside() {
        // manifest 에 폴더 밖 경로가 적혀 있어도 그곳에 쓰지 않는다
        let (tmp, folder, base) = setup("outside");
        let snap = take(&folder, &base, &never).unwrap();
        let mut map: Map<String, Value> =
            serde_json::from_str(&read(&snap.place.join("manifest.json"))).unwrap();
        map.insert("../evil.txt".into(), Value::String("x".into()));
        fs::write(
            snap.place.join("manifest.json"),
            serde_json::to_string(&map).unwrap(),
        )
        .unwrap();
        write(&snap.place.join("files").join("../evil.txt"), "x");
        let err = snap.restore(None).unwrap_err();
        assert!(err.to_string().contains("폴더 밖 경로"));
        assert!(!tmp.0.join("evil.txt").exists());
    }

    #[test]
    fn display_texts() {
        assert_eq!(
            SnapError::Cancelled.to_string(),
            "사본을 뜨는 중에 멈췄어요."
        );
        assert_eq!(
            SnapError::Io("권한 없음".into()).to_string(),
            "변경 전 사본을 만들지 못해 이번 변경은 되돌릴 수 없어요. (권한 없음)"
        );
    }

    /// 작업 폴더 자체가 밖을 가리키게 되면 비교·되돌리기·켤 때 복구가 밖을 건드리지 않는다(이슈 502)
    #[cfg(unix)]
    #[test]
    fn moved_folder_is_not_followed() {
        let (tmp, folder, base) = setup("moved-root");
        let out = tmp.0.join("밖");
        let away = tmp.0.join("옮긴 진짜");
        for f in ["menu.txt", "old.txt"] {
            write(&out.join(f), "밖의 내용");
        }
        let snap = take(&folder, &base, &never).unwrap();
        write(&folder.join("menu.txt"), "고침");
        write(&folder.join("new.txt"), "새것");
        let swap = || {
            fs::rename(&folder, &away).unwrap();
            std::os::unix::fs::symlink(&out, &folder).unwrap();
        };
        let unswap = || {
            fs::remove_file(&folder).unwrap();
            fs::rename(&away, &folder).unwrap();
        };
        let before = picture(&out);

        swap();
        let why = crate::spot::moved();
        assert_eq!(snap.diff().unwrap_err().to_string(), why);
        assert_eq!(snap.compare("menu.txt").unwrap_err().to_string(), why);
        assert_eq!(snap.restore(None).unwrap_err().to_string(), why);
        assert!(take(&folder, &base, &never).is_err());
        assert_eq!(picture(&out), before);
        unswap();

        // 되돌리다 바뀌면 처음 연 폴더에서 푼다
        let root = Root::open(&folder).unwrap();
        let place = Root::trusted(&snap.place).unwrap();
        let undone = snap.undone_place();
        let changes = snap.diff().unwrap();
        let mut steps = vec![];
        snap.apply((&root, &place), &changes, &undone, "x", &mut steps)
            .unwrap();
        swap();
        assert!(roll_back(steps, &root, &place) && clear_empty(&undone));
        assert_eq!(picture(&out), before);
        assert_eq!(read(&away.join("menu.txt")), "고침");
        assert_eq!(read(&away.join("new.txt")), "새것");
        unswap();

        // 되돌리다 꺼진 뒤 바뀌었으면 옮기지 않고 남겨 둔다
        crash_at_end(&snap);
        swap();
        assert_eq!(recover_all(&base).len(), 1);
        assert_eq!(picture(&out), before);
        unswap();
    }

    /// 지운 파일만 되살리다 꺼지면 옮겨 둔 폴더가 없어도 임시 파일은 치운다(이슈 502 리뷰)
    #[test]
    fn recover_drops_the_temp_file_without_a_stash() {
        let (_tmp, folder, base) = setup("temp-only");
        let snap = take(&folder, &base, &never).unwrap();
        let undone = snap.place.join("undone");
        fs::create_dir_all(&undone).unwrap();
        let temp = temp_name();
        write(&folder.join(&temp), "쓰다 만 것");
        let mark = undone.join("1").with_extension(REVERTING);
        fs::write(mark, mark_text(&folder, &temp, true)).unwrap();
        assert!(recover_all(&base).is_empty());
        assert!(!folder.join(&temp).exists());
    }
}
