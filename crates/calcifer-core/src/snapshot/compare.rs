//! 바뀐 내용 전후 보기(이슈 206): 사본 속 파일과 지금 파일을 줄 단위로 비교한다.
//! 화면과 AI 를 모른다(설계서 S1). 읽기만 하고 사용자 폴더와 사본에 아무것도 쓰지 않는다.

use super::Snapshot;
use serde::Serialize;
use similar::{ChangeTag, TextDiff};
use std::io;
use std::path::{Component, Path};
use std::time::Duration;

/// 한쪽에서 읽는 글 크기. 넘으면 앞부분만 비교하고 `cut` 을 켠다
const READ_MAX: u64 = 200 * 1024;
/// 묶음 앞뒤로 남기는 같은 줄 수
const CONTEXT: usize = 3;
/// 화면에 보내는 줄 수 한도(아주 많이 바뀐 파일)
const LINES_MAX: usize = 2000;
/// 비교가 오래 걸리면 대충 맞춘다(similar 의 deadline)
const DIFF_TIMEOUT: Duration = Duration::from_millis(800);

/// 비교 한 줄. `old`·`new` 는 1부터 센 줄 번호(지운 줄은 new 가, 더한 줄은 old 가 없다)
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Line {
    pub op: &'static str,
    pub old: Option<usize>,
    pub new: Option<usize>,
    pub text: String,
}

/// 파일 하나의 전후. 화면은 `kind` 로 나눠 그린다.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FileDiff {
    /// 글 비교. `hunks` 는 바뀐 곳 묶음(앞뒤 몇 줄 포함). `office` 면 문서에서 뽑은 글끼리 비교한 것.
    /// `same` 이면 글은 같다(수정 시각만 바뀐 경우 등)
    Text {
        hunks: Vec<Vec<Line>>,
        cut: bool,
        same: bool,
        office: bool,
    },
    /// 사진: 바꾸기 전과 지금(없으면 null)
    Image {
        before: Option<String>,
        after: Option<String>,
    },
    /// 비교하지 않는 파일. 이유를 쉬운 말로
    Other { reason: String },
}

fn other(reason: &str) -> FileDiff {
    FileDiff::Other {
        reason: reason.to_string(),
    }
}

impl Snapshot {
    /// 사본 때의 `rel` 과 지금 `rel` 을 비교한다. 폴더 밖을 가리키는 경로는 오류.
    pub fn compare(&self, rel: &str) -> io::Result<FileDiff> {
        let parts: Vec<Component> = Path::new(rel).components().collect();
        if parts.is_empty() || parts.iter().any(|c| !matches!(c, Component::Normal(_))) {
            return Err(io::Error::other(crate::tr!("폴더 밖 경로예요.")));
        }
        if crate::share::secret(rel) {
            return Ok(other(crate::tr!(
                "비밀값이 들었을 수 있는 파일이라 내용을 보여 주지 않아요."
            )));
        }
        crate::spot::Root::open(&self.folder)?;
        let store = self.place.join("files");
        let before_path = store.join(rel);
        let after_path = self.folder.join(rel);
        // 사본에 적힌 파일만 '전'으로 본다. 링크를 따라 밖으로 나가지 않는다
        let had = self.known()?.contains(rel)
            && crate::files::inside(&before_path, std::slice::from_ref(&store));
        let has = after_path.exists()
            && crate::files::inside(&after_path, std::slice::from_ref(&self.folder));
        if !had && !has {
            return Ok(other(crate::tr!(
                "이 파일을 찾지 못했어요. 그 뒤에 지워졌을 수 있어요."
            )));
        }
        if crate::files::is_image(&after_path) {
            let before = had
                .then(|| crate::files::data_url(&before_path, std::slice::from_ref(&store)))
                .flatten();
            let after = has
                .then(|| crate::files::data_url(&after_path, std::slice::from_ref(&self.folder)))
                .flatten();
            if before.is_none() && after.is_none() {
                return Ok(other(crate::tr!(
                    "사진이 커서(8MB 넘음) 여기서 보여 주지 않아요."
                )));
            }
            return Ok(FileDiff::Image { before, after });
        }
        let office = matches!(ext(rel).as_str(), "docx" | "xlsx" | "pptx");
        let read = |p: &Path, there: bool| -> Option<(String, bool)> {
            if !there {
                return Some((String::new(), false));
            }
            if office {
                return crate::office::extract(p).map(|t| (t, false));
            }
            crate::files::read_text(p, READ_MAX)
        };
        let (Some((old, cut_old)), Some((new, cut_new))) =
            (read(&before_path, had), read(&after_path, has))
        else {
            return Ok(other(if office {
                crate::tr!("이 문서에서 글을 읽지 못해 비교하지 못했어요.")
            } else {
                crate::tr!("글로 된 파일이 아니라 바뀐 줄을 보여 줄 수 없어요.")
            }));
        };
        let (hunks, many) = hunks(&old, &new);
        Ok(FileDiff::Text {
            same: hunks.is_empty(),
            hunks,
            cut: cut_old || cut_new || many,
            office,
        })
    }
}

fn ext(rel: &str) -> String {
    Path::new(rel)
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

/// 줄 비교를 묶음으로. (묶음들, 줄 한도로 잘랐는지)
fn hunks(old: &str, new: &str) -> (Vec<Vec<Line>>, bool) {
    let diff = TextDiff::configure()
        .timeout(DIFF_TIMEOUT)
        .diff_lines(old, new);
    let mut out = Vec::new();
    let mut count = 0;
    for group in diff.grouped_ops(CONTEXT) {
        let mut lines = Vec::new();
        for op in &group {
            for change in diff.iter_changes(op) {
                if count >= LINES_MAX {
                    if !lines.is_empty() {
                        out.push(lines);
                    }
                    return (out, true);
                }
                count += 1;
                lines.push(Line {
                    op: match change.tag() {
                        ChangeTag::Equal => "same",
                        ChangeTag::Delete => "del",
                        ChangeTag::Insert => "add",
                    },
                    old: change.old_index().map(|i| i + 1),
                    new: change.new_index().map(|i| i + 1),
                    text: change.value().trim_end_matches(['\n', '\r']).to_string(),
                });
            }
        }
        out.push(lines);
    }
    (out, false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn setup(name: &str) -> (PathBuf, Snapshot) {
        let base = std::env::temp_dir()
            .canonicalize()
            .unwrap()
            .join(format!("calcifer-cmp-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let folder = base.join("폴더");
        fs::create_dir_all(&folder).unwrap();
        let lines: Vec<String> = (1..=20).map(|i| format!("줄 {i}")).collect();
        fs::write(folder.join("메뉴.md"), lines.join("\n") + "\n").unwrap();
        fs::write(folder.join("지울.txt"), "사라질 글\n").unwrap();
        fs::write(folder.join("그림.png"), [0x89, b'P', b'N', b'G', 0, 1]).unwrap();
        fs::write(folder.join("묶음.bin"), [1, 0, 2]).unwrap();
        fs::write(folder.join("api_key.txt"), "sk-old").unwrap();
        let snap = super::super::take(&folder, &base.join("snaps"), &|| false).unwrap();
        (base, snap)
    }

    /// CP949 로 저장한 CSV 도 바뀐 줄이 한글로 보여요(이슈 425).
    #[test]
    fn compare_reads_cp949() {
        let base = std::env::temp_dir()
            .canonicalize()
            .unwrap()
            .join(format!("calcifer-cp949-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let folder = base.join("가게");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("a.csv"), b"\xb6\xf3\xb6\xbc,1\r\n").unwrap();
        let snap = super::super::take(&folder, &base.join("snaps"), &|| false).unwrap();
        std::fs::write(folder.join("a.csv"), b"\xb6\xf3\xb6\xbc,20\r\n").unwrap();
        let FileDiff::Text { hunks, .. } = snap.compare("a.csv").unwrap() else {
            panic!()
        };
        let lines: Vec<&str> = hunks.iter().flatten().map(|l| l.text.as_str()).collect();
        assert_eq!(lines, ["라떼,1", "라떼,20"]);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn compare_shows_changed_lines_with_context() {
        let (base, snap) = setup("lines");
        let mut lines: Vec<String> = (1..=20).map(|i| format!("줄 {i}")).collect();
        lines[9] = "줄 10 고침".into();
        lines.insert(15, "새 줄".into());
        fs::write(snap.folder.join("메뉴.md"), lines.join("\n") + "\n").unwrap();
        let FileDiff::Text {
            hunks,
            same,
            cut,
            office,
        } = snap.compare("메뉴.md").unwrap()
        else {
            panic!()
        };
        assert!(!same && !cut && !office);
        let flat: Vec<(&str, Option<usize>, Option<usize>, &str)> = hunks
            .iter()
            .flatten()
            .map(|l| (l.op, l.old, l.new, l.text.as_str()))
            .collect();
        assert!(flat.contains(&("del", Some(10), None, "줄 10")));
        assert!(flat.contains(&("add", None, Some(10), "줄 10 고침")));
        assert!(flat.contains(&("add", None, Some(16), "새 줄")));
        assert!(
            !flat.iter().any(|l| l.3 == "줄 1"),
            "멀리 떨어진 같은 줄은 빼요"
        );
        assert!(
            flat.contains(&("same", Some(7), Some(7), "줄 7")),
            "앞뒤 3줄은 남겨요"
        );
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn compare_each_kind() {
        let (base, snap) = setup("kinds");
        fs::write(snap.folder.join("새.txt"), "처음 생긴 글\n").unwrap();
        fs::remove_file(snap.folder.join("지울.txt")).unwrap();
        fs::write(snap.folder.join("그림.png"), [0x89, b'P', b'N', b'G', 0, 2]).unwrap();
        fs::write(snap.folder.join("묶음.bin"), [3, 0, 4]).unwrap();
        let added = snap.compare("새.txt").unwrap();
        assert!(
            matches!(&added, FileDiff::Text { hunks, .. } if hunks[0].iter().all(|l| l.op == "add")),
            "새 파일은 모두 더한 줄: {added:?}"
        );
        let removed = snap.compare("지울.txt").unwrap();
        assert!(
            matches!(&removed, FileDiff::Text { hunks, .. } if hunks[0].iter().all(|l| l.op == "del")),
            "지운 파일은 모두 지운 줄: {removed:?}"
        );
        assert!(matches!(
            snap.compare("그림.png").unwrap(),
            FileDiff::Image { before: Some(b), after: Some(a) } if b != a
        ));
        assert!(matches!(
            snap.compare("묶음.bin").unwrap(),
            FileDiff::Other { .. }
        ));
        assert!(
            matches!(
                snap.compare("메뉴.md").unwrap(),
                FileDiff::Text { same: true, .. }
            ),
            "안 바뀐 파일"
        );
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn compare_refuses_outside_and_secret() {
        let (base, snap) = setup("guard");
        fs::write(base.join("바깥.txt"), "밖").unwrap();
        assert!(snap.compare("../바깥.txt").is_err());
        assert!(snap.compare("/etc/hosts").is_err());
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(base.join("바깥.txt"), snap.folder.join("링크.txt"))
                .unwrap();
            assert!(
                matches!(snap.compare("링크.txt").unwrap(), FileDiff::Other { .. }),
                "링크를 따라 밖으로 나가지 않아요"
            );
        }
        assert!(matches!(
            snap.compare("api_key.txt").unwrap(),
            FileDiff::Other { reason } if reason.contains("비밀값")
        ));
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn compare_caps_very_big_changes() {
        let old: String = (0..3000).map(|i| format!("a{i}\n")).collect();
        let new: String = (0..3000).map(|i| format!("b{i}\n")).collect();
        let (hunks, cut) = hunks(&old, &new);
        assert!(cut);
        assert_eq!(hunks.iter().map(Vec::len).sum::<usize>(), LINES_MAX);
    }
}
