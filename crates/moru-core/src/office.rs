//! 엑셀·워드·파워포인트 첨부를 글로 바꾼 사본(이슈 139).
//!
//! AI 프로그램은 사진·PDF·글 파일은 바로 읽지만 docx·xlsx·pptx 는 읽지 못한다. 첨부를 보관할 때 글만 뽑아
//! 같은 폴더에 `<이름>.글.txt` 로 두고, AI 에게는 그 사본을 읽으라고 알린다. 원본은 그대로 둔다.
//! 압축을 푸는 크기와 뽑는 글 길이에 한도를 둔다(이상한 파일이 메모리를 다 쓰지 않게).
//!
//! 만들기는 반대 방향이다. Moru 가 파이썬 표준 라이브러리만 쓰는 도우미(`assets/moru_docs.py`)를 데이터 폴더
//! `tools/` 에 깔아 두고, AI 는 그 도우미를 부르는 짧은 스크립트를 써서 사용자가 허락한 명령으로 돌린다.
//! 인터넷이 막혀 패키지를 깔 수 없어도 엑셀·워드·파워포인트·PDF(한글 포함)를 만든다.

use regex::Regex;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

/// 사본 이름 끝(원본 이름 뒤에 붙인다)
pub const SIDE: &str = ".글.txt";
/// 압축 안 한 부분 하나를 읽는 한도
const MAX_PART: u64 = 16 << 20;
/// 뽑는 글 한도(넘으면 자르고 잘랐다고 적는다)
const MAX_TEXT: usize = 200_000;
/// 표에서 읽는 줄 한도(시트 하나)
const MAX_ROWS: usize = 5_000;

/// 문서 만들기 도우미 원본
pub const HELPER: &str = include_str!("../assets/moru_docs.py");
/// 도우미를 두는 데이터 폴더 아래 폴더 이름
pub const TOOLS: &str = "tools";

/// 도우미 폴더(`data` 는 Moru 데이터 폴더)
pub fn tools_dir(data: &Path) -> PathBuf {
    data.join(TOOLS)
}

/// 도우미를 깔고 그 폴더를 돌려준다. 내용이 같으면 다시 쓰지 않는다
pub fn install_helper(data: &Path) -> std::io::Result<PathBuf> {
    let dir = tools_dir(data);
    fs::create_dir_all(&dir)?;
    let file = dir.join("moru_docs.py");
    if fs::read_to_string(&file).ok().as_deref() != Some(HELPER) {
        fs::write(&file, HELPER)?;
    }
    Ok(dir)
}

/// 명령으로 파이썬을 돌릴 수 있는지(파일만 본다). 맥의 /usr/bin/python3 는 개발 도구가 없으면 설치 창을 띄우는
/// 껍데기라, 개발 도구나 Xcode 안의 진짜 파이썬이 있을 때만 된다고 본다
pub fn python_ready() -> bool {
    if cfg!(target_os = "macos") {
        return Path::new("/Library/Developer/CommandLineTools/usr/bin/python3").exists()
            || Path::new("/Applications/Xcode.app/Contents/Developer/usr/bin/python3").exists();
    }
    std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).any(|d| d.join("python3").is_file()))
        .unwrap_or(false)
}

/// 바꿀 수 있는 요청에 붙이는 문서 만들기 안내. `tools` 가 없으면(명령·파이썬을 못 씀) 대신 만들 것을 알린다
pub fn make_guide(tools: Option<&Path>) -> String {
    let Some(dir) = tools else {
        return "이 컴퓨터에서는 엑셀·워드·파워포인트·PDF 파일을 만들 수 없어요(명령이나 파이썬을 쓸 수 없음). 그런 파일을 원하면 같은 내용을 마크다운·CSV·HTML 파일로 만들고, 그렇게 한 까닭을 알려 주세요.".into();
    };
    let dir = format!("{:?}", dir.display().to_string());
    format!(
        "엑셀(.xlsx)·워드(.docx)·파워포인트(.pptx)·PDF 파일을 만들어야 하면, 이 폴더에 `.moru-만들기.py` 같은 만들기 스크립트를 쓰고 그 스크립트를 실행하는 명령(`python3 .moru-만들기.py`)을 MORU_RUN 목록에 '…파일을 만들어요' 설명과 함께 적으세요. 스크립트는 바깥 패키지 없이 Moru 도우미만 쓰세요. 맨 위에 `import sys; sys.path.insert(0, {dir}); import moru_docs` 를 쓰고 다음을 부르세요: moru_docs.excel(경로, {{\"시트 이름\": [[칸, ...], ...]}}), moru_docs.word(경로, [(\"h1\", 제목), (\"h2\", 소제목), (\"p\", 글), (\"li\", 목록 한 줄), (\"table\", [[칸, ...], ...])]), moru_docs.slides(경로, [{{\"title\": 제목, \"lines\": [줄, ...]}}]), moru_docs.pdf(경로, word 와 같은 목록). 표의 첫 줄은 머리줄이에요. 사용자가 명령을 허락하지 않으면 그 파일은 만들 수 없어요. 그때는 같은 내용을 마크다운·CSV 파일로 만들고 그렇게 했다고 알려 주세요."
    )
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

fn kind(p: &Path) -> Option<Kind> {
    let ext = p.extension()?.to_string_lossy().to_ascii_lowercase();
    match ext.as_str() {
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
    let mut zip = zip::ZipArchive::new(fs::File::open(p).ok()?).ok()?;
    let text = match k {
        Kind::Word => word(&part(&mut zip, "word/document.xml")?),
        Kind::Slides => slides(&mut zip),
        Kind::Excel => excel(&mut zip)?,
    };
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    Some(cap(text))
}

fn cap(text: &str) -> String {
    match text.char_indices().nth(MAX_TEXT) {
        Some((at, _)) => format!("{}\n\n(글이 길어 여기까지만 옮겼어요)", &text[..at]),
        None => text.to_string(),
    }
}

type Zip = zip::ZipArchive<fs::File>;

fn part(zip: &mut Zip, name: &str) -> Option<String> {
    let f = zip.by_name(name).ok()?;
    let mut bytes = Vec::new();
    f.take(MAX_PART).read_to_end(&mut bytes).ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

fn decode(s: &str) -> String {
    html_escape::decode_html_entities(s).into_owned()
}

/// 줄 끝 공백과 세 줄 넘는 빈 줄을 정리한다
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

static WORD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"<w:t(?:\s[^>]*)?>([^<]*)</w:t>|<w:tab/>|<w:br/>|</w:p>|</w:tc>|</w:tr>").unwrap()
});

fn word(xml: &str) -> String {
    let mut out = String::new();
    for c in WORD.captures_iter(xml) {
        match (c.get(1), c.get(0).map(|m| m.as_str())) {
            (Some(t), _) => out.push_str(&decode(t.as_str())),
            (None, Some("<w:tab/>" | "</w:tc>")) => out.push('\t'),
            (None, _) => out.push('\n'),
        }
    }
    tidy(&out)
}

static SLIDE_NAME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^ppt/slides/slide(\d+)\.xml$").unwrap());
static SLIDE_TEXT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"<a:t>([^<]*)</a:t>|</a:p>").unwrap());

fn slides(zip: &mut Zip) -> String {
    let mut names: Vec<(u32, String)> = zip
        .file_names()
        .filter_map(|n| {
            let c = SLIDE_NAME.captures(n)?;
            Some((c[1].parse().ok()?, n.to_string()))
        })
        .collect();
    names.sort();
    let mut out = String::new();
    for (n, name) in names {
        let Some(xml) = part(zip, &name) else {
            continue;
        };
        out.push_str(&format!("\n## 슬라이드 {n}\n"));
        for c in SLIDE_TEXT.captures_iter(&xml) {
            match c.get(1) {
                Some(t) => out.push_str(&decode(t.as_str())),
                None => out.push('\n'),
            }
        }
    }
    tidy(&out)
}

static TAG: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"<(sheet|Relationship)\s[^>]*>").unwrap());
static SI: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)<si>(.*?)</si>").unwrap());
static T: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<t(?:\s[^>]*)?>([^<]*)</t>").unwrap());
static ROW: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)<row[^>]*>(.*?)</row>").unwrap());
static CELL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?s)<c\s([^>]*?)(?:/>|>(.*?)</c>)").unwrap());
static V: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<v>([^<]*)</v>").unwrap());

/// 태그 안 속성 값 하나(`name="값"`)
fn attr(tag: &str, name: &str) -> Option<String> {
    let at = tag.find(&format!(" {name}=\""))? + name.len() + 3;
    let end = tag[at..].find('"')?;
    Some(decode(&tag[at..at + end]))
}

/// 열 글자(A·B·…·AA)를 0부터 센 번호로
fn column(r: &str) -> usize {
    r.chars()
        .take_while(|c| c.is_ascii_alphabetic())
        .fold(0, |n, c| {
            n * 26 + (c.to_ascii_uppercase() as usize - 'A' as usize + 1)
        })
        .saturating_sub(1)
}

fn excel(zip: &mut Zip) -> Option<String> {
    let book = part(zip, "xl/workbook.xml")?;
    let rels = part(zip, "xl/_rels/workbook.xml.rels").unwrap_or_default();
    let shared: Vec<String> = part(zip, "xl/sharedStrings.xml")
        .map(|x| {
            SI.captures_iter(&x)
                .map(|si| T.captures_iter(&si[1]).map(|t| decode(&t[1])).collect())
                .collect()
        })
        .unwrap_or_default();
    let targets: Vec<(String, String)> = TAG
        .find_iter(&rels)
        .filter_map(|m| Some((attr(m.as_str(), "Id")?, attr(m.as_str(), "Target")?)))
        .collect();
    let mut out = String::new();
    for m in TAG
        .find_iter(&book)
        .filter(|m| m.as_str().starts_with("<sheet "))
    {
        let tag = m.as_str();
        let name = attr(tag, "name").unwrap_or_default();
        let Some(rid) = attr(tag, "r:id") else {
            continue;
        };
        let Some((_, target)) = targets.iter().find(|(id, _)| *id == rid) else {
            continue;
        };
        let path = match target.strip_prefix('/') {
            Some(abs) => abs.to_string(),
            None => format!("xl/{target}"),
        };
        let Some(xml) = part(zip, &path) else {
            continue;
        };
        out.push_str(&format!("\n## 시트: {name}\n"));
        for row in ROW.captures_iter(&xml).take(MAX_ROWS) {
            let mut cells: Vec<String> = vec![];
            for c in CELL.captures_iter(&row[1]) {
                let attrs = format!(" {}", &c[1]);
                let body = c.get(2).map(|b| b.as_str()).unwrap_or("");
                let value = match attr(&attrs, "t").as_deref() {
                    Some("s") => V
                        .captures(body)
                        .and_then(|v| v[1].trim().parse::<usize>().ok())
                        .and_then(|i| shared.get(i).cloned())
                        .unwrap_or_default(),
                    Some("inlineStr") => T.captures_iter(body).map(|t| decode(&t[1])).collect(),
                    _ => V.captures(body).map(|v| decode(&v[1])).unwrap_or_default(),
                };
                let at = attr(&attrs, "r").map(|r| column(&r)).unwrap_or(cells.len());
                if at >= cells.len() && at < 1_000 {
                    cells.resize(at, String::new());
                    cells.push(value.replace(['\t', '\n'], " "));
                }
            }
            out.push_str(cells.join("\t").trim_end());
            out.push('\n');
        }
    }
    Some(tidy(&out))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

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
        let d = std::env::temp_dir().join(format!("moru-office-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn word_paragraphs_tables_and_entities_become_lines() {
        let d = dir("word");
        let p = d.join("메뉴판.docx");
        make(
            &p,
            &[(
                "word/document.xml",
                r#"<w:document><w:body>
            <w:p><w:r><w:t>아메리카노</w:t></w:r><w:r><w:t xml:space="preserve"> &amp; 라떼</w:t></w:r></w:p>
            <w:tbl><w:tr><w:tc><w:p><w:r><w:t>이름</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>가격</w:t></w:r></w:p></w:tc></w:tr></w:tbl>
            </w:body></w:document>"#,
            )],
        );
        let text = extract(&p).unwrap();
        assert!(text.starts_with("아메리카노 & 라떼\n"), "{text}");
        assert!(text.contains("이름"));
        assert!(text.contains("가격"));
        let side = write_sidecar(&p).unwrap();
        assert_eq!(side, d.join("메뉴판.docx.글.txt"));
        assert_eq!(fs::read_to_string(side).unwrap(), text);
    }

    #[test]
    fn slides_come_in_number_order() {
        let d = dir("slides");
        let p = d.join("발표.pptx");
        let slide = |t: &str| format!("<p:sld><a:p><a:r><a:t>{t}</a:t></a:r></a:p></p:sld>");
        make(
            &p,
            &[
                ("ppt/slides/slide10.xml", &slide("열")),
                ("ppt/slides/slide2.xml", &slide("둘")),
            ],
        );
        let text = extract(&p).unwrap();
        assert!(
            text.find("슬라이드 2").unwrap() < text.find("슬라이드 10").unwrap(),
            "{text}"
        );
        assert!(text.contains("둘") && text.contains("열"));
    }

    #[test]
    fn excel_sheets_rows_shared_and_inline_strings() {
        let d = dir("excel");
        let p = d.join("가격표.xlsx");
        make(
            &p,
            &[
                (
                    "xl/workbook.xml",
                    r#"<workbook><sheets><sheet name="메뉴" sheetId="1" r:id="rId1"/></sheets></workbook>"#,
                ),
                (
                    "xl/_rels/workbook.xml.rels",
                    r#"<Relationships><Relationship Target="worksheets/sheet1.xml" Id="rId1" Type="x"/></Relationships>"#,
                ),
                (
                    "xl/sharedStrings.xml",
                    r#"<sst><si><t>이름</t></si><si><r><t>가</t></r><r><t>격</t></r></si></sst>"#,
                ),
                (
                    "xl/worksheets/sheet1.xml",
                    r#"<worksheet><sheetData>
                <row r="1"><c r="A1" t="s"><v>0</v></c><c r="C1" t="s"><v>1</v></c></row>
                <row r="2"><c r="A2" t="inlineStr"><is><t>라떼</t></is></c><c r="C2"><v>4500</v></c></row>
            </sheetData></worksheet>"#,
                ),
            ],
        );
        let text = extract(&p).unwrap();
        assert!(
            text.contains("## 시트: 메뉴\n이름\t\t가격\n라떼\t\t4500"),
            "{text}"
        );
    }

    #[test]
    fn other_files_and_broken_files_are_left_alone() {
        let d = dir("other");
        let txt = d.join("메모.txt");
        fs::write(&txt, "글").unwrap();
        assert!(extract(&txt).is_none());
        let broken = d.join("깨진.docx");
        fs::write(&broken, "zip 아님").unwrap();
        assert!(extract(&broken).is_none());
        assert!(write_sidecar(&broken).is_none());
        assert!(!sidecar(&broken).exists());
        assert!(convertible(Path::new("a.XLSX")) && !convertible(Path::new("a.pdf")));
        assert_eq!(column("AB12"), 27);
    }

    #[test]
    fn helper_makes_documents_that_read_back() {
        let d = dir("helper");
        let tools = install_helper(&d).unwrap();
        assert_eq!(
            fs::read_to_string(tools.join("moru_docs.py")).unwrap(),
            HELPER
        );
        let guide = make_guide(Some(&tools));
        assert!(guide.contains(&format!(
            "sys.path.insert(0, {:?})",
            tools.display().to_string()
        )));
        assert!(make_guide(None).contains("만들 수 없어요"));
        let Ok(python) = which_python() else { return };
        let script = d.join("make.py");
        fs::write(&script, format!(
            "import sys; sys.path.insert(0, {:?}); import moru_docs as m\n\
             rows = [['이름', '가격'], ['라떼 & 우유', 4500]]\n\
             m.excel('표.xlsx', {{'메뉴': rows, '메뉴 ': [['둘']]}})\n\
             m.word('글.docx', [('h1', '안내'), ('li', '딸기'), ('table', rows)])\n\
             m.slides('발표.pptx', [{{'title': '첫 장', 'lines': ['하나']}}, {{'title': '둘째 장'}}])\n\
             m.pdf('글.pdf', [('h1', '안내'), ('p', '가' * 4000)])\n",
            tools.display().to_string()
        )).unwrap();
        let ok = std::process::Command::new(python)
            .arg(&script)
            .current_dir(&d)
            .status()
            .unwrap();
        assert!(ok.success());
        assert!(
            extract(&d.join("표.xlsx"))
                .unwrap()
                .contains("이름\t가격\n라떼 & 우유\t4500")
        );
        let word = extract(&d.join("글.docx")).unwrap();
        assert!(
            word.contains("안내") && word.contains("• 딸기") && word.contains("라떼 & 우유"),
            "{word}"
        );
        let slides = extract(&d.join("발표.pptx")).unwrap();
        assert!(slides.contains("## 슬라이드 2\n둘째 장"), "{slides}");
        let pdf = fs::read(d.join("글.pdf")).unwrap();
        assert!(pdf.starts_with(b"%PDF-1.4") && pdf.ends_with(b"%%EOF\n"));
        assert!(
            String::from_utf8_lossy(&pdf).contains("/Count 2"),
            "긴 글은 다음 쪽으로"
        );
    }

    /// 시험용 파이썬(없으면 시험을 건너뛴다)
    fn which_python() -> Result<PathBuf, ()> {
        let p = std::env::var_os("PATH").ok_or(())?;
        std::env::split_paths(&p)
            .map(|d| d.join("python3"))
            .find(|f| f.is_file())
            .ok_or(())
    }

    #[test]
    fn long_text_is_cut_with_a_note() {
        let long = "가".repeat(MAX_TEXT + 10);
        let cut = cap(&long);
        assert!(cut.ends_with("(글이 길어 여기까지만 옮겼어요)"));
        assert_eq!(cut.chars().filter(|c| *c == '가').count(), MAX_TEXT);
    }
}
