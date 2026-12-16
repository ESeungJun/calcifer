//! AI 답(마크다운) → 화면에 넣을 HTML. 설계서 S6·「신뢰 경계」.
//!
//! - 원문 HTML(블록·인라인)은 태그로 그리지 않고 글자로 보인다.
//! - 링크는 http·https·mailto 만 남긴다. 그 밖(javascript:, file:, data: …)은 글자만 남긴다.
//! - 그림은 바깥 주소를 불러오지 않게 대체 글자로만 보인다(CSP 도 막지만 한 번 더).
//! - 화면은 이 결과만 `ui/src/Markdown.svelte` 의 `{@html}` 로 넣는다(check-security).

use crate::tr;
use pulldown_cmark::{CowStr, Event, LinkType, Options, Parser, Tag, TagEnd, html};

fn safe_link(url: &str) -> bool {
    let low = url.trim().to_ascii_lowercase();
    low.starts_with("https://") || low.starts_with("http://") || low.starts_with("mailto:")
}

pub fn render(text: &str) -> String {
    let opts = Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_GFM;
    let mut link_depth: Vec<bool> = vec![]; // 열린 링크마다 남겼는지
    let events = Parser::new_ext(text, opts).filter_map(|ev| match ev {
        Event::Html(h) | Event::InlineHtml(h) => Some(Event::Text(h)),
        Event::Start(Tag::Link {
            link_type,
            dest_url,
            title,
            id,
        }) => {
            // 꺾쇠 메일 주소(<a@b.c>)는 Email 종류로 오고 html 이 mailto: 를 붙인다
            let keep = safe_link(&dest_url) || matches!(link_type, LinkType::Email);
            link_depth.push(keep);
            keep.then_some(Event::Start(Tag::Link {
                link_type,
                dest_url,
                title,
                id,
            }))
        }
        Event::End(TagEnd::Link) => {
            let keep = link_depth.pop().unwrap_or(false);
            keep.then_some(Event::End(TagEnd::Link))
        }
        Event::Start(Tag::Image { .. }) => Some(Event::Text(CowStr::Borrowed(tr!("[그림: ")))),
        Event::End(TagEnd::Image) => Some(Event::Text(CowStr::Borrowed("]"))),
        other => Some(other),
    });
    let mut out = String::with_capacity(text.len() * 2);
    html::push_html(&mut out, events);
    out
}

#[cfg(test)]
mod tests {
    use super::render;

    #[test]
    fn formats_basic_markdown() {
        let h = render("**굵게** 와 `코드`\n\n| 방식 | 비용 |\n|---|---|\n| HTML | 무료 |\n");
        assert!(h.contains("<strong>굵게</strong>"));
        assert!(h.contains("<code>코드</code>"));
        assert!(h.contains("<table>"));
        assert!(h.contains("<td>무료</td>"));
    }

    #[test]
    fn raw_html_is_shown_as_text() {
        let h = render("안녕 <script>alert(1)</script>\n\n<img src=x onerror=alert(1)>\n");
        assert!(!h.contains("<script"));
        assert!(!h.contains("<img"));
        assert!(h.contains("&lt;script&gt;"));
    }

    #[test]
    fn only_web_links_survive() {
        let h = render(
            "[좋음](https://example.com) [나쁨](javascript:alert(1)) [파일](file:///etc/passwd) [메일](mailto:a@b.c) <x@y.z>",
        );
        assert!(h.contains(r#"<a href="https://example.com">좋음</a>"#));
        assert!(!h.contains("javascript:"));
        assert!(!h.contains("file:"));
        assert!(h.contains("나쁨"));
        assert!(h.contains("mailto:a@b.c"));
        assert!(h.contains("mailto:x@y.z"));
    }

    #[test]
    fn images_are_not_loaded() {
        let h = render("![로고](https://evil.example/track.png)");
        assert!(!h.contains("<img"));
        assert!(h.contains("[그림: 로고]"));
    }

    #[test]
    fn attribute_injection_is_escaped() {
        let h = render("[x](https://a.example/\"onmouseover=\"alert(1))");
        assert!(!h.contains("\"onmouseover"));
    }
}
