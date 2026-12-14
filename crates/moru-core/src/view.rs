//! 기록 한 줄 → 화면이 그릴 모양. 사람이 읽을 답과 시스템 기록(작업 내역)을 여기서 나눈다(#99).
//! 마크다운은 여기서 HTML 로 바꿔 넘긴다(설계서 S6: 화면은 받은 HTML 만 넣는다).

use crate::engine::Role;
use crate::markdown;
use crate::run::{self, StageLog};
use crate::store::Message;
use serde::Serialize;
use std::path::Path;

#[derive(Clone, Debug, Serialize)]
pub struct FileRef {
    pub path: String,
    pub name: String,
    pub image: bool,
    pub page: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Change {
    /// "new" | "mod" | "del"
    pub tag: &'static str,
    pub path: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct View {
    /// mine · answer · plan · report · log · summary · note · memory · error · revert
    pub kind: &'static str,
    pub title: String,
    pub body: String,
    /// 마크다운을 바꾼 HTML(answer·plan·report·error)
    pub html: Option<String>,
    /// 말풍선 아래 작은 글(내 요청: 서비스·모델·생각할 시간)
    pub meta: String,
    pub files: Vec<FileRef>,
    pub log: Option<StageLog>,
    /// 변경 요약: 첫 줄과 파일 목록
    pub head: String,
    pub changes: Vec<Change>,
    pub more: String,
    /// 기록 안 자리(다시 보내기·판 바꾸기에 씀, conversation 이 채움)
    pub index: usize,
    /// 내 요청의 판 수(1이면 판 없음)와 지금 보이는 판(0부터)
    pub versions: usize,
    pub at: usize,
}

fn file_ref(p: &str) -> FileRef {
    let path = Path::new(p);
    let low = p.to_lowercase();
    FileRef {
        path: p.to_string(),
        name: path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| p.to_string()),
        image: crate::files::is_image(path),
        page: low.ends_with(".html") || low.ends_with(".htm"),
    }
}

fn base(kind: &'static str, m: &Message) -> View {
    View {
        kind,
        title: m.title.clone(),
        body: m.body.clone(),
        html: None,
        meta: String::new(),
        files: m.files.iter().map(|f| file_ref(f)).collect(),
        log: None,
        head: String::new(),
        changes: vec![],
        more: String::new(),
        index: 0,
        versions: 1,
        at: 0,
    }
}

/// "나   ·   Claude Code   /   Opus 5.5   /   균형" → "Claude Code, Opus 5.5, 균형"
pub fn mine_meta(title: &str) -> String {
    let rest = title.split_once('·').map(|(_, r)| r).unwrap_or("");
    rest.split('/')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn view(m: &Message) -> View {
    let t = m.title.as_str();
    if t.starts_with(run::MINE) && (t == run::MINE || t.contains('·')) {
        let mut v = base("mine", m);
        v.meta = mine_meta(t);
        v.versions = m.versions.len() + 1;
        v.at = m.at.min(m.versions.len());
        return v;
    }
    match t {
        run::ANSWER => {
            let mut v = base("answer", m);
            v.html = Some(markdown::render(&m.body));
            v
        }
        run::PLAN => {
            let mut v = base("plan", m);
            v.html = Some(markdown::render(&m.body));
            v
        }
        run::LOG => {
            let mut v = base("log", m);
            v.log = serde_json::from_str(&m.body).ok();
            v.body.clear();
            v
        }
        run::SUMMARY => {
            let mut v = base("summary", m);
            let mut lines = m.body.lines();
            v.head = lines.next().unwrap_or("").to_string();
            for line in lines {
                let l = line.trim();
                let (tag, rest) = if let Some(r) = l.strip_prefix("새 파일") {
                    ("new", r)
                } else if let Some(r) = l
                    .strip_prefix("바뀐 파일")
                    .or_else(|| l.strip_prefix("고친 파일"))
                {
                    ("mod", r)
                } else if let Some(r) = l.strip_prefix("지운 파일") {
                    ("del", r)
                } else {
                    if l.starts_with("외 ") {
                        v.more = l.to_string();
                    }
                    continue;
                };
                v.changes.push(Change {
                    tag,
                    path: rest.trim().to_string(),
                });
            }
            v
        }
        run::NOTE if m.body.starts_with(run::REMEMBERED) => base("memory", m),
        run::NOTE => base("note", m),
        run::REVERT => base("revert", m),
        run::LIMIT => base("limit", m),
        run::FAILED | "오류" => {
            let mut v = base("error", m);
            v.html = Some(markdown::render(&m.body));
            v
        }
        _ if Role::from_name(t).is_some() => {
            let mut v = base("report", m);
            v.html = Some(markdown::render(&m.body));
            v
        }
        _ => base("note", m),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sorts_messages_into_kinds() {
        let k = |t: &str, b: &str| view(&Message::new(t, b)).kind;
        assert_eq!(
            k("나   ·   Claude Code   /   기본 모델   /   자동", "x"),
            "mine"
        );
        assert_eq!(k("답변", "**a**"), "answer");
        assert_eq!(k("변경 계획", "a"), "plan");
        assert_eq!(k("구현", "a"), "report");
        assert_eq!(k("작업 내역", "{}"), "log");
        assert_eq!(k("안내", "기억했어요: 짧게"), "memory");
        assert_eq!(k("안내", "파일을 바꾸지 않았어요."), "note");
        assert_eq!(k("요청 확인 실패", "x"), "error");
        assert_eq!(k("나중에", "x"), "note");
        assert_eq!(k("한도", "{\"resets_at\":null}"), "limit");
    }

    #[test]
    fn mine_meta_reads_1x_title() {
        assert_eq!(
            mine_meta("나   ·   Claude Code   /   Opus 5.5   /   균형"),
            "Claude Code, Opus 5.5, 균형"
        );
    }

    #[test]
    fn summary_lists_changes_with_new_words() {
        let v = view(&Message::new(
            "변경 요약",
            "파일 2개를 만들고, 1개를 고쳤어요.\n새 파일  a.html\n고친 파일  b.css\n외 3개",
        ));
        assert_eq!(v.head, "파일 2개를 만들고, 1개를 고쳤어요.");
        assert_eq!(v.changes.len(), 2);
        assert_eq!(v.changes[1].tag, "mod");
        assert_eq!(v.more, "외 3개");
    }

    #[test]
    fn answer_html_is_safe() {
        let v = view(&Message::new(
            "답변",
            "**굵게** <script>x</script>\n\n<script>y</script> 줄 첫머리",
        ));
        let h = v.html.unwrap();
        assert!(h.contains("<strong>굵게</strong>"), "{h}");
        assert!(!h.contains("<script"), "{h}");
    }
}
