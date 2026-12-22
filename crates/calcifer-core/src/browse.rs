//! 웹사이트 대신 조작하기(이슈 148).
//!
//! 설정에서 허락한 사이트가 있으면 브라우저 조작 연결(Playwright MCP)을 앱이 직접 만들어 붙인다.
//! - 브라우저는 기록을 남기지 않는 새 창(`--isolated`)이라 사용자가 평소 쓰는 브라우저의 로그인·쿠키는 쓰지 않는다.
//! - 허락한 사이트만 연다(`--allowed-origins`). Playwright 문서대로 이것만으로는 보안 경계가 아니어서,
//!   클릭·입력처럼 바꾸는 도구는 계획을 확인받은 뒤에만 쓰고(연결 정책 "ask"), 코드 실행·파일 올리기는 막는다.
//! - 보기 도구(열기·화면 읽기·캡처)는 질문 단계에서도 쓴다.

use crate::connections::{Connection, Tool};
use std::path::Path;

/// 연결 이름. 대화 내역에는 `browser <도구>` 로 보인다
pub const NAME: &str = "browser";
/// 고정한 판(바뀌는 도구 이름을 앱이 모른 채 넘기지 않게)
pub const PACKAGE: &str = "@playwright/mcp@0.0.87";
/// 허락할 수 있는 사이트 수
pub const MAX_SITES: usize = 20;

/// (도구, 쓰기 방식). 여기 없는 도구는 넘기지 않는다
const TOOLS: &[(&str, &str)] = &[
    ("browser_navigate", "auto"),
    ("browser_navigate_back", "auto"),
    ("browser_snapshot", "auto"),
    ("browser_take_screenshot", "auto"),
    ("browser_wait_for", "auto"),
    ("browser_tabs", "auto"),
    ("browser_close", "auto"),
    ("browser_resize", "auto"),
    ("browser_hover", "auto"),
    ("browser_click", "ask"),
    ("browser_type", "ask"),
    ("browser_fill_form", "ask"),
    ("browser_select_option", "ask"),
    ("browser_press_key", "ask"),
    ("browser_drag", "ask"),
    ("browser_handle_dialog", "ask"),
    ("browser_file_upload", "block"),
    ("browser_evaluate", "block"),
    ("browser_run_code", "block"),
    ("browser_install", "block"),
];

/// 사용자가 쓴 사이트를 `https://host[:port]` 꼴로. 경로·물음표 뒤는 버린다
pub fn origin(input: &str) -> Result<String, String> {
    let s = input.trim().trim_end_matches('/');
    let (scheme, rest) = match s.split_once("://") {
        Some((sc, r)) => (sc.to_ascii_lowercase(), r),
        None => ("https".to_string(), s),
    };
    if scheme != "https" && scheme != "http" {
        return Err(crate::tr!("웹사이트 주소(https://…)만 허용할 수 있어요.").into());
    }
    let host = rest
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    let ok = !host.is_empty()
        && host.len() <= 253
        && !host.contains('@')
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '[' | ']'))
        && !host.starts_with('.')
        && (host.contains('.') || host.starts_with("localhost"));
    if !ok {
        return Err(crate::tr!(
            "'{input}' 은 사이트 주소로 읽지 못했어요. 예: naver.com",
            input = input.trim()
        ));
    }
    Ok(format!("{scheme}://{host}"))
}

/// 저장된 사이트 목록에서 쓸 수 있는 것만(중복 없이, 상한까지)
pub fn sites(saved: &[String]) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for s in saved {
        if let Ok(o) = origin(s)
            && !out.contains(&o)
        {
            out.push(o);
        }
    }
    out.truncate(MAX_SITES);
    out
}

/// 허락한 사이트가 있으면 붙일 브라우저 연결. 결과 파일(캡처)은 사용자 폴더가 아니라 `out` 에 둔다
pub fn connection(saved: &[String], out: &Path) -> Option<Connection> {
    let list = sites(saved);
    if list.is_empty() {
        return None;
    }
    let mut c = Connection {
        name: NAME.into(),
        command: "npx".into(),
        args: vec![
            "-y".into(),
            PACKAGE.into(),
            "--isolated".into(),
            "--allowed-origins".into(),
            list.join(";"),
            "--output-dir".into(),
            out.display().to_string(),
        ],
        enabled: true,
        approved: true,
        source: "calcifer".into(),
        ..Connection::default()
    };
    for (name, mode) in TOOLS {
        c.tools.push(Tool::new(*name, "", *mode == "auto"));
        c.policy.insert((*name).into(), (*mode).into());
    }
    Some(c)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connections;

    #[test]
    fn origins_are_normalized_and_odd_ones_refused() {
        assert_eq!(origin("Naver.com/news?q=1").unwrap(), "https://naver.com");
        assert_eq!(
            origin("http://localhost:3000/").unwrap(),
            "http://localhost:3000"
        );
        assert!(origin("file:///etc/passwd").is_err());
        assert!(origin("javascript:alert(1)").is_err());
        assert!(origin("https://user@evil.com").is_err());
        assert!(origin("가게").is_err());
        assert_eq!(
            sites(&["a.com".into(), "https://a.com".into(), "x".into()]),
            vec!["https://a.com"]
        );
    }

    #[test]
    fn connection_only_with_sites_and_writes_need_confirmation() {
        assert!(connection(&[], Path::new("/o")).is_none());
        let c = connection(
            &["shop.example.com".into(), "b.example.org".into()],
            Path::new("/o"),
        )
        .unwrap();
        assert!(
            c.args
                .contains(&"https://shop.example.com;https://b.example.org".to_string())
        );
        assert!(c.args.contains(&"--isolated".to_string()));
        assert!(c.missing().is_empty() && c.risky().is_empty());
        let read = c.read_tools();
        assert!(
            read.contains(&"browser_navigate".to_string())
                && !read.contains(&"browser_click".to_string())
        );
        let write = c.write_tools().unwrap();
        assert!(write.contains(&"browser_click".to_string()));
        assert!(
            !write.contains(&"browser_evaluate".to_string())
                && !write.contains(&"browser_file_upload".to_string())
        );
        assert_eq!(
            connections::usable(std::slice::from_ref(&c), false).len(),
            1
        );
        let (args, _) = connections::for_claude(&[c], false);
        let after = |name: &str| args[args.iter().position(|a| a == name).unwrap() + 1].clone();
        let allowed = after("--allowedTools");
        assert!(
            allowed.contains("mcp__browser__browser_snapshot")
                && !allowed.contains("mcp__browser__browser_click")
        );
        assert!(after("--disallowedTools").contains("mcp__browser__browser_click"));
    }
}
