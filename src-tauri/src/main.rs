// Windows 출시본에서 콘솔 창이 뜨지 않게 한다. 지우지 않는다.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // 컴퓨터 앱 대신 조작(이슈 256): AI 도구가 이 실행 파일을 연결로 띄울 때는 창 없이 표준 입출력으로만 돈다
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() == Some(calcifer_core::desktop::FLAG) {
        // 허락 목록은 이 컴퓨터 설정에도 있는 앱만 쓴다(실행 인자만 믿지 않음, 보안 리뷰 #102·#256)
        let mut saved: Vec<String> = vec![];
        if let Some(base) = calcifer_core::paths::default_base() {
            let data = calcifer_core::paths::current(&base);
            let prefs = calcifer_core::store::Prefs::open(data.join("ui.json"));
            calcifer_core::i18n::set(
                prefs
                    .data
                    .get("lang")
                    .and_then(|v| v.as_str())
                    .unwrap_or("ko"),
            );
            saved = prefs
                .data
                .get("desktop_apps")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .unwrap_or_default();
        }
        calcifer_core::desktop::serve_stdio(&args.next().unwrap_or_default(), &saved);
        return;
    }
    calcifer_app_lib::run()
}
