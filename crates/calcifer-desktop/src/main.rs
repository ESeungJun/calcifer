//! 앱 조작 도우미(이슈 297). 같은 실행 파일이 두 가지로 돈다.
//! - `--desktop-mcp <번들 ID 목록>`: AI CLI 가 띄우는 중계. 도우미 앱에 소켓으로 붙어 MCP 를 넘긴다
//! - `--serve`(LaunchServices 로 뜸): 맥 권한을 받아 실제로 조작하는 서버. 그 밖의 인자로는 돌지 않는다
//!
//! 자세한 것은 `calcifer_core::desktop_helper`.

fn main() {
    let mut args = std::env::args().skip(1);
    let done = match args.next().as_deref() {
        Some(calcifer_core::desktop::FLAG) => {
            calcifer_core::desktop_helper::relay(&args.next().unwrap_or_default())
        }
        Some(calcifer_core::desktop_helper::SERVE) => calcifer_core::desktop_helper::serve(),
        // 그 밖의 인자(또는 인자 없이)로는 돌지 않는다: 다른 프로그램이 서버를 자식으로 띄우지 못하게
        _ => Err("calcifer-desktop --desktop-mcp <번들 ID 목록> | --serve".to_string()), // i18n-ok: 쓰는 법(명령 줄)
    };
    if let Err(e) = done {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
