// Windows 출시본에서 콘솔 창이 뜨지 않게 한다. 지우지 않는다.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // 컴퓨터 앱 대신 조작 서버는 따로 서명한 도우미(crates/calcifer-desktop)가 돈다(이슈 297).
    // 본체가 조작 서버로 돌면 맥 권한이 Calcifer 전체에 붙어 다른 도구 연결도 함께 받는다
    calcifer_app_lib::run()
}

#[cfg(test)]
mod tests {
    #[test]
    fn main_binary_never_serves_app_control() {
        // 본체 실행 파일에는 조작 서버 경로가 없어요(이슈 297)
        let src = include_str!("main.rs");
        let code = &src[..src.find("#[cfg(test)]").unwrap()];
        for word in ["serve_stdio", "desktop::FLAG", "--desktop-mcp"] {
            assert!(!code.contains(word), "{word}");
        }
    }

    #[test]
    fn main_app_never_asks_for_apple_events() {
        // 본체가 Apple 이벤트 설명 문구를 가지면, 본체 아래 다른 도구 연결이 osascript 로
        // 본체 이름의 자동화 허락 창을 띄울 수 있다. 그 문구는 앱 조작 도우미에만 둔다(이슈 297 보안 리뷰)
        let plist = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/Info.plist"))
            .unwrap_or_default();
        assert!(!plist.contains("NSAppleEventsUsageDescription"));
    }
}
