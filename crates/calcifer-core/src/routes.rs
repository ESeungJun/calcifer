//! 대화 하나에서 여러 폴더 다루기(이슈 178).
//!
//! 대화에 다른 폴더를 붙여 두면(대화 정보 `extra.folders`) AI 가 요청을 보고 폴더마다 할 일을 나눠
//! '## 폴더별로 맡길 일' 목록으로 답한다(안내 [`guide`]). 사용자가 카드에서 확인하면 폴더마다 새 대화를 만들어
//! 맡긴다. 폴더마다 일은 지금처럼 그 폴더 안에서만 하고, 바꾸기 전 계획 확인도 그대로다.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};

/// 대화 하나에 더 붙일 수 있는 폴더 수
pub const MAX_LINKED: usize = 4;
/// 안내에 보여 줄 폴더마다 맨 위 파일 이름 수
const PEEK: usize = 12;

/// 대화에 붙인 폴더
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Linked {
    pub path: String,
    pub name: String,
}

/// 맡길 일 하나(폴더 이름과 할 일)
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Part {
    pub folder: String,
    pub task: String,
}

/// 대화 정보에서 붙인 폴더 목록
pub fn linked(extra: &Map<String, Value>) -> Vec<Linked> {
    extra
        .get("folders")
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default()
}

fn name_of(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| p.display().to_string())
}

/// 붙일 폴더를 확인한다. 실제 경로(링크 풂)로 돌려준다
pub fn check_add(main: &Path, list: &[Linked], new: &Path) -> Result<Linked, String> {
    let real = new
        .canonicalize()
        .map_err(|_| crate::tr!("그 폴더를 찾지 못했어요.").to_string())?;
    if !real.is_dir() {
        return Err(crate::tr!("폴더만 붙일 수 있어요.").into());
    }
    if real.parent().is_none() || std::env::home_dir().is_some_and(|h| h == real) {
        return Err(
            crate::tr!("컴퓨터 전체나 홈 폴더는 붙일 수 없어요. 일할 폴더를 골라 주세요.").into(),
        );
    }
    let main_real = main.canonicalize().unwrap_or_else(|_| main.to_path_buf());
    if real == main_real {
        return Err(crate::tr!("이 대화의 폴더예요. 다른 폴더를 골라 주세요.").into());
    }
    let key = real.display().to_string();
    if list.iter().any(|l| l.path == key) {
        return Err(crate::tr!("이미 붙인 폴더예요.").into());
    }
    let name = name_of(&real);
    if name == name_of(&main_real) || list.iter().any(|l| l.name == name) {
        return Err(crate::tr!(
            "'{name}' 과 이름이 같은 폴더가 이미 있어요. 폴더 이름으로 일을 나눠서, 이름이 다른 폴더만 붙일 수 있어요.",
            name
        ));
    }
    if list.len() >= MAX_LINKED {
        return Err(crate::tr!(
            "폴더는 {MAX_LINKED}개까지 붙일 수 있어요.",
            MAX_LINKED
        ));
    }
    Ok(Linked { name, path: key })
}

/// 맡길 수 있는 폴더(이 대화 폴더 + 붙인 폴더) 중 이름이 맞는 것
pub fn resolve(main: &Path, list: &[Linked], name: &str) -> Option<PathBuf> {
    let name = name.trim();
    if name_of(main) == name {
        return Some(main.to_path_buf());
    }
    list.iter()
        .find(|l| l.name == name)
        .map(|l| PathBuf::from(&l.path))
}

fn peek(dir: &Path) -> String {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.file_name().to_string_lossy().to_string())
                .filter(|n| !n.starts_with('.'))
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    let more = names.len().saturating_sub(PEEK);
    names.truncate(PEEK);
    let mut s = names.join(", ");
    if more > 0 {
        s.push_str(&format!(" 외 {more}개")); // i18n-ok: AI 에게 주는 안내 글
    }
    s
}

/// AI 에게 주는 안내(안에 넣은 '나눠 맡는' 역할). 붙인 폴더가 없으면 빈 글
pub fn guide(main: &Path, list: &[Linked]) -> String {
    if list.is_empty() {
        return String::new();
    }
    // i18n-ok-begin: AI 에게 주는 안내 글
    let mut lines = vec![format!(
        "- {} (이 대화의 폴더, 지금 여기서 일해요): {}",
        name_of(main),
        peek(main)
    )];
    for l in list {
        lines.push(format!("- {}: {}", l.name, peek(Path::new(&l.path))));
    }
    format!(
        "이 대화에는 폴더가 여러 개 연결돼 있어요. 폴더 이름과 맨 위 파일은 아래와 같아요.\n{}\n\n\
         요청이 이 대화의 폴더가 아닌 다른 폴더의 일을 포함하면, 파일을 바꾸지 말고 계획만 답해 주세요. \
         '## 폴더별로 맡길 일' 제목 아래 '1. 폴더 이름: 그 폴더에서 할 일' 꼴의 번호 목록으로 쓰고, \
         폴더 이름은 위 목록의 이름을 그대로 써 주세요. 어느 폴더의 일인지 애매하면 목록을 쓰지 말고 먼저 물어봐 주세요. \
         이 대화의 폴더 일만이면 평소처럼 해 주세요.\n\n",
        lines.join("\n")
    )
    // i18n-ok-end
}

/// 폴더 하나에 맡길 글
pub fn task_text(part: &Part, all: &[Part], from: &str) -> String {
    let others: Vec<String> = all
        .iter()
        .filter(|p| p.folder != part.folder)
        .map(|p| format!("- {}: {}", p.folder, p.task))
        .collect();
    // i18n-ok-begin: AI 에게 맡기는 글
    let mut s = format!(
        "'{from}' 대화에서 이 폴더에 맡긴 일이에요. 이 폴더 안에서만 해 주세요.\n\n{}",
        part.task
    );
    if !others.is_empty() {
        s.push_str(&format!(
            "\n\n다른 폴더 일은 다른 대화가 따로 맡고 있어요. 손대지 마세요.\n{}",
            others.join("\n")
        ));
    }
    // i18n-ok-end
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir()
            .join(format!("calcifer-routes-{}", std::process::id()))
            .join(name);
        std::fs::create_dir_all(&d).unwrap();
        d.canonicalize().unwrap()
    }

    #[test]
    fn links_folders_and_routes_only_to_linked_ones() {
        let main = tmp("가게 홈");
        let menu = tmp("메뉴판");
        std::fs::write(menu.join("menu.md"), "x").unwrap();
        let mut list = vec![];
        let l = check_add(&main, &list, &menu).unwrap();
        assert_eq!(l.name, "메뉴판");
        list.push(l);
        assert!(check_add(&main, &list, &menu).is_err(), "두 번");
        assert!(check_add(&main, &list, &main).is_err(), "이 대화 폴더");
        assert!(
            check_add(&main, &list, Path::new("/")).is_err(),
            "컴퓨터 전체"
        );
        assert!(check_add(&main, &list, &main.join("없음")).is_err());
        let other = tmp("다른/메뉴판");
        assert!(check_add(&main, &list, &other).is_err(), "같은 이름");

        assert_eq!(resolve(&main, &list, "메뉴판"), Some(menu.clone()));
        assert_eq!(resolve(&main, &list, " 가게 홈 "), Some(main.clone()));
        assert_eq!(resolve(&main, &list, "/etc"), None, "붙이지 않은 곳");

        let g = guide(&main, &list);
        assert!(g.contains("## 폴더별로 맡길 일") && g.contains("- 메뉴판: menu.md"));
        assert_eq!(guide(&main, &[]), "");

        let parts = vec![
            Part {
                folder: "메뉴판".into(),
                task: "가격 올리기".into(),
            },
            Part {
                folder: "가게 홈".into(),
                task: "새 가격 반영".into(),
            },
        ];
        let t = task_text(&parts[0], &parts, "가격 정리");
        assert!(t.contains("가격 올리기") && t.contains("- 가게 홈: 새 가격 반영"));
    }
}
