//! 진행 상황 칸(이슈 112): 폴더마다 할 일 목록(할 일·하는 중·끝남)과, 마지막 답에서 뽑은
//! '다음에 할 만한 것' 제안. 할 일은 앱 데이터 폴더 `progress.json` 에 폴더 경로별로 둔다
//! (사용자 프로젝트 폴더에 파일을 만들지 않는다). 제안은 AI 를 따로 부르지 않고 답 글에서 뽑는다.

use crate::tr;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const FILE: &str = "progress.json";
/// 폴더 하나에 둘 수 있는 할 일 수
pub const MAX_ITEMS: usize = 200;
pub const TEXT_CHARS: usize = 300;
/// 답 하나에서 뽑는 제안 수
pub const MAX_SUGGEST: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Todo,
    Doing,
    Done,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub id: String,
    pub text: String,
    pub state: State,
    /// 만든 때(초)
    pub created: i64,
}

fn clean(text: &str) -> Result<String, String> {
    let t = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.is_empty() {
        return Err(tr!("할 일을 적어 주세요.").into());
    }
    if t.chars().count() > TEXT_CHARS {
        return Err(tr!(
            "할 일은 {TEXT_CHARS}자까지 적을 수 있어요.",
            TEXT_CHARS
        ));
    }
    Ok(t)
}

pub struct Board {
    path: PathBuf,
    folders: BTreeMap<String, Vec<Item>>,
}

impl Board {
    pub fn open(base: &Path) -> Board {
        let path = base.join(FILE);
        let folders = std::fs::read_to_string(&path)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        Board { path, folders }
    }

    fn save(&self) -> Result<(), String> {
        let text = serde_json::to_string_pretty(&self.folders).map_err(|e| e.to_string())?;
        crate::store::write_atomic(&self.path, &text, true)
            .map_err(|_| tr!("할 일을 저장하지 못했어요. 다시 해 주세요.").to_string())
    }

    pub fn items(&self, folder: &str) -> &[Item] {
        self.folders.get(folder).map(Vec::as_slice).unwrap_or(&[])
    }

    /// 더한다. 같은 글이 끝나지 않은 채 이미 있으면 그대로 둔다
    pub fn add(&mut self, folder: &str, id: String, text: &str, now: i64) -> Result<(), String> {
        let text = clean(text)?;
        let list = self.folders.entry(folder.to_string()).or_default();
        if list
            .iter()
            .any(|i| i.text == text && i.state != State::Done)
        {
            return Ok(());
        }
        if list.len() >= MAX_ITEMS {
            return Err(tr!(
                "할 일은 {MAX_ITEMS}개까지 둘 수 있어요. 끝난 것을 지워 주세요.",
                MAX_ITEMS
            ));
        }
        list.push(Item {
            id,
            text,
            state: State::Todo,
            created: now,
        });
        self.save()
    }

    pub fn set_state(&mut self, folder: &str, id: &str, state: State) -> Result<(), String> {
        let item = self
            .folders
            .get_mut(folder)
            .and_then(|l| l.iter_mut().find(|i| i.id == id))
            .ok_or(tr!("그 할 일을 찾지 못했어요."))?;
        item.state = state;
        self.save()
    }

    pub fn remove(&mut self, folder: &str, id: &str) -> Result<(), String> {
        if let Some(l) = self.folders.get_mut(folder) {
            l.retain(|i| i.id != id);
            if l.is_empty() {
                self.folders.remove(folder);
            }
        }
        self.save()
    }

    /// 끝난 것만 모두 지운다
    pub fn clear_done(&mut self, folder: &str) -> Result<(), String> {
        if let Some(l) = self.folders.get_mut(folder) {
            l.retain(|i| i.state != State::Done);
        }
        self.save()
    }
}

/// '다음' 꼴 제목인지: "다음에 할 일", "다음 단계", "Next steps" 따위
fn next_heading(line: &str) -> bool {
    // 제목 꼴만 본다: '#' 제목, 굵은 줄, ':' 로 끝나는 줄. 평범한 문장("다음은 없어요.")은 아니다
    let raw = line.trim();
    let shaped = raw.starts_with('#')
        || (raw.starts_with("**") && raw.trim_end_matches([':', '：']).ends_with("**"))
        || raw.ends_with(':')
        || raw.ends_with('：');
    if !shaped {
        return false;
    }
    let t = line
        .trim()
        .trim_start_matches('#')
        .trim()
        .trim_matches(|c: char| c == '*' || c == '_' || c == ':' || c == '：')
        .trim()
        .to_lowercase();
    if t.is_empty() || t.chars().count() > 30 {
        return false;
    }
    // i18n-ok-begin: AI 답에서 찾는 제목
    t.starts_with("다음")
        || t.starts_with("next step")
        || t.starts_with("앞으로 할")
        || t.starts_with("이어서 할")
    // i18n-ok-end
}

/// 목록 줄이면 그 글: "- 글", "* 글", "1. 글", "1) 글", "- [ ] 글"
fn list_text(line: &str) -> Option<String> {
    let t = line.trim_start();
    let rest = if let Some(r) = t
        .strip_prefix("- ")
        .or_else(|| t.strip_prefix("* "))
        .or_else(|| t.strip_prefix("• "))
    {
        r
    } else {
        let digits = t.chars().take_while(char::is_ascii_digit).count();
        if digits == 0 || digits > 2 {
            return None;
        }
        let r = &t[digits..];
        r.strip_prefix(". ").or_else(|| r.strip_prefix(") "))?
    };
    let rest = rest
        .trim_start_matches("[ ] ")
        .trim_start_matches("[x] ")
        .trim();
    // 굵게 표시만 걷는다(링크·코드는 그대로 글로 둔다)
    let text = rest.replace("**", "").trim().to_string();
    (!text.is_empty()).then_some(text)
}

/// 답 글에서 '다음에 할 만한 것' 목록을 뽑는다. '다음…' 제목(또는 그 글로 끝나는 굵은 줄·문장) 바로 아래 목록만 본다.
/// 코드 블록 안은 보지 않는다. 이미 목록에 있는 글은 뺀다.
pub fn suggest(answer: &str, have: &[Item]) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut inside = false;
    let mut code = false;
    for line in answer.lines() {
        if line.trim_start().starts_with("```") {
            code = !code;
            continue;
        }
        if code {
            continue;
        }
        if let Some(t) = list_text(line) {
            if inside && !t.is_empty() {
                let t: String = t.chars().take(TEXT_CHARS).collect();
                if !out.contains(&t) && !have.iter().any(|i| i.text == t) {
                    out.push(t);
                }
                if out.len() >= MAX_SUGGEST {
                    break;
                }
            }
            continue;
        }
        if line.trim().is_empty() {
            continue;
        }
        // 목록이 아닌 줄: 새 '다음' 제목이면 들어가고, 다른 글이면 나온다
        inside = next_heading(line);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suggest_reads_only_the_next_list() {
        let answer = "메뉴판을 만들었어요.\n\n- 가격표 정리\n\n## 다음에 할 일\n\n1. **사진** 넣기\n2) 인쇄용 PDF 만들기\n- [ ] 가격 다시 확인\n\n```\n- 코드 안 목록\n```\n\n다른 이야기\n- 여기는 아님\n\n**Next steps:**\n- 가격 다시 확인\n- 영어 메뉴판";
        let have = vec![Item {
            id: "a".into(),
            text: "영어 메뉴판".into(),
            state: State::Done,
            created: 0,
        }];
        assert_eq!(
            suggest(answer, &have),
            vec!["사진 넣기", "인쇄용 PDF 만들기", "가격 다시 확인"]
        );
        assert!(suggest("다음은 없어요.\n- 그냥 목록", &[]).is_empty());
    }

    #[test]
    fn progress_store_keeps_items_per_folder() {
        let base = std::env::temp_dir().join(format!("calcifer-progress-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let mut b = Board::open(&base);
        assert!(b.add("/가게", "1".into(), "   ", 1).is_err());
        b.add("/가게", "1".into(), "  메뉴판\n 만들기 ", 1).unwrap();
        b.add("/가게", "2".into(), "메뉴판 만들기", 2).unwrap();
        b.add("/가게", "3".into(), "사진 찍기", 3).unwrap();
        b.add("/블로그", "4".into(), "글 쓰기", 4).unwrap();
        b.set_state("/가게", "1", State::Done).unwrap();
        b.set_state("/가게", "3", State::Doing).unwrap();
        assert!(b.set_state("/가게", "없음", State::Done).is_err());
        let again = Board::open(&base);
        let items = again.items("/가게");
        assert_eq!(items.len(), 2, "같은 글은 한 번만");
        assert_eq!(
            (items[0].text.as_str(), items[0].state),
            ("메뉴판 만들기", State::Done)
        );
        assert_eq!(items[1].state, State::Doing);
        assert_eq!(again.items("/블로그").len(), 1);
        let mut b = again;
        b.clear_done("/가게").unwrap();
        b.remove("/블로그", "4").unwrap();
        let again = Board::open(&base);
        assert_eq!(again.items("/가게").len(), 1);
        assert!(again.items("/블로그").is_empty());
        let _ = std::fs::remove_dir_all(&base);
    }
}
