//! QA: 폴더 보여 주기(#142)·휴대폰에서 보기(#156·#399) 서버를 실제 소켓으로 띄운다.
//! `cargo run -p calcifer-core --example lan_qa -- <빈 폴더>`
//! 폴더에 시험 파일을 만들고 두 주소를 한 줄씩 찍은 뒤 120초 동안 듣는다. 휴대폰의 답은 표준 출력에 찍는다.
//! `approve` 줄의 주소에는 한 번 쓰는 묶기 코드가 붙어 있다.
use calcifer_core::approve::{Approve, Approver, Asking, Chat, Line, Thread};
use calcifer_core::lan::Lan;
use calcifer_core::run::Status;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Default)]
struct Fake(AtomicBool);

fn chat(id: &str, title: &str, folder: &str, status: Status, ago: u64) -> Chat {
    let now = calcifer_core::messenger::now() as u64;
    let running = status == Status::Running;
    Chat {
        id: id.into(),
        title: title.into(),
        folder: folder.into(),
        status,
        stage: running.then(|| "구현".into()),
        step: running.into(),
        steps: if running { 3 } else { 0 },
        updated: now - ago,
    }
}

fn line(kind: &'static str, text: &str, md: &str, files: &[&str]) -> Line {
    Line {
        kind,
        text: text.into(),
        html: (!md.is_empty()).then(|| calcifer_core::markdown::render(md)),
        files: files.iter().map(|f| f.to_string()).collect(),
    }
}

impl Approver for Fake {
    fn chats(&self) -> Vec<Chat> {
        let first = if self.0.load(Ordering::Relaxed) {
            Status::Running
        } else {
            Status::Waiting
        };
        vec![
            chat(
                "qa-chat",
                "가게 소개 페이지에 겨울 메뉴 넣고 가격을 표로 정리하기",
                "카페",
                first,
                40,
            ),
            chat(
                "qa-run",
                "예약 문의 자동 답장 글 다듬기",
                "카페",
                Status::Running,
                180,
            ),
            chat(
                "qa-new",
                "12월 매출 정리",
                "가게 운영",
                Status::Unread,
                1500,
            ),
            chat(
                "qa-fail",
                "사진 크기 한꺼번에 줄이기",
                "사진",
                Status::Failed,
                9000,
            ),
            chat(
                "qa-old",
                "인스타그램 소개 글 세 가지 안",
                "홍보",
                Status::Idle,
                200_000,
            ),
        ]
    }
    fn thread(&self, id: &str) -> Option<Thread> {
        let chat = self.chats().into_iter().find(|c| c.id == id)?;
        let lines = match id {
            "qa-chat" => vec![
                line(
                    "mine",
                    "겨울 메뉴 세 개를 넣고 가격은 표로 보여 줘",
                    "",
                    &["메뉴 사진.jpg"],
                ),
                line(
                    "answer",
                    "",
                    "메뉴판을 봤어요. 지금은 가격이 문장 안에 있어요.\n\n| 메뉴 | 가격 |\n|---|---|\n| 라테 | 5,000원 |\n| 생강차 | 6,000원 |\n\n**생강차**는 새로 넣을게요. <b>태그</b>는 글자로 보여야 해요.",
                    &[],
                ),
                line(
                    "plan",
                    "",
                    "1. `index.html` 에 겨울 메뉴 칸을 새로 만들어요.\n2. `메뉴.md` 의 가격을 표로 바꿔요.\n3. 쓰지 않는 `옛메뉴.html` 을 지워요.",
                    &[],
                ),
            ],
            _ => vec![
                line("mine", "12월 매출을 날짜별로 정리해 줘", "", &[]),
                line(
                    "answer",
                    "",
                    "날짜별로 정리했어요. 가장 많이 팔린 날은 **12월 20일**이에요.",
                    &[],
                ),
                line(
                    "summary",
                    "파일 2개를 바꿨어요",
                    "",
                    &["매출/12월.xlsx", "매출/요약.md"],
                ),
            ],
        };
        let ask = self.asking().into_iter().find(|a| a.id == id);
        Some(Thread {
            chat,
            lines,
            more: 0,
            ask,
        })
    }
    fn asking(&self) -> Vec<Asking> {
        if self.0.load(Ordering::Relaxed) {
            return vec![];
        }
        vec![Asking {
            id: "qa-chat".into(),
            title: "가게 소개 페이지에 겨울 메뉴 넣고 가격을 표로 정리하기".into(),
            folder: "카페".into(),
            plan: String::new(),
            deletes: 1,
            runs: 0,
            outs: vec!["공지 채널에 새 가격 알리는 글 보내기".into()],
            seq: 1,
        }]
    }
    fn answer(&self, id: &str, seq: u64, yes: bool) -> bool {
        println!("answer {id} {seq} {yes}");
        !self.0.swap(true, Ordering::Relaxed)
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
    let phone = Approve::new(dir.join(".phones"));
    std::fs::create_dir_all(dir.join(".phones")).unwrap();
    let _ = std::fs::remove_file(dir.join(".phones/phones.json"));
    let approve = phone
        .start(Arc::new(Fake::default()))
        .await
        .expect("휴대폰에서 보기");
    println!("share {}", share.url);
    println!("approve {}", approve.pair.expect("묶기 코드").url);
    tokio::time::sleep(std::time::Duration::from_secs(120)).await;
}
