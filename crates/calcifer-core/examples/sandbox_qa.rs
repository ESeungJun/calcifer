//! QA(2026-12-16, #189): 명령 단계에 넘기는 샌드박스 설정을 실제 폴더로 만들어 찍는다.
//! `cargo run -p calcifer-core --example sandbox_qa -- <폴더>` → 표준 출력에 --settings JSON 의 sandbox 부분
use calcifer_core::engine::{Role, ServiceId, StageRequest, claude_args, effort_value};

fn main() {
    let folder = std::env::args().nth(1).expect("폴더를 주세요");
    let req = StageRequest {
        service: ServiceId::Claude,
        role: Role::Build,
        folder: folder.into(),
        model: None,
        effort: effort_value("균형"),
        prompt: String::new(),
        files: vec![],
        dirs: vec![],
        link_args: vec![],
        link_env: vec![],
        link_paths: vec![],
        extensions: false,
        web: false,
        commands: vec!["npm test".into()],
        data: None,
        account: None,
        private_home: None,
        limit: calcifer_core::engine::LIMIT,
        alone: false,
    };
    let a = claude_args(&req);
    let at = a
        .iter()
        .position(|x| x == "--settings")
        .expect("--settings 가 없어요");
    let s: serde_json::Value = serde_json::from_str(&a[at + 1]).unwrap();
    println!("{}", serde_json::to_string_pretty(&s["sandbox"]).unwrap());
}
