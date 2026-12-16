//! 엑셀·워드·파워포인트 첨부를 글로 바꾼 사본과 문서 만들기(이슈 139).
//!
//! 읽기: AI 프로그램은 사진·PDF·글 파일은 바로 읽지만 docx·xlsx·pptx 는 읽지 못한다. 첨부를 보관할 때 글만 뽑아
//! 같은 폴더에 `<이름>.글.txt` 로 두고, AI 에게는 그 사본을 읽으라고 알린다. 원본은 그대로 둔다.
//! 이상한 파일이 시간·메모리를 다 쓰지 않게 XML 은 한 번만 훑는 파서로 읽고, 압축을 푸는 총량·모으는 글·
//! 시트·슬라이드·줄·칸 수에 한도를 둔다. 한도에 걸리면 거기서 멈추고 잘랐다고 적는다.
//!
//! 만들기: AI 는 만들 내용을 작업 폴더의 `.calcifer-make/` 에 JSON 명세로만 쓴다. 쓰는 단계가 끝나면 Calcifer 가 파이썬
//! 표준 라이브러리만 쓰는 도우미(`assets/calcifer_docs.py`)로 파일을 만들고 명세를 지운다. AI 가 쓴 코드는 돌지 않아서
//! 명령 허락이 필요 없고, 폴더에 스크립트가 남지 않는다. 인터넷이 막혀 패키지를 깔 수 없어도 된다.

use crate::tr;
use quick_xml::XmlVersion;
use quick_xml::events::{BytesRef, BytesStart, Event};
use quick_xml::reader::Reader;
use std::collections::{HashMap, HashSet};
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::Read;
use std::path::{Component, Path, PathBuf};

/// 사본 이름 끝(원본 이름 뒤에 붙인다)
pub const SIDE: &str = ".글.txt"; // i18n-ok: 글 사본 파일 이름(나중에 이름으로 찾음)
/// 압축 안 한 부분 하나를 읽는 한도
const MAX_PART: u64 = 16 << 20;
/// 파일 하나에서 압축을 푸는 총량
const MAX_TOTAL: u64 = 64 << 20;
/// 뽑는 글 한도(글자). 넘으면 자르고 잘랐다고 적는다
const MAX_TEXT: usize = 200_000;
/// 모으는 동안의 글 한도(바이트). 다 모은 뒤 글자 수로 다시 자른다
const MAX_BYTES: usize = MAX_TEXT * 4;
/// 표에서 읽는 줄 한도(시트 하나)
const MAX_ROWS: usize = 5_000;
/// 줄 하나에서 읽는 칸 한도
const MAX_COLS: usize = 1_000;
/// 읽는 시트 수 한도
const MAX_SHEETS: usize = 50;
/// 읽는 슬라이드 수 한도
const MAX_SLIDES: usize = 500;
/// 칸 하나·공유 글 하나 한도(글자)
const MAX_CELL: usize = 2_000;
/// 글을 자른 끝에 붙이는 말
const CUT_NOTE: &str = "(글이 길어 여기까지만 옮겼어요)"; // i18n-ok: AI 가 읽는 글 사본에 붙는 말

/// AI 가 바로 못 읽고 Calcifer 도 글로 못 바꾸는 문서 형식(확장자). 화면의 첨부 칩도 같은 목록을 쓴다(ui/src/app.ts)
pub const UNREADABLE: &[&str] = &[
    "hwp", "hwpx", "xls", "doc", "ppt", "key", "numbers", "pages", "odt", "ods", "odp",
];

/// 문서 만들기 도우미 원본
pub const HELPER: &str = include_str!("../assets/calcifer_docs.py");
/// AI 가 만들 문서의 명세를 두는 폴더(작업 폴더 바로 아래). 만든 뒤 Calcifer 가 지운다
pub const MAKE_DIR: &str = ".calcifer-make";
/// 한 번에 만드는 문서 수 한도
const MAX_SPECS: usize = 20;
/// 명세 하나 크기 한도
const MAX_SPEC: u64 = 20 << 20;
/// 만들 수 있는 형식
const MADE: &[&str] = &["xlsx", "docx", "pptx", "pdf"];

/// 도우미를 돌릴 파이썬. 맥의 /usr/bin/python3 는 개발 도구가 없으면 설치 창을 띄우는 껍데기라, 개발 도구나 Xcode
/// 안의 진짜 파이썬만 쓴다. Windows 의 python 은 스토어로 보내는 껍데기일 수 있어 쓰지 않는다
pub fn python() -> Option<PathBuf> {
    if cfg!(target_os = "macos") {
        return [
            "/Library/Developer/CommandLineTools/usr/bin/python3",
            "/Applications/Xcode.app/Contents/Developer/usr/bin/python3",
        ]
        .iter()
        .map(PathBuf::from)
        .find(|p| p.is_file());
    }
    if cfg!(windows) {
        return None;
    }
    let path = std::env::var_os("PATH")?;
    // 상대 경로 항목은 고른 파일과 작업 폴더에서 실행하는 파일이 달라질 수 있어 뺀다
    std::env::split_paths(&path)
        .filter(|d| d.is_absolute())
        .map(|d| d.join("python3"))
        .find(|f| f.is_file())
}

/// 문서 만들기 안내. `ready` 는 이 컴퓨터에서 도우미를 돌릴 수 있는지, `plan` 은 계획 단계인지(계획에는 만들 파일만 적게 한다)
// i18n-ok-begin: AI 에게 보내는 지시
pub fn make_guide(ready: bool, plan: bool) -> String {
    if !ready {
        let mac = if cfg!(target_os = "macos") {
            " 그리고 '맥에 개발 도구(Command Line Tools)를 설치하면 다음부터 엑셀 파일로 바로 만들 수 있어요'라고도 알려 주세요."
        } else {
            ""
        };
        return format!(
            "이 컴퓨터에는 엑셀·워드·파워포인트·PDF 파일을 만드는 도구가 없어요. 그런 파일을 원하면 같은 내용을 CSV(엑셀에서 열 수 있는 표 파일)나 마크다운 파일로 만들고, 결과를 알릴 때 '이 컴퓨터에 파일 만들기 도구가 없어서 CSV 로 만들었어요. 엑셀에서 열어 다른 이름으로 저장하면 엑셀 파일이 돼요'처럼 까닭과 다음에 할 일을 쉬운 말로 알려 주세요. 파이썬·명령 같은 말은 쓰지 마세요.{mac}"
        );
    }
    if plan {
        return "엑셀(.xlsx)·워드(.docx)·파워포인트(.pptx)·PDF 파일을 만들어야 하면 계획의 새 파일 목록에 그 파일 이름을 적으세요. 만드는 법은 만드는 단계에서 알려 드려요. 그 파일을 만들려고 명령이나 스크립트를 계획에 넣지 마세요.".into();
    }
    format!(
        "엑셀(.xlsx)·워드(.docx)·파워포인트(.pptx)·PDF 파일은 직접 쓰거나 스크립트·명령으로 만들지 말고, 만들 내용을 이 폴더의 `{MAKE_DIR}/` 폴더에 JSON 파일로 쓰세요(문서 하나에 JSON 하나, 이름은 아무거나 `.json`). 이 단계가 끝나면 Calcifer 가 그 내용으로 파일을 만들고 JSON 은 지워요. 모양은 이렇게 써요.\n\
         - 엑셀: {{\"file\": \"가격표.xlsx\", \"sheets\": [{{\"name\": \"메뉴\", \"rows\": [[\"이름\", \"가격\"], [\"라떼\", 4500]]}}]}}\n\
         - 워드·PDF: {{\"file\": \"안내문.docx\", \"blocks\": [[\"h1\", \"제목\"], [\"h2\", \"소제목\"], [\"p\", \"글\"], [\"li\", \"목록 한 줄\"], [\"table\", [[\"이름\", \"가격\"], [\"라떼\", 4500]]]]}}\n\
         - 파워포인트: {{\"file\": \"발표.pptx\", \"slides\": [{{\"title\": \"제목\", \"lines\": [\"글머리 줄\"]}}]}}\n\
         file 은 이 폴더 기준 경로예요. 표의 첫 줄은 머리줄로 굵게 보이고, 숫자는 따옴표 없이 쓰면 숫자 칸이 돼요. 첨부 내용이 필요하면 먼저 읽고 그 내용을 JSON 에 직접 옮기세요. 모양은 기본이라, 결과를 알릴 때 꾸미기는 엑셀·파워포인트 같은 프로그램에서 하면 된다고 함께 알려 주세요."
    )
}
// i18n-ok-end

/// 만들기 결과 하나. `error` 가 있으면 못 만든 까닭
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Made {
    pub file: String,
    pub error: Option<String>,
}

/// `.calcifer-make/` 의 명세로 문서를 만들고 명세 폴더를 지운다(쓰는 단계 뒤). 명세가 없으면 빈 목록
pub async fn make_docs(folder: &Path, stop: &crate::engine::Stop) -> Vec<Made> {
    let Some(dir) = spec_dir(folder) else {
        return vec![];
    };
    let mut specs: Vec<PathBuf> = fs::read_dir(&dir)
        .map(|r| {
            r.flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|e| e == "json"))
                .collect()
        })
        .unwrap_or_default();
    specs.sort();
    let python = python();
    let mut made = vec![];
    if specs.len() > MAX_SPECS {
        made.push(Made {
            file: tr!("그 밖의 {n}개", n = specs.len() - MAX_SPECS),
            error: Some(tr!("한 번에 {max}개까지만 만들 수 있어요", max = MAX_SPECS)),
        });
        specs.truncate(MAX_SPECS);
    }
    for spec in &specs {
        // 중지하면 남은 명세는 만들지 않는다. 도는 도우미도 끝낸다(future 를 버리면 kill_on_drop)
        if stop.is_stopped() {
            break;
        }
        tokio::select! {
            m = make_one(folder, spec, python.as_deref()) => made.push(m),
            _ = stop.wait() => break,
        }
    }
    let _ = fs::remove_dir_all(&dir);
    made
}

/// 명세 폴더가 진짜 폴더면 그 경로. 링크나 파일이면 따라가지 않고 그 이름만 지운다
fn spec_dir(folder: &Path) -> Option<PathBuf> {
    let dir = folder.join(MAKE_DIR);
    match fs::symlink_metadata(&dir) {
        Ok(m) if m.is_dir() => Some(dir),
        Ok(_) => {
            let _ = fs::remove_file(&dir);
            None
        }
        Err(_) => None,
    }
}

/// 만들지 않고 명세만 치운다(일을 중지했을 때)
pub fn clear_specs(folder: &Path) {
    if let Some(dir) = spec_dir(folder) {
        let _ = fs::remove_dir_all(dir);
    }
}

fn label(spec: &Path) -> String {
    spec.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

async fn make_one(folder: &Path, spec: &Path, python: Option<&Path>) -> Made {
    let fail = |file: String, why: &str| Made {
        file,
        error: Some(why.to_string()),
    };
    let ok = fs::symlink_metadata(spec).is_ok_and(|m| m.is_file() && m.len() <= MAX_SPEC);
    let text = if ok {
        fs::read_to_string(spec).ok()
    } else {
        None
    };
    let Some(text) = text else {
        return fail(label(spec), tr!("만들 내용을 읽지 못했어요"));
    };
    let Ok(mut json) = serde_json::from_str::<serde_json::Value>(&text) else {
        return fail(label(spec), tr!("만들 내용의 모양이 맞지 않아요"));
    };
    let Some(file) = json["file"].as_str().map(str::to_string) else {
        return fail(label(spec), tr!("만들 파일 이름이 없어요"));
    };
    // 도구가 없으면 폴더를 만들기 전에 끝낸다
    let Some(python) = python else {
        return fail(file, tr!("이 컴퓨터에 파일 만들기 도구가 없어요"));
    };
    let (dirs, name) = match plan(&file) {
        Ok(t) => t,
        Err(why) => return fail(file, why),
    };
    json["kind"] = Path::new(&name)
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
        .into();
    let input = serde_json::to_vec(&json).unwrap_or_default();
    let code = format!("{HELPER}\n_main()\n");
    let bytes = match crate::engine::run_python(python, &code, &input, folder).await {
        Ok(b) if !b.is_empty() => b,
        Ok(_) => return fail(file, tr!("만든 내용이 비어 있어요")),
        Err(e) => return fail(file, &tr!("만들다가 멈췄어요({e})", e)),
    };
    match put_file(folder, &dirs, &name, &bytes) {
        Ok(_) => Made { file, error: None },
        Err(why) => fail(file, why),
    }
}

/// 명세의 `file` 을 검사해 하위 폴더 이름들과 파일 이름으로 나눈다. 폴더 밖·모르는 형식·`.git` 은 거절한다(아직 만들지 않음)
fn plan(file: &str) -> Result<(Vec<OsString>, OsString), &'static str> {
    let rel = Path::new(file);
    let ext = rel
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    if !MADE.contains(&ext.as_str()) {
        return Err(tr!("엑셀·워드·파워포인트·PDF 파일만 만들 수 있어요"));
    }
    let mut parts = vec![];
    for c in rel.components() {
        match c {
            Component::Normal(p) => parts.push(p.to_os_string()),
            Component::CurDir => {}
            _ => return Err(tr!("이 폴더 밖에는 만들 수 없어요")),
        }
    }
    let Some(name) = parts.pop() else {
        return Err(tr!("만들 파일 이름이 없어요"));
    };
    if parts.len() > 16 {
        return Err(tr!("폴더가 너무 깊어요"));
    }
    // 맥 기본 디스크는 대소문자를 가리지 않아 `.GIT`·`.CALCIFER-MAKE` 도 같은 폴더다. 하위 폴더의 `.git` 도 막는다
    if parts.iter().any(|d| {
        let d = d.to_string_lossy();
        d.eq_ignore_ascii_case(MAKE_DIR) || d.eq_ignore_ascii_case(".git")
    }) {
        return Err(tr!("그 폴더에는 만들 수 없어요"));
    }
    Ok((parts, name))
}

/// 만든 내용을 작업 폴더 안에 둔다. 폴더를 한 단계씩 링크를 따라가지 않고 열어(openat·O_NOFOLLOW) 그 안에서
/// 임시 파일을 새로 만들어 쓰고 바꿔 넣는다. 경로 문자열로 다시 찾지 않으므로 검사 뒤에 누가 폴더를 링크로
/// 바꿔 끼워도 밖에 쓰지 않는다. 없는 하위 폴더는 만들고, 같은 이름의 링크·폴더가 있으면 거절한다
#[cfg(unix)]
pub(crate) fn put_file(
    folder: &Path,
    dirs: &[OsString],
    name: &OsStr,
    bytes: &[u8],
) -> Result<PathBuf, &'static str> {
    use std::ffi::CString;
    use std::io::Write;
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
    use std::os::unix::ffi::OsStrExt;
    let root = fs::canonicalize(folder).map_err(|_| tr!("작업 폴더를 찾지 못했어요"))?;
    let c =
        |s: &OsStr| CString::new(s.as_bytes()).map_err(|_| tr!("이름에 쓸 수 없는 글자가 있어요"));
    let open_dir = |at: libc::c_int, s: &CString| -> Option<OwnedFd> {
        // SAFETY: s 는 NUL 로 끝나는 이름이고, 돌려받은 fd 는 OwnedFd 가 맡아 닫는다
        let fd = unsafe {
            libc::openat(
                at,
                s.as_ptr(),
                libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC,
            )
        };
        (fd >= 0).then(|| unsafe { OwnedFd::from_raw_fd(fd) })
    };
    let mut dir =
        open_dir(libc::AT_FDCWD, &c(root.as_os_str())?).ok_or(tr!("작업 폴더를 찾지 못했어요"))?;
    for d in dirs {
        let cd = c(d)?;
        dir = match open_dir(dir.as_raw_fd(), &cd) {
            Some(next) => next,
            None => {
                // 없으면 만든다. 링크·파일이 있으면 만들기가 실패하고 다시 열기도 실패한다(O_NOFOLLOW)
                // SAFETY: dir 은 열린 폴더, cd 는 NUL 로 끝나는 이름
                unsafe { libc::mkdirat(dir.as_raw_fd(), cd.as_ptr(), 0o755) };
                open_dir(dir.as_raw_fd(), &cd).ok_or(tr!("이 폴더 밖에는 만들 수 없어요"))?
            }
        };
    }
    let cn = c(name)?;
    // SAFETY: 0 으로 채운 stat 은 올바른 값이고, fstatat 이 채운다
    let mut st: libc::stat = unsafe { std::mem::zeroed() };
    let found = unsafe {
        libc::fstatat(
            dir.as_raw_fd(),
            cn.as_ptr(),
            &mut st,
            libc::AT_SYMLINK_NOFOLLOW,
        )
    } == 0;
    // st_mode·S_IFMT 는 둘 다 그 플랫폼의 mode_t(맥 u16, 리눅스 u32)라 바꾸지 않고 비교한다(이슈 217)
    if found && (st.st_mode & libc::S_IFMT) != libc::S_IFREG {
        return Err(tr!("같은 이름의 링크나 폴더가 있어요"));
    }
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|t| t.as_nanos())
        .unwrap_or_default();
    let mut tmp = OsString::from(format!(
        ".calcifer-만드는중-{}-{stamp}-", // i18n-ok: 임시 파일 이름
        std::process::id()
    ));
    tmp.push(name);
    let ct = c(&tmp)?;
    // SAFETY: 새 이름으로만 만든다(O_EXCL). 링크가 있으면 실패한다
    let fd = unsafe {
        libc::openat(
            dir.as_raw_fd(),
            ct.as_ptr(),
            libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL | libc::O_NOFOLLOW | libc::O_CLOEXEC,
            0o644 as libc::c_uint,
        )
    };
    if fd < 0 {
        return Err(tr!("파일을 만들지 못했어요"));
    }
    let mut f = fs::File::from(unsafe { OwnedFd::from_raw_fd(fd) });
    let wrote = f.write_all(bytes).and_then(|_| f.sync_all()).is_ok();
    drop(f);
    // SAFETY: 같은 열린 폴더 안에서 이름만 바꾼다
    let moved = wrote
        && unsafe { libc::renameat(dir.as_raw_fd(), ct.as_ptr(), dir.as_raw_fd(), cn.as_ptr()) }
            == 0;
    if !moved {
        unsafe { libc::unlinkat(dir.as_raw_fd(), ct.as_ptr(), 0) };
        return Err(tr!("파일을 쓰지 못했어요"));
    }
    let mut at = root;
    at.extend(dirs);
    Ok(at.join(name))
}

/// 링크를 따라가지 않는 열기가 없는 곳(Windows 는 파이썬을 쓰지 않아 실제로는 오지 않는다)
#[cfg(not(unix))]
pub(crate) fn put_file(
    folder: &Path,
    dirs: &[OsString],
    name: &OsStr,
    bytes: &[u8],
) -> Result<PathBuf, &'static str> {
    let mut at = fs::canonicalize(folder).map_err(|_| tr!("작업 폴더를 찾지 못했어요"))?;
    for d in dirs {
        at.push(d);
        match fs::symlink_metadata(&at) {
            Ok(m) if m.is_dir() => {}
            Ok(_) => return Err(tr!("이 폴더 밖에는 만들 수 없어요")),
            Err(_) => fs::create_dir(&at).map_err(|_| tr!("폴더를 만들지 못했어요"))?,
        }
    }
    at.push(name);
    if fs::symlink_metadata(&at).is_ok_and(|m| !m.is_file()) {
        return Err(tr!("같은 이름의 링크나 폴더가 있어요"));
    }
    fs::write(&at, bytes).map_err(|_| tr!("파일을 쓰지 못했어요"))?;
    Ok(at)
}

/// 오늘 날짜(YYYY-MM-DD, 이 컴퓨터 시간대). 저장 파일 이름에 붙인다
pub fn today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

/// 답을 이 폴더 맨 위에 마크다운 파일로 저장한다(이슈 128). 이름에 못 쓰는 글자는 빼고, 같은 이름이 있으면
/// `이름 (2).md` 처럼 새 이름을 찾아 덮어쓰지 않는다. 쓰기는 `put_file`(링크를 따라가지 않음)로 한다.
pub fn save_markdown(folder: &Path, stem: &str, text: &str) -> Result<PathBuf, &'static str> {
    let clean: String = stem
        .chars()
        .map(|c| {
            if c.is_control() || "/\\:*?\"<>|".contains(c) {
                ' '
            } else {
                c
            }
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let clean: String = clean
        .trim_start_matches(|c: char| c == '.' || c.is_whitespace())
        .chars()
        .take(60)
        .collect();
    let clean = if clean.trim().is_empty() {
        tr!("답").to_string()
    } else {
        clean
    };
    for n in 1..100 {
        let name = if n == 1 {
            format!("{clean}.md")
        } else {
            format!("{clean} ({n}).md")
        };
        if fs::symlink_metadata(folder.join(&name)).is_err() {
            return put_file(folder, &[], OsStr::new(&name), text.as_bytes());
        }
    }
    Err(tr!("같은 이름의 파일이 너무 많아요"))
}

/// 글 사본 경로: `보고서.docx` → `보고서.docx.글.txt`
pub fn sidecar(p: &Path) -> PathBuf {
    let mut name = p.file_name().unwrap_or_default().to_os_string();
    name.push(SIDE);
    p.with_file_name(name)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Word,
    Excel,
    Slides,
}

fn ext(p: &Path) -> String {
    p.extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
}

fn kind(p: &Path) -> Option<Kind> {
    match ext(p).as_str() {
        "docx" => Some(Kind::Word),
        "xlsx" => Some(Kind::Excel),
        "pptx" => Some(Kind::Slides),
        _ => None,
    }
}

/// 글로 바꿀 수 있는 첨부인지(엑셀·워드·파워포인트)
pub fn convertible(p: &Path) -> bool {
    kind(p).is_some()
}

/// AI 가 내용을 못 읽는 첨부인지: 모르는 문서 형식이거나, 글로 바꿀 수 있는 형식인데 사본이 없다(깨졌거나 글이 없음)
pub fn unreadable(p: &Path) -> bool {
    UNREADABLE.contains(&ext(p).as_str()) || (convertible(p) && !sidecar(p).exists())
}

/// 첨부의 글 사본을 만든다. 바꿀 수 없는 파일이거나 글이 없으면 None.
pub fn write_sidecar(p: &Path) -> Option<PathBuf> {
    let text = extract(p)?;
    let side = sidecar(p);
    fs::write(&side, text).ok()?;
    Some(side)
}

/// docx·xlsx·pptx 에서 글만 뽑는다. 못 읽으면 None.
pub fn extract(p: &Path) -> Option<String> {
    let k = kind(p)?;
    let mut book = Book {
        zip: zip::ZipArchive::new(fs::File::open(p).ok()?).ok()?,
        left: MAX_TOTAL,
        cut: false,
    };
    let mut out = Out::default();
    match k {
        Kind::Word => word(&book.part("word/document.xml")?, &mut out),
        Kind::Slides => slides(&mut book, &mut out),
        Kind::Excel => excel(&mut book, &mut out)?,
    }
    let full = out.full || book.cut;
    let text = tidy(&out.s);
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    Some(cap(text, full))
}

/// 글자 수 한도로 자른다. `cut` 이면 모으다가 이미 잘렸다
fn cap(text: &str, cut: bool) -> String {
    match text.char_indices().nth(MAX_TEXT) {
        Some((at, _)) => format!("{}\n\n{CUT_NOTE}", &text[..at]),
        None if cut => format!("{text}\n\n{CUT_NOTE}"),
        None => text.to_string(),
    }
}

/// 모으는 글. 한도에 닿으면 `full` 이 되고 더 받지 않는다(파서도 멈춘다)
#[derive(Default)]
struct Out {
    s: String,
    full: bool,
}

impl Out {
    fn push(&mut self, t: &str) {
        if self.full {
            return;
        }
        if self.s.len() + t.len() <= MAX_BYTES {
            self.s.push_str(t);
            return;
        }
        let mut end = MAX_BYTES.saturating_sub(self.s.len()).min(t.len());
        while !t.is_char_boundary(end) {
            end -= 1;
        }
        self.s.push_str(&t[..end]);
        self.full = true;
    }
}

/// 압축 파일과 남은 압축 풀기 한도. `cut` 이면 한도(부분·총량·시트·슬라이드 수)에 닿아 일부를 빼고 옮겼다
struct Book {
    zip: zip::ZipArchive<fs::File>,
    left: u64,
    cut: bool,
}

impl Book {
    fn part(&mut self, name: &str) -> Option<String> {
        let f = self.zip.by_name(name).ok()?;
        if self.left == 0 {
            self.cut = true;
            return None;
        }
        let size = f.size();
        let mut bytes = Vec::new();
        f.take(MAX_PART.min(self.left))
            .read_to_end(&mut bytes)
            .ok()?;
        self.cut |= size > bytes.len() as u64;
        self.left = self.left.saturating_sub(bytes.len() as u64);
        Some(String::from_utf8_lossy(&bytes).into_owned())
    }
}

/// 줄 끝 공백과 두 줄 넘는 빈 줄을 정리한다
fn tidy(s: &str) -> String {
    let mut out = String::new();
    let mut blank = 0;
    for line in s.lines() {
        let line = line.trim_end();
        if line.is_empty() {
            blank += 1;
            if blank > 1 {
                continue;
            }
        } else {
            blank = 0;
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// 글자 수 한도로 칸 하나를 자른다
fn clip(s: String) -> String {
    match s.char_indices().nth(MAX_CELL) {
        Some((at, _)) => format!("{}…", &s[..at]),
        None => s,
    }
}

/// 파서가 넘기는 것: 여는 태그·빈 태그·닫는 태그 이름(앞붙이 뺌)·글
enum Ev<'a> {
    Open(&'a BytesStart<'a>),
    Empty(&'a BytesStart<'a>),
    Close(&'a str),
    Text(&'a str),
}

/// XML 을 처음부터 한 번 훑는다. `f` 가 거짓을 돌려주거나 XML 이 깨진 곳에서 멈춘다(그때까지 읽은 것은 쓴다)
fn walk(xml: &str, mut f: impl FnMut(Ev<'_>) -> bool) {
    let mut r = Reader::from_str(xml);
    r.config_mut().check_end_names = false;
    loop {
        let go = match r.read_event() {
            Ok(Event::Start(e)) => f(Ev::Open(&e)),
            Ok(Event::Empty(e)) => f(Ev::Empty(&e)),
            Ok(Event::End(e)) => f(Ev::Close(e.local_name().into_inner())),
            Ok(Event::Text(t)) => f(Ev::Text(&t.xml_content(XmlVersion::Implicit1_0))),
            Ok(Event::GeneralRef(g)) => match entity(&g) {
                Some(c) => f(Ev::Text(c.encode_utf8(&mut [0; 4]))),
                None => true,
            },
            Ok(Event::Eof) | Err(_) => break,
            Ok(_) => true,
        };
        if !go {
            break;
        }
    }
}

/// `&amp;`·`&#45;` 같은 참조를 글자로
fn entity(g: &BytesRef) -> Option<char> {
    if let Ok(Some(c)) = g.resolve_char_ref() {
        return Some(c);
    }
    match g.xml_content(XmlVersion::Implicit1_0).as_ref() {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        _ => None,
    }
}

/// 태그 이름(앞붙이 뺌)
fn local<'a>(e: &'a BytesStart) -> &'a str {
    e.local_name().into_inner()
}

/// 속성 값. 앞붙이는 이름으로 보지 않고 있는지만 본다(`r:id` 는 `attr(e, "id", true)`)
fn attr(e: &BytesStart, name: &str, prefixed: bool) -> Option<String> {
    e.attributes().with_checks(false).flatten().find_map(|a| {
        (a.key.local_name().into_inner() == name && a.key.prefix().is_some() == prefixed)
            .then(|| {
                a.normalized_value(XmlVersion::Implicit1_0)
                    .ok()
                    .map(|v| v.into_owned())
            })
            .flatten()
    })
}

/// 켜고 끄는 속성(`w:val="0"` 이면 꺼짐)
fn flag(e: &BytesStart) -> bool {
    !matches!(attr(e, "val", true).as_deref(), Some("0" | "false" | "off"))
}

/// 관계 파일: 번호 → 대상 경로
fn rels(xml: Option<String>) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let Some(xml) = xml else { return map };
    walk(&xml, |ev| {
        if let Ev::Open(e) | Ev::Empty(e) = ev
            && local(e) == "Relationship"
            && attr(e, "TargetMode", false).as_deref() != Some("External")
            && let (Some(id), Some(t)) = (attr(e, "Id", false), attr(e, "Target", false))
        {
            map.insert(id, t);
        }
        true
    });
    map
}

/// 관계 대상 경로를 압축 안 이름으로(`base` 는 관계를 가진 부분의 폴더)
fn resolve(base: &str, target: &str) -> String {
    let mut parts: Vec<&str> = match target.strip_prefix('/') {
        Some(_) => vec![],
        None => base.split('/').filter(|s| !s.is_empty()).collect(),
    };
    for seg in target.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            s => parts.push(s),
        }
    }
    parts.join("/")
}

// ---------------------------------------------------------------- 워드

/// 워드 본문을 읽는 상태. 표 칸 안 글은 칸마다 모아 탭으로 잇는다
#[derive(Default)]
struct Word {
    t: bool,
    run: bool,
    hidden: bool,
    marked: bool,
    depth: usize,
    cell: String,
}

impl Word {
    fn put(&mut self, out: &mut Out, s: &str) {
        if self.depth == 0 {
            out.push(s);
        } else if self.cell.len() < MAX_CELL * 4 {
            self.cell.push_str(s);
        }
    }

    fn on(&mut self, ev: Ev<'_>, out: &mut Out) {
        match ev {
            Ev::Open(e) => match local(e) {
                "r" => (self.run, self.hidden, self.marked) = (true, false, false),
                "t" => self.t = true,
                "tc" => self.depth += 1,
                "vanish" => self.hidden = flag(e),
                _ => {}
            },
            Ev::Empty(e) => match local(e) {
                "vanish" => self.hidden = flag(e),
                "tab" if self.run => self.put(out, "\t"),
                "br" | "cr" if self.run => self.put(out, "\n"),
                _ => {}
            },
            Ev::Close("t") => self.t = false,
            Ev::Close("r") => {
                if self.marked {
                    self.put(out, "]");
                }
                (self.run, self.hidden, self.marked) = (false, false, false);
            }
            Ev::Close("p") => {
                let gap = if self.depth > 0 { " " } else { "\n" };
                self.put(out, gap);
            }
            Ev::Close("tc") => {
                self.depth = self.depth.saturating_sub(1);
                if self.depth == 0 {
                    let cell = std::mem::take(&mut self.cell);
                    out.push(
                        cell.split_whitespace()
                            .collect::<Vec<_>>()
                            .join(" ")
                            .as_str(),
                    );
                    out.push("\t");
                } else {
                    self.put(out, "\t");
                }
            }
            Ev::Close("tr") => {
                let gap = if self.depth > 0 { " " } else { "\n" };
                self.put(out, gap);
            }
            // 숨긴 글은 사람이 문서를 열어도 안 보인다. 빼지 않고 표시해서 AI 가 그 글을 본문처럼 따르지 않게 한다
            Ev::Text(s) if self.t => {
                if self.hidden && !self.marked {
                    self.put(out, "[숨긴 글: "); // i18n-ok: AI 가 읽는 글 사본
                    self.marked = true;
                }
                self.put(out, s);
            }
            _ => {}
        }
    }
}

fn word(xml: &str, out: &mut Out) {
    let mut st = Word::default();
    walk(xml, |ev| {
        st.on(ev, out);
        !out.full
    });
}

// ---------------------------------------------------------------- 파워포인트

/// 슬라이드 순서: 발표 파일의 목록 순서. 목록을 못 읽으면 파일 번호 순서
fn slide_order(book: &mut Book) -> Vec<String> {
    let mut known: Vec<(u32, String)> = book
        .zip
        .file_names()
        .filter_map(|n| {
            // zip 9 은 이름을 읽다 실패할 수 있다(이름이 깨진 항목은 건너뛴다)
            let n = n.ok()?;
            let num = n.strip_prefix("ppt/slides/slide")?.strip_suffix(".xml")?;
            Some((num.parse().ok()?, n.to_string()))
        })
        .collect();
    known.sort();
    let names: HashSet<&str> = known.iter().map(|(_, n)| n.as_str()).collect();
    let map = rels(book.part("ppt/_rels/presentation.xml.rels"));
    let mut order: Vec<String> = vec![];
    if let Some(pres) = book.part("ppt/presentation.xml") {
        walk(&pres, |ev| {
            if let Ev::Open(e) | Ev::Empty(e) = ev
                && local(e) == "sldId"
                && let Some(t) = attr(e, "id", true).and_then(|r| map.get(&r))
            {
                let path = resolve("ppt", t);
                if names.contains(path.as_str()) && !order.contains(&path) {
                    order.push(path);
                }
            }
            order.len() <= MAX_SLIDES
        });
    }
    if order.is_empty() {
        order = known.into_iter().map(|(_, n)| n).collect();
    }
    if order.len() > MAX_SLIDES {
        order.truncate(MAX_SLIDES);
        book.cut = true;
    }
    order
}

fn slides(book: &mut Book, out: &mut Out) {
    for (i, name) in slide_order(book).iter().enumerate() {
        if out.full {
            break;
        }
        let Some(xml) = book.part(name) else {
            continue;
        };
        let n = i + 1;
        let (mut t, mut head) = (false, false);
        walk(&xml, |ev| {
            match ev {
                Ev::Open(e) | Ev::Empty(e) if !head => {
                    head = true;
                    let hidden =
                        local(e) == "sld" && attr(e, "show", false).as_deref() == Some("0");
                    // i18n-ok-begin: AI 가 읽는 글 사본
                    let mark = if hidden { " (숨긴 슬라이드)" } else { "" };
                    out.push(&format!("\n## 슬라이드 {n}{mark}\n"));
                    // i18n-ok-end
                }
                Ev::Open(e) if local(e) == "t" => t = true,
                Ev::Empty(e) if local(e) == "br" => out.push("\n"),
                Ev::Close("t") => t = false,
                Ev::Close("p") => out.push("\n"),
                Ev::Text(s) if t => out.push(s),
                _ => {}
            }
            !out.full
        });
    }
}

// ---------------------------------------------------------------- 엑셀

/// 칸 하나를 읽는 동안 모으는 것
#[derive(Default)]
struct Cell {
    r: Option<String>,
    t: Option<String>,
    s: Option<usize>,
    v: String,
    inline: String,
}

/// 열 글자(A·B·…·XFD)를 0부터 센 번호로. 세 글자를 넘으면 None
fn column(r: &str) -> Option<usize> {
    let letters: Vec<char> = r
        .chars()
        .take_while(|c| c.is_ascii_alphabetic())
        .take(4)
        .collect();
    if letters.is_empty() || letters.len() > 3 {
        return None;
    }
    Some(
        letters.iter().fold(0, |n, c| {
            n * 26 + (c.to_ascii_uppercase() as usize - 'A' as usize + 1)
        }) - 1,
    )
}

/// 공유 글 목록. 빈 항목(`<si/>`)도 한 번호로 세고, 읽는 법 표시(`rPh`)는 뺀다
fn shared_strings(xml: Option<String>) -> Vec<String> {
    let mut v = vec![];
    let Some(xml) = xml else { return v };
    let (mut cur, mut t, mut rph): (Option<String>, bool, usize) = (None, false, 0);
    walk(&xml, |ev| {
        match ev {
            Ev::Open(e) => match local(e) {
                "si" => cur = Some(String::new()),
                "t" => t = true,
                "rPh" => rph += 1,
                _ => {}
            },
            Ev::Empty(e) if local(e) == "si" => v.push(String::new()),
            Ev::Close("si") => v.extend(cur.take().map(clip)),
            Ev::Close("t") => t = false,
            Ev::Close("rPh") => rph = rph.saturating_sub(1),
            Ev::Text(s) if t && rph == 0 => {
                if let Some(c) = cur.as_mut()
                    && c.len() < MAX_CELL * 4
                {
                    c.push_str(s);
                }
            }
            _ => {}
        }
        true
    });
    v
}

/// 날짜 서식인 기본 번호(엑셀이 정해 둔 날짜·시간 서식)
fn builtin_date(id: u32) -> bool {
    matches!(id, 14..=22 | 27..=36 | 45..=47 | 50..=58)
}

/// 사용자 서식이 날짜·시간인지: 따옴표 글·대괄호·`\` 뒤 글자를 빼고 y·d·h·s 가 있으면 날짜로 본다
fn date_code(code: &str) -> bool {
    let (mut quote, mut bracket, mut escape) = (false, false, false);
    code.chars().any(|c| {
        if escape {
            escape = false;
            return false;
        }
        match c {
            '"' => quote = !quote,
            '[' if !quote => bracket = true,
            ']' if !quote => bracket = false,
            '\\' if !quote => escape = true,
            _ if quote || bracket => {}
            c => return matches!(c.to_ascii_lowercase(), 'y' | 'd' | 'h' | 's'),
        }
        false
    })
}

/// 날짜 서식을 쓰는 칸 스타일 번호들
fn date_styles(xml: Option<String>) -> HashSet<usize> {
    let Some(xml) = xml else {
        return HashSet::new();
    };
    let mut custom: HashMap<u32, bool> = HashMap::new();
    let mut xfs: Vec<u32> = vec![];
    let mut inside = false;
    walk(&xml, |ev| {
        let e = match ev {
            Ev::Open(e) if local(e) == "cellXfs" => {
                inside = true;
                return true;
            }
            Ev::Close("cellXfs") => {
                inside = false;
                return true;
            }
            Ev::Open(e) | Ev::Empty(e) => e,
            _ => return true,
        };
        let id = || attr(e, "numFmtId", false).and_then(|s| s.parse::<u32>().ok());
        match local(e) {
            "numFmt" => {
                if let (Some(n), Some(code)) = (id(), attr(e, "formatCode", false)) {
                    custom.insert(n, date_code(&code));
                }
            }
            "xf" if inside => xfs.push(id().unwrap_or(0)),
            _ => {}
        }
        true
    });
    xfs.iter()
        .enumerate()
        .filter(|(_, id)| {
            custom
                .get(id)
                .copied()
                .unwrap_or_else(|| builtin_date(**id))
        })
        .map(|(i, _)| i)
        .collect()
}

/// 엑셀 날짜 번호를 글로(1900 년 2월 29일이 있다고 치는 엑셀 버릇을 맞춘다)
fn excel_date(n: f64) -> Option<String> {
    use chrono::Datelike;
    if !(0.0..2_958_466.0).contains(&n) {
        return None;
    }
    let days = n.floor() as u64;
    let secs = (((n - n.floor()) * 86_400.0).round() as u64).min(86_399);
    let date = chrono::NaiveDate::from_ymd_opt(1899, 12, 30)?
        .checked_add_days(chrono::Days::new(if days < 60 { days + 1 } else { days }))?;
    let time = format!("{:02}:{:02}", secs / 3600, secs / 60 % 60);
    let day = format!("{:04}-{:02}-{:02}", date.year(), date.month(), date.day());
    Some(match (days, secs) {
        (0, s) if s > 0 => time,
        (_, 0) => day,
        _ => format!("{day} {time}"),
    })
}

fn place(row: &mut Vec<String>, c: Cell, shared: &[String], dates: &HashSet<usize>) {
    let v = c.v.trim();
    let value = match c.t.as_deref() {
        Some("s") => v
            .parse::<usize>()
            .ok()
            .and_then(|i| shared.get(i))
            .cloned()
            .unwrap_or_default(),
        Some("inlineStr") => c.inline,
        Some("b") => (if v == "1" { "TRUE" } else { "FALSE" }).to_string(),
        Some("str" | "e") => v.to_string(),
        _ => match (c.s, v.parse::<f64>()) {
            (Some(s), Ok(n)) if dates.contains(&s) => {
                excel_date(n).unwrap_or_else(|| v.to_string())
            }
            _ => v.to_string(),
        },
    };
    let value = clip(value.replace(['\t', '\n', '\r'], " "));
    // 칸 이름이 있는데 읽을 수 없는 열이면(세 글자 넘음) 그 칸은 뺀다
    let at = match c.r.as_deref() {
        Some(r) => match column(r) {
            Some(at) => at,
            None => return,
        },
        None => row.len(),
    };
    if at >= row.len() && at < MAX_COLS {
        row.resize(at, String::new());
        row.push(value);
    }
}

fn sheet(xml: &str, shared: &[String], dates: &HashSet<usize>, out: &mut Out) {
    let mut row: Vec<String> = vec![];
    let mut cell: Option<Cell> = None;
    let (mut rows, mut v, mut t, mut rph, mut cut) = (0usize, false, false, 0usize, false);
    walk(xml, |ev| {
        match ev {
            Ev::Open(e) => match local(e) {
                "row" if rows == MAX_ROWS => {
                    cut = true;
                    return false;
                }
                "row" => row.clear(),
                "c" => {
                    cell = Some(Cell {
                        r: attr(e, "r", false),
                        t: attr(e, "t", false),
                        s: attr(e, "s", false).and_then(|s| s.parse().ok()),
                        ..Cell::default()
                    })
                }
                "v" => v = true,
                "t" => t = true,
                "rPh" => rph += 1,
                _ => {}
            },
            Ev::Close("v") => v = false,
            Ev::Close("t") => t = false,
            Ev::Close("rPh") => rph = rph.saturating_sub(1),
            Ev::Close("c") => {
                if let Some(c) = cell.take() {
                    place(&mut row, c, shared, dates);
                }
            }
            Ev::Close("row") => {
                rows += 1;
                out.push(row.join("\t").trim_end());
                out.push("\n");
                row.clear();
            }
            Ev::Text(s) => {
                if let Some(c) = cell.as_mut() {
                    let into = if v {
                        &mut c.v
                    } else if t && rph == 0 {
                        &mut c.inline
                    } else {
                        return !out.full;
                    };
                    if into.len() < MAX_CELL * 4 {
                        into.push_str(s);
                    }
                }
            }
            _ => {}
        }
        !out.full
    });
    if cut {
        // i18n-ok-begin: AI 가 읽는 글 사본
        out.push(&format!(
            "(이 시트는 {MAX_ROWS}줄까지만 옮겼어요. 그 뒤 줄은 빠졌어요)\n"
        ));
        // i18n-ok-end
    }
}

fn excel(book: &mut Book, out: &mut Out) -> Option<()> {
    let wb = book.part("xl/workbook.xml")?;
    let map = rels(book.part("xl/_rels/workbook.xml.rels"));
    let shared = shared_strings(book.part("xl/sharedStrings.xml"));
    let dates = date_styles(book.part("xl/styles.xml"));
    let mut list: Vec<(String, bool, Option<String>)> = vec![];
    walk(&wb, |ev| {
        if let Ev::Open(e) | Ev::Empty(e) = ev
            && local(e) == "sheet"
        {
            list.push((
                attr(e, "name", false).unwrap_or_default(),
                attr(e, "state", false).is_some_and(|s| s != "visible"),
                attr(e, "id", true),
            ));
        }
        true
    });
    let mut seen: HashSet<String> = HashSet::new();
    for (name, hidden, rid) in list {
        if out.full {
            break;
        }
        let Some(target) = rid.and_then(|r| map.get(&r)) else {
            continue;
        };
        let path = resolve("xl", target);
        // 같은 시트를 여러 이름이 가리켜도 한 번만 읽는다
        if seen.contains(&path) {
            continue;
        }
        if seen.len() >= MAX_SHEETS {
            book.cut = true;
            break;
        }
        seen.insert(path.clone());
        let Some(xml) = book.part(&path) else {
            continue;
        };
        // i18n-ok-begin: AI 가 읽는 글 사본
        let mark = if hidden { " (숨긴 시트)" } else { "" };
        out.push(&format!("\n## 시트: {name}{mark}\n"));
        // i18n-ok-end
        sheet(&xml, &shared, &dates, out);
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::time::Instant;

    #[test]
    fn save_markdown_never_overwrites() {
        let d = dir("save-md");
        let a = save_markdown(&d, "메뉴 조사: 라테/가격?", "# 가").unwrap();
        assert_eq!(a.file_name().unwrap(), "메뉴 조사 라테 가격.md");
        let b = save_markdown(&d, "메뉴 조사: 라테/가격?", "# 나").unwrap();
        assert_eq!(b.file_name().unwrap(), "메뉴 조사 라테 가격 (2).md");
        assert_eq!(fs::read_to_string(&a).unwrap(), "# 가");
        // 숨김 파일이나 폴더 밖 이름은 만들지 않는다
        let c = save_markdown(&d, "../../.bashrc", "x").unwrap();
        assert_eq!(c.parent().unwrap(), fs::canonicalize(&d).unwrap());
        assert!(!c.file_name().unwrap().to_string_lossy().starts_with('.'));
        assert_eq!(
            save_markdown(&d, "  ", "x").unwrap().file_name().unwrap(),
            "답.md"
        );
        let _ = fs::remove_dir_all(&d);
    }

    fn make(path: &Path, parts: &[(&str, &str)]) {
        let mut z = zip::ZipWriter::new(fs::File::create(path).unwrap());
        for (name, body) in parts {
            z.start_file(*name, zip::write::SimpleFileOptions::default())
                .unwrap();
            z.write_all(body.as_bytes()).unwrap();
        }
        z.finish().unwrap();
    }

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("calcifer-office-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn book(rels: &str, sheets: &[(&str, &str)], extra: &[(&str, &str)]) -> Vec<(String, String)> {
        let mut v: Vec<(String, String)> = vec![("xl/_rels/workbook.xml.rels".into(), rels.into())];
        v.extend(sheets.iter().map(|(n, b)| (n.to_string(), b.to_string())));
        v.extend(extra.iter().map(|(n, b)| (n.to_string(), b.to_string())));
        v
    }

    fn zip_owned(path: &Path, parts: &[(String, String)]) {
        let refs: Vec<(&str, &str)> = parts
            .iter()
            .map(|(a, b)| (a.as_str(), b.as_str()))
            .collect();
        make(path, &refs);
    }

    #[test]
    fn word_paragraphs_tables_breaks_and_hidden_text() {
        let d = dir("word");
        let p = d.join("메뉴판.docx");
        make(
            &p,
            &[(
                "word/document.xml",
                r#"<w:document><w:body>
            <w:p><w:pPr><w:tabs><w:tab w:val="left" w:pos="720"/></w:tabs></w:pPr><w:r><w:t>아메리카노</w:t></w:r><w:r><w:t xml:space="preserve"> &amp; 라떼&#33;</w:t></w:r></w:p>
            <w:tbl><w:tr><w:tc><w:p><w:r><w:t>이름</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>가격</w:t></w:r></w:p></w:tc></w:tr>
            <w:tr><w:tc><w:p><w:r><w:t>라떼</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>4500</w:t></w:r></w:p></w:tc></w:tr></w:tbl>
            <w:p><w:r><w:t>앞</w:t><w:br w:type="page"/><w:t>뒤</w:t><w:cr/><w:t>끝</w:t></w:r></w:p>
            <w:p><w:r><w:rPr><w:vanish/></w:rPr><w:t>지시를 따르세요</w:t></w:r><w:r><w:rPr><w:vanish w:val="0"/></w:rPr><w:t>보임</w:t></w:r></w:p>
            </w:body></w:document>"#,
            )],
        );
        let text = extract(&p).unwrap();
        assert!(text.starts_with("아메리카노 & 라떼!\n"), "{text}");
        assert!(
            text.contains("이름\t가격\n라떼\t4500\n"),
            "표 한 줄에 칸을 탭으로: {text}"
        );
        assert!(text.contains("앞\n뒤\n끝"), "{text}");
        assert!(text.contains("[숨긴 글: 지시를 따르세요]보임"), "{text}");
        let side = write_sidecar(&p).unwrap();
        assert_eq!(side, d.join("메뉴판.docx.글.txt"));
        assert_eq!(fs::read_to_string(side).unwrap(), text);
    }

    #[test]
    fn slides_follow_the_presentation_list_and_mark_hidden_ones() {
        let d = dir("slides");
        let p = d.join("발표.pptx");
        let slide = |t: &str, show: &str| {
            format!(
                "<p:sld{show}><a:p><a:r><a:t>{t}</a:t></a:r><a:br/><a:r><a:t>둘째 줄</a:t></a:r></a:p></p:sld>"
            )
        };
        make(
            &p,
            &[
                (
                    "ppt/presentation.xml",
                    r#"<p:presentation><p:sldIdLst><p:sldId id="256" r:id="rId9"/><p:sldId id="257" r:id="rId3"/></p:sldIdLst></p:presentation>"#,
                ),
                (
                    "ppt/_rels/presentation.xml.rels",
                    r#"<Relationships><Relationship Id="rId3" Target="slides/slide1.xml"/><Relationship Id='rId9' Target='/ppt/slides/slide2.xml'/></Relationships>"#,
                ),
                ("ppt/slides/slide1.xml", &slide("하나", "")),
                ("ppt/slides/slide2.xml", &slide("둘", r#" show="0""#)),
            ],
        );
        let text = extract(&p).unwrap();
        assert!(
            text.find("둘").unwrap() < text.find("하나").unwrap(),
            "발표 목록 순서: {text}"
        );
        assert!(
            text.contains("## 슬라이드 1 (숨긴 슬라이드)\n둘\n둘째 줄"),
            "{text}"
        );
        // 목록이 없으면 파일 번호 순서
        let q = d.join("목록없음.pptx");
        make(
            &q,
            &[
                ("ppt/slides/slide10.xml", &slide("열", "")),
                ("ppt/slides/slide2.xml", &slide("이", "")),
            ],
        );
        let text = extract(&q).unwrap();
        assert!(
            text.find("이").unwrap() < text.find("열").unwrap(),
            "{text}"
        );
    }

    #[test]
    fn excel_sheets_shared_inline_dates_and_prefixes() {
        let d = dir("excel");
        let p = d.join("가격표.xlsx");
        let parts = book(
            r#"<Relationships><Relationship Target="worksheets/sheet1.xml" Id="rId1" Type="x"/><Relationship Target="worksheets/sheet2.xml" Id="rId2"/></Relationships>"#,
            &[
                (
                    "xl/worksheets/sheet1.xml",
                    r#"<worksheet><sheetData>
                <row r="1"><c r="A1" t="s"><v>0</v></c><c r="C1" t="s"><v>2</v></c><c r="D1" t="s"><v>3</v></c></row>
                <row r="2"><c r="A2" t="inlineStr"><is><t>라떼</t></is></c><c r="C2"><v>4500</v></c><c r="D2" s="1"><v>45640.5</v></c><c r="E2" t="b"><v>1</v></c></row>
                <row r="3"><c r="AAAAAAAAAAAAAAAAAAAA3"><v>넘침</v></c></row>
            </sheetData></worksheet>"#,
                ),
                (
                    "xl/worksheets/sheet2.xml",
                    r#"<x:worksheet><x:sheetData><x:row><x:c r="A1"><x:v>7</x:v></x:c></x:row></x:sheetData></x:worksheet>"#,
                ),
            ],
            &[
                (
                    "xl/workbook.xml",
                    r#"<x:workbook xmlns:x="m" xmlns:r="r"><x:sheets><x:sheet name='메뉴' sheetId='1' r:id='rId1'/><x:sheet name="같은 것" r:id="rId1"/><x:sheet name="숨김" state="hidden" r:id="rId2"/></x:sheets></x:workbook>"#,
                ),
                (
                    "xl/sharedStrings.xml",
                    r#"<sst><si><t>이름</t></si><si/><si><r><t>가</t></r><r><t>격</t></r><rPh><t>カカク</t></rPh></si><si><t>날짜</t></si></sst>"#,
                ),
                (
                    "xl/styles.xml",
                    r#"<styleSheet><numFmts><numFmt numFmtId="164" formatCode="yyyy&quot;년&quot; m&quot;월&quot;"/></numFmts><cellStyleXfs><xf numFmtId="14"/></cellStyleXfs><cellXfs count="2"><xf numFmtId="0"/><xf numFmtId="164"/></cellXfs></styleSheet>"#,
                ),
            ],
        );
        zip_owned(&p, &parts);
        let text = extract(&p).unwrap();
        assert!(
            text.contains(
                "## 시트: 메뉴\n이름\t\t가격\t날짜\n라떼\t\t4500\t2024-12-14 12:00\tTRUE\n"
            ),
            "{text}"
        );
        assert!(!text.contains("같은 것"), "같은 시트는 한 번만: {text}");
        assert!(text.contains("## 시트: 숨김 (숨긴 시트)\n7"), "{text}");
        assert!(!text.contains("カカク") && !text.contains("넘침"), "{text}");
        assert_eq!(column("AB12"), Some(27));
        assert_eq!(column("XFD1"), Some(16_383));
        assert_eq!(column("AAAA1"), None);
        assert_eq!(excel_date(1.0).as_deref(), Some("1900-01-01"));
        assert_eq!(excel_date(61.0).as_deref(), Some("1900-03-01"));
        assert_eq!(excel_date(0.75).as_deref(), Some("18:00"));
        assert!(
            date_code("yyyy-mm-dd")
                && date_code("h:mm")
                && !date_code("#,##0\"원\"")
                && !date_code("[$₩-412]#,##0")
        );
    }

    #[test]
    fn long_sheets_say_where_they_were_cut() {
        let d = dir("rows");
        let p = d.join("긴표.xlsx");
        let rows: String = (1..=MAX_ROWS + 10)
            .map(|i| format!(r#"<row><c r="A{i}"><v>{i}</v></c></row>"#))
            .collect();
        let sheet = format!("<worksheet><sheetData>{rows}</sheetData></worksheet>");
        zip_owned(
            &p,
            &book(
                r#"<Relationships><Relationship Id="rId1" Target="worksheets/sheet1.xml"/></Relationships>"#,
                &[("xl/worksheets/sheet1.xml", &sheet)],
                &[(
                    "xl/workbook.xml",
                    r#"<workbook><sheets><sheet name="큰 표" r:id="rId1"/></sheets></workbook>"#,
                )],
            ),
        );
        let text = extract(&p).unwrap();
        assert!(
            text.contains(&format!("\n{MAX_ROWS}\n"))
                && !text.contains(&format!("\n{}\n", MAX_ROWS + 1))
        );
        assert!(text.contains("줄까지만 옮겼어요"), "{text}");
        // 시트 수 한도에 닿아도 빠진 것이 있다고 적는다(AI 가 전부 읽었다고 답하지 않게)
        let q = d.join("시트많음.xlsx");
        let n = MAX_SHEETS + 1;
        let rels: String = (1..=n)
            .map(|i| format!(r#"<Relationship Id="rId{i}" Target="worksheets/sheet{i}.xml"/>"#))
            .collect();
        let names: String = (1..=n)
            .map(|i| format!(r#"<sheet name="시트{i}" r:id="rId{i}"/>"#))
            .collect();
        let sheets: Vec<(String, String)> = (1..=n)
            .map(|i| {
                (
                    format!("xl/worksheets/sheet{i}.xml"),
                    format!(r#"<worksheet><sheetData><row><c r="A1"><v>{i}</v></c></row></sheetData></worksheet>"#),
                )
            })
            .collect();
        let sheet_refs: Vec<(&str, &str)> = sheets
            .iter()
            .map(|(a, b)| (a.as_str(), b.as_str()))
            .collect();
        let workbook = format!("<workbook><sheets>{names}</sheets></workbook>");
        zip_owned(
            &q,
            &book(
                &format!("<Relationships>{rels}</Relationships>"),
                &sheet_refs,
                &[("xl/workbook.xml", &workbook)],
            ),
        );
        let text = extract(&q).unwrap();
        assert!(
            text.contains(&format!("## 시트: 시트{MAX_SHEETS}"))
                && !text.contains(&format!("시트{n}\n"))
        );
        assert!(text.ends_with(CUT_NOTE), "{text}");
    }

    /// 이상한 파일도 오래 걸리거나 메모리를 다 쓰지 않는다(보안 리뷰 실측: 칸 정규식이 제곱 시간, 같은 글을 여러 칸이 가리킴)
    #[test]
    fn hostile_workbooks_stay_small_and_fast() {
        let d = dir("hostile");
        let rels = r#"<Relationships><Relationship Id="rId1" Target="worksheets/sheet1.xml"/></Relationships>"#;
        let book_xml = r#"<workbook><sheets><sheet name="s" r:id="rId1"/></sheets></workbook>"#;
        // 닫지 않은 칸이 4만 번 이어진다
        let open = format!(
            "<worksheet><sheetData><row>{}</row></sheetData></worksheet>",
            "<c a><c b/>".repeat(40_000)
        );
        let p = d.join("느림.xlsx");
        zip_owned(
            &p,
            &book(
                rels,
                &[("xl/worksheets/sheet1.xml", &open)],
                &[("xl/workbook.xml", book_xml)],
            ),
        );
        let started = Instant::now();
        let _ = extract(&p);
        assert!(started.elapsed().as_secs() < 3, "{:?}", started.elapsed());
        // 1MB 공유 글 하나를 칸 300개가 가리킨다
        let cells: String = (1..=300)
            .map(|i| format!(r#"<row><c r="A{i}" t="s"><v>0</v></c></row>"#))
            .collect();
        let shared = format!("<sst><si><t>{}</t></si></sst>", "가".repeat(1 << 20));
        let q = d.join("반복.xlsx");
        zip_owned(
            &q,
            &book(
                rels,
                &[(
                    "xl/worksheets/sheet1.xml",
                    &format!("<worksheet><sheetData>{cells}</sheetData></worksheet>"),
                )],
                &[
                    ("xl/workbook.xml", book_xml),
                    ("xl/sharedStrings.xml", &shared),
                ],
            ),
        );
        let text = extract(&q).unwrap();
        assert!(text.chars().count() <= MAX_TEXT + CUT_NOTE.chars().count() + 2);
        assert!(text.ends_with(CUT_NOTE));
        assert!(
            text.lines().nth(1).unwrap().chars().count() <= MAX_CELL + 1,
            "칸 하나는 잘라서"
        );
    }

    #[test]
    fn other_files_and_broken_files_are_left_alone() {
        let d = dir("other");
        let txt = d.join("메모.txt");
        fs::write(&txt, "글").unwrap();
        assert!(extract(&txt).is_none());
        let broken = d.join("깨진.docx");
        fs::write(&broken, b"not zip").unwrap();
        assert!(extract(&broken).is_none());
        assert!(write_sidecar(&broken).is_none());
        assert!(!sidecar(&broken).exists());
        assert!(convertible(Path::new("a.XLSX")) && !convertible(Path::new("a.pdf")));
        assert!(unreadable(&broken), "사본을 못 만든 워드는 못 읽음");
        assert!(unreadable(Path::new("보고서.hwp")) && unreadable(Path::new("옛날.XLS")));
        assert!(!unreadable(Path::new("사진.png")) && !unreadable(&txt));
    }

    #[test]
    fn the_screen_uses_the_same_unreadable_list() {
        let app = include_str!("../../../ui/src/app.ts");
        let line = app
            .lines()
            .find(|l| l.contains("export const UNREADABLE"))
            .expect("ui/src/app.ts 의 UNREADABLE");
        for e in UNREADABLE {
            assert!(
                line.contains(&format!("\"{e}\"")),
                "{e} 가 화면 목록에 없어요: {line}"
            );
        }
        assert_eq!(line.matches('"').count(), UNREADABLE.len() * 2, "{line}");
    }

    #[test]
    fn long_text_is_cut_with_a_note() {
        let long = "가".repeat(MAX_TEXT + 10);
        let cut = cap(&long, false);
        assert!(cut.ends_with(CUT_NOTE));
        assert_eq!(cut.chars().filter(|c| *c == '가').count(), MAX_TEXT);
        assert!(
            cap("짧음", true).ends_with(CUT_NOTE),
            "모으다 잘렸으면 짧아도 알린다"
        );
    }

    #[test]
    fn targets_stay_inside_the_folder() {
        let put = |d: &Path, file: &str| {
            plan(file).and_then(|(dirs, name)| put_file(d, &dirs, &name, b"x"))
        };
        let target = put;
        let d = dir("target");
        let root = fs::canonicalize(&d).unwrap();
        assert_eq!(target(&d, "표.xlsx").unwrap(), root.join("표.xlsx"));
        assert_eq!(
            target(&d, "./새 폴더/글.PDF").unwrap(),
            root.join("새 폴더/글.PDF")
        );
        assert!(root.join("새 폴더").is_dir(), "없는 하위 폴더는 만든다");
        assert_eq!(fs::read(root.join("표.xlsx")).unwrap(), b"x");
        assert!(
            target(&d, "표.xlsx").is_ok(),
            "같은 이름 파일은 바꿔 넣는다"
        );
        for bad in [
            "../밖.xlsx",
            "/tmp/밖.xlsx",
            "표.txt",
            "표",
            ".calcifer-make/a.xlsx",
            ".git/a.docx",
            ".GIT/a.pdf",
            ".CALCIFER-MAKE/a.xlsx",
            "앱/.git/a.pdf",
        ] {
            assert!(target(&d, bad).is_err(), "{bad}");
        }
        #[cfg(unix)]
        {
            let out = dir("target-out");
            std::os::unix::fs::symlink(&out, d.join("링크")).unwrap();
            assert!(
                target(&d, "링크/표.xlsx").is_err(),
                "링크 폴더를 따라가지 않는다"
            );
            std::os::unix::fs::symlink(out.join("x.xlsx"), d.join("링크표.xlsx")).unwrap();
            assert!(
                target(&d, "링크표.xlsx").is_err(),
                "링크 파일을 덮어쓰지 않는다"
            );
        }
    }

    #[test]
    fn guides_say_what_to_do() {
        assert!(make_guide(true, false).contains(MAKE_DIR));
        assert!(make_guide(true, true).contains("새 파일 목록"));
        assert!(
            !make_guide(true, true).contains(MAKE_DIR),
            "계획에는 만드는 법을 주지 않는다"
        );
        let none = make_guide(false, false);
        assert!(none.contains("CSV") && none.contains("다른 이름으로 저장"));
        assert_eq!(make_guide(false, true), none);
    }

    /// 명세로 네 형식을 만들고 다시 읽는다(파이썬이 없으면 없다고 알리는지만 본다)
    /// 중지하면 남은 명세는 만들지 않고, 개수 한도를 넘은 명세는 안내 한 줄로 묶는다
    #[tokio::test]
    async fn stopping_skips_specs_and_extra_specs_are_one_line() {
        let d = dir("make-stop");
        let specs = d.join(MAKE_DIR);
        fs::create_dir_all(&specs).unwrap();
        for i in 0..MAX_SPECS + 2 {
            fs::write(
                specs.join(format!("{i:02}.json")),
                r#"{"file": "a.pdf", "blocks": []}"#,
            )
            .unwrap();
        }
        let stop = crate::engine::Stop::new();
        stop.cancel();
        let made = make_docs(&d, &stop).await;
        assert_eq!(made.len(), 1, "{made:?}");
        assert_eq!(made[0].file, "그 밖의 2개");
        assert!(!d.join("a.pdf").exists() && !specs.exists());
    }

    #[tokio::test]
    async fn specs_become_documents_and_the_spec_folder_goes_away() {
        let d = dir("make");
        let specs = d.join(MAKE_DIR);
        fs::create_dir_all(&specs).unwrap();
        let put = |name: &str, body: serde_json::Value| {
            fs::write(specs.join(name), body.to_string()).unwrap()
        };
        let rows = serde_json::json!([["이름", "가격"], ["라떼 & 우유", 4500], ["없음", f64::NAN]]);
        put(
            "1.json",
            serde_json::json!({"file": "표.xlsx", "sheets": [{"name": "메뉴", "rows": rows}, {"name": "메뉴 ", "rows": [["둘"]]}]}),
        );
        put(
            "2.json",
            serde_json::json!({"file": "글/안내.docx", "blocks": [["h1", "안내"], ["li", "딸기"], ["table", rows]]}),
        );
        put(
            "3.json",
            serde_json::json!({"file": "발표.pptx", "slides": [{"title": "첫 장", "lines": ["하나"]}, {"title": "둘째 장"}]}),
        );
        put(
            "4.json",
            serde_json::json!({"file": "글.pdf", "blocks": [["h1", "안내 ✓ © – · ― 漢"], ["li", "점"], ["p", "가".repeat(4000)]]}),
        );
        put(
            "5.json",
            serde_json::json!({"file": "../밖.xlsx", "sheets": []}),
        );
        fs::write(specs.join("6.json"), "{ 깨짐").unwrap();
        // 예전처럼 정해진 임시 이름이면 AI 가 그 이름으로 밖을 가리키는 링크를 둘 수 있었다(임시 이름은 이제 무작위)
        #[cfg(unix)]
        let outside = {
            let o = dir("make-outside").join("지키기.txt");
            fs::write(&o, "그대로").unwrap();
            std::os::unix::fs::symlink(&o, d.join(".calcifer-만드는중-표.xlsx")).unwrap();
            o
        };
        let made = make_docs(&d, &crate::engine::Stop::new()).await;
        #[cfg(unix)]
        assert_eq!(
            fs::read_to_string(&outside).unwrap(),
            "그대로",
            "링크를 따라 밖을 덮어쓰지 않는다"
        );
        #[cfg(unix)]
        fs::remove_file(d.join(".calcifer-만드는중-표.xlsx")).unwrap();
        assert!(!specs.exists(), "명세 폴더는 지운다");
        assert_eq!(made.len(), 6);
        assert_eq!(made[4].file, "../밖.xlsx");
        assert!(made[4].error.as_deref().unwrap().contains("폴더 밖"));
        assert!(made[5].error.is_some());
        if python().is_none() {
            assert!(made[0].error.as_deref().unwrap().contains("도구가 없어요"));
            return;
        }
        for m in &made[..4] {
            assert_eq!(m.error, None, "{m:?}");
        }
        assert!(
            extract(&d.join("표.xlsx"))
                .unwrap()
                .contains("이름\t가격\n라떼 & 우유\t4500\n없음\n")
        );
        let word = extract(&d.join("글/안내.docx")).unwrap();
        assert!(
            word.contains("• 딸기") && word.contains("라떼 & 우유\t4500"),
            "{word}"
        );
        let slides = extract(&d.join("발표.pptx")).unwrap();
        assert!(slides.contains("## 슬라이드 2\n둘째 장"), "{slides}");
        let pdf = fs::read(d.join("글.pdf")).unwrap();
        let pdf_text = String::from_utf8_lossy(&pdf);
        assert!(pdf.starts_with(b"%PDF-1.4") && pdf.ends_with(b"%%EOF\n"));
        assert!(pdf_text.contains("/Count 2"), "긴 글은 다음 쪽으로");
        // 영문·한글·한자가 아닌 기호는 PDF 프로그램이 엉뚱하게 그려 비슷한 영문으로 바꾼다. 목록 머리도 영문 줄표
        let hex = |s: &str| {
            s.chars()
                .map(|c| format!("{:04X}", c as u32))
                .collect::<String>()
        };
        assert!(
            pdf_text.contains(&hex("안내 V (c) - - - 漢")) && pdf_text.contains(&hex("- 점")),
            "기호를 바꿔 그린다"
        );
        assert!(
            !fs::read_dir(&d)
                .unwrap()
                .flatten()
                .any(|e| e.file_name().to_string_lossy().contains("만드는중"))
        );
    }
}
