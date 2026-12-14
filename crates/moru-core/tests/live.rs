//! 실계정 시험(손으로만 돌림): `cargo test -p moru-core --test live -- --ignored --nocapture`
//! 앱이 쓰는 엔진 경로(대화 만들기 → 보내기 → 답 기록·한도 값)를 실제 Claude Code 로 끝까지 돌린다.
//! 사용량을 조금 쓰고, 이 컴퓨터에 Claude Code 가 설치·로그인돼 있어야 한다.

use moru_core::engine::ServiceId;
use moru_core::run::{Ask, Event, Moru, Sink};
use std::sync::{Arc, Mutex};
use std::time::Duration;

struct Log(Arc<Mutex<Vec<String>>>);
impl Sink for Log {
    fn send(&self, e: Event) {
        self.0.lock().unwrap().push(format!("{e:?}"));
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn claude_answers_a_question_end_to_end() {
    let root = std::env::temp_dir().join(format!("moru-live-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (base, folder) = (root.join("data"), root.join("가게"));
    std::fs::create_dir_all(&base).unwrap();
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("메뉴.txt"), "아메리카노 3000원\n라테 3500원\n").unwrap();
    let events = Arc::new(Mutex::new(vec![]));
    let moru = Arc::new(Moru::new(
        base.clone(),
        Box::new(Log(events.clone())),
        tokio::runtime::Handle::current(),
    ));
    let id = moru.create(&folder).unwrap();
    let ask = Ask {
        id: id.clone(),
        text: "메뉴.txt 에서 라테 값만 숫자로 알려 줘. 파일은 바꾸지 마.".into(),
        service: ServiceId::Claude,
        model: Some("haiku".into()),
        model_label: "Haiku".into(),
        effort: "자동".into(),
        files: vec![],
        dirs: vec![],
        files_note: String::new(),
        guide: String::new(),
        readonly: false,
        taste: String::new(),
        remember: false,
        read_links: Default::default(),
        write_links: Default::default(),
        extensions: false,
    };
    moru.submit(ask, None, None).unwrap();
    for _ in 0..240 {
        if !moru.is_running(&id) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    let store = moru.store.lock().unwrap();
    let s = store.get(&id).unwrap();
    for m in &s.messages {
        println!(
            "[{}] {}",
            m.title,
            m.body.chars().take(200).collect::<String>()
        );
    }
    let answer = s
        .messages
        .iter()
        .find(|m| m.title == "답변")
        .expect("답변 기록");
    assert!(
        answer.body.contains("3500") || answer.body.contains("3,500"),
        "{}",
        answer.body
    );
    assert!(
        s.messages.iter().any(|m| m.title == "작업 내역"),
        "작업 내역 기록"
    );
    let limits = moru_core::usage::limits(&base);
    println!("한도: {limits:?}");
    println!("이벤트 {}개", events.lock().unwrap().len());
    drop(store);
    std::fs::remove_dir_all(&root).unwrap();
}

#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn claude_changes_files_after_confirm_and_reverts() {
    use moru_core::run::Status;
    let root = std::env::temp_dir().join(format!("moru-live-edit-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (base, folder) = (root.join("data"), root.join("가게"));
    std::fs::create_dir_all(&base).unwrap();
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("메뉴.txt"), "아메리카노 3000원\n").unwrap();
    let moru = Arc::new(Moru::new(
        base.clone(),
        Box::new(Log(Arc::new(Mutex::new(vec![])))),
        tokio::runtime::Handle::current(),
    ));
    let id = moru.create(&folder).unwrap();
    let ask = Ask {
        id: id.clone(),
        text: "인사.txt 파일을 새로 만들고 안에 '어서 오세요' 한 줄만 써 줘.".into(),
        service: ServiceId::Claude,
        model: Some("haiku".into()),
        model_label: "Haiku".into(),
        effort: "자동".into(),
        files: vec![],
        dirs: vec![],
        files_note: String::new(),
        guide: String::new(),
        readonly: false,
        taste: String::new(),
        remember: false,
        read_links: Default::default(),
        write_links: Default::default(),
        extensions: false,
    };
    moru.submit(ask, None, None).unwrap();
    // 계획을 보여 주고 확인을 기다릴 때까지
    let mut asked = false;
    for _ in 0..240 {
        if moru.live(&id).is_some_and(|l| l.status == Status::Waiting) {
            asked = true;
            break;
        }
        if !moru.is_running(&id) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    assert!(asked, "변경 계획 확인을 기다려야 해요");
    assert!(
        !folder.join("인사.txt").exists(),
        "확인 전에는 파일을 바꾸지 않아요"
    );
    assert!(moru.confirm(&id, true));
    for _ in 0..1200 {
        if !moru.is_running(&id) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    {
        let store = moru.store.lock().unwrap();
        for m in &store.get(&id).unwrap().messages {
            println!(
                "[{}] {}",
                m.title,
                m.body
                    .chars()
                    .take(160)
                    .collect::<String>()
                    .replace('\n', " / ")
            );
        }
    }
    let made = std::fs::read_to_string(folder.join("인사.txt")).expect("인사.txt 가 생겨야 해요");
    assert!(made.contains("어서 오세요"), "{made}");
    let changes = moru.revert_preview(&id).unwrap();
    assert_eq!(changes.added, vec!["인사.txt".to_string()]);
    let msg = moru.revert(&id, None).await.unwrap();
    println!("되돌리기: {msg}");
    assert!(
        !folder.join("인사.txt").exists(),
        "되돌리면 새 파일이 없어져요"
    );
    assert_eq!(
        std::fs::read_to_string(folder.join("메뉴.txt")).unwrap(),
        "아메리카노 3000원\n"
    );
    std::fs::remove_dir_all(&root).unwrap();
}
