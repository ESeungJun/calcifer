//! 실계정 시험(손으로만 돌림): `cargo test -p calcifer-core --test live -- --ignored --nocapture`
//! 앱이 쓰는 엔진 경로(대화 만들기 → 보내기 → 답 기록·한도 값)를 실제 Claude Code 로 끝까지 돌린다.
//! 사용량을 조금 쓰고, 이 컴퓨터에 Claude Code 가 설치·로그인돼 있어야 한다.

use calcifer_core::engine::ServiceId;
use calcifer_core::run::{Ask, Calcifer, Event, Sink};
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
    let root = std::env::temp_dir().join(format!("calcifer-live-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (base, folder) = (root.join("data"), root.join("가게"));
    std::fs::create_dir_all(&base).unwrap();
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("메뉴.txt"), "아메리카노 3000원\n라테 3500원\n").unwrap();
    let events = Arc::new(Mutex::new(vec![]));
    let calcifer = Arc::new(Calcifer::new(
        base.clone(),
        Box::new(Log(events.clone())),
        tokio::runtime::Handle::current(),
    ));
    let id = calcifer.create(&folder).unwrap();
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
        tone: String::new(),
        remember: false,
        recall: false,
        grants: Default::default(),
        read_links: Default::default(),
        write_links: Default::default(),
        extensions: false,
        web: false,
        folder_note: String::new(),
        locked: false,
        trust: false,
        commands: vec![],
        account: None,
        rewind: None,
        handoff: None,
        revise: false,
        source: Default::default(),
    };
    calcifer.submit(ask, None, None).unwrap();
    for _ in 0..240 {
        if !calcifer.is_running(&id) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    let store = calcifer.store.lock().unwrap();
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
    let limits = calcifer_core::usage::limits(&base);
    println!("한도: {limits:?}");
    println!("이벤트 {}개", events.lock().unwrap().len());
    drop(store);
    std::fs::remove_dir_all(&root).unwrap();
}

#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn claude_changes_files_after_confirm_and_reverts() {
    use calcifer_core::run::Status;
    let root = std::env::temp_dir().join(format!("calcifer-live-edit-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (base, folder) = (root.join("data"), root.join("가게"));
    std::fs::create_dir_all(&base).unwrap();
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("메뉴.txt"), "아메리카노 3000원\n").unwrap();
    let calcifer = Arc::new(Calcifer::new(
        base.clone(),
        Box::new(Log(Arc::new(Mutex::new(vec![])))),
        tokio::runtime::Handle::current(),
    ));
    let id = calcifer.create(&folder).unwrap();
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
        tone: String::new(),
        remember: false,
        recall: false,
        grants: Default::default(),
        read_links: Default::default(),
        write_links: Default::default(),
        extensions: false,
        web: false,
        folder_note: String::new(),
        locked: false,
        trust: false,
        commands: vec![],
        account: None,
        rewind: None,
        handoff: None,
        revise: false,
        source: Default::default(),
    };
    calcifer.submit(ask, None, None).unwrap();
    // 계획을 보여 주고 확인을 기다릴 때까지
    let mut asked = false;
    for _ in 0..240 {
        if calcifer
            .live(&id)
            .is_some_and(|l| l.status == Status::Waiting)
        {
            asked = true;
            break;
        }
        if !calcifer.is_running(&id) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    assert!(asked, "변경 계획 확인을 기다려야 해요");
    assert!(
        !folder.join("인사.txt").exists(),
        "확인 전에는 파일을 바꾸지 않아요"
    );
    assert!(calcifer.confirm(&id, true, false, false, false));
    for _ in 0..1200 {
        if !calcifer.is_running(&id) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    {
        let store = calcifer.store.lock().unwrap();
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
    let changes = calcifer.revert_preview(&id).unwrap();
    assert_eq!(changes.added, vec!["인사.txt".to_string()]);
    let msg = calcifer.revert(&id, None).await.unwrap();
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

/// 이 저장소에서 저장 기록·검토 요청을 실제로 읽는다(gh 로그인 필요). 이슈 111
#[tokio::test]
#[ignore]
async fn reads_this_repo_history_and_prs() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let s = calcifer_core::gitview::summary(&root);
    assert_eq!(s.state, calcifer_core::gitview::GitState::Ok);
    assert!(!s.commits.is_empty());
    println!(
        "갈래 {:?}, 기록 {}개, 바뀐 파일 {}개",
        s.branch,
        s.commits.len(),
        s.changed.len()
    );
    let p = calcifer_core::gitview::prs(&root).await;
    println!(
        "PR 상태 {:?}, {}개, 첫 줄 {:?}",
        p.state,
        p.items.len(),
        p.items.first().map(|x| (&x.title, &x.state))
    );
    assert_eq!(p.state, calcifer_core::gitview::PrState::Ok);
}
