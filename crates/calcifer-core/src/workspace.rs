//! 따로 된 작업 공간(이슈 144): 폴더의 사본에서 AI 가 일하게 하고, 끝나면 바뀐 것을 원래 폴더에 넣거나 버린다.
//! 같은 요청을 사본 여러 개에서 동시에 돌리면 '여러 안'을 받아 비교할 수 있다.
//!
//! 앱 데이터 `workspaces/<id>/` 아래에(AI 명령이 읽지도 쓰지도 못하는 곳이라 비교 기준이 바뀌지 않는다)
//! - `base/`: 사본을 뜬 때의 원래 폴더(되돌리기 사본과 같은 꼴: `files/` + `manifest.json`)
//! - `kept/<시각>/`: 넣을 때 덮어쓰거나 지운 원래 파일 보관(넣은 뒤에도 잃는 파일이 없게)
//! - `meta.json`: 원래 폴더와 일하는 사본 자리
//!
//! AI 가 일하는 사본은 앱 데이터 밖 `<work_root>/<id 앞 8자>/<폴더 이름>/` 에 둔다(앱은 `~/Calcifer 작업 공간`).
//! 앱 데이터 안이면 명령 샌드박스가 그 폴더를 막아 빌드·설치를 돌릴 수 없다.
//!
//! 넣기 전에 사본 쪽 변경(base → work)과 원래 폴더 쪽 변경(base → 원래)을 따로 구해, 둘 다 바꾼 파일은
//! '겹친 파일'로 사용자가 고른다(내용이 같으면 겹친 것으로 보지 않는다).

use crate::snapshot::{self, Snapshot};
use crate::spot::{self, Root, Spot};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

pub const DIR: &str = "workspaces";
/// 한 번에 만들 수 있는 안 수
pub const MAX_COPIES: usize = 3;
/// 큰 일을 나눠 맡길 때 한 번에 만들 수 있는 일 수(이슈 145)
pub const MAX_PARTS: usize = 4;

/// 앱이 쓰는 사본 자리: 홈 아래 눈에 보이는 폴더(사용자가 Finder 로 열어 볼 수 있게)
pub const WORK_DIR_NAME: &str = "Calcifer 작업 공간"; // i18n-ok: 폴더 이름(나중에 이름으로 다시 찾음)

pub fn default_work_root() -> Option<PathBuf> {
    std::env::home_dir().map(|h| h.join(WORK_DIR_NAME))
}

#[derive(Serialize, Deserialize)]
struct Meta {
    /// 원래 폴더의 실제 경로. `real` 이 없는 옛 기록은 사용자가 고른 경로라 열 때 실제 경로로 바꾼다(이슈 502)
    origin: String,
    work: String,
    #[serde(default)]
    real: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Workspace {
    pub id: String,
    pub origin: PathBuf,
    pub root: PathBuf,
    /// AI 가 일하는 사본 폴더
    pub work: PathBuf,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Added,
    Modified,
    Removed,
}

/// 넣을 파일 하나. conflict: 사본을 뜬 뒤 원래 폴더의 같은 파일도 (다르게) 바뀌었다
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PlanFile {
    pub path: String,
    pub kind: Kind,
    pub conflict: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Applied {
    pub written: usize,
    pub removed: usize,
    pub skipped: usize,
    /// 덮어쓰거나 지운 원래 파일을 옮겨 둔 곳(없으면 None)
    pub kept: Option<String>,
}

fn io(e: impl std::fmt::Display) -> String {
    crate::tr!("작업 공간을 다루지 못했어요. ({e})", e = e)
}

/// 상대 경로를 폴더 이름들과 파일 이름으로. '..'·빈 칸·절대 경로는 거절
fn split(rel: &str) -> Option<(Vec<OsString>, OsString)> {
    let parts: Vec<&str> = rel.split('/').collect();
    if parts
        .iter()
        .any(|p| p.is_empty() || *p == "." || *p == ".." || p.contains('\\'))
    {
        return None;
    }
    let (name, dirs) = parts.split_last()?;
    Some((
        dirs.iter().map(OsString::from).collect(),
        OsString::from(name),
    ))
}

/// `root/rel` 이 링크를 지나지 않는 보통 파일이면 그 내용
fn read_plain(root: &Root, rel: &str) -> Option<Vec<u8>> {
    Spot::new(root, &root.path().join(rel)).ok()?.read().ok()
}

/// 경로의 폴더들이 모두 링크가 아닌 진짜 폴더인지(원래 폴더 밖으로 새지 않게)
fn plain_dirs(root: &Path, dirs: &[OsString]) -> bool {
    let mut at = root.to_path_buf();
    for d in dirs {
        at.push(d);
        match fs::symlink_metadata(&at) {
            Ok(m) if m.file_type().is_dir() => {}
            Ok(_) => return false,
            Err(_) => return true, // 아직 없는 폴더는 put_file 이 만든다
        }
    }
    true
}

impl Workspace {
    fn base_place(&self) -> PathBuf {
        self.root.join("base")
    }

    /// AI 가 일하는 사본 폴더
    pub fn work_dir(&self) -> PathBuf {
        self.work.clone()
    }

    /// `origin` 의 사본을 만든다(`base`: 앱 데이터, `work_root`: 사본을 둘 곳). 폴더가 크면(되돌리기 사본과 같은 한도) 거절한다
    pub fn create(
        base: &Path,
        work_root: &Path,
        origin: &Path,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<Workspace, String> {
        if !origin.is_dir() {
            return Err(crate::tr!("폴더를 찾지 못했어요.").into());
        }
        // 사본 자리가 원래 폴더 안이면 사본을 뜨는 동안 사본까지 다시 담긴다
        let o = fs::canonicalize(origin).map_err(io)?;
        let origin = &spot::real_of(origin).map_err(io)?;
        // 아직 없는 자리면 있는 데까지 실제 경로로 푼다(/var → /private/var 같은 링크)
        let w = work_root
            .ancestors()
            .find_map(|a| {
                let real = fs::canonicalize(a).ok()?;
                Some(real.join(work_root.strip_prefix(a).ok()?))
            })
            .unwrap_or_else(|| work_root.to_path_buf());
        if w.starts_with(&o) {
            return Err(crate::tr!(
                "이 폴더 안에 작업 공간 자리가 있어서 따로 된 작업 공간을 만들 수 없어요. 하위 폴더에서 해 주세요."
            )
            .into());
        }
        let id = uuid::Uuid::new_v4().simple().to_string();
        let root = base.join(DIR).join(&id);
        fs::create_dir_all(&root).map_err(io)?;
        let name = origin
            .file_name()
            .map(|n| n.to_os_string())
            .unwrap_or_else(|| OsString::from("사본")); // i18n-ok: 폴더 이름
        let mut ws = Workspace {
            work: work_root.join(&id[..8]).join(name),
            id,
            origin: origin.to_path_buf(),
            root,
        };
        let made = (|ws: &mut Workspace| -> Result<(), String> {
            let snap = snapshot::take(origin, &ws.root, cancelled).map_err(|e| match e {
                snapshot::SnapError::TooBig(why) => {
                    crate::tr!("{why}. 너무 커서 따로 된 작업 공간을 만들 수 없어요.", why)
                }
                other => other.to_string(),
            })?;
            fs::rename(&snap.place, ws.base_place()).map_err(io)?;
            let work = ws.work_dir();
            fs::create_dir_all(&work).map_err(io)?;
            ws.work = spot::real_of(&work).map_err(io)?;
            let from = ws.base_place().join("files");
            for rel in snapshot::files(&from) {
                let target = work.join(&rel);
                if let Some(p) = target.parent() {
                    fs::create_dir_all(p).map_err(io)?;
                }
                fs::copy(from.join(&rel), &target).map_err(io)?;
            }
            let meta = Meta {
                origin: origin.display().to_string(),
                work: ws.work.display().to_string(),
                real: true,
            };
            let text = serde_json::to_string(&meta).map_err(io)?;
            crate::store::write_atomic(&ws.root.join("meta.json"), &text, true).map_err(io)
        })(&mut ws);
        if let Err(e) = made {
            let _ = ws.discard();
            return Err(e);
        }
        Ok(ws)
    }

    pub fn open(base: &Path, id: &str) -> Option<Workspace> {
        if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric()) {
            return None;
        }
        let root = base.join(DIR).join(id);
        let meta: Meta =
            serde_json::from_str(&fs::read_to_string(root.join("meta.json")).ok()?).ok()?;
        let (mut origin, mut work) = (PathBuf::from(meta.origin), PathBuf::from(meta.work));
        if !meta.real {
            origin = spot::real_of(&origin).unwrap_or(origin);
            // 사본 폴더는 앱이 만든 것이라 그 이름이 링크일 까닭이 없다. 상위 폴더까지만 풀어 바뀐 것을 알아보게 둔다
            if let (Some(up), Some(name)) = (work.parent(), work.file_name())
                && let Ok(up) = spot::real_of(up)
            {
                work = up.join(name);
            }
        }
        Some(Workspace {
            id: id.to_string(),
            origin,
            work,
            root,
        })
    }

    /// (사본, 원래 폴더)를 연다. 다른 곳을 가리키게 됐으면 열지 않는다(이슈 502)
    fn roots(&self) -> Result<(Root, Root), String> {
        let open = |p: &Path| Root::open(p).map_err(|e| e.to_string());
        Ok((open(&self.work)?, open(&self.origin)?))
    }

    /// 넣을 것 목록. 사본에서 바뀐 파일마다, 원래 폴더도 다르게 바뀌었으면 겹친 것으로 표시한다
    pub fn plan(&self) -> Result<Vec<PlanFile>, String> {
        self.plan_in(&self.roots()?)
    }

    fn plan_in(&self, (work, origin): &(Root, Root)) -> Result<Vec<PlanFile>, String> {
        let place = self.base_place();
        let mine = Snapshot::new(self.work_dir(), &place).diff().map_err(io)?;
        let theirs = Snapshot::new(&self.origin, &place).diff().map_err(io)?;
        let touched: HashSet<&str> = theirs
            .added
            .iter()
            .chain(&theirs.modified)
            .chain(&theirs.removed)
            .map(String::as_str)
            .collect();
        let mut out = vec![];
        for (list, kind) in [
            (&mine.added, Kind::Added),
            (&mine.modified, Kind::Modified),
            (&mine.removed, Kind::Removed),
        ] {
            for p in list {
                // 원래 폴더가 이미 같으면(앞서 넣었거나 같게 바꿈) 넣을 것이 없다
                if read_plain(work, p) == read_plain(origin, p) {
                    continue;
                }
                out.push(PlanFile {
                    path: p.clone(),
                    kind,
                    conflict: touched.contains(p.as_str()),
                });
            }
        }
        out.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(out)
    }

    /// 사본의 변경을 원래 폴더에 넣는다. 겹친 파일은 `mine` 에 든 것만 사본 것으로 넣고 나머지는 원래 것을 둔다.
    /// 덮어쓰거나 지울 원래 파일은 먼저 `kept/<시각>/` 에 복사해 둔다
    pub fn apply(&self, mine: &HashSet<String>) -> Result<Applied, String> {
        if !self.origin.is_dir() {
            return Err(crate::tr!("원래 폴더를 찾지 못했어요. 옮기거나 지웠을 수 있어요.").into());
        }
        let roots = self.roots()?;
        let (work, origin) = &roots;
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let kept = self.root.join("kept").join(stamp.to_string());
        let mut done = Applied::default();
        for f in self.plan_in(&roots)? {
            if f.conflict && !mine.contains(&f.path) {
                done.skipped += 1;
                continue;
            }
            let Some((dirs, name)) = split(&f.path) else {
                done.skipped += 1;
                continue;
            };
            if !plain_dirs(&self.origin, &dirs) {
                done.skipped += 1;
                continue;
            }
            let target = self.origin.join(&f.path);
            // 원래 파일이 있으면 보관해 둔다
            if let Some(old) = read_plain(origin, &f.path) {
                let to = kept.join(&f.path);
                if let Some(p) = to.parent() {
                    fs::create_dir_all(p).map_err(io)?;
                }
                fs::write(&to, old).map_err(io)?;
                done.kept = Some(kept.display().to_string());
            } else if fs::symlink_metadata(&target).is_ok() {
                // 링크·폴더가 그 자리에 있으면 건드리지 않는다
                done.skipped += 1;
                continue;
            }
            match f.kind {
                Kind::Added | Kind::Modified => {
                    let Some(bytes) = read_plain(work, &f.path) else {
                        done.skipped += 1;
                        continue;
                    };
                    crate::office::put_file(origin, &dirs, &name, &bytes).map_err(|e| {
                        crate::tr!("'{path}' 을(를) 넣지 못했어요. ({e})", path = f.path, e = e)
                    })?;
                    done.written += 1;
                }
                Kind::Removed => {
                    if fs::symlink_metadata(&target).is_ok_and(|m| m.file_type().is_file()) {
                        Spot::new(origin, &target)
                            .and_then(|t| t.remove_file())
                            .map_err(io)?;
                        done.removed += 1;
                    }
                }
            }
        }
        Ok(done)
    }

    /// 작업 공간을 지운다(사본·보관 파일 모두). 사본은 `<work_root>/<id 앞 8자>/` 째 지운다
    pub fn discard(&self) -> Result<(), String> {
        if self.root.parent().and_then(Path::file_name) != Some(std::ffi::OsStr::new(DIR)) {
            return Err(crate::tr!("작업 공간 자리가 이상해 지우지 않았어요.").into());
        }
        if let Some(slot) = self.work.parent() {
            // 만든 자리(id 앞 8자)가 맞을 때만, 링크면 링크만 지운다
            if slot.file_name().and_then(|n| n.to_str()) == self.id.get(..8) {
                match fs::symlink_metadata(slot) {
                    Ok(m) if m.file_type().is_dir() => fs::remove_dir_all(slot).map_err(io)?,
                    Ok(_) => fs::remove_file(slot).map_err(io)?,
                    Err(_) => {}
                }
            }
        }
        if self.root.exists() {
            fs::remove_dir_all(&self.root).map_err(io)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir()
            .canonicalize()
            .unwrap()
            .join(format!("calcifer-ws-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn copy_then_apply_with_conflict_choice() {
        let base = tmp("base");
        let spaces = tmp("spaces");
        let origin = tmp("origin").join("가게");
        fs::create_dir_all(origin.join("메뉴")).unwrap();
        fs::write(origin.join("메뉴/가격.txt"), "아메리카노 3000").unwrap();
        fs::write(origin.join("소개.txt"), "동네 카페").unwrap();
        fs::write(origin.join("지울것.txt"), "옛 글").unwrap();
        fs::write(origin.join("같이.txt"), "처음").unwrap();
        let ws = Workspace::create(&base, &spaces, &origin, &|| false).unwrap();
        let work = ws.work_dir();
        assert!(work.starts_with(&spaces), "사본은 앱 데이터 밖");
        assert_eq!(work.file_name().unwrap(), "가게");
        assert_eq!(
            fs::read_to_string(work.join("메뉴/가격.txt")).unwrap(),
            "아메리카노 3000"
        );
        // 사본에서 일한 것
        fs::write(work.join("메뉴/가격.txt"), "아메리카노 3500").unwrap();
        fs::write(work.join("새 메뉴.txt"), "라떼").unwrap();
        fs::remove_file(work.join("지울것.txt")).unwrap();
        fs::write(work.join("소개.txt"), "사본 소개").unwrap();
        fs::write(work.join("같이.txt"), "둘 다 같게").unwrap();
        // 그 사이 원래 폴더에서도 바뀐 것
        fs::write(origin.join("소개.txt"), "원래 소개").unwrap();
        fs::write(origin.join("같이.txt"), "둘 다 같게").unwrap();
        let again = Workspace::open(&base, &ws.id).unwrap();
        assert_eq!(again, ws);
        let plan = ws.plan().unwrap();
        let find = |p: &str| plan.iter().find(|f| f.path == p).unwrap().clone();
        assert_eq!(find("메뉴/가격.txt").kind, Kind::Modified);
        assert!(!find("메뉴/가격.txt").conflict);
        assert_eq!(find("새 메뉴.txt").kind, Kind::Added);
        assert_eq!(find("지울것.txt").kind, Kind::Removed);
        assert!(find("소개.txt").conflict, "둘 다 다르게 바꿈");
        assert!(
            plan.iter().all(|f| f.path != "같이.txt"),
            "내용이 이미 같으면 넣을 것 아님"
        );
        // 겹친 파일은 원래 것을 둔다
        let done = ws.apply(&HashSet::new()).unwrap();
        assert_eq!((done.written, done.removed, done.skipped), (2, 1, 1));
        // 넣은 뒤에는 겹친 파일만 남는다
        let left: Vec<String> = ws.plan().unwrap().into_iter().map(|f| f.path).collect();
        assert_eq!(left, vec!["소개.txt".to_string()]);
        assert_eq!(
            fs::read_to_string(origin.join("메뉴/가격.txt")).unwrap(),
            "아메리카노 3500"
        );
        assert_eq!(
            fs::read_to_string(origin.join("새 메뉴.txt")).unwrap(),
            "라떼"
        );
        assert!(!origin.join("지울것.txt").exists());
        assert_eq!(
            fs::read_to_string(origin.join("소개.txt")).unwrap(),
            "원래 소개"
        );
        // 덮어쓰거나 지운 원래 파일은 보관
        let kept = PathBuf::from(done.kept.unwrap());
        assert_eq!(
            fs::read_to_string(kept.join("메뉴/가격.txt")).unwrap(),
            "아메리카노 3000"
        );
        assert_eq!(
            fs::read_to_string(kept.join("지울것.txt")).unwrap(),
            "옛 글"
        );
        // 겹친 파일을 사본 것으로 고르면 넣는다
        let pick: HashSet<String> = ["소개.txt".to_string()].into();
        ws.apply(&pick).unwrap();
        assert_eq!(
            fs::read_to_string(origin.join("소개.txt")).unwrap(),
            "사본 소개"
        );
        ws.discard().unwrap();
        assert!(!ws.root.exists() && !work.exists());
        assert!(Workspace::open(&base, "../x").is_none());
        // 사본 자리가 원래 폴더 안이면 만들지 않는다
        assert!(Workspace::create(&base, &origin.join("안쪽"), &origin, &|| false).is_err());
        let _ = fs::remove_dir_all(&spaces);
        let _ = fs::remove_dir_all(&base);
        let _ = fs::remove_dir_all(origin.parent().unwrap());
    }

    #[cfg(unix)]
    #[test]
    fn apply_never_writes_through_links() {
        let base = tmp("lbase");
        let spaces = tmp("lspaces");
        let origin = tmp("lorigin").join("폴더");
        let outside = tmp("loutside");
        fs::create_dir_all(origin.join("안")).unwrap();
        fs::write(origin.join("안/a.txt"), "a").unwrap();
        let ws = Workspace::create(&base, &spaces, &origin, &|| false).unwrap();
        fs::write(ws.work_dir().join("안/a.txt"), "바뀜").unwrap();
        // 원래 폴더의 '안' 을 바깥을 가리키는 링크로 바꿔 끼운다
        fs::remove_dir_all(origin.join("안")).unwrap();
        std::os::unix::fs::symlink(&outside, origin.join("안")).unwrap();
        let done = ws.apply(&["안/a.txt".to_string()].into()).unwrap();
        assert_eq!(done.written, 0);
        assert!(!outside.join("a.txt").exists(), "링크 너머에 쓰면 안 됨");
        assert!(split("../x").is_none() && split("a//b").is_none() && split("a/b").is_some());
        for d in [
            &base,
            &spaces,
            &outside,
            &origin.parent().unwrap().to_path_buf(),
        ] {
            let _ = fs::remove_dir_all(d);
        }
    }

    /// 링크로 된 폴더도 원래 폴더로 쓸 수 있고, 만든 뒤 원래 폴더가 다른 곳을 가리키게 되면 넣지 않는다(이슈 502)
    #[cfg(unix)]
    #[test]
    fn linked_origin_works_and_moved_origin_stops() {
        use std::os::unix::fs::symlink;
        let base = tmp("link-base");
        let real = base.join("진짜");
        let out = base.join("밖");
        for d in [&real, &out] {
            fs::create_dir_all(d).unwrap();
            fs::write(d.join("a.txt"), "처음").unwrap();
        }
        let link = base.join("고른 폴더");
        symlink(&real, &link).unwrap();
        let ws = Workspace::create(&base, &base.join("spaces"), &link, &|| false).unwrap();
        fs::write(ws.work.join("a.txt"), "고침").unwrap();
        // 실제 경로가 없는 예전 기록도 예전처럼 넣는다
        let meta = ws.root.join("meta.json");
        let new = fs::read_to_string(&meta).unwrap();
        let old = serde_json::json!({ "origin": link, "work": ws.work });
        fs::write(&meta, old.to_string()).unwrap();
        let again = Workspace::open(&base, &ws.id).unwrap();
        assert_eq!(again, ws);
        assert_eq!(again.apply(&HashSet::new()).unwrap().written, 1);
        assert_eq!(fs::read_to_string(real.join("a.txt")).unwrap(), "고침");

        // 예전 기록이라도 사본 폴더 자리에 링크가 들어오면 따라가지 않는다
        let kept = base.join("치운 사본");
        fs::rename(&ws.work, &kept).unwrap();
        symlink(&out, &ws.work).unwrap();
        let again = Workspace::open(&base, &ws.id).unwrap();
        assert_eq!(again.apply(&HashSet::new()).unwrap_err(), spot::moved());
        assert_eq!(fs::read_to_string(real.join("a.txt")).unwrap(), "고침");
        fs::remove_file(&ws.work).unwrap();
        fs::rename(&kept, &ws.work).unwrap();

        fs::write(&meta, new).unwrap();
        fs::write(ws.work.join("a.txt"), "또 고침").unwrap();
        fs::rename(&real, base.join("옮김")).unwrap();
        symlink(&out, &real).unwrap();
        let ws = Workspace::open(&base, &ws.id).unwrap();
        assert_eq!(ws.apply(&HashSet::new()).unwrap_err(), spot::moved());
        assert_eq!(fs::read_to_string(out.join("a.txt")).unwrap(), "처음");
        let _ = fs::remove_dir_all(&base);
    }
}
