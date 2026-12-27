//! 대화 내용 검색(#120 P1-7). 왼쪽 목록 검색이 제목뿐 아니라 내 요청·답·계획·변경 요약 글까지 찾는다.
//!
//! - 작업 내역(단계 보고 원문)·한도 카드 본문(JSON)은 찾지 않는다. 사용자가 읽은 글이 아니다.
//! - 대화마다 처음 맞은 자리 하나와 맞은 메시지 수를 돌려준다. 미리보기는 마크다운 기호를 걷고 앞뒤를 줄인다.
//! - 지금 보이는 판만 찾는다(다시 보내기 전 판은 ‹ › 로 볼 때만).

use crate::run::{HANDOFF, LIMIT, LOG, OPINION};
use crate::store::Session;
use serde::Serialize;

/// 대화 하나에서 찾은 것.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Hit {
    pub id: String,
    /// 처음 맞은 메시지 자리
    pub index: usize,
    /// 맞은 곳 앞뒤 글(한 줄)
    pub snippet: String,
    /// 맞은 메시지 수
    pub count: usize,
}

/// 미리보기 앞뒤로 남길 글자 수.
const AROUND: usize = 18;
/// 너무 많이 맞으면 화면이 길어지므로 대화 수를 줄인다.
pub const MAX_HITS: usize = 50;

/// `query` 가 든 대화(최근 순서 그대로). 대소문자는 가리지 않는다. 빈 검색어면 빈 목록.
pub fn search(sessions: &[Session], query: &str) -> Vec<Hit> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return vec![];
    }
    sessions
        .iter()
        .filter_map(|s| {
            let mut first = None;
            let mut count = 0;
            for (i, m) in s.messages.iter().enumerate() {
                if [LOG, LIMIT, HANDOFF, OPINION].contains(&m.title.as_str()) {
                    continue;
                }
                let text = plain(&m.body);
                if let Some(at) = text.to_lowercase().find(&q) {
                    count += 1;
                    if first.is_none() {
                        first = Some((i, snippet(&text, at, q.len())));
                    }
                }
            }
            first.map(|(index, snippet)| Hit {
                id: s.id.clone(),
                index,
                snippet,
                count,
            })
        })
        .take(MAX_HITS)
        .collect()
}

/// 마크다운 기호(`**`, `|`, `#`, `` ` ``, 표 줄)를 걷고 공백을 한 칸으로.
fn plain(body: &str) -> String {
    let mut out = String::with_capacity(body.len());
    for line in body.lines() {
        let t = line.trim();
        // 표 구분 줄(|---|---|)은 통째로 뺀다
        if !t.is_empty() && t.chars().all(|c| matches!(c, '|' | '-' | ':' | ' ')) {
            continue;
        }
        let cleaned: String = t
            .trim_start_matches(['#', '>', '-', '*', ' '])
            .chars()
            .map(|c| if matches!(c, '|' | '`') { ' ' } else { c })
            .collect::<String>()
            .replace("**", "");
        if !cleaned.trim().is_empty() {
            out.push_str(cleaned.trim());
            out.push(' ');
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `text` 의 바이트 자리 `at`(소문자 글 기준) 앞뒤를 글자 단위로 잘라 한 줄로.
fn snippet(text: &str, at: usize, len: usize) -> String {
    // 소문자로 바꾸면 바이트 길이가 달라질 수 있어 글자 수로 다시 센다
    let lower = text.to_lowercase();
    let start_ch = lower[..at.min(lower.len())].chars().count();
    let len_ch = lower[at.min(lower.len())..]
        .chars()
        .take_while({
            let mut n = 0;
            move |c| {
                n += c.len_utf8();
                n <= len
            }
        })
        .count();
    let chars: Vec<char> = text.chars().collect();
    let from = start_ch.saturating_sub(AROUND);
    let to = (start_ch + len_ch + AROUND * 2).min(chars.len());
    let mut s: String = chars[from.min(chars.len())..to].iter().collect();
    if from > 0 {
        s.insert(0, '…');
    }
    if to < chars.len() {
        s.push('…');
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Message;

    fn conv(id: &str, msgs: Vec<Message>) -> Session {
        let mut s = Session::new("/a");
        s.id = id.into();
        s.messages = msgs;
        s
    }

    #[test]
    fn finds_answers_and_skips_work_log_and_limit() {
        let all = vec![
            conv(
                "a",
                vec![
                    Message::new("나", "소개 글 써 줘"),
                    Message::new(
                        "답변",
                        "**메뉴** 가격표예요.\n\n| 이름 | 가격 |\n|---|---|\n| 라테 | 5,000원 |",
                    ),
                ],
            ),
            conv(
                "b",
                vec![
                    Message::new("나", "안녕"),
                    Message::new(LOG, "가격 단계 보고"),
                ],
            ),
            conv("c", vec![Message::new(LIMIT, r#"{"service":"가격"}"#)]),
        ];
        let hits = search(&all, "가격");
        assert_eq!(hits.len(), 1, "작업 내역·한도 카드는 찾지 않아요");
        assert_eq!(hits[0].id, "a");
        assert_eq!(hits[0].index, 1);
        assert_eq!(hits[0].count, 1);
        assert!(
            !hits[0].snippet.contains("**") && !hits[0].snippet.contains('|'),
            "{}",
            hits[0].snippet
        );
        assert!(hits[0].snippet.contains("메뉴 가격표예요."));
    }

    #[test]
    fn case_insensitive_and_long_text_is_cut_with_ellipsis() {
        let long = format!("{}README 를 고쳤어요{}", "앞".repeat(40), "뒤".repeat(80));
        let all = vec![conv("a", vec![Message::new("답변", long)])];
        let hits = search(&all, "readme");
        assert_eq!(hits.len(), 1);
        let s = &hits[0].snippet;
        assert!(s.starts_with('…') && s.ends_with('…'), "{s}");
        assert!(s.contains("README 를 고쳤어요"));
        assert!(s.chars().count() < 80);
        assert!(search(&all, "  ").is_empty());
    }
}
