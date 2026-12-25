//! 팀 꾸러미(이슈 143): 폴더 지침·스킬·연결을 zip 하나로 묶어 주고받는다. 스킬 하나만 담으면 '스킬 나누기'다.
//!
//! zip 안 모양(받을 때 이 밖의 이름은 거절한다):
//! - `calcifer-pack.json`: 꾸러미 표시와 판 번호
//! - `guide.json`: 폴더 지침(지침·항상 지킬 것·읽기만). 늘 참고할 파일은 폴더마다 달라 넣지 않는다
//! - `links.json`: 연결 설정(`connections::share_config`, 열쇠 값 없음)
//! - `skills/<이름>/…`: 스킬 폴더의 파일들(링크·숨김 파일은 넣지 않는다)
//!
//! 받을 때는 남이 만든 파일로 본다: 이름은 정해진 꼴만, 개수·크기를 제한하고, 링크 항목은 거절한다.
//! 화면이 내용을 모두 보여 준 뒤 사용자가 고른 것만 더한다. 스킬은 같은 이름이 있으면 건너뛴다.

use crate::folders::FolderGuide;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};

pub const MARK: &str = "calcifer-pack.json";
const KIND: &str = "calcifer-team-pack";
/// 받을 때 한도
const MAX_ENTRIES: usize = 300;
const MAX_FILE: u64 = 512 * 1024;
const MAX_TOTAL: u64 = 8 * 1024 * 1024;
/// 만들 때 스킬 하나에 넣을 파일 수
const MAX_SKILL_FILES: usize = 100;

#[derive(Serialize, Deserialize)]
struct Mark {
    kind: String,
    version: u32,
}

/// 지침 중 나눌 부분
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SharedGuide {
    pub guide: String,
    pub keep: Vec<String>,
    pub readonly: bool,
}

impl SharedGuide {
    pub fn from_guide(g: &FolderGuide) -> Self {
        SharedGuide {
            guide: g.guide.clone(),
            keep: g.keep.clone(),
            readonly: g.readonly,
        }
    }
    pub fn is_empty(&self) -> bool {
        self.guide.trim().is_empty() && self.keep.is_empty() && !self.readonly
    }
}

/// 꾸러미 안 스킬 하나
#[derive(Clone, Debug, Serialize)]
pub struct PackSkill {
    pub name: String,
    pub description: String,
    /// SKILL.md 글(미리 보기)
    pub body: String,
    /// 스킬 폴더 안 상대 경로들(SKILL.md 포함)
    pub files: Vec<String>,
    #[serde(skip)]
    data: Vec<(String, Vec<u8>)>,
}

/// 읽은 꾸러미(화면 미리 보기)
#[derive(Clone, Debug, Default, Serialize)]
pub struct Pack {
    pub guide: Option<SharedGuide>,
    pub skills: Vec<PackSkill>,
    /// 연결 설정 글(그대로 '연결 추가'에 넣는다). 없으면 빈 글
    pub links: String,
    /// 연결 이름들(미리 보기)
    pub link_names: Vec<String>,
}

/// 만들기. `skills` 는 스킬 폴더 경로들. 담은 항목 수를 돌려준다.
pub fn make(
    target: &Path,
    guide: Option<&SharedGuide>,
    skills: &[PathBuf],
    links: Option<&serde_json::Value>,
) -> Result<usize, String> {
    use zip::write::SimpleFileOptions;
    let mut part = target.as_os_str().to_owned();
    part.push(".part");
    let part = PathBuf::from(part);
    let run = || -> Result<usize, String> {
        let file = fs::File::create(&part)
            .map_err(|e| crate::tr!("zip 파일을 만들지 못했어요: {e}", e = e))?;
        let mut zip = zip::ZipWriter::new(file);
        let opt = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        let mut put = |name: &str, bytes: &[u8]| -> Result<(), String> {
            zip.start_file(name, opt).map_err(|e| e.to_string())?;
            zip.write_all(bytes).map_err(|e| e.to_string())
        };
        let mark = serde_json::to_vec_pretty(&Mark {
            kind: KIND.into(),
            version: 1,
        })
        .map_err(|e| e.to_string())?;
        put(MARK, &mark)?;
        let mut count = 0;
        if let Some(g) = guide.filter(|g| !g.is_empty()) {
            put(
                "guide.json",
                &serde_json::to_vec_pretty(g).map_err(|e| e.to_string())?,
            )?;
            count += 1;
        }
        if let Some(l) =
            links.filter(|l| l["mcpServers"].as_object().is_some_and(|o| !o.is_empty()))
        {
            put(
                "links.json",
                &serde_json::to_vec_pretty(l).map_err(|e| e.to_string())?,
            )?;
            count += 1;
        }
        for dir in skills {
            let name = dir
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .filter(|n| skill_name_ok(n))
                .ok_or(crate::tr!("스킬 폴더 이름에 쓸 수 없는 글자가 있어요."))?;
            if !dir.join("SKILL.md").is_file() {
                return Err(crate::tr!("'{name}' 에 SKILL.md 가 없어요.", name));
            }
            for rel in skill_files(dir)? {
                let bytes = fs::read(dir.join(&rel))
                    .map_err(|e| crate::tr!("'{name}' 파일을 읽지 못했어요: {e}", name, e = e))?;
                put(&format!("skills/{name}/{rel}"), &bytes)?;
            }
            count += 1;
        }
        zip.finish().map_err(|e| e.to_string())?;
        Ok(count)
    };
    match run() {
        Ok(n) => fs::rename(&part, target).map(|_| n).map_err(|e| {
            let _ = fs::remove_file(&part);
            crate::tr!("zip 파일을 저장하지 못했어요: {e}", e = e)
        }),
        Err(e) => {
            let _ = fs::remove_file(&part);
            Err(e)
        }
    }
}

/// 스킬 폴더 안 파일(링크·숨김·큰 파일·비밀값으로 보이는 파일 제외, 상대 경로 '/' 로).
/// 비밀 파일(credentials.json·*.pem·열쇠가 적힌 글)은 꾸러미에 싣지 않는다(이슈 418 보안 리뷰)
fn skill_files(dir: &Path) -> Result<Vec<String>, String> {
    let mut out = vec![];
    let mut stack = vec![PathBuf::new()];
    while let Some(rel) = stack.pop() {
        let rd = fs::read_dir(dir.join(&rel))
            .map_err(|e| crate::tr!("스킬 폴더를 읽지 못했어요: {e}", e = e))?;
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            if n.starts_with('.') {
                continue;
            }
            let Ok(meta) = fs::symlink_metadata(e.path()) else {
                continue;
            };
            let r = rel.join(&n);
            if meta.is_dir() {
                stack.push(r);
            } else if meta.is_file() && meta.len() <= MAX_FILE {
                let shown = r
                    .components()
                    .map(|c| c.as_os_str().to_string_lossy())
                    .collect::<Vec<_>>()
                    .join("/");
                if crate::share::secret(&shown) || crate::share::secret_text(&e.path(), meta.len())
                {
                    // 설명서(SKILL.md)를 빼면 받는 쪽이 꾸러미 전체를 읽지 못한다. 빼지 않고 멈춰 알린다(이슈 418 2회차)
                    if shown == "SKILL.md" {
                        return Err(crate::tr!(
                            "SKILL.md 에 비밀값처럼 보이는 글이 있어서 꾸러미에 넣지 않았어요. 그 글을 지운 뒤 다시 만들어 주세요."
                        )
                        .to_string());
                    }
                    continue;
                }
                out.push(shown);
            }
        }
        if out.len() > MAX_SKILL_FILES {
            return Err(crate::tr!(
                "스킬 하나에 파일이 {MAX_SKILL_FILES}개보다 많아요.",
                MAX_SKILL_FILES
            ));
        }
    }
    out.sort();
    Ok(out)
}

fn skill_name_ok(n: &str) -> bool {
    !n.is_empty()
        && n.len() <= 64
        && !n.starts_with('.')
        && n.chars()
            .all(|c| c.is_alphanumeric() || c == '-' || c == '_' || c == '.')
}

/// 받기: 꾸러미를 읽어 미리 보기로. 이상한 꾸러미는 거절한다.
pub fn read(zip_path: &Path) -> Result<Pack, String> {
    let bad = |m: &str| crate::tr!("이 꾸러미는 열 수 없어요: {m}", m);
    let file = fs::File::open(zip_path).map_err(|e| bad(&e.to_string()))?;
    let mut zip = zip::ZipArchive::new(file).map_err(|_| bad(crate::tr!("zip 파일이 아니에요")))?;
    if zip.len() > MAX_ENTRIES {
        return Err(bad(crate::tr!("항목이 너무 많아요")));
    }
    let mut pack = Pack::default();
    let mut total = 0u64;
    let mut marked = false;
    let mut skills: std::collections::BTreeMap<String, Vec<(String, Vec<u8>)>> = Default::default();
    for i in 0..zip.len() {
        let mut f = zip
            .by_index(i)
            .map_err(|_| bad(crate::tr!("항목을 읽지 못했어요")))?;
        if f.is_dir() {
            continue;
        }
        if f.is_symlink() {
            return Err(bad(crate::tr!("링크가 들어 있어요")));
        }
        let name = f.name().map(|n| n.to_string()).unwrap_or_default();
        let Some(path) = f.enclosed_name() else {
            return Err(bad(crate::tr!("폴더 밖을 가리키는 이름이 있어요")));
        };
        if f.size() > MAX_FILE {
            return Err(bad(crate::tr!("너무 큰 파일이 있어요")));
        }
        total += f.size();
        if total > MAX_TOTAL {
            return Err(bad(crate::tr!("꾸러미가 너무 커요")));
        }
        let mut bytes = vec![];
        f.by_ref()
            .take(MAX_FILE + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| bad(crate::tr!("항목을 읽지 못했어요")))?;
        if bytes.len() as u64 > MAX_FILE {
            return Err(bad(crate::tr!("너무 큰 파일이 있어요")));
        }
        let parts: Vec<String> = path
            .components()
            .map(|c| match c {
                Component::Normal(s) => Ok(s.to_string_lossy().to_string()),
                _ => Err(()),
            })
            .collect::<Result<_, _>>()
            .map_err(|_| bad(crate::tr!("이상한 이름이 있어요")))?;
        match parts
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>()
            .as_slice()
        {
            [n] if *n == MARK => {
                let m: Mark = serde_json::from_slice(&bytes)
                    .map_err(|_| bad(crate::tr!("꾸러미 표시가 깨졌어요")))?;
                if m.kind != KIND || m.version != 1 {
                    return Err(bad(crate::tr!("Calcifer 꾸러미가 아니거나 새 판이에요")));
                }
                marked = true;
            }
            ["guide.json"] => {
                let g: SharedGuide = serde_json::from_slice(&bytes)
                    .map_err(|_| bad(crate::tr!("지침이 깨졌어요")))?;
                pack.guide = Some(g).filter(|g| !g.is_empty());
            }
            ["links.json"] => {
                let text = String::from_utf8(bytes)
                    .map_err(|_| bad(crate::tr!("연결 설정이 깨졌어요")))?;
                let v: serde_json::Value = serde_json::from_str(&text)
                    .map_err(|_| bad(crate::tr!("연결 설정이 깨졌어요")))?;
                pack.link_names = v["mcpServers"]
                    .as_object()
                    .map(|o| o.keys().cloned().collect())
                    .unwrap_or_default();
                pack.links = text;
            }
            ["skills", skill, rest @ ..] if !rest.is_empty() && skill_name_ok(skill) => {
                if rest.iter().any(|r| r.starts_with('.')) {
                    return Err(bad(crate::tr!("숨김 파일이 있어요")));
                }
                skills
                    .entry(skill.to_string())
                    .or_default()
                    .push((rest.join("/"), bytes));
            }
            _ => return Err(bad(&crate::tr!("모르는 항목 '{name}'", name))),
        }
    }
    if !marked {
        return Err(bad(crate::tr!("Calcifer 꾸러미 표시가 없어요")));
    }
    for (name, data) in skills {
        let Some(body) = data
            .iter()
            .find(|(r, _)| r == "SKILL.md")
            .map(|(_, b)| String::from_utf8_lossy(b).to_string())
        else {
            return Err(bad(&crate::tr!("'{name}' 스킬에 SKILL.md 가 없어요", name)));
        };
        let description = crate::extensions::front(&body)
            .ok()
            .flatten()
            .and_then(|m| m.get("description").cloned())
            .unwrap_or_default();
        pack.skills.push(PackSkill {
            name,
            description,
            body,
            files: data.iter().map(|(r, _)| r.clone()).collect(),
            data,
        });
    }
    Ok(pack)
}

/// 받은 스킬 하나를 `root`(…/.claude/skills) 아래에 더한다. 같은 이름이 있으면 false(건너뜀).
pub fn add_skill(root: &Path, skill: &PackSkill) -> Result<bool, String> {
    if root.join(&skill.name).exists() {
        return Ok(false);
    }
    fs::create_dir_all(root).map_err(|e| crate::tr!("스킬 폴더를 만들지 못했어요: {e}", e = e))?;
    let written = write_skill(root, skill);
    if written.is_err() {
        // 반쯤 쓴 폴더를 남기지 않는다(이슈 418): 남으면 다시 받아도 '이미 있음'으로 건너뛴다
        let _ = fs::remove_dir_all(root.join(&skill.name));
    }
    written.map(|()| true)
}

fn write_skill(root: &Path, skill: &PackSkill) -> Result<(), String> {
    let root = crate::spot::Root::resolve(root)
        .map_err(|e| crate::tr!("스킬 폴더를 만들지 못했어요: {e}", e = e))?;
    for (rel, bytes) in &skill.data {
        let mut dirs: Vec<std::ffi::OsString> = vec![skill.name.clone().into()];
        let parts: Vec<&str> = rel.split('/').collect();
        let (file, sub) = parts.split_last().ok_or(crate::tr!("이름이 비었어요"))?;
        dirs.extend(sub.iter().map(std::ffi::OsString::from));
        crate::office::put_file(&root, &dirs, std::ffi::OsStr::new(file), bytes).map_err(|e| {
            crate::tr!(
                "'{name}' 스킬을 쓰지 못했어요: {e}",
                name = skill.name,
                e = e
            )
        })?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("calcifer-pack-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    /// 스킬 폴더 안 비밀 파일은 꾸러미에 싣지 않고, 쓰다 실패하면 반쯤 쓴 폴더를 남기지 않는다(이슈 418)
    #[test]
    fn skill_files_skip_secrets_and_failed_add_leaves_nothing() {
        let d = dir("secret-skill");
        let skill = d.join("메모");
        fs::create_dir_all(&skill).unwrap();
        fs::write(skill.join("SKILL.md"), "본문").unwrap();
        fs::write(skill.join("credentials.json"), "{}").unwrap();
        fs::write(skill.join("server.pem"), "x").unwrap();
        assert_eq!(skill_files(&skill).unwrap(), vec!["SKILL.md".to_string()]);
        // 설명서 자체가 걸리면 조용히 빼지 않고 멈춘다(받는 쪽이 SKILL.md 없는 꾸러미를 읽지 못함)
        fs::write(skill.join("SKILL.md"), "api_key = \"sk-abcdefghijklmnop\"").unwrap();
        assert!(skill_files(&skill).unwrap_err().contains("SKILL.md"));
        let root = d.join("skills");
        let bad = PackSkill {
            name: "깨짐".into(),
            description: String::new(),
            body: String::new(),
            files: vec![],
            data: vec![
                ("SKILL.md".into(), b"ok".to_vec()),
                ("../밖.md".into(), b"x".to_vec()),
            ],
        };
        assert!(add_skill(&root, &bad).is_err());
        assert!(!root.join("깨짐").exists(), "반쯤 쓴 폴더가 남지 않음");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn make_and_read_round_trip_without_secrets() {
        let d = dir("round");
        let skill = d.join("src").join("meeting-notes");
        fs::create_dir_all(skill.join("ref")).unwrap();
        fs::write(
            skill.join("SKILL.md"),
            "---\nname: meeting-notes\ndescription: 회의록\n---\n본문",
        )
        .unwrap();
        fs::write(skill.join("ref").join("양식.md"), "양식").unwrap();
        fs::write(skill.join(".hidden"), "x").unwrap();
        let guide = SharedGuide {
            guide: "존댓말".into(),
            keep: vec!["가격은 원 단위".into()],
            readonly: true,
        };
        let links = serde_json::json!({"mcpServers": {"notion": {"type": "http", "url": "https://mcp.example.com/mcp", "headers": {"Authorization": crate::connections::SHARE_FILL}}}});
        let zip = d.join("팀.zip");
        assert_eq!(
            make(
                &zip,
                Some(&guide),
                std::slice::from_ref(&skill),
                Some(&links)
            )
            .unwrap(),
            3
        );
        let p = read(&zip).unwrap();
        assert_eq!(p.guide, Some(guide));
        assert_eq!(p.link_names, vec!["notion".to_string()]);
        assert_eq!(p.skills.len(), 1);
        assert_eq!(p.skills[0].description, "회의록");
        assert_eq!(
            p.skills[0].files,
            vec!["SKILL.md".to_string(), "ref/양식.md".to_string()]
        );

        let root = d.join("home").join(".claude").join("skills");
        assert!(add_skill(&root, &p.skills[0]).unwrap());
        assert_eq!(
            fs::read_to_string(root.join("meeting-notes/ref/양식.md")).unwrap(),
            "양식"
        );
        assert!(
            !add_skill(&root, &p.skills[0]).unwrap(),
            "같은 이름은 건너뜀"
        );
        let _ = fs::remove_dir_all(&d);
    }

    fn raw_zip(path: &Path, entries: &[(&str, &[u8])]) {
        use zip::write::SimpleFileOptions;
        let mut z = zip::ZipWriter::new(fs::File::create(path).unwrap());
        for (n, b) in entries {
            z.start_file(*n, SimpleFileOptions::default()).unwrap();
            z.write_all(b).unwrap();
        }
        z.finish().unwrap();
    }

    #[test]
    fn read_refuses_strange_packs() {
        let d = dir("bad");
        let mark: &[u8] = br#"{"kind":"calcifer-team-pack","version":1}"#;
        type Case<'a> = (&'a str, Vec<(&'a str, &'a [u8])>);
        let cases: Vec<Case> = vec![
            ("표시 없음", vec![("guide.json", b"{}")]),
            ("밖으로", vec![(MARK, mark), ("../evil.txt", b"x")]),
            ("모르는 항목", vec![(MARK, mark), ("run.sh", b"x")]),
            (
                "숨김",
                vec![
                    (MARK, mark),
                    ("skills/a/.env", b"x"),
                    ("skills/a/SKILL.md", b"x"),
                ],
            ),
            ("SKILL.md 없음", vec![(MARK, mark), ("skills/a/b.md", b"x")]),
            (
                "다른 판",
                vec![(MARK, br#"{"kind":"calcifer-team-pack","version":9}"#)],
            ),
        ];
        for (why, entries) in cases {
            let z = d.join("x.zip");
            raw_zip(&z, &entries);
            assert!(read(&z).is_err(), "{why} 는 거절해야 해요");
        }
        let z = d.join("ok.zip");
        raw_zip(&z, &[(MARK, mark)]);
        assert!(read(&z).unwrap().skills.is_empty());
        let _ = fs::remove_dir_all(&d);
    }
}
