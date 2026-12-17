//! QA(2026-12-17, #310): 본체 자리에서 확인 단계를 앱 조작 도우미에 등록해 본다.
//! 시험용 묶음의 `Calcifer.app/Contents/MacOS/` 에 이 실행 파일을 두고 돌린다(절차는 scripts/verify/stage-gate.sh).
//! `stage_qa <단계 표> <번들 ID 목록 JSON>` → "registered"·"none"·"error: …" 를 찍고, 표준 입력에 한 줄이 오면 등록을 놓고 끝난다
fn main() {
    let mut args = std::env::args().skip(1);
    let token = args.next().expect("단계 표를 주세요");
    let apps: Vec<String> =
        serde_json::from_str(&args.next().unwrap_or_else(|| "[]".into())).expect("번들 ID 목록");
    let exe = std::env::current_exe().expect("실행 파일 경로");
    let held = calcifer_core::desktop_helper::register(&exe, &token, &apps);
    match &held {
        Ok(Some(_)) => println!("registered"),
        Ok(None) => println!("none"),
        Err(e) => println!("error: {e}"),
    }
    let mut line = String::new();
    let _ = std::io::stdin().read_line(&mut line);
    drop(held);
    println!("released");
}
