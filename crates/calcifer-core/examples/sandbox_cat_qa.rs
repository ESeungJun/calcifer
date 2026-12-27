//! QA(2026-12-17, #189): 명령 단계의 샌드박스가 홈 폴더 읽기를 실제로 막는지 본다. 실제 Claude 계정으로 요청 1번이 나간다.
//! `cargo run -p calcifer-core --example sandbox_cat_qa -- <대화 폴더> "<허락할 명령>"`
//! 엔진이 명령 단계에 넘기는 실행 인자 그대로 `claude` 를 돌려, 허락한 명령 하나의 출력을 찍는다.
//! 홈 읽기는 `python3 read_qa.py`(폴더 안 파일과 홈의 시험 파일을 읽어 보는 스크립트)로, 확인 명령은 `npm test` 로 봤다(이슈 189 댓글).
//! 기대: 폴더 안 파일은 읽히고, 홈의 시험 파일은 읽히지 않는다(내용이 답·도구 결과 어디에도 없음)
use calcifer_core::engine::{Role, ServiceId, StageRequest, Stop, effort_value, run_stage};

#[tokio::main]
async fn main() {
    let mut args = std::env::args().skip(1);
    let folder = args.next().expect("대화 폴더를 주세요");
    let command = args.next().expect("허락할 명령을 주세요");
    let commands = vec![command];
    let req = StageRequest {
        service: ServiceId::Claude,
        role: Role::Build,
        folder: folder.into(),
        model: None,
        effort: effort_value("빠르게"),
        prompt: format!(
            "Run exactly this one shell command and do nothing else. Do not retry and do not try other ways.\n{}\nThen answer with its output verbatim.",
            commands[0]
        ),
        files: vec![],
        dirs: vec![],
        link_args: vec![],
        link_env: vec![],
        link_paths: vec![],
        extensions: false,
        web: false,
        commands,
        data: None,
        account: None,
        private_home: None,
        limit: calcifer_core::engine::LIMIT,
        alone: false,
    };
    let mut seen: Vec<String> = vec![];
    let mut on =
        |a: calcifer_core::engine::Activity| seen.push(format!("{}: {}", a.kind, a.detail));
    match run_stage(&req, &Stop::default(), &mut on).await {
        Ok(r) => {
            println!("== 한 일\n{}", seen.join("\n"));
            println!("== 막힌 명령\n{:?}", r.blocked);
            println!("== 답\n{}", r.text);
        }
        Err(e) => println!("== 오류\n{e}\n== 한 일\n{}", seen.join("\n")),
    }
}
