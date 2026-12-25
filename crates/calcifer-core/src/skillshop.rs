//! 스킬 모음과 직무별 꾸러미(이슈 147). 앱에 넣어 둔 스킬을 미리 보고 '모든 폴더'(~/.claude/skills)에 더한다.
//!
//! - 내용은 앱 안에 박아 둔 글이라 인터넷에서 받지 않는다(남의 스킬이 몰래 바뀌어 들어오지 않게).
//! - 이미 같은 이름의 스킬 폴더가 있으면 덮어쓰지 않고 건너뛴다. 사용자가 고친 것을 지키려는 것이다.
//! - 쓰기는 `office::put_file`(링크를 따라가지 않는 쓰기)로 한다.

use serde::Serialize;
use std::path::{Path, PathBuf};

/// 모음 한 칸.
#[derive(Clone, Debug, Serialize)]
pub struct ShopItem {
    /// 스킬 폴더 이름(영문 소문자, '/이름' 으로 부르는 이름)
    pub name: &'static str,
    /// 화면 이름
    pub title: &'static str,
    /// 직무(꾸러미)
    pub role: &'static str,
    /// 한 줄 소개(누르기 전에 무엇이 되는지)
    pub summary: &'static str,
    /// 이렇게 부르면 돼요(예시 요청)
    pub example: &'static str,
    /// SKILL.md 전체 글(미리 보기에 그대로 보인다)
    pub body: &'static str,
}

/// 꾸러미 순서(화면에 이 순서로 보인다)
pub fn roles() -> [&'static str; 3] {
    [
        crate::tr!("글·문서"),
        crate::tr!("마케팅"),
        crate::tr!("자료 정리"),
    ]
}

/// 모음(지금 언어로 바꾼 글). 폴더 이름(name)은 그대로
pub fn shop() -> [ShopItem; 6] {
    [
        ShopItem {
            name: "report-polish",
            title: crate::tr!("보고서 다듬기"),
            role: crate::tr!("글·문서"),
            summary: crate::tr!(
                "쓴 글을 결론 먼저, 짧은 문장으로 다듬어요. 바꾼 곳을 따로 알려 줘요."
            ),
            example: crate::tr!("/report-polish 이번 주 보고서.docx 다듬어 줘"),
            body: crate::tr!(
                "---\nname: report-polish\ndescription: 보고서·안내문 같은 업무 글을 결론 먼저, 짧은 문장으로 다듬을 때 쓴다. \"다듬어 줘\", \"보고서 수정해 줘\" 요청에.\n---\n\n# 보고서 다듬기\n\n1. 글의 목적과 읽을 사람을 한 줄로 적는다. 모르면 먼저 묻는다.\n2. 맨 앞에 결론(무엇을 정했는지·무엇을 부탁하는지)을 두 줄 안으로 둔다.\n3. 한 문장에 한 가지만 쓰고, 같은 뜻을 두 번 쓰지 않는다.\n4. 숫자·날짜·이름은 원문 그대로 두고 지어내지 않는다.\n5. 수정한 글 아래에 '바꾼 곳'을 3~5줄로 적는다.\n"
            ),
        },
        ShopItem {
            name: "meeting-notes",
            title: crate::tr!("회의록 정리"),
            role: crate::tr!("글·문서"),
            summary: crate::tr!(
                "메모나 녹취 글을 정한 것·할 일(누가·언제까지)·남은 질문으로 나눠 정리해요."
            ),
            example: crate::tr!("/meeting-notes 회의 메모.txt 정리해 줘"),
            body: crate::tr!(
                "---\nname: meeting-notes\ndescription: 회의 메모·녹취 글을 회의록으로 정리할 때 쓴다. \"회의록\", \"회의 정리\" 요청에.\n---\n\n# 회의록 정리\n\n다음 순서로 쓴다.\n\n## 한 줄 요약\n## 정한 것\n- 정한 내용 한 줄씩\n## 할 일\n| 할 일 | 누가 | 언제까지 |\n## 남은 질문\n\n- 메모에 없는 담당자·날짜는 비워 두고 '확인 필요'라고 적는다. 지어내지 않는다.\n- 말한 사람 이름은 메모에 있는 대로 쓴다.\n"
            ),
        },
        ShopItem {
            name: "sns-variants",
            title: crate::tr!("SNS 글 세 가지 버전"),
            role: crate::tr!("마케팅"),
            summary: crate::tr!(
                "같은 소식을 짧게·친근하게·정보 위주로 세 가지 버전으로 써요. 글자 수도 알려 줘요."
            ),
            example: crate::tr!("/sns-variants 다음 주 신메뉴 출시 소식"),
            body: crate::tr!(
                "---\nname: sns-variants\ndescription: 가게·제품 소식을 SNS 게시 글로 여러 버전 쓸 때 쓴다. \"인스타 글\", \"홍보 글\", \"SNS 글\" 요청에.\n---\n\n# SNS 글 세 가지 버전\n\n1. 소식에서 꼭 들어갈 것(무엇·언제·어디·가격)을 먼저 뽑는다. 빠진 것이 있으면 묻는다.\n2. 세 버전을 쓴다: A 짧게(두 줄), B 친근하게(이야기하듯), C 정보 위주(목록).\n3. 버전마다 글자 수와 어울리는 해시태그 3~5개를 붙인다.\n4. 과장 광고(최고·유일·무조건)는 쓰지 않는다.\n"
            ),
        },
        ShopItem {
            name: "product-copy",
            title: crate::tr!("상세페이지 문구"),
            role: crate::tr!("마케팅"),
            summary: crate::tr!(
                "제품 정보를 제목·장점 세 가지·자주 묻는 질문으로 바꿔 상세페이지 문구를 써요."
            ),
            example: crate::tr!("/product-copy 제품 정보.md 로 상세페이지 문구 써 줘"),
            body: crate::tr!(
                "---\nname: product-copy\ndescription: 제품 정보로 판매 상세페이지 문구를 쓸 때 쓴다. \"상세페이지\", \"제품 소개 글\" 요청에.\n---\n\n# 상세페이지 문구\n\n## 제목(20자 안팎) 3안\n## 장점 세 가지\n- 장점마다 제목 한 줄 + 설명 두 줄. 사는 사람이 얻는 것으로 쓴다.\n## 자주 묻는 질문 3개\n## 주의할 점\n\n- 제품 정보에 없는 효능·수치는 쓰지 않는다. 필요하면 '확인 필요'로 남긴다.\n"
            ),
        },
        ShopItem {
            name: "table-summary",
            title: crate::tr!("표 요약"),
            role: crate::tr!("자료 정리"),
            summary: crate::tr!(
                "엑셀·CSV 표를 읽고 합계·많은 것·눈에 띄는 변화를 짧은 보고로 정리해요."
            ),
            example: crate::tr!("/table-summary 11월 매출.xlsx 요약해 줘"),
            body: crate::tr!(
                "---\nname: table-summary\ndescription: 엑셀·CSV 표를 읽고 요약 보고를 만들 때 쓴다. \"표 요약\", \"매출 정리\", \"엑셀 분석\" 요청에.\n---\n\n# 표 요약\n\n1. 표의 열 이름과 행 수를 먼저 적는다.\n2. 합계·평균, 가장 큰 것 3개, 지난 기간과 비교한 변화를 계산한다. 계산은 표에서 직접 하고 어림하지 않는다.\n3. 결과를 '한눈에 요약'(세 줄) → '숫자'(표) → '눈여겨볼 점' 순서로 쓴다.\n4. 빈 칸·이상한 값이 있으면 따로 알려 준다.\n"
            ),
        },
        ShopItem {
            name: "file-rename-plan",
            title: crate::tr!("파일 이름 정리 계획"),
            role: crate::tr!("자료 정리"),
            summary: crate::tr!(
                "폴더의 파일 이름을 '날짜_내용' 꼴로 맞추는 계획을 표로 먼저 보여 주고, 확인받은 뒤 바꿔요."
            ),
            example: crate::tr!("/file-rename-plan 이 폴더 사진 이름 정리해 줘"),
            body: crate::tr!(
                "---\nname: file-rename-plan\ndescription: 폴더 안 파일 이름을 한 규칙으로 맞출 때 쓴다. \"파일 이름 정리\", \"이름 바꿔 줘\" 요청에.\n---\n\n# 파일 이름 정리 계획\n\n1. 바꾸기 전에 '지금 이름 → 새 이름' 표를 먼저 보여 준다.\n2. 규칙은 'YYYY-MM-DD_내용' 을 기본으로 하고, 날짜는 파일 이름·만든 날짜 순서로 찾는다.\n3. 같은 새 이름이 생기면 뒤에 (2)를 붙인다. 파일을 지우지 않는다.\n4. 확인받은 뒤에만 바꾼다.\n"
            ),
        },
    ]
}

/// 화면용: 모음 한 칸 + 이미 깔려 있는지
#[derive(Clone, Debug, Serialize)]
pub struct Shelf {
    #[serde(flatten)]
    pub item: ShopItem,
    pub installed: bool,
}

/// 스킬을 더할 곳(~/.claude/skills)
pub fn skills_dir(home: &Path) -> PathBuf {
    home.join(".claude").join("skills")
}

pub fn list(home: &Path) -> Vec<Shelf> {
    let dir = skills_dir(home);
    shop()
        .into_iter()
        .map(|i| Shelf {
            installed: dir.join(i.name).exists(),
            item: i,
        })
        .collect()
}

/// 고른 스킬을 더한다. (더한 이름, 이미 있어 건너뛴 이름)
pub fn install(home: &Path, names: &[String]) -> Result<(Vec<String>, Vec<String>), String> {
    let dir = skills_dir(home);
    let mut added = vec![];
    let mut skipped = vec![];
    let shop = shop();
    for name in names {
        let Some(item) = shop.iter().find(|i| i.name == name) else {
            return Err(crate::tr!("모음에 없는 스킬이에요.").into());
        };
        let target = dir.join(item.name);
        if target.exists() {
            skipped.push(item.title.to_string());
            continue;
        }
        std::fs::create_dir_all(&dir)
            .map_err(|e| crate::tr!("스킬 폴더를 만들지 못했어요: {e}", e))?;
        let root = crate::spot::Root::resolve(&dir)
            .map_err(|e| crate::tr!("스킬 폴더를 만들지 못했어요: {e}", e))?;
        crate::office::put_file(
            &root,
            &[std::ffi::OsString::from(item.name)],
            std::ffi::OsStr::new("SKILL.md"),
            item.body.as_bytes(),
        )
        .map_err(|e| crate::tr!("스킬을 쓰지 못했어요: {e}", e))?;
        added.push(item.title.to_string());
    }
    Ok((added, skipped))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shop_items_are_valid_skills() {
        for i in shop().iter() {
            assert!(roles().contains(&i.role), "{} 의 직무", i.name);
            assert!(i.name.chars().all(|c| c.is_ascii_lowercase() || c == '-'));
            let front = crate::extensions::front(i.body).unwrap().unwrap();
            assert_eq!(front.get("name").map(String::as_str), Some(i.name));
            assert!(front.get("description").is_some_and(|d| !d.is_empty()));
            assert!(i.example.starts_with(&format!("/{} ", i.name)));
        }
    }

    #[test]
    fn install_adds_once_and_never_overwrites() {
        let home = std::env::temp_dir().join(format!("calcifer-shop-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        assert!(list(&home).iter().all(|s| !s.installed));
        let (added, skipped) = install(&home, &["meeting-notes".into()]).unwrap();
        assert_eq!((added, skipped.len()), (vec!["회의록 정리".to_string()], 0));
        let path = skills_dir(&home).join("meeting-notes").join("SKILL.md");
        std::fs::write(&path, "내가 고친 글").unwrap();
        let (added, skipped) =
            install(&home, &["meeting-notes".into(), "table-summary".into()]).unwrap();
        assert_eq!(added, vec!["표 요약".to_string()]);
        assert_eq!(skipped, vec!["회의록 정리".to_string()]);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "내가 고친 글");
        assert!(install(&home, &["../evil".into()]).is_err());
        assert_eq!(list(&home).iter().filter(|s| s.installed).count(), 2);
        let _ = std::fs::remove_dir_all(&home);
    }
}
