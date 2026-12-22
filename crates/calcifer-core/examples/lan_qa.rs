//! QA(2026-12-16): 폴더 보여 주기(#142)·휴대폰 확인(#156) 서버를 실제 소켓으로 띄운다.
//! `cargo run -p calcifer-core --example lan_qa -- <빈 폴더>`
//! 폴더에 시험 파일을 만들고 두 주소를 한 줄씩 찍은 뒤 120초 동안 듣는다. 휴대폰 확인의 답은 표준 출력에 찍는다.
use calcifer_core::approve::{Approve, Approver, Asking};
use calcifer_core::lan::Lan;
use std::sync::Arc;

struct Fake;

impl Approver for Fake {
    fn asking(&self) -> Vec<Asking> {
        vec![Asking {
            id: "qa-chat".into(),
            title: "가게 소개 페이지".into(),
            folder: "카페".into(),
            plan: "index.html 을 새로 만들고, 메뉴.md 의 가격을 표로 바꿀게요.\n<b>굵게</b> 같은 태그는 글자로 보여야 해요.".into(),
            deletes: 1,
            runs: 2,
            outs: vec!["공지 채널에 새 가격 알리는 글 보내기".into()],
            seq: 1,
        }]
    }
    fn answer(&self, id: &str, seq: u64, yes: bool) -> bool {
        println!("answer {id} {seq} {yes}");
        true
    }
}

#[tokio::main]
async fn main() {
    let dir = std::path::PathBuf::from(std::env::args().nth(1).expect("폴더를 주세요"));
    std::fs::create_dir_all(dir.join("사진")).unwrap();
    std::fs::create_dir_all(dir.join(".git")).unwrap();
    std::fs::write(dir.join("index.html"), "<!doctype html><meta charset=utf-8><meta name=viewport content='width=device-width'><title>카페</title><h1>동네 카페</h1><p>라테 5,000원</p><link rel=stylesheet href=style.css>").unwrap();
    std::fs::write(
        dir.join("style.css"),
        "body{font-family:sans-serif;padding:16px}h1{color:#c2410c}",
    )
    .unwrap();
    std::fs::write(dir.join("메뉴.md"), "# 메뉴\n- 라테 5000\n").unwrap();
    std::fs::write(dir.join(".env"), "TOKEN=qa\n").unwrap();
    std::fs::write(dir.join(".git/config"), "[core]\n").unwrap();
    let lan = Lan::default();
    let share = lan.start("qa-chat", &dir).await.expect("폴더 보여 주기");
    let phone = Approve::default();
    let approve = phone.start(Arc::new(Fake)).await.expect("휴대폰 확인");
    println!("share {}", share.url);
    println!("approve {}", approve.url);
    tokio::time::sleep(std::time::Duration::from_secs(120)).await;
}
