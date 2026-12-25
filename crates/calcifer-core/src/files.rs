//! 오른쪽 파일 패널(폴더 구조)과 대화 안 사진 보기. 1.x `filepanel.py` 의 화면 아닌 부분.
//!
//! - 사진은 웹뷰가 디스크를 직접 읽지 않게 data: 주소로 넘긴다(CSP img-src 'self' data:).
//! - 넘겨도 되는 파일은 그 대화 폴더나 첨부 보관 폴더 안의 것뿐이다(링크를 따라 밖으로 나가지 않게 정규화).
//! - 패널 안 보기(`peek`, #204)는 대화 폴더 안 파일을 종류별로 앞부분만 읽는다.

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

/// 허용된 폴더의 파일을 못 여는 까닭: 없어졌는지, 폴더 밖인지(이슈 469)
pub fn refused(path: &Path, roots: &[PathBuf]) -> &'static str {
    let plain = !path
        .components()
        .any(|c| c == std::path::Component::ParentDir);
    let gone = std::fs::symlink_metadata(path).is_err();
    if gone && plain && roots.iter().any(|r| path.starts_with(r)) {
        crate::tr!("파일이 없어요. 되돌렸거나 지웠을 수 있어요.")
    } else {
        crate::tr!("이 대화 폴더 밖의 파일은 열 수 없어요.")
    }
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

/// 패널 안 보기(#204)에서 글로 읽을 앞부분 크기
const PEEK_TEXT: u64 = 200 * 1024;
/// 표로 보일 줄·칸 수
const PEEK_ROWS: usize = 500;
const PEEK_COLS: usize = 50;
/// 미리보기 창(#141)으로 넘기는 형식(앱 창 CSP 는 frame·object 를 막는다)
const PAGE: &[&str] = &["html", "htm", "xhtml", "pdf"];

/// 오른쪽 패널에서 파일 하나를 보는 자료(#204). 화면은 `kind` 로 나눠 그린다.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Peek {
    /// 글. 마크다운이면 답과 같은 변환기로 만든 `html` 도 준다. `cut` 이면 앞부분만
    Text {
        text: String,
        html: Option<String>,
        cut: bool,
    },
    /// CSV·TSV 의 앞 줄들(첫 줄이 머리)
    Table { rows: Vec<Vec<String>>, cut: bool },
    /// 사진 data: 주소
    Image { url: String },
    /// 엑셀·워드·PPT 에서 뽑은 글(첨부 읽기와 같은 추출)
    Office { text: String },
    /// 웹페이지·PDF: 미리보기 창으로 연다
    Page,
    /// 여기서 보여 주지 않는 파일. 이유를 쉬운 말로
    Other { reason: String },
}

fn other(reason: &str) -> Peek {
    Peek::Other {
        reason: reason.to_string(),
    }
}

/// `path`(대화 폴더 `root` 안)를 패널에서 볼 자료로. 폴더 밖이면 None.
/// 숨김 이름이 든 경로와 비밀값이 들었을 법한 이름은 내용을 읽지 않는다.
pub fn peek(path: &Path, root: &Path) -> Option<Peek> {
    let under = path.strip_prefix(root).is_ok_and(|r| {
        r.components()
            .all(|c| matches!(c, std::path::Component::Normal(_)))
    });
    if under && std::fs::symlink_metadata(path).is_err() {
        return Some(other(crate::tr!(
            "파일을 찾지 못했어요. 지워졌거나 이름이 바뀌었을 수 있어요."
        )));
    }
    if !inside(path, &[root.to_path_buf()]) {
        return None;
    }
    let real = std::fs::canonicalize(path).ok()?;
    let base = std::fs::canonicalize(root).ok()?;
    let rel = real.strip_prefix(&base).ok()?;
    let rel_s = rel.to_string_lossy().replace('\\', "/");
    if rel
        .components()
        .any(|c| c.as_os_str().to_string_lossy().starts_with('.'))
    {
        return Some(other(crate::tr!("숨김 파일은 여기서 보여 주지 않아요.")));
    }
    if crate::share::secret(&rel_s) {
        return Some(other(crate::tr!(
            "비밀값이 들었을 수 있는 파일이라 여기서 보여 주지 않아요. 꼭 봐야 하면 '앱에서 열기'를 눌러 주세요."
        )));
    }
    let meta = std::fs::metadata(&real).ok()?;
    if !meta.is_file() {
        return Some(other(crate::tr!("파일이 아니에요.")));
    }
    let e = ext(&real);
    if PAGE.contains(&e.as_str()) {
        return Some(Peek::Page);
    }
    if is_image(&real) {
        return Some(match data_url(&real, &[base]) {
            Some(url) => Peek::Image { url },
            None => other(crate::tr!("사진이 커서(8MB 넘음) 여기서 보여 주지 않아요.")),
        });
    }
    if matches!(e.as_str(), "docx" | "xlsx" | "pptx") {
        return Some(match crate::office::extract(&real) {
            Some(text) => Peek::Office { text },
            None => other(crate::tr!("이 문서에서 글을 읽지 못했어요.")),
        });
    }
    let (text, cut) = match read_text(&real, PEEK_TEXT) {
        Some(t) => t,
        None => {
            return Some(other(crate::tr!(
                "글로 된 파일이 아니라 여기서 보여 주지 않아요."
            )));
        }
    };
    Some(match e.as_str() {
        "csv" | "tsv" => {
            let (rows, more) = table(&text, if e == "tsv" { b'\t' } else { b',' });
            Peek::Table {
                rows,
                cut: cut || more,
            }
        }
        _ => Peek::Text {
            html: matches!(e.as_str(), "md" | "markdown").then(|| crate::markdown::render(&text)),
            text,
            cut,
        },
    })
}

/// 앞 `max` 바이트를 글로 읽는다. 글이 아니면(그림·압축 등) None. (글, 뒤가 더 있는지)
pub(crate) fn read_text(path: &Path, max: u64) -> Option<(String, bool)> {
    use std::io::Read;
    let file = std::fs::File::open(path).ok()?;
    let cut = file.metadata().ok()?.len() > max;
    let mut bytes = Vec::new();
    file.take(max).read_to_end(&mut bytes).ok()?;
    Some((decode(&bytes, cut)?, cut))
}

/// 바이트를 글로 푼다: UTF-16(BOM 이 있을 때) → UTF-8 → CP949(한국 윈도 엑셀 CSV, 이슈 425).
/// `cut` 이면 끝에서 반으로 잘린 글자를 버린다. 0 바이트가 있으면 글이 아니다.
fn decode(bytes: &[u8], cut: bool) -> Option<String> {
    let utf16 = match bytes {
        [0xff, 0xfe, ..] => Some(encoding_rs::UTF_16LE),
        [0xfe, 0xff, ..] => Some(encoding_rs::UTF_16BE),
        _ => None,
    };
    if let Some(kind) = utf16 {
        let (text, broken) = kind.decode_with_bom_removal(bytes);
        let text = text.trim_end_matches(char::REPLACEMENT_CHARACTER);
        // 잘리지 않았는데 깨졌으면 앞 두 바이트만 우연히 같은 다른 파일이다
        return ((cut || !broken) && !text.contains('\0')).then(|| text.to_string());
    }
    if bytes.contains(&0) {
        return None;
    }
    let utf8: String = bytes.utf8_chunks().map(|c| c.valid()).collect();
    // 깨진 곳보다 세 바이트 넘는 온전한 글자(한글 등)가 많으면 몇 바이트만 깨진 UTF-8 이다
    let mut broken = bytes
        .utf8_chunks()
        .filter(|c| !c.invalid().is_empty())
        .count();
    if cut && std::str::from_utf8(bytes).is_err_and(|e| e.error_len().is_none()) {
        broken = 0; // 끝 글자만 반으로 잘렸다
    }
    if broken > utf8.chars().filter(|c| c.len_utf8() > 2).count() {
        let cp949 = |b| encoding_rs::EUC_KR.decode_without_bom_handling_and_without_replacement(b);
        let front = || cut.then(|| cp949(&bytes[..bytes.len() - 1])).flatten();
        if let Some(text) = cp949(bytes).or_else(front) {
            return Some(text.into_owned());
        }
    }
    Some(utf8)
}

/// 따옴표("")를 아는 간단한 CSV 읽기. (줄들, 더 있는지)
fn table(text: &str, sep: u8) -> (Vec<Vec<String>>, bool) {
    let sep = sep as char;
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut cell = String::new();
    let mut quoted = false;
    let mut chars = text.trim_start_matches('\u{feff}').chars().peekable();
    while let Some(c) = chars.next() {
        if quoted {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    cell.push('"');
                    chars.next();
                } else {
                    quoted = false;
                }
            } else {
                cell.push(c);
            }
        } else if c == '"' && cell.is_empty() {
            quoted = true;
        } else if c == sep {
            if row.len() < PEEK_COLS {
                row.push(std::mem::take(&mut cell));
            } else {
                cell.clear();
            }
        } else if c == '\n' || c == '\r' {
            if c == '\r' && chars.peek() == Some(&'\n') {
                chars.next();
            }
            if row.len() < PEEK_COLS {
                row.push(std::mem::take(&mut cell));
            }
            cell.clear();
            rows.push(std::mem::take(&mut row));
            if rows.len() >= PEEK_ROWS {
                return (rows, chars.next().is_some());
            }
        } else {
            cell.push(c);
        }
    }
    if !cell.is_empty() || !row.is_empty() {
        if row.len() < PEEK_COLS {
            row.push(cell);
        }
        rows.push(row);
    }
    (rows, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_file_is_not_called_outside() {
        let root = [PathBuf::from("/없는 폴더")];
        let said = |p: &str| refused(Path::new(p), &root);
        assert!(said("/없는 폴더/a.html").starts_with("파일이 없어요"));
        for p in ["/다른 폴더/a.html", "/없는 폴더/../a.html"] {
            assert!(said(p).contains("폴더 밖"), "{p}");
        }
    }

    fn peek_dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("calcifer-peek-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn peek_shows_each_kind() {
        let d = peek_dir("kinds");
        std::fs::write(d.join("메뉴.md"), "# 메뉴\n- 라떼").unwrap();
        std::fs::write(d.join("a.txt"), "안녕").unwrap();
        std::fs::write(
            d.join("가격.csv"),
            "이름,가격\n\"라떼, 큰 것\",\"5,000\"\r\n\"말\"\"차\",3000",
        )
        .unwrap();
        std::fs::write(d.join("표.tsv"), "a\tb\n1\t2\n").unwrap();
        std::fs::write(d.join("index.html"), "<p>").unwrap();
        std::fs::write(d.join("문서.pdf"), "%PDF").unwrap();
        std::fs::write(d.join("그림.png"), [0x89, b'P', b'N', b'G', 0]).unwrap();
        std::fs::write(d.join("묶음.zip"), [b'P', b'K', 0, 0]).unwrap();
        assert_eq!(
            peek(&d.join("메뉴.md"), &d),
            Some(Peek::Text {
                text: "# 메뉴\n- 라떼".into(),
                html: Some(crate::markdown::render("# 메뉴\n- 라떼")),
                cut: false
            })
        );
        assert!(matches!(
            peek(&d.join("a.txt"), &d),
            Some(Peek::Text { html: None, .. })
        ));
        assert_eq!(
            peek(&d.join("가격.csv"), &d),
            Some(Peek::Table {
                rows: vec![
                    vec!["이름".into(), "가격".into()],
                    vec!["라떼, 큰 것".into(), "5,000".into()],
                    vec!["말\"차".into(), "3000".into()],
                ],
                cut: false,
            })
        );
        assert_eq!(
            peek(&d.join("표.tsv"), &d),
            Some(Peek::Table {
                rows: vec![vec!["a".into(), "b".into()], vec!["1".into(), "2".into()]],
                cut: false
            })
        );
        assert_eq!(peek(&d.join("index.html"), &d), Some(Peek::Page));
        assert_eq!(peek(&d.join("문서.pdf"), &d), Some(Peek::Page));
        assert!(
            matches!(peek(&d.join("그림.png"), &d), Some(Peek::Image { url }) if url.starts_with("data:image/png;base64,"))
        );
        assert!(
            matches!(peek(&d.join("묶음.zip"), &d), Some(Peek::Other { .. })),
            "글이 아닌 파일"
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    /// 한국 윈도 엑셀이 저장한 CP949·유니코드 텍스트(UTF-16)도 한글로 보여요(이슈 425).
    #[test]
    fn peek_reads_korean_windows_files() {
        let d = peek_dir("cp949");
        // "이름,가격\r\n라떼,5000\r\n똠방,1" ('똠'은 EUC-KR 에 없고 CP949 에만 있는 글자)
        let csv =
            b"\xc0\xcc\xb8\xa7,\xb0\xa1\xb0\xdd\r\n\xb6\xf3\xb6\xbc,5000\r\n\x8c\x63\xb9\xe6,1";
        std::fs::write(d.join("가격.csv"), csv).unwrap();
        let rows = |v: &[[&str; 2]]| v.iter().map(|r| r.map(String::from).to_vec()).collect();
        assert_eq!(
            peek(&d.join("가격.csv"), &d),
            Some(Peek::Table {
                rows: rows(&[["이름", "가격"], ["라떼", "5000"], ["똠방", "1"]]),
                cut: false
            })
        );
        let text = |name: &str| match peek(&d.join(name), &d) {
            Some(Peek::Text { text, .. }) => text,
            other => panic!("{name}: {other:?}"),
        };
        let utf16: Vec<u8> = "\u{feff}이름\t가격"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        std::fs::write(d.join("유니코드.txt"), utf16).unwrap();
        assert_eq!(
            text("유니코드.txt").trim_start_matches('\u{feff}'),
            "이름\t가격"
        );
        // 200KB 에서 글자가 반으로 잘려도 앞부분은 한글로 읽는다
        std::fs::write(
            d.join("긴.txt"),
            [b"a".to_vec(), b"\xb0\xa1".repeat(150_000)].concat(),
        )
        .unwrap();
        let long = text("긴.txt");
        assert!(long.len() > 1000 && long[1..].chars().all(|c| c == '가'));
        // 200KB 에서 한글이 반으로 잘린 UTF-8 은 끝 글자만 버린다(남은 두 바이트가 CP949 한자로 읽히지 않게)
        let ascii = [vec![b'a'; PEEK_TEXT as usize - 2], "가나".into()].concat();
        std::fs::write(d.join("영문.txt"), ascii).unwrap();
        assert!(text("영문.txt").chars().all(|c| c == 'a'));
        // 앞 두 바이트만 UTF-16 표시와 같은 파일은 글로 보지 않는다
        std::fs::write(d.join("자료.bin"), [0xff, 0xfe, 0, 0, 1, 0]).unwrap();
        assert!(matches!(
            peek(&d.join("자료.bin"), &d),
            Some(Peek::Other { .. })
        ));
        // 몇 바이트만 깨진 UTF-8 한글은 CP949 로 잘못 읽지 않는다
        std::fs::write(
            d.join("깨짐.txt"),
            ["라떼와 말차".as_bytes(), b"\xb0", " 주문".as_bytes()].concat(),
        )
        .unwrap();
        assert_eq!(text("깨짐.txt"), "라떼와 말차 주문");
    }

    #[test]
    fn peek_refuses_outside_hidden_and_secret() {
        let d = peek_dir("guard");
        let out = peek_dir("guard-out");
        std::fs::write(out.join("바깥.txt"), "밖").unwrap();
        std::fs::create_dir_all(d.join(".git")).unwrap();
        std::fs::write(d.join(".git/config"), "x").unwrap();
        std::fs::write(d.join(".env"), "KEY=1").unwrap();
        std::fs::write(d.join("api_key.txt"), "sk-1").unwrap();
        assert_eq!(peek(&out.join("바깥.txt"), &d), None, "폴더 밖");
        assert!(
            matches!(peek(&d.join("없는.txt"), &d), Some(Peek::Other { reason }) if reason.contains("찾지 못했어요")),
            "지워진 파일"
        );
        assert_eq!(
            peek(&d.join("../없는.txt"), &d),
            None,
            "../ 로 밖은 있든 없든 거절"
        );
        assert_eq!(
            peek(
                &d.join("../")
                    .join(out.file_name().unwrap())
                    .join("바깥.txt"),
                &d
            ),
            None,
            "../ 로 밖"
        );
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(out.join("바깥.txt"), d.join("링크.txt")).unwrap();
            assert_eq!(peek(&d.join("링크.txt"), &d), None, "링크를 따라 밖");
        }
        for hidden in [".git/config", ".env"] {
            assert!(
                matches!(peek(&d.join(hidden), &d), Some(Peek::Other { .. })),
                "{hidden}"
            );
        }
        assert!(
            matches!(peek(&d.join("api_key.txt"), &d), Some(Peek::Other { reason }) if reason.contains("비밀값"))
        );
        let _ = std::fs::remove_dir_all(&d);
        let _ = std::fs::remove_dir_all(&out);
    }

    #[test]
    fn peek_reads_only_the_front_of_big_files() {
        let d = peek_dir("big");
        // 잘림: 글은 앞 200KB, 끝에서 잘린 한글 조각은 버린다
        std::fs::write(d.join("긴.txt"), "가".repeat(100_000)).unwrap();
        let Some(Peek::Text { text, cut, .. }) = peek(&d.join("긴.txt"), &d) else {
            panic!()
        };
        assert!(cut);
        assert!(text.len() <= PEEK_TEXT as usize && text.chars().all(|c| c == '가'));
        let mut csv = String::new();
        for i in 0..(PEEK_ROWS + 10) {
            csv.push_str(&format!("{i},x\n"));
        }
        std::fs::write(d.join("긴.csv"), csv).unwrap();
        let Some(Peek::Table { rows, cut }) = peek(&d.join("긴.csv"), &d) else {
            panic!()
        };
        assert!(cut);
        assert_eq!(rows.len(), PEEK_ROWS);
        let wide = (0..PEEK_COLS + 5)
            .map(|i| i.to_string())
            .collect::<Vec<_>>()
            .join(",");
        std::fs::write(d.join("넓은.csv"), wide).unwrap();
        let Some(Peek::Table { rows, .. }) = peek(&d.join("넓은.csv"), &d) else {
            panic!()
        };
        assert_eq!(rows[0].len(), PEEK_COLS);
        let _ = std::fs::remove_dir_all(&d);
    }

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
    // i18n-ok-begin: 시험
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
    // i18n-ok-end
}
