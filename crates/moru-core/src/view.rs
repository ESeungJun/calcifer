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
    /// AI 가 고르라고 낸 보기(답 끝 `MORU_CHOICES` 목록, #120 P1-3). 화면이 단추로 보인다
    pub choices: Vec<String>,
}

/// 답 끝 보기 목록의 표식(engine::CHOICE_GUIDE 가 쓰게 한다)
pub const CHOICE_MARK: &str = "MORU_CHOICES";
const MAX_CHOICES: usize = 6;
const CHOICE_CHARS: usize = 80;

/// 답에서 보기 목록(표식 줄과 바로 뒤 목록 줄)을 떼어 낸다. 표식이 없거나 보기가 둘 미만이면 그대로.
pub fn take_choices(body: &str) -> (String, Vec<String>) {
    let lines: Vec<&str> = body.lines().collect();
    let is_mark = |l: &str| {
        l.trim()
            .trim_matches(|c| matches!(c, '`' | '*' | '_' | ':'))
            == CHOICE_MARK
    };
    let Some(at) = lines.iter().rposition(|l| is_mark(l)) else {
        return (body.to_string(), vec![]);
    };
    let mut choices = vec![];
    let mut end = at + 1;
    while end < lines.len() {
        let l = lines[end].trim();
        let item = l
            .strip_prefix("- ")
            .or_else(|| l.strip_prefix("* "))
            .or_else(|| {
                let (n, rest) = l.split_once(". ")?;
                n.chars().all(|c| c.is_ascii_digit()).then_some(rest)
            });
        match item {
            Some(t) if !t.trim().is_empty() => {
                choices.push(t.trim().chars().take(CHOICE_CHARS).collect())
            }
            _ if l.is_empty() && choices.is_empty() => {}
            _ => break,
        }
        end += 1;
    }
    if choices.len() < 2 {
        return (body.to_string(), vec![]);
    }
    choices.truncate(MAX_CHOICES);
    let rest: Vec<&str> = lines[..at].iter().chain(&lines[end..]).copied().collect();
    (rest.join("\n").trim_end().to_string(), choices)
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
        choices: vec![],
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
            let (body, choices) = take_choices(&m.body);
            v.html = Some(markdown::render(&body));
            v.body = body;
            v.choices = choices;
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

    #[test]
    fn choices_are_taken_off_the_answer() {
        let (body, c) = take_choices(
            "어느 쪽이 좋을까요?\n\nMORU_CHOICES\n- 따뜻한 말투\n- 짧고 단정한 말투\n2. 둘 다 써 보기",
        );
        assert_eq!(body, "어느 쪽이 좋을까요?");
        assert_eq!(c, ["따뜻한 말투", "짧고 단정한 말투", "둘 다 써 보기"]);
        // 표식 뒤 목록이 끝나면 뒷글은 남겨요. 꾸밈 기호가 붙어도 알아봐요
        let (body, c) =
            take_choices("고르세요\n**MORU_CHOICES**\n- 가\n- 나\n\n더 궁금하면 물어보세요");
        assert_eq!(
            (body.as_str(), c.len()),
            ("고르세요\n\n더 궁금하면 물어보세요", 2)
        );
        // 보기가 하나뿐이거나 표식이 없으면 그대로
        assert_eq!(take_choices("MORU_CHOICES\n- 하나").1.len(), 0);
        assert_eq!(take_choices("- 가\n- 나").0, "- 가\n- 나");
    }
}
