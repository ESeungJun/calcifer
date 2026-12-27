//! 대화 내보내기 글(이슈 143): 마크다운·웹페이지(HTML). PDF 는 앱이 이 HTML 을 숨긴 창에 그려 만든다.
//!
//! - 작업 내역(log)은 빼고 사람이 읽을 말풍선만 담는다. 답은 화면에 보이는 글(보기 표식을 뗀 것)로.
//! - HTML 은 한 파일로 열리게 글꼴·색을 안에 두고, CSP 로 바깥 불러오기·스크립트를 막는다.
//!   답은 `markdown::render`(원문 HTML 을 글자로, 안전한 링크만)를, 내 요청은 글자 그대로(이스케이프) 넣는다.

use crate::store::Session;
use crate::tr;
use crate::view;

/// 내보낼 말풍선 하나
struct Part {
    head: String,
    /// 마크다운 원문
    body: String,
    mine: bool,
    files: Vec<String>,
}

/// 저장된 기록 제목(한국어 값)을 내보낼 때 지금 언어로. 모르는 제목은 그대로
fn shown_title(title: &str) -> String {
    use crate::engine::Role;
    use crate::run;
    let shown = match title {
        run::ANSWER => tr!("답변"),
        run::PLAN => tr!("변경 계획"),
        run::NOTE => tr!("안내"),
        run::SUMMARY => tr!("변경 요약"),
        run::REVERT => tr!("되돌리기"),
        run::FAILED => tr!("요청 확인 실패"),
        run::RECALLED => tr!("참고한 대화"),
        run::LIMIT => tr!("한도"),
        _ => match Role::from_name(title) {
            Some(Role::Chat) => tr!("답변"),
            // 화면과 같은 쉬운 단계 이름(이슈 400)
            Some(Role::Design) => tr!("계획"),
            Some(Role::Build) => tr!("만들기"),
            Some(Role::Care) => tr!("다듬기"),
            Some(Role::Check) => tr!("안전 점검"),
            None => return title.to_string(),
        },
    };
    shown.to_string()
}

fn parts(s: &Session) -> Vec<Part> {
    s.messages
        .iter()
        .filter_map(|m| {
            let v = view::view(m);
            if matches!(v.kind, "log" | "handoff" | "opinion") {
                return None;
            }
            let mine = v.kind == "mine";
            // 단계 보고서는 이름을 남긴다. 어느 단계를 못 했는지 알 수 있어야 한다
            let stopped = v.fault.as_ref();
            let stopped = stopped.filter(|f| v.kind == "error" && f.cause == "stop");
            let head = if mine {
                if v.meta.is_empty() {
                    tr!("나").to_string()
                } else {
                    tr!("나 ({meta})", meta = v.meta)
                }
            } else if let Some(f) = stopped {
                f.title.to_string() // 직접 멈춘 것을 '실패'로 내보내지 않는다(이슈 469)
            } else {
                shown_title(&m.title)
            };
            let body = if v.kind == "answer" {
                v.body.clone()
            } else if v.kind == "limit" {
                // 카드 본문은 앱이 읽는 값이라 그대로 내보내지 않는다(이슈 481)
                let ai = crate::run::handoff::limited_ai(&m.body);
                tr!("{ai} 사용량을 다 써서 여기서 멈췄어요.", ai)
            } else {
                m.body.clone()
            };
            Some(Part {
                head,
                body,
                mine,
                files: m.files.clone(),
            })
        })
        .collect()
}

/// 마크다운 한 파일
pub fn markdown(s: &Session) -> String {
    let mut out = format!(
        "# {}\n\n{}\n",
        s.title,
        tr!("폴더: {folder}", folder = s.folder)
    );
    for p in parts(s) {
        out.push_str(&format!("\n## {}\n\n{}\n", p.head, p.body));
        for f in &p.files {
            out.push_str(&format!("\n- {}\n", tr!("첨부: {f}", f)));
        }
    }
    out
}

fn escape(t: &str) -> String {
    t.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

const STYLE: &str = r#"
:root { color-scheme: light dark; --bg:#fff; --fg:#1d1d1f; --sub:#6e6e73; --line:#e5e5ea; --mine:#f2f2f7; --code:#f5f5f7; }
@media (prefers-color-scheme: dark) { :root { --bg:#1c1c1e; --fg:#f5f5f7; --sub:#a1a1a6; --line:#38383a; --mine:#2c2c2e; --code:#2c2c2e; } }
@media print { :root { --bg:#fff; --fg:#000; --sub:#555; --line:#ccc; --mine:#f2f2f2; --code:#f5f5f5; } }
body { margin:0; background:var(--bg); color:var(--fg); font:15px/1.65 -apple-system, "Apple SD Gothic Neo", "Malgun Gothic", sans-serif; word-break:keep-all; }
main { max-width:760px; margin:0 auto; padding:40px 28px 60px; }
h1 { font-size:24px; margin:0 0 4px; }
.folder { color:var(--sub); font-size:13px; margin:0 0 28px; overflow-wrap:anywhere; }
section { margin:0 0 22px; padding:0 0 18px; border-bottom:1px solid var(--line); break-inside:avoid-page; }
section.mine { background:var(--mine); border:0; border-radius:12px; padding:12px 16px; }
.head { color:var(--sub); font-size:12px; font-weight:600; margin:0 0 6px; }
.mine .text { white-space:pre-wrap; margin:0; }
pre, code { font:13px/1.5 "SF Mono", Menlo, Consolas, monospace; }
pre { background:var(--code); padding:10px 12px; border-radius:8px; overflow-x:auto; white-space:pre-wrap; }
table { border-collapse:collapse; } th, td { border:1px solid var(--line); padding:4px 8px; }
a { color:inherit; }
.files { color:var(--sub); font-size:12px; margin:8px 0 0; padding-left:18px; }
"#;

/// 웹페이지 한 파일(라이트·다크, 인쇄용 색)
pub fn html(s: &Session) -> String {
    let mut body = String::new();
    for p in parts(s) {
        let text = if p.mine {
            format!("<p class=\"text\">{}</p>", escape(&p.body))
        } else {
            crate::markdown::render(&p.body)
        };
        let files = if p.files.is_empty() {
            String::new()
        } else {
            format!(
                "<ul class=\"files\">{}</ul>",
                p.files
                    .iter()
                    .map(|f| format!("<li>{}</li>", tr!("첨부: {f}", f = escape(f))))
                    .collect::<String>()
            )
        };
        body.push_str(&format!(
            "<section class=\"{}\"><p class=\"head\">{}</p>{text}{files}</section>\n",
            if p.mine { "mine" } else { "ai" },
            escape(&p.head)
        ));
    }
    format!(
        "<!DOCTYPE html>\n<html lang=\"{lang}\"><head><meta charset=\"utf-8\">\
<meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; style-src 'unsafe-inline'; img-src data:\">\
<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>{title}</title><style>{STYLE}</style></head>\
<body><main><h1>{title}</h1><p class=\"folder\">{folder}</p>\n{body}</main></body></html>\n",
        title = escape(&s.title),
        folder = tr!("폴더: {folder}", folder = escape(&s.folder)),
        lang = if crate::i18n::lang() == crate::i18n::Lang::En {
            "en"
        } else {
            "ko"
        },
    )
}

/// 파일 이름으로 쓸 수 있게(경로·예약 글자 빼고, 비면 '대화')
pub fn file_stem(title: &str) -> String {
    let t: String = title
        .chars()
        .filter(|c| !"/\\:*?\"<>|".contains(*c) && !c.is_control())
        .collect();
    let t = t.trim().trim_start_matches('.').trim();
    if t.is_empty() {
        tr!("대화").into()
    } else {
        t.chars().take(80).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Message;

    fn msg(title: &str, body: &str) -> Message {
        Message::new(title, body)
    }

    #[test]
    fn html_escapes_mine_and_renders_answers_safely() {
        let mut s = Session::new("/x/카페");
        s.title = "가격 <정리>".into();
        s.messages = vec![
            msg(crate::run::MINE, "<script>alert(1)</script> 정리해 줘"),
            msg(crate::run::LOG, "작업 내역"),
            msg(
                crate::run::ANSWER,
                "## 요약\n\n<img src=x onerror=alert(1)> [링크](javascript:alert(1))",
            ),
        ];
        let h = html(&s);
        assert!(h.contains("가격 &lt;정리&gt;"));
        assert!(h.contains("&lt;script&gt;alert(1)&lt;/script&gt; 정리해 줘"));
        assert!(!h.contains("<script>") && !h.contains("<img") && !h.contains("javascript:"));
        assert!(h.contains("<h2>요약</h2>"));
        assert!(!h.contains("작업 내역"));
        assert!(h.contains("default-src 'none'"));
        let md = markdown(&s);
        assert!(
            md.starts_with("# 가격 <정리>") && md.contains("## 답변") && !md.contains("작업 내역")
        );
    }

    #[test]
    fn stopped_request_is_not_exported_as_failed() {
        let mut s = Session::new("/x/카페");
        let said = crate::engine::StageError::Stopped.to_string();
        s.messages.push(Message::new(crate::run::FAILED, &said));
        for stage in ["구현", "보안 검토"] {
            s.messages.push(Message::new(stage, &said));
        }
        let md = markdown(&s);
        assert!(
            md.contains("## 만들기") && md.contains("## 안전 점검"),
            "{md}"
        );
        assert!(
            md.contains("여기서 멈췄어요") && !md.contains("실패"),
            "{md}"
        );
    }

    #[test]
    fn file_stem_is_safe() {
        assert_eq!(file_stem("a/b:c"), "abc");
        assert_eq!(file_stem("  ..  "), "대화");
        assert_eq!(file_stem("..숨김"), "숨김");
    }
}
