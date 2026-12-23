//! 결과 공유(#31): 대화 폴더에서 고른 파일만 zip 으로 묶는다. 1.x `share.py` 를 옮겼다.
//!
//! - 숨김 파일·폴더와 사본에서 빼는 폴더(node_modules 등)는 후보에 넣지 않는다. 링크는 따라가지 않는다.
//! - 비밀값으로 보이는 파일은 후보에는 두되 기본으로 고르지 않는다(`secret` 표시).
//! - 대화 기록·앱 설정은 대화 폴더 밖에 있어 들어가지 않는다.

use regex::Regex;
use serde::Serialize;
use std::collections::BTreeSet;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

/// 이보다 많으면 목록을 자르고 알린다.
pub const MAX_FILES: usize = 2000;

/// 사본에서 빼는 폴더·파일(1.x `snapshot.SKIP_DIRS`·`SKIP_FILES` 와 같음).
const SKIP_DIRS: &[&str] = &[
    ".git",
    ".hg",
    ".svn",
    "node_modules",
    ".venv",
    "venv",
    "__pycache__",
    ".idea",
    ".gradle",
];
const SKIP_FILES: &[&str] = &[".DS_Store", "Thumbs.db"];

const SECRET_NAMES: &[&str] = &[
    ".env",
    ".npmrc",
    ".pypirc",
    ".netrc",
    ".git-credentials",
    "id_rsa",
    "id_ed25519",
    "id_ecdsa",
    "id_dsa",
    "credentials",
    "credentials.json",
    "secrets.json",
    "secret.json",
    "service-account.json",
    "keystore.jks",
];
const SECRET_SUFFIXES: &[&str] = &[
    ".pem",
    ".key",
    ".p12",
    ".pfx",
    ".keystore",
    ".jks",
    ".kdbx",
    ".ppk",
    ".asc",
    ".gpg",
];

/// 이름에 이런 말이 들면 비밀값 파일로 본다. tokens.css(디자인 토큰)처럼 흔한 이름은 걸리지 않게 좁게 둔다.
/// memory 가 기억을 거를 때도 쓴다.
pub static SECRET_WORDS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        // i18n-ok: 비밀값 이름 검사 규칙(정규식)
        r"(?i)(secret|passw(or)?d|credential|api[_-]?key|access[_-]?token|auth[_-]?token|비밀|비번|암호)",
    )
    .expect("SECRET_WORDS")
});

/// 내용 검사(#35): 글 파일만, 앞부분만 읽는다. 사진·압축 파일·큰 파일은 읽지 않는다. `""` 는 확장자 없는 파일.
const TEXT_SUFFIXES: &[&str] = &[
    "",
    ".txt",
    ".md",
    ".csv",
    ".tsv",
    ".json",
    ".yaml",
    ".yml",
    ".toml",
    ".ini",
    ".cfg",
    ".conf",
    ".env",
    ".properties",
    ".xml",
    ".html",
    ".htm",
    ".css",
    ".js",
    ".mjs",
    ".cjs",
    ".ts",
    ".tsx",
    ".jsx",
    ".vue",
    ".svelte",
    ".py",
    ".rb",
    ".php",
    ".java",
    ".kt",
    ".swift",
    ".go",
    ".rs",
    ".c",
    ".h",
    ".cpp",
    ".cs",
    ".sh",
    ".bat",
    ".ps1",
    ".sql",
    ".gradle",
    ".plist",
];
/// 파일마다 앞부분만 읽는 양.
pub const SCAN_BYTES: u64 = 64 * 1024;
/// 이보다 큰 파일은 읽지 않는다.
pub const SCAN_MAX_SIZE: u64 = 2 * 1024 * 1024;
/// 한 번에 읽는 양. 창이 바로 떠야 해서 작은 파일(설정 파일)부터 이만큼만 본다.
pub const SCAN_BUDGET: u64 = 8 * 1024 * 1024;
/// 이 낱말이 하나도 없는 글은 정규식을 돌리지 않는다(대부분의 글이 여기서 끝난다).
const HINTS: &[&str] = &[
    "private key",
    "sk-",
    "gh",
    "github_pat_",
    "akia",
    "aiza",
    "xox",
    "key",
    "secret",
    "passw",
    "token",
];

/// 글 속 비밀값(개인 키·API 키·토큰·`password = '…'` 꼴). memory 가 기억을 거를 때도 쓴다.
pub static SECRET_TEXT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"-----BEGIN [A-Z ]*PRIVATE KEY-----",     // 개인 키
        r"|\bsk-(?:ant-|proj-)?[A-Za-z0-9_-]{20,}", // Anthropic·OpenAI 키
        r"|\bgh[pousr]_[A-Za-z0-9]{30,}",          // GitHub 토큰
        r"|\bgithub_pat_[A-Za-z0-9_]{30,}",
        r"|\bAKIA[0-9A-Z]{16}\b",          // AWS 접근 키
        r"|\bAIza[0-9A-Za-z_-]{35}",       // Google API 키
        r"|\bxox[abprs]-[A-Za-z0-9-]{10,}", // Slack 토큰
        r"|(?i:\b(?:api[_-]?key|secret|passw(?:or)?d|access[_-]?token|auth[_-]?token|client[_-]?secret)\b",
        r#"["']?\s*[:=]\s*["'][^"'\s]{8,}["'])"#, // password = '…' 꼴
    ))
    .expect("SECRET_TEXT")
});

/// 비밀값으로 본 까닭. JSON 으로는 1.x 와 같은 `"name"`·`"content"`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Why {
    /// 파일 이름으로 걸림(BY_NAME).
    Name,
    /// 파일 내용으로 걸림(BY_CONTENT).
    Content,
}

/// 공유 후보 파일 하나. `secret` 이면 기본으로 고르지 않는다.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Candidate {
    /// 대화 폴더 기준 상대 경로(`/` 구분).
    pub rel: String,
    pub size: u64,
    pub secret: bool,
    /// 비밀값으로 본 까닭. `secret` 이 아니면 `None`.
    pub why: Option<Why>,
}

impl Candidate {
    fn mark(&mut self, why: Why) {
        self.secret = true;
        self.why = Some(why);
    }
}

/// 후보 목록과 안내용 표시(1.x 가 돌려주던 세 값).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Candidates {
    pub files: Vec<Candidate>,
    /// `MAX_FILES` 를 넘어 목록을 잘랐다.
    pub cut: bool,
    /// 읽는 한도(`SCAN_BUDGET`)를 넘어 내용을 다 보지 못했다.
    pub partial: bool,
}

/// 1.x `Path(name).suffix` 와 같은 규칙: 맨 앞 점이 아니고 끝이 아닌 마지막 점부터. 없으면 `""`.
pub fn suffix(name: &str) -> &str {
    match name.rfind('.') {
        Some(i) if i > 0 && i < name.len() - 1 => &name[i..],
        _ => "",
    }
}

/// 1.x `Path(name).stem` 과 같은 규칙.
pub fn stem(name: &str) -> &str {
    match name.rfind('.') {
        Some(i) if i > 0 && i < name.len() - 1 => &name[..i],
        _ => name,
    }
}

fn base_name(rel: &str) -> &str {
    rel.rsplit(['/', '\\']).next().unwrap_or(rel)
}

/// 공유에서 빼는 이름인지: 숨김(점으로 시작)·사본에서 빼는 폴더·파일(같은 와이파이로 보여 주기, 이슈 142).
pub fn skipped(name: &str) -> bool {
    name.starts_with('.') || SKIP_DIRS.contains(&name) || SKIP_FILES.contains(&name)
}

/// 비밀값이 들었을 법한 파일인지(이름으로만 본다).
pub fn secret(rel: &str) -> bool {
    // 맥은 한글 이름을 풀어 쓴 꼴(NFD)로 줄 수 있다. 모아 쓴 꼴(NFC)로 맞춰야 '비밀·비번·암호'가 걸린다(이슈 418)
    use unicode_normalization::UnicodeNormalization;
    let name = base_name(rel).nfc().collect::<String>().to_lowercase();
    if SECRET_NAMES.contains(&name.as_str()) || name.starts_with(".env") {
        return true;
    }
    if SECRET_SUFFIXES.contains(&suffix(&name)) {
        return true;
    }
    SECRET_WORDS.is_match(stem(&name))
}

/// 내용 검사 대상인지: 글 파일이고 너무 크지 않다.
fn scannable(rel: &str, size: u64) -> bool {
    TEXT_SUFFIXES.contains(&suffix(base_name(rel)).to_lowercase().as_str()) && size <= SCAN_MAX_SIZE
}

/// 글 파일 앞부분에 비밀값처럼 보이는 글이 있는지. 읽지 못하면 false.
pub fn secret_text(path: &Path, size: u64) -> bool {
    fs::File::open(path).is_ok_and(|f| secret_text_in(path, size, f))
}

/// [`secret_text`] 와 같고, 이미 연 파일에서 읽는다(확인한 파일과 내주는 파일이 같게, 이슈 430)
pub fn secret_text_in(path: &Path, size: u64, from: impl Read) -> bool {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy())
        .unwrap_or_default();
    if !scannable(&name, size) {
        return false;
    }
    let mut bytes = Vec::new();
    if from.take(SCAN_BYTES).read_to_end(&mut bytes).is_err() {
        return false;
    }
    // 1.x `decode("utf8", "ignore")`: 깨진 바이트는 버린다(끝에서 잘린 글자 포함).
    let text: String = bytes.utf8_chunks().map(|c| c.valid()).collect();
    let lower = text.to_lowercase();
    if !HINTS.iter().any(|h| lower.contains(h)) {
        return false;
    }
    SECRET_TEXT.is_match(&text)
}

/// 대화 폴더의 공유 후보. 숨김(점으로 시작) 파일·폴더와 제외 폴더는 빼되,
/// `.env` 처럼 비밀값 파일은 숨김이어도 넣어서 '빠졌다'는 걸 사용자가 볼 수 있게 한다(기본 해제).
/// 내용 검사는 목록에 남은 파일만, 작은 파일부터 `SCAN_BUDGET` 까지 읽는다.
pub fn candidates(folder: &Path) -> Candidates {
    candidates_within(folder, SCAN_BUDGET)
}

fn candidates_within(folder: &Path, budget: u64) -> Candidates {
    let mut found = walk(folder);
    found.sort_by(|a, b| a.rel.cmp(&b.rel));
    let cut = found.len() > MAX_FILES;
    found.truncate(MAX_FILES);
    let mut order: Vec<usize> = (0..found.len())
        .filter(|&i| found[i].why.is_none())
        .collect();
    order.sort_by_key(|&i| found[i].size);
    let (mut budget, mut partial) = (budget, false);
    for i in order {
        let entry = &mut found[i];
        if !scannable(&entry.rel, entry.size) {
            continue;
        }
        let cost = entry.size.min(SCAN_BYTES);
        if cost > budget {
            partial = true;
            break;
        }
        budget -= cost;
        if secret_text(&folder.join(&entry.rel), entry.size) {
            entry.mark(Why::Content);
        }
    }
    Candidates {
        files: found,
        cut,
        partial,
    }
}

/// 폴더를 훑어 후보(이름 검사까지)를 모은다. 링크는 따라가지 않는다.
/// 이름이 UTF-8 이 아닌 파일은 zip 이름으로 옮길 수 없어 뺀다.
fn walk(root: &Path) -> Vec<Candidate> {
    let mut found = Vec::new();
    let mut stack = vec![(root.to_path_buf(), String::new())];
    while let Some((here, prefix)) = stack.pop() {
        let Ok(read) = fs::read_dir(&here) else {
            continue;
        };
        let mut entries: Vec<_> = read.flatten().collect();
        entries.sort_by_key(|e| e.file_name());
        for entry in entries {
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let os_name = entry.file_name();
            let Some(name) = os_name.to_str() else {
                continue;
            };
            if kind.is_symlink() {
                continue;
            }
            let hidden = name.starts_with('.');
            let rel = format!("{prefix}{name}");
            if kind.is_dir() {
                if !hidden && !SKIP_DIRS.contains(&name) {
                    stack.push((entry.path(), format!("{rel}/")));
                }
            } else if kind.is_file() && !SKIP_FILES.contains(&name) {
                let by_name = secret(&rel);
                if hidden && !by_name {
                    continue;
                }
                let Ok(meta) = entry.metadata() else { continue };
                let why = by_name.then_some(Why::Name);
                found.push(Candidate {
                    rel,
                    size: meta.len(),
                    secret: by_name,
                    why,
                });
            }
        }
    }
    found
}

/// 없는 파일이어도 쓸 수 있는 절대 경로(1.x `Path.resolve()` 처럼 있는 부분까지 링크를 푼다).
fn resolve(path: &Path) -> PathBuf {
    if let Ok(real) = path.canonicalize() {
        return real;
    }
    match (path.parent(), path.file_name()) {
        (Some(parent), Some(name)) => resolve(if parent.as_os_str().is_empty() {
            Path::new(".")
        } else {
            parent
        })
        .join(name),
        _ => path.to_path_buf(),
    }
}

/// `rels`(상대 경로)만 `target` 에 묶는다. 폴더 밖이거나 링크·없는 파일은 건너뛴다. 넣은 수를 돌려준다.
/// `<target>.part` 에 쓴 뒤 이름을 바꿔, 실패해도 반쯤 쓴 zip 이 남지 않는다.
pub fn make_zip(folder: &Path, rels: &[String], target: &Path) -> Result<usize, String> {
    let root = folder
        .canonicalize()
        .map_err(|e| crate::tr!("대화 폴더를 열지 못했어요: {e}", e = e))?;
    let mut part = target.as_os_str().to_owned();
    part.push(".part");
    let part = PathBuf::from(part);
    let result = write_zip(folder, &root, rels, target, &part);
    match result {
        Ok(count) => match fs::rename(&part, target) {
            Ok(()) => Ok(count),
            Err(e) => {
                let _ = fs::remove_file(&part);
                Err(crate::tr!("zip 파일을 저장하지 못했어요: {e}", e = e))
            }
        },
        Err(e) => {
            let _ = fs::remove_file(&part);
            Err(crate::tr!("zip 파일을 만들지 못했어요: {e}", e = e))
        }
    }
}

fn write_zip(
    folder: &Path,
    root: &Path,
    rels: &[String],
    target: &Path,
    part: &Path,
) -> std::io::Result<usize> {
    use zip::write::SimpleFileOptions;
    let mut zip = zip::ZipWriter::new(fs::File::create(part)?);
    let skip = [resolve(target), resolve(part)]; // 결과 zip 을 같은 폴더에 저장할 때 자기 자신은 넣지 않는다
    let mut count = 0;
    for rel in rels.iter().collect::<BTreeSet<_>>() {
        let path = folder.join(rel);
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if !meta.is_file() {
            continue; // 링크·폴더·없는 파일
        }
        let real = resolve(&path);
        if skip.contains(&real) {
            continue;
        }
        // 폴더 밖이면 건너뛴다. zip 안 이름도 풀린 경로에서 만들어 `..` 이 들어가지 않게 한다.
        let Some(name) = real.strip_prefix(root).ok().and_then(zip_name) else {
            continue;
        };
        let mut options = SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated)
            .large_file(meta.len() >= u64::from(u32::MAX));
        if let Some(time) = meta.modified().ok().and_then(zip_time) {
            options = options.last_modified_time(time);
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            options = options.unix_permissions(meta.permissions().mode());
        }
        zip.start_file(name, options)?;
        std::io::copy(&mut fs::File::open(&path)?, &mut zip)?;
        count += 1;
    }
    zip.finish()?;
    Ok(count)
}

/// 폴더 안 상대 경로를 zip 이름(`/` 구분)으로. 비었거나 UTF-8 이 아니면 None.
fn zip_name(rel: &Path) -> Option<String> {
    let parts: Option<Vec<&str>> = rel.components().map(|c| c.as_os_str().to_str()).collect();
    let parts = parts?;
    (!parts.is_empty()).then(|| parts.join("/"))
}

fn zip_time(time: std::time::SystemTime) -> Option<zip::DateTime> {
    use chrono::{Datelike, Timelike};
    let t = chrono::DateTime::<chrono::Local>::from(time);
    zip::DateTime::from_date_and_time(
        u16::try_from(t.year()).ok()?,
        t.month() as u8,
        t.day() as u8,
        t.hour() as u8,
        t.minute() as u8,
        t.second() as u8,
    )
    .ok()
}

/// 목록에 보일 크기 글(1.x `size_text`): 1MB 이상은 `1.5MB`, 그 밖은 최소 `1KB`.
pub fn size_text(n: u64) -> String {
    if n >= 1024 * 1024 {
        format!("{:.1}MB", n as f64 / 1024.0 / 1024.0)
    } else {
        format!("{}KB", (n / 1024).max(1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    struct Temp(PathBuf);
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// 1.x 시험과 같은 대화 폴더(`가게`)를 만든다.
    fn setup(name: &str) -> (Temp, PathBuf) {
        let tmp =
            std::env::temp_dir().join(format!("calcifer-share-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let folder = tmp.join("가게");
        for (rel, text) in [
            ("index.html", "<p>메뉴</p>"),
            ("css/tokens.css", "a{}"),
            ("menu.txt", "김밥"),
            (".env", "KEY=1"),
            ("server.pem", "x"),
            ("db_password.txt", "x"),
            (".hidden.txt", "숨김"),
            ("node_modules/lib.js", "x"),
            (".git/config", "x"),
            ("사진/김밥.png", "x"),
        ] {
            write(&folder.join(rel), text);
        }
        (Temp(tmp), folder)
    }

    fn write(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn whys(found: &Candidates) -> std::collections::HashMap<String, Option<Why>> {
        found.files.iter().map(|c| (c.rel.clone(), c.why)).collect()
    }

    fn names(zip_path: &Path) -> Vec<String> {
        let mut archive = zip::ZipArchive::new(fs::File::open(zip_path).unwrap()).unwrap();
        let mut out: Vec<String> = (0..archive.len())
            .map(|i| archive.by_index(i).unwrap().name().unwrap().to_string())
            .collect();
        out.sort();
        out
    }

    /// 풀어 쓴 한글 이름(NFD, 맥 파일 이름)도 비밀값 이름으로 본다(이슈 418)
    #[test]
    fn decomposed_korean_secret_name_is_caught() {
        use unicode_normalization::UnicodeNormalization;
        let nfd: String = "메모/비밀.txt".nfd().collect();
        assert_ne!(nfd, "메모/비밀.txt");
        assert!(secret(&nfd));
    }

    #[test]
    fn candidates_skip_hidden_but_show_secrets() {
        // 후보: 숨김·제외 폴더는 빠지고, 비밀값 파일은 숨김이어도 보이되 표시가 붙어요.
        let (_tmp, folder) = setup("candidates");
        let found = candidates(&folder);
        assert!(!found.partial && !found.cut);
        let rels: Vec<&str> = found.files.iter().map(|c| c.rel.as_str()).collect();
        assert_eq!(
            rels,
            [
                ".env",
                "css/tokens.css",
                "db_password.txt",
                "index.html",
                "menu.txt",
                "server.pem",
                "사진/김밥.png"
            ]
        );
        let secrets: Vec<&str> = found
            .files
            .iter()
            .filter(|c| c.secret)
            .map(|c| c.rel.as_str())
            .collect();
        assert_eq!(secrets, [".env", "db_password.txt", "server.pem"]);
        assert!(found.files.iter().all(|c| c.secret == c.why.is_some()));
    }

    #[test]
    fn secret_names() {
        for name in [
            ".env.local",
            "id_rsa",
            "credentials.json",
            "api_key.txt",
            "비밀번호.txt",
            "cert.p12",
            "sub/.npmrc",
        ] {
            assert!(secret(name), "{name}");
        }
        for name in [
            "tokens.css",
            "index.html",
            "keyboard.png",
            "README.md",
            "passport-photo.jpg",
        ] {
            assert!(!secret(name), "{name}");
        }
    }

    #[test]
    fn python_suffix_rules() {
        assert_eq!((suffix(".env"), stem(".env")), ("", ".env"));
        assert_eq!((suffix("a.tar.gz"), stem("a.tar.gz")), (".gz", "a.tar"));
        assert_eq!((suffix("a."), stem("a.")), ("", "a."));
        assert_eq!((suffix("사진.PNG"), stem("사진.PNG")), (".PNG", "사진"));
    }

    #[cfg(unix)]
    #[test]
    fn zip_only_picked() {
        // zip: 고른 파일만 들어가고 폴더 밖 경로·링크는 건너뛰어요.
        let (tmp, folder) = setup("zip");
        let outside = tmp.0.join("밖.txt");
        fs::write(&outside, "밖").unwrap();
        std::os::unix::fs::symlink(&outside, folder.join("link.txt")).unwrap();
        let out = tmp.0.join("결과.zip");
        let rels: Vec<String> = [
            "index.html",
            "사진/김밥.png",
            "link.txt",
            "../밖.txt",
            "없는.txt",
            "css/../menu.txt",
        ]
        .map(String::from)
        .into();
        assert_eq!(make_zip(&folder, &rels, &out), Ok(3));
        assert_eq!(names(&out), ["index.html", "menu.txt", "사진/김밥.png"]);
        let mut archive = zip::ZipArchive::new(fs::File::open(&out).unwrap()).unwrap();
        let mut text = String::new();
        archive
            .by_name("index.html")
            .unwrap()
            .read_to_string(&mut text)
            .unwrap();
        assert_eq!(text, "<p>메뉴</p>");
        assert!(!tmp.0.join("결과.zip.part").exists());
    }

    #[test]
    fn zip_inside_folder_skips_itself() {
        let (_tmp, folder) = setup("self");
        let out = folder.join("결과.zip");
        fs::write(&out, b"old").unwrap();
        let rels = vec!["menu.txt".to_string(), "결과.zip".to_string()];
        assert_eq!(make_zip(&folder, &rels, &out), Ok(1));
        assert_eq!(names(&out), ["menu.txt"]);
    }

    #[test]
    fn zip_failure_leaves_no_part() {
        let (tmp, folder) = setup("fail");
        let out = tmp.0.join("없는 폴더").join("결과.zip");
        assert!(make_zip(&folder, &["menu.txt".to_string()], &out).is_err());
        assert!(!out.exists());
        assert!(make_zip(&tmp.0.join("없는 대화"), &[], &tmp.0.join("x.zip")).is_err());
    }

    #[test]
    fn secret_in_content() {
        // 내용 비밀값: 글 파일 안에 키·비밀번호 줄이 있으면 기본 해제되고, 이름으로 걸린 것과 까닭이 달라요.
        let (_tmp, folder) = setup("content");
        write(
            &folder.join("config.js"),
            &format!("const API_KEY = 'sk-ant-api03-{}';\n", "x".repeat(40)),
        );
        write(
            &folder.join("settings.json"),
            r#"{"password": "hunter2hunter"}"#,
        );
        write(
            &folder.join("app.js"),
            "const token = getToken();\npassword = input()\n",
        );
        let found = whys(&candidates(&folder));
        assert_eq!(found["config.js"], Some(Why::Content));
        assert_eq!(found["settings.json"], Some(Why::Content));
        assert_eq!(found["app.js"], None);
        assert_eq!(found[".env"], Some(Why::Name));
        assert_eq!(found["index.html"], None);
        assert_eq!(serde_json::to_value(Why::Content).unwrap(), "content");
    }

    #[test]
    fn scan_limits() {
        // 내용 검사 한도: 사진·모르는 종류·큰 파일은 읽지 않아요.
        let (_tmp, folder) = setup("limits");
        let key = "-----BEGIN RSA PRIVATE KEY-----\n";
        write(&folder.join("photo.png"), key);
        write(&folder.join("data.bin"), key);
        let mut big = fs::File::create(folder.join("big.txt")).unwrap();
        big.write_all(key.as_bytes()).unwrap();
        big.write_all(&vec![b'x'; SCAN_MAX_SIZE as usize + 1])
            .unwrap();
        drop(big);
        write(&folder.join("small.txt"), key);
        let found = candidates(&folder);
        let why = whys(&found);
        assert_eq!(why["small.txt"], Some(Why::Content));
        for name in ["photo.png", "data.bin", "big.txt"] {
            assert_eq!(why[name], None, "{name}");
            let c = found.files.iter().find(|c| c.rel == name).unwrap();
            assert!(!scannable(&c.rel, c.size), "{name} 은 읽지 않아요");
        }
    }

    #[test]
    fn scan_budget() {
        // 내용 검사 한도: 작은 파일부터 읽고, 한도를 넘으면 큰 파일은 건너뛰고 알려요.
        let (_tmp, folder) = setup("budget");
        let key = "password = 'hunter2hunter'\n";
        write(&folder.join("small.cfg"), key);
        write(
            &folder.join("large.txt"),
            &format!("{key}{}", "x".repeat(5000)),
        );
        let found = candidates_within(&folder, 2000);
        let why = whys(&found);
        assert_eq!(why["small.cfg"], Some(Why::Content));
        assert_eq!(why["large.txt"], None);
        assert!(found.partial);
    }

    #[test]
    fn size_text_like_1x() {
        assert_eq!(size_text(10), "1KB");
        assert_eq!(size_text(5 * 1024), "5KB");
        assert_eq!(size_text(1536 * 1024), "1.5MB");
    }
}
