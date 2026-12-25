//! 그림 옮기기(이슈 249). Codex 내장 `image_gen` 이 `$CODEX_HOME/generated_images/<대화 ID>/` 에 둔 그림을
//! 쓰는 단계가 끝난 뒤 대화 폴더 `images/` 로 옮긴다. 화면을 모른다(설계서 S1).
//!
//! AI 에게 폴더 밖 복사 명령을 허락하지 않으려고 Calcifer 가 직접 옮긴다(보안 리뷰). 그래서:
//! - 이번 단계의 대화 ID 폴더 하나만 본다(다른 대화·프로젝트의 그림이 섞이지 않게). ID 꼴이 이상하면 아무것도 하지 않는다.
//! - 그림 확장자의 보통 파일만(링크는 따라가지 않는다), 한 장 50MB 까지 옮긴다.
//! - 폴더 안 `images` 가 링크면 옮기지 않는다(폴더 밖으로 쓰지 않게). 같은 이름이 있으면 `-2`, `-3` 을 붙인다.
use crate::spot::{Root, Spot};
use crate::tr;
use std::path::Path;

const EXTS: &[&str] = &["png", "jpg", "jpeg", "webp"];
const MAX: u64 = 50 * 1024 * 1024;
pub const DIR: &str = "images";

fn valid_thread(id: &str) -> bool {
    (8..=64).contains(&id.len()) && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

fn free_name(dir: &Path, name: &str) -> String {
    if !dir.join(name).exists() {
        return name.to_string();
    }
    let p = Path::new(name);
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("그림"); // i18n-ok: 파일 이름
    let ext = p.extension().and_then(|s| s.to_str()).unwrap_or("png");
    (2..)
        .map(|n| format!("{stem}-{n}.{ext}"))
        .find(|n| !dir.join(n).exists())
        .expect("빈 이름") // i18n-ok: 패닉
}

/// 옮긴 그림의 폴더 기준 경로(`images/…`). 없거나 옮길 수 없으면 빈 목록.
pub fn take_codex(codex_home: &Path, thread: &str, folder: &Path) -> Vec<String> {
    if !valid_thread(thread) {
        return vec![];
    }
    let src = codex_home.join("generated_images").join(thread);
    let Ok(entries) = std::fs::read_dir(&src) else {
        return vec![];
    };
    let mut files: Vec<_> = entries
        .flatten()
        .filter(|e| {
            let Ok(m) = std::fs::symlink_metadata(e.path()) else {
                return false;
            };
            let ext = e
                .path()
                .extension()
                .and_then(|x| x.to_str())
                .map(str::to_ascii_lowercase)
                .unwrap_or_default();
            m.is_file() && m.len() <= MAX && EXTS.contains(&ext.as_str())
        })
        .map(|e| e.path())
        .collect();
    if files.is_empty() {
        return vec![];
    }
    files.sort();
    let (Ok(root), Ok(home)) = (Root::open(folder), Root::trusted(&src)) else {
        return vec![];
    };
    let dest = folder.join(DIR);
    match std::fs::symlink_metadata(&dest) {
        Ok(m) if !m.is_dir() => return vec![],
        Ok(_) => {}
        Err(_) => {
            if Spot::new(&root, &dest)
                .and_then(|d| d.create_dir())
                .is_err()
            {
                return vec![];
            }
        }
    }
    let mut out = vec![];
    for f in files {
        let Some(name) = f.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let name = free_name(&dest, name);
        let copied = Spot::new(&home, &f)
            .and_then(|from| from.copy_file(&Spot::new(&root, &dest.join(&name))?))
            .is_ok();
        if copied {
            out.push(format!("{DIR}/{name}"));
        }
    }
    out
}

/// 옮긴 그림 안내 한 줄
pub fn note(taken: &[String]) -> Option<String> {
    (!taken.is_empty()).then(|| {
        let n = taken.len();
        let files = taken.join(", ");
        tr!(
            "AI 가 만든 그림 {n}개를 폴더에 저장했어요: {files}.",
            n,
            files
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "01a268c1-eef5-7432-abc4-54dad6d80b7d";

    fn place(name: &str) -> (std::path::PathBuf, std::path::PathBuf, std::path::PathBuf) {
        let root = std::env::temp_dir()
            .canonicalize()
            .unwrap()
            .join(format!("calcifer-images-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let home = root.join("codex");
        let folder = root.join("폴더");
        std::fs::create_dir_all(home.join("generated_images").join(ID)).unwrap();
        std::fs::create_dir_all(home.join("generated_images").join("other-thread-1234")).unwrap();
        std::fs::create_dir_all(&folder).unwrap();
        (root, home, folder)
    }

    /// 그림 저장 위치: 이번 대화의 그림만 images/ 로, 다른 대화·그림 아닌 파일은 빼고
    #[test]
    fn takes_only_this_threads_images() {
        let (root, home, folder) = place("only");
        let mine = home.join("generated_images").join(ID);
        std::fs::write(mine.join("exec-a.png"), b"png").unwrap();
        std::fs::write(mine.join("notes.txt"), b"x").unwrap();
        std::fs::write(
            home.join("generated_images/other-thread-1234/exec-b.png"),
            b"other",
        )
        .unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink("/etc/hosts", mine.join("link.png")).unwrap();
        let got = take_codex(&home, ID, &folder);
        assert_eq!(got, vec!["images/exec-a.png".to_string()]);
        assert!(!folder.join("images/exec-b.png").exists());
        // 같은 이름이 있으면 덮어쓰지 않는다
        let again = take_codex(&home, ID, &folder);
        assert_eq!(again, vec!["images/exec-a-2.png".to_string()]);
        assert_eq!(
            std::fs::read(folder.join("images/exec-a.png")).unwrap(),
            b"png"
        );
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn refuses_odd_ids_and_linked_images_dir() {
        let (root, home, folder) = place("odd");
        std::fs::write(home.join("generated_images").join(ID).join("a.png"), b"png").unwrap();
        assert!(take_codex(&home, "../x", &folder).is_empty());
        assert!(take_codex(&home, "", &folder).is_empty());
        #[cfg(unix)]
        {
            let outside = root.join("밖");
            std::fs::create_dir_all(&outside).unwrap();
            std::os::unix::fs::symlink(&outside, folder.join("images")).unwrap();
            assert!(take_codex(&home, ID, &folder).is_empty());
            assert!(!outside.join("a.png").exists(), "폴더 밖으로 쓰지 않아요");
        }
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn note_lists_files() {
        assert_eq!(note(&[]), None);
        assert!(note(&["images/a.png".into()]).unwrap().contains("1개"));
    }

    /// 폴더가 다른 곳을 가리키게 되면 그림을 넣지 않는다(이슈 502)
    #[cfg(unix)]
    #[test]
    fn moved_folder_gets_no_images() {
        let (root, home, folder) = place("moved");
        let src = home.join("generated_images").join(ID);
        std::fs::write(src.join("a.png"), "그림").unwrap();
        let out = root.join("밖");
        std::fs::create_dir_all(&out).unwrap();
        std::fs::remove_dir(&folder).unwrap();
        std::os::unix::fs::symlink(&out, &folder).unwrap();
        assert!(take_codex(&home, ID, &folder).is_empty());
        assert_eq!(std::fs::read_dir(&out).unwrap().count(), 0);
        let _ = std::fs::remove_dir_all(&root);
    }
}
