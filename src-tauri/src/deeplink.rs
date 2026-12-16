//! `calcifer://` 링크(이슈 160). 메모·문서에 붙여 둔 링크를 누르면 Calcifer 를 앞으로 가져오고 그 대화를 연다.
//! 링크는 아무 웹페이지나 다른 앱이 열 수 있으므로 대화 열기만 받는다. 보내기·지우기·파일 읽기 같은 일은 받지 않는다.

use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager};

pub const SCHEME: &str = "calcifer";

/// 링크가 가리키는 곳
#[derive(Debug, PartialEq, Eq)]
pub enum Target {
    /// 창만 앞으로(`calcifer://` · `calcifer://open`)
    Home,
    /// 그 대화 열기(`calcifer://chat/<id>`)
    Chat(String),
}

/// 대화 id 는 영숫자와 '-' 만(앱이 만드는 uuid 꼴), 64자까지
fn id_ok(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// 링크를 읽는다. 모르는 꼴이면 None(아무것도 하지 않는다)
pub fn parse(url: &str) -> Option<Target> {
    let rest = url.strip_prefix(SCHEME)?.strip_prefix("://")?;
    // 물음표·# 뒤는 쓰지 않는다
    let path = rest
        .split(['?', '#'])
        .next()
        .unwrap_or("")
        .trim_end_matches('/');
    match path.split_once('/') {
        None if path.is_empty() || path == "open" => Some(Target::Home),
        Some(("chat", id)) if id_ok(id) => Some(Target::Chat(id.to_string())),
        _ => None,
    }
}

/// 화면이 아직 준비되지 않았을 때 받은 대화(앱을 링크로 켰을 때). 화면이 켜지며 한 번 가져간다
#[derive(Default)]
pub struct Pending(pub Mutex<Option<String>>);

/// 받은 링크들을 처리한다
pub fn handle(app: &AppHandle, urls: &[String]) {
    let Some(target) = urls.iter().find_map(|u| parse(u)) else {
        return;
    };
    crate::keep::show(app);
    if let Target::Chat(id) = target {
        if let Some(p) = app.try_state::<Pending>() {
            *p.0.lock().unwrap() = Some(id.clone());
        }
        let _ = app.emit("open-chat", id);
    }
}

/// 링크로 켜졌을 때 열 대화(한 번만 돌려준다)
#[tauri::command]
pub fn link_pending(pending: tauri::State<Pending>) -> Option<String> {
    pending.0.lock().unwrap().take()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_only_open_and_chat_links() {
        assert_eq!(parse("calcifer://"), Some(Target::Home));
        assert_eq!(parse("calcifer://open"), Some(Target::Home));
        assert_eq!(
            parse("calcifer://chat/3f2a-9b?x=1"),
            Some(Target::Chat("3f2a-9b".into()))
        );
        assert_eq!(parse("calcifer://chat/a/"), Some(Target::Chat("a".into())));
        for bad in [
            "calcifer://chat/",
            "calcifer://chat/../x",
            "calcifer://chat/a b",
            "calcifer://send/abc",
            "calcifer://chat/a/b",
            "https://chat/abc",
            "calcifer:chat/abc",
        ] {
            assert_eq!(parse(bad), None, "{bad}");
        }
    }
}
