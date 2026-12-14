//! 가짜 Claude Code 로 엔진 흐름을 끝까지 돌리는 시험(실계정 없이 CI 에서 돈다).
//! 가짜 CLI 는 요청 글에 "고쳐" 가 있으면 변경 계획(MORU_EDIT)을 돌려주고, 쓰기 단계(acceptEdits)에서만 파일을 만든다.
//! 이슈 104(승인 거절이면 파일이 안 바뀜)·105(다른 폴더의 두 대화가 동시에 돔).

#![cfg(unix)]

use moru_core::engine::ServiceId;
use moru_core::run::{Ask, Event, Moru, Sink, Status};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

struct Quiet;
impl Sink for Quiet {
    fn send(&self, _: Event) {}
}

/// 받은 "list" 알림 수를 센다(앱이 잠자기 막기·메뉴 막대를 맞추는 신호).
struct Lists(Arc<std::sync::atomic::AtomicUsize>);
impl Sink for Lists {
    fn send(&self, event: Event) {
        if event.kind == "list" {
            self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }
    }
}

const FAKE: &str = r#"#!/bin/sh
prompt=$(cat)
write=no
for a in "$@"; do [ "$a" = "acceptEdits" ] && write=yes; done
sleep 1
if [ "$write" = yes ]; then
  echo "가짜가 바꿈" > "바뀜.txt"
  text="바꿨어요"
else
  case "$prompt" in
    *버텨*)
      # SIGTERM 을 무시하는 자식(같은 묶음). 출력은 닫아 엔진이 끝을 기다리지 않게 한다
      (trap '' TERM; exec sleep 30) </dev/null >/dev/null 2>&1 &
      echo $! > "버팀.pid"
      # 우두머리는 계속 일하는 중(앱을 끝낼 때 SIGTERM 에 바로 끝남)
      sleep 5
      text='답이에요' ;;
    *고쳐*) text='MORU_EDIT\n바뀜.txt 를 새로 만들어요' ;;
    *) text='답이에요' ;;
  esac
fi
printf '{"type":"result","is_error":false,"result":"%s","usage":{"input_tokens":1,"output_tokens":1}}\n' "$text"
"#;

/// 가짜 claude 를 PATH 맨 앞에 한 번만 둔다(이 시험 파일 안의 시험들이 함께 쓴다).
fn fake_path() {
    static ONCE: OnceLock<()> = OnceLock::new();
    ONCE.get_or_init(|| {
        use std::os::unix::fs::PermissionsExt;
        // 남이 미리 만들 수 없는 곳(빌드 폴더의 시험용 칸)에, 이미 있으면 실패하는 새 이름으로 만든다(보안 리뷰 2회차)
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("fake-cli-{}-{nanos}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let exe = dir.join("claude");
        std::fs::write(&exe, FAKE).unwrap();
        std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
        let old = std::env::var_os("PATH").unwrap_or_default();
        let mut dirs = vec![dir];
        dirs.extend(std::env::split_paths(&old));
        // SAFETY: 시험 시작 때 한 번, 엔진이 실행 파일을 찾기 전에만 바꾼다
        unsafe { std::env::set_var("PATH", std::env::join_paths(dirs).unwrap()) };
    });
}

fn setup(name: &str, folders: &[&str]) -> (Arc<Moru>, PathBuf, Vec<PathBuf>) {
    setup_with(name, folders, Box::new(Quiet))
}

fn setup_with(
    name: &str,
    folders: &[&str],
    sink: Box<dyn Sink>,
) -> (Arc<Moru>, PathBuf, Vec<PathBuf>) {
    fake_path();
    let root = std::env::temp_dir().join(format!("moru-fake-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let base = root.join("data");
    std::fs::create_dir_all(&base).unwrap();
    let dirs: Vec<PathBuf> = folders
        .iter()
        .map(|f| {
            let d = root.join(f);
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join("메뉴.txt"), "아메리카노 3000원\n").unwrap();
            d
        })
        .collect();
    let moru = Arc::new(Moru::new(base, sink, tokio::runtime::Handle::current()));
    (moru, root, dirs)
}

fn ask(id: &str, text: &str) -> Ask {
    Ask {
        id: id.into(),
        text: text.into(),
        service: ServiceId::Claude,
        model: None,
        model_label: "기본 모델".into(),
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
    }
}

async fn until(limit: Duration, mut f: impl FnMut() -> bool) -> bool {
    let start = Instant::now();
    while start.elapsed() < limit {
        if f() {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    false
}

fn untouched(folder: &Path) {
    assert!(!folder.join("바뀜.txt").exists(), "파일이 생기면 안 돼요");
    assert_eq!(
        std::fs::read_to_string(folder.join("메뉴.txt")).unwrap(),
        "아메리카노 3000원\n"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn approval_declined_keeps_files() {
    let (moru, root, dirs) = setup("decline", &["가게"]);
    let folder = &dirs[0];
    let id = moru.create(folder).unwrap();
    moru.submit(ask(&id, "메뉴를 고쳐 줘"), None, None).unwrap();
    assert!(
        until(Duration::from_secs(20), || moru
            .live(&id)
            .is_some_and(|l| l.status == Status::Waiting))
        .await,
        "변경 계획 확인을 기다려야 해요"
    );
    untouched(folder);
    assert!(moru.confirm(&id, false));
    assert!(until(Duration::from_secs(20), || !moru.is_running(&id)).await);
    untouched(folder);
    let msgs = moru
        .store
        .lock()
        .unwrap()
        .get(&id)
        .unwrap()
        .messages
        .clone();
    assert!(
        msgs.iter()
            .any(|m| m.body.contains("파일을 바꾸지 않았어요")),
        "거절 안내가 남아야 해요"
    );
    // 목록 줄의 지난 시각(#118): 끝난 대화에는 마지막 활동 시각이 남아요
    let updated = moru.store.lock().unwrap().get(&id).unwrap().updated();
    assert!(
        updated > 1_700_000_000,
        "끝난 시각이 기록돼야 해요: {updated}"
    );
    std::fs::remove_dir_all(&root).ok();
}

#[tokio::test(flavor = "multi_thread")]
async fn approval_accepted_writes_files() {
    let lists = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let (moru, root, dirs) = setup_with("accept", &["가게"], Box::new(Lists(lists.clone())));
    let folder = &dirs[0];
    let id = moru.create(folder).unwrap();
    moru.submit(ask(&id, "메뉴를 고쳐 줘"), None, None).unwrap();
    assert!(
        until(Duration::from_secs(20), || moru
            .live(&id)
            .is_some_and(|l| l.status == Status::Waiting))
        .await
    );
    // 확인을 오래 기다려도 진행 시간은 '변경 시작'을 누른 때부터 센다(#108 시나리오에서 22분으로 보임)
    let asked = moru.live(&id).unwrap().started;
    tokio::time::sleep(Duration::from_millis(1100)).await;
    let before = lists.load(std::sync::atomic::Ordering::SeqCst);
    assert!(moru.confirm(&id, true));
    assert!(
        until(Duration::from_secs(10), || moru.live(&id).is_some_and(
            |l| l.status == Status::Running && l.started > asked
        ))
        .await,
        "승인하면 진행 시간이 처음부터 다시 세져야 해요"
    );
    // 승인 뒤 변경이 도는 동안 목록 알림이 와야 앱이 잠자기 막기를 다시 잡는다(코드 리뷰 2회차 #155)
    assert!(
        until(Duration::from_secs(5), || moru.waiting() == 0
            && moru.is_running(&id)
            && lists.load(std::sync::atomic::Ordering::SeqCst) > before)
        .await,
        "승인하면 변경이 끝나기 전에 목록을 다시 알려야 해요"
    );
    assert!(until(Duration::from_secs(60), || !moru.is_running(&id)).await);
    assert!(
        folder.join("바뀜.txt").exists(),
        "승인하면 쓰기 단계가 돌아요"
    );
    std::fs::remove_dir_all(&root).ok();
}

#[tokio::test(flavor = "multi_thread")]
async fn concurrent_runs_in_different_folders() {
    let (moru, root, dirs) = setup("concurrent", &["가게", "카페"]);
    let a = moru.create(&dirs[0]).unwrap();
    let b = moru.create(&dirs[1]).unwrap();
    let start = Instant::now();
    moru.submit(ask(&a, "안녕"), None, None).unwrap();
    moru.submit(ask(&b, "안녕"), None, None).unwrap();
    assert!(
        until(Duration::from_secs(5), || moru.is_running(&a)
            && moru.is_running(&b))
        .await,
        "두 대화가 함께 돌아야 해요"
    );
    assert!(
        until(Duration::from_secs(20), || !moru.is_running(&a)
            && !moru.is_running(&b))
        .await
    );
    // 가짜 CLI 가 한 번에 1초씩 자니, 차례로 돌았다면 2초를 넘는다
    assert!(
        start.elapsed() < Duration::from_millis(1900),
        "동시에 돌면 2초 안에 끝나요: {:?}",
        start.elapsed()
    );
    for id in [&a, &b] {
        let msgs = moru.store.lock().unwrap().get(id).unwrap().messages.clone();
        assert!(
            msgs.iter().any(|m| m.body == "답이에요"),
            "{id} 답이 남아야 해요"
        );
    }
    std::fs::remove_dir_all(&root).ok();
}

/// 앱을 끝낼 때(#155): 일하던 대화가 멈추고 답이 남지 않아요.
#[tokio::test(flavor = "multi_thread")]
async fn shutdown_stops_running_conversations() {
    let (moru, root, dirs) = setup("shutdown", &["가게"]);
    let a = moru.create(&dirs[0]).unwrap();
    moru.submit(ask(&a, "안녕"), None, None).unwrap();
    assert!(until(Duration::from_secs(5), || moru.running() == 1).await);
    // 가짜 CLI 가 뜰 틈
    tokio::time::sleep(Duration::from_millis(300)).await;
    let m = Arc::clone(&moru);
    let start = Instant::now();
    tokio::task::spawn_blocking(move || m.shutdown(Duration::from_secs(2)))
        .await
        .unwrap();
    assert_eq!(moru.running(), 0, "멈춘 뒤에는 일하는 대화가 없어요");
    assert!(
        start.elapsed() < Duration::from_millis(900),
        "가짜 CLI 가 1초 자기 전에 끝나요: {:?}",
        start.elapsed()
    );
    let msgs = moru.store.lock().unwrap().get(&a).unwrap().messages.clone();
    assert!(
        !msgs.iter().any(|m| m.body == "답이에요"),
        "멈춘 대화에는 답이 남지 않아요"
    );
    std::fs::remove_dir_all(&root).ok();
}

#[tokio::test(flavor = "multi_thread")]
async fn shutdown_kills_children_that_ignore_sigterm() {
    // 우두머리(가짜 CLI)는 SIGTERM 에 바로 끝나고 자식은 무시할 때도 묶음이 남지 않아야 한다(보안 리뷰 2회차 #155)
    let (moru, root, dirs) = setup("shutdown-child", &["가게"]);
    let a = moru.create(&dirs[0]).unwrap();
    moru.submit(ask(&a, "버텨 줘"), None, None).unwrap();
    let pid_file = dirs[0].join("버팀.pid");
    assert!(until(Duration::from_secs(5), || pid_file.exists()).await);
    tokio::time::sleep(Duration::from_millis(100)).await;
    let child: i32 = std::fs::read_to_string(&pid_file)
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    // 안전: 신호 0 은 살아 있는지만 본다
    let alive = || unsafe { libc::kill(child, 0) } == 0;
    assert!(alive(), "자식이 떠 있어야 해요");
    let m = Arc::clone(&moru);
    tokio::task::spawn_blocking(move || m.shutdown(Duration::from_secs(2)))
        .await
        .unwrap();
    assert!(
        until(Duration::from_secs(2), || !alive()).await,
        "SIGTERM 을 무시하는 자식도 끝나야 해요"
    );
    std::fs::remove_dir_all(&root).ok();
}
