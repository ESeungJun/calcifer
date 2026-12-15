//! 오른쪽 파일 패널(폴더 구조)과 대화 안 사진 보기. 1.x `filepanel.py` 의 화면 아닌 부분.
//!
//! - 사진은 웹뷰가 디스크를 직접 읽지 않게 data: 주소로 넘긴다(CSP img-src 'self' data:).
//! - 넘겨도 되는 파일은 그 대화 폴더나 첨부 보관 폴더 안의 것뿐이다(링크를 따라 밖으로 나가지 않게 정규화).

use base64::Engine;
use serde::Serialize;
use std::path::{Path, PathBuf};

/// 묻지 않고 바로 여는 문서·사진·영상. 이 밖의 것(확장자 없음·실행 권한·모르는 형식·앱 묶음)은 열기 전에 묻는다.
const SAFE_OPEN: &[&str] = &[
    "txt", "md", "markdown", "rtf", "pdf", "csv", "tsv", "json", "yaml", "yml", "xml", "log",
    "html", "htm", "png", "jpg", "jpeg", "gif", "webp", "bmp", "heic", "svg", "mp3", "wav", "m4a",
    "mp4", "mov", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "hwp", "hwpx", "pages", "numbers",
    "key", "odt", "ods", "odp",
];
const IMAGE: &[&str] = &["png", "jpg", "jpeg", "gif", "webp", "bmp"];
const MAX_PREVIEW: u64 = 8 * 1024 * 1024;
const MAX_NODES: usize = 2000;

#[derive(Clone, Debug, Serialize)]
pub struct Node {
    pub name: String,
    /// 폴더 기준 상대 경로('/')
    pub rel: String,
    pub dir: bool,
    pub depth: usize,
}

fn ext(p: &Path) -> String {
    p.extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

pub fn is_image(p: &Path) -> bool {
    IMAGE.contains(&ext(p).as_str())
}

/// 열면 실행될 수 있어 먼저 물어야 하는지. 링크면 가리키는 실제 파일도 본다.
pub fn runnable(p: &Path) -> bool {
    fn risky(q: &Path) -> bool {
        if q.is_dir() {
            // 폴더는 Finder 로 열리지만 .app 같은 묶음은 실행된다
            return !ext(q).is_empty();
        }
        if !SAFE_OPEN.contains(&ext(q).as_str()) {
            return true;
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if std::fs::metadata(q).is_ok_and(|m| m.permissions().mode() & 0o111 != 0) {
                return true;
            }
        }
        false
    }
    risky(p) || std::fs::canonicalize(p).map(|r| risky(&r)).unwrap_or(false)
}

/// 폴더 구조(폴더 먼저, 이름순). 숨김·제외 폴더는 빼고 MAX_NODES 개까지.
pub fn tree(folder: &Path) -> Vec<Node> {
    let mut out = vec![];
    walk(folder, folder, 0, &mut out);
    out
}

fn walk(root: &Path, here: &Path, depth: usize, out: &mut Vec<Node>) {
    if depth > 8 || out.len() >= MAX_NODES {
        return;
    }
    let Ok(rd) = std::fs::read_dir(here) else {
        return;
    };
    let mut items: Vec<(bool, String, PathBuf)> = rd
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with('.') || name == "Thumbs.db" {
                return None;
            }
            let ft = e.file_type().ok()?;
            if ft.is_symlink() {
                return None;
            }
            let dir = ft.is_dir();
            if dir && crate::snapshot::SKIP_DIRS.contains(&name.as_str()) {
                return None;
            }
            Some((dir, name, e.path()))
        })
        .collect();
    items.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| a.1.to_lowercase().cmp(&b.1.to_lowercase()))
    });
    for (dir, name, path) in items {
        if out.len() >= MAX_NODES {
            return;
        }
        let rel = path
            .strip_prefix(root)
            .map(|r| r.to_string_lossy().replace('\\', "/"))
            .unwrap_or_default();
        out.push(Node {
            name,
            rel,
            dir,
            depth,
        });
        if dir {
            walk(root, &path, depth + 1, out);
        }
    }
}

/// path 가 roots 중 하나 안에 있는지(정규화한 뒤).
pub fn inside(path: &Path, roots: &[PathBuf]) -> bool {
    let Ok(real) = std::fs::canonicalize(path) else {
        return false;
    };
    roots
        .iter()
        .filter_map(|r| std::fs::canonicalize(r).ok())
        .any(|r| real.starts_with(&r))
}

/// 사진을 data: 주소로. 허용된 폴더 밖이거나 사진이 아니거나 크면 None.
pub fn data_url(path: &Path, roots: &[PathBuf]) -> Option<String> {
    if !is_image(path) || !inside(path, roots) {
        return None;
    }
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_PREVIEW {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    let mime = match ext(path).as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        _ => "image/png",
    };
    Some(format!(
        "data:{mime};base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tree_skips_hidden_and_heavy_folders() {
        let d = std::env::temp_dir().join(format!("calcifer-tree-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        for p in ["b/c.txt", "a.txt", ".git/x", "node_modules/y", ".hidden"] {
            let f = d.join(p);
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(f, "1").unwrap();
        }
        let t = tree(&d);
        let rels: Vec<&str> = t.iter().map(|n| n.rel.as_str()).collect();
        assert_eq!(rels, vec!["b", "b/c.txt", "a.txt"]);
        assert_eq!(t[1].depth, 1);
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn preview_only_inside_allowed_roots() {
        let d = std::env::temp_dir().join(format!("calcifer-prev-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("ok")).unwrap();
        std::fs::write(d.join("ok/a.png"), [137, 80, 78, 71]).unwrap();
        std::fs::write(d.join("b.png"), [1]).unwrap();
        let roots = vec![d.join("ok")];
        assert!(
            data_url(&d.join("ok/a.png"), &roots)
                .unwrap()
                .starts_with("data:image/png;base64,")
        );
        assert!(data_url(&d.join("b.png"), &roots).is_none());
        assert!(data_url(&d.join("ok/../b.png"), &roots).is_none());
        assert!(runnable(Path::new("x.command")) && !runnable(Path::new("x.txt")));
        assert!(runnable(Path::new("Makefile")), "확장자 없음은 묻는다");
        assert!(runnable(Path::new("x.unknownext")), "모르는 형식은 묻는다");
        std::fs::remove_dir_all(d).unwrap();
    }
}

#[cfg(all(test, unix))]
mod open_tests {
    use super::runnable;
    use std::os::unix::fs::{PermissionsExt, symlink};

    #[test]
    fn exec_bit_and_links_are_runnable() {
        let dir = std::env::temp_dir().join(format!("calcifer-open-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let script = dir.join("run.sh");
        std::fs::write(&script, "echo hi").unwrap();
        let doc = dir.join("메모.txt");
        std::fs::write(&doc, "hi").unwrap();
        assert!(!runnable(&doc));
        std::fs::set_permissions(&doc, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(runnable(&doc), "실행 권한이 있으면 묻는다");
        let link = dir.join("보기.txt");
        symlink(&script, &link).unwrap();
        assert!(
            runnable(&link),
            "안전해 보이는 이름의 링크라도 실제 파일을 본다"
        );
        std::fs::create_dir_all(dir.join("Evil.app")).unwrap();
        assert!(runnable(&dir.join("Evil.app")));
        assert!(!runnable(&dir), "보통 폴더는 묻지 않는다");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
