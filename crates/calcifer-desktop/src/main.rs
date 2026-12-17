//! 앱 조작 도우미(이슈 297). 같은 실행 파일이 두 가지로 돈다.
//! - `--desktop-mcp <번들 ID 목록>`: AI CLI 가 띄우는 중계. 도우미 앱에 소켓으로 붙어 MCP 를 넘긴다
//! - 그 밖(`--serve`, LaunchServices 로 뜸): 맥 권한을 받아 실제로 조작하는 서버
//!
//! 자세한 것은 `calcifer_core::desktop_helper`.

fn main() {
    let mut args = std::env::args().skip(1);
    let done = match args.next().as_deref() {
        Some(calcifer_core::desktop::FLAG) => {
            calcifer_core::desktop_helper::relay(&args.next().unwrap_or_default())
        }
        _ => calcifer_core::desktop_helper::serve(),
    };
    if let Err(e) = done {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
