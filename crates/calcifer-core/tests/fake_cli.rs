//! 가짜 Claude Code 로 엔진 흐름을 끝까지 돌리는 시험(실계정 없이 CI 에서 돈다).
//! 가짜 CLI 는 요청 글에 "고쳐" 가 있으면 변경 계획(CALCIFER_EDIT)을 돌려주고, 쓰기 단계(acceptEdits)에서만 파일을 만든다.
//! 이슈 104(승인 거절이면 파일이 안 바뀜)·105(다른 폴더의 두 대화가 동시에 돔).

#![cfg(unix)]

use calcifer_core::engine::ServiceId;
use calcifer_core::run::{Ask, Calcifer, Event, QUEUE_MAX, Sent, Sink, Status};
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
if [ "$1" = auth ] && [ "$2" = login ]; then
  echo "Opening browser to sign in"
  echo "https://claude.ai/oauth/authorize?code=true&state=x"
  for try in 1 2; do
    printf 'Paste code here if prompted > '
    read code
    [ "$code" = good ] && { echo "Login successful."; exit 0; }
    echo "Invalid code"
  done
  exit 1
fi
# 로그인 확인(#252): 더한 계정 폴더는 그 안에 logged 가 있을 때만 로그인돼 있다
if [ "$1" = auth ] && [ "$2" = status ]; then
  case "$CLAUDE_CONFIG_DIR" in */accounts/*) [ -f "$CLAUDE_CONFIG_DIR/logged" ] && exit 0; exit 1 ;; esac
  exit 0
fi
prompt=$(cat)
write=no
# 쓰는 단계: 도구 목록에 Edit 가 있다(명령을 연 단계는 acceptEdits 대신 dontAsk 라서 권한 모드로는 못 가린다)
for a in "$@"; do case "$a" in *Edit*) write=yes ;; esac; done
sleep 1
if [ "$write" = yes ]; then
  # 바꿀 때마다 한 줄씩 늘린다(앞선 시점 되돌리기 시험, 이슈 210)
  echo "가짜가 바꿈" >> "바뀜.txt"
  # 지우기 시험: AI 가 지시를 어기고 계획에 없던 파일을 지운다(계획의 파일은 Calcifer 가 지운다)
  case "$prompt" in *정리해*) rm -f "남길.txt" ;; esac
  text="바꿨어요"
  # 그림 안내 시험(이슈 249): 쓰는 단계가 받은 지시를 남긴다
  case "$prompt" in *그림시험*) printf '%s' "$prompt" > "받은지시.txt" ;; esac
  # 바깥 도구 시험(이슈 452): 쓰는 단계가 받은 인자와 지시를 남긴다
  case "$prompt" in *도구인자*) printf '%s\n' "$@" > "인자.txt"; printf '%s' "$prompt" > "받은지시.txt" ;; esac
  # 명령 시험(이슈 150): 받은 인자를 남기고, 허락 밖 명령 하나가 막혔다고 알린다
  case "$prompt" in *명령시험*)
    printf '%s\n' "$@" > "인자.txt"
    printf '{"type":"result","is_error":false,"result":"%s","usage":{"input_tokens":1,"output_tokens":1},"permission_denials":[{"tool_name":"Bash","tool_input":{"command":"curl x"}}]}\n' "$text"
    exit 0 ;;
  esac
else
  case "$prompt" in
    *버텨*)
      # SIGTERM 을 무시하는 자식(같은 묶음). 출력은 닫아 엔진이 끝을 기다리지 않게 한다
      (trap '' TERM; exec sleep 30) </dev/null >/dev/null 2>&1 &
      echo $! > "버팀.pid"
      # 우두머리는 계속 일하는 중(앱을 끝낼 때 SIGTERM 에 바로 끝남)
      sleep 5
      text='답이에요' ;;
    # 바깥 도구 시험(이슈 452): 계획에 연결한 도구로 할 일을 적는 경우와 적지 않는 경우
    *알리는도구인자*) [ -f "질문지시.txt" ] || printf '%s' "$prompt" > "질문지시.txt"; text='CALCIFER_EDIT\n안내문을 고치고 알릴게요\nCALCIFER_TOOLS\n- 공지 채널에 글 보내기\nCALCIFER_RUN\n- `npm test` — 확인' ;;
    *도구뿐인자*) text='CALCIFER_EDIT\nCALCIFER_TOOLS\n- 공지 채널에 글 보내기' ;;
    *말없는도구인자*) text='CALCIFER_EDIT\n안내문을 고칠게요' ;;
    # 정리해: 옛 이름(Moru) 표식도 끝까지 읽히는지 본다(#183)
    *정리해*) text='MORU_EDIT\n옛 파일을 지울게요\nMORU_DELETE\n- 옛.txt' ;;
    *명령시험*) text='CALCIFER_EDIT\n페이지를 만들어요\nCALCIFER_RUN\n- `npm test` — 잘 되는지 확인해요' ;;
    # 첫 읽기 단계(계획)의 지시만 남긴다. 뒤의 보안 검토도 읽기 단계라 덮어쓰지 않게
    *그림시험*) [ -f "계획지시.txt" ] || printf '%s' "$prompt" > "계획지시.txt"; text='CALCIFER_EDIT\n포스터를 images/ 에 그려요' ;;
    *고쳐*) text='CALCIFER_EDIT\n바뀜.txt 를 새로 만들어요' ;;
    # 연결 시험(이슈 422): 마지막 실행이 받은 인자를 남긴다
    *연결시험*) printf '%s\n' "$@" > "연결인자.txt"; text='답이에요' ;;
    # 계정 시험(#252): 받은 설정 폴더 환경 변수를 남긴다
    *계정시험*) printf '%s' "${CLAUDE_CONFIG_DIR:-없음}" > "계정폴더.txt"; text='답이에요' ;;
    # 대기열 시험(이슈 208): 폴더마다 처음 한 번만 답 없이 실패한다(뒤 요청의 앞 기록에도 이 글이 남아서)
    *실패해*)
      if [ ! -f 실패함 ]; then : > 실패함; echo "가짜 실패" >&2; exit 1; fi
      text='답이에요' ;;
    *) text='답이에요' ;;
  esac
fi
printf '{"type":"result","is_error":false,"result":"%s","usage":{"input_tokens":1,"output_tokens":1}}\n' "$text"
"#;

/// 가짜 Codex(이슈 441): 질문에는 계획을 내고, 쓰는 단계에서는 받은 인자를 남긴다.
const FAKE_CODEX: &str = r#"#!/bin/sh
case "$1" in --version) echo 'codex-cli 0.179.0'; exit 0 ;; exec) ;; *) exit 0 ;; esac
cat > /dev/null
text='CALCIFER_EDIT\n안내를 보내요'
case "$*" in *:workspace*|*workspace-write*) printf '%s\n' "$@" > 인자.txt; text='보냈어요' ;; esac
printf '%s\n' "{\"type\":\"item.completed\",\"item\":{\"id\":\"i\",\"type\":\"agent_message\",\"text\":\"$text\"}}"
echo '{"type":"turn.completed","usage":{"input_tokens":1,"output_tokens":1}}'
"#;

/// 가짜 Gemini CLI(#253). 실행 인자·환경·정책 파일을 폴더에 남기고, 승인 방식(--approval-mode)을 진짜처럼 따른다:
/// default(읽는 단계)에서는 쓰기를 시도해도 거절되고, auto_edit(쓰는 단계)에서만 파일을 바꾼다.
/// 진짜처럼 요청을 홈 폴더에 저장한다(이슈 495): 임시 홈을 받았을 때만. 시험하는 사람의 진짜 홈에는 쓰지 않는다
const FAKE_GEMINI: &str = r#"#!/bin/sh
[ "$1" = --version ] && { echo 0.64.0; exit; }
prompt=$(cat)
printf '%s' "$GEMINI_CLI_HOME" > gemini-홈.txt
[ -n "$GEMINI_CLI_HOME" ] && printf '%s' "$prompt" > "$TMPDIR/gemini-client-error.json" && printf '%s' "$TMPDIR" > gemini-임시.txt
[ -n "$GEMINI_CLI_HOME" ] && mkdir -p "$GEMINI_CLI_HOME/.gemini/tmp/f/chats" && printf '%s' "$prompt" > "$GEMINI_CLI_HOME/.gemini/tmp/f/chats/s.jsonl" && cp "$GEMINI_CLI_HOME/.gemini/tmp/f/chats/s.jsonl" gemini-기록.txt
mode=; policy=; prev=
for a in "$@"; do
  case "$prev" in --approval-mode) mode=$a ;; --policy) policy=$a ;; esac
  prev=$a
done
printf '%s\n' "$@" > "gemini-인자-$mode.txt"
printf '%s' "$GEMINI_CLI_TRUST_WORKSPACE" > gemini-믿음.txt
[ -n "$policy" ] && cp "$policy" "gemini-정책-$mode.txt"
echo '{"type":"init","session_id":"s1","model":"gemini-test"}'
if [ "$mode" = auto_edit ]; then
  echo "가짜가 바꿈" >> "바뀜.txt"
  echo '{"type":"tool_use","tool_name":"write_file","tool_id":"w1","parameters":{"file_path":"바뀜.txt","content":"x"}}'
  echo '{"type":"tool_result","tool_id":"w1","status":"success"}'
  text="바꿨어요"
else
  echo '{"type":"tool_use","tool_name":"write_file","tool_id":"w1","parameters":{"file_path":"메뉴.txt","content":"x"}}'
  echo '{"type":"tool_result","tool_id":"w1","status":"error","error":{"type":"policy_violation","message":"Tool execution denied by policy."}}'
  case "$prompt" in
    *고쳐*) text='CALCIFER_EDIT\n바뀜.txt 를 새로 만들어요' ;;
    *) text='답이에요' ;;
  esac
fi
printf '{"type":"message","role":"assistant","content":"%s","delta":true}\n' "$text"
echo '{"type":"result","status":"success","stats":{"input_tokens":3,"output_tokens":2}}'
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
        let gemini = dir.join("gemini");
        std::fs::write(&gemini, FAKE_GEMINI).unwrap();
        std::fs::set_permissions(&gemini, std::fs::Permissions::from_mode(0o755)).unwrap();
        let codex = dir.join("codex");
        std::fs::write(&codex, FAKE_CODEX).unwrap();
        std::fs::set_permissions(&codex, std::fs::Permissions::from_mode(0o755)).unwrap();
        let old = std::env::var_os("PATH").unwrap_or_default();
        let mut dirs = vec![dir];
        dirs.extend(std::env::split_paths(&old));
        // SAFETY: 시험 시작 때 한 번, 엔진이 실행 파일을 찾기 전에만 바꾼다
        unsafe { std::env::set_var("PATH", std::env::join_paths(dirs).unwrap()) };
    });
}

fn setup(name: &str, folders: &[&str]) -> (Arc<Calcifer>, PathBuf, Vec<PathBuf>) {
    setup_with(name, folders, Box::new(Quiet))
}

fn setup_with(
    name: &str,
    folders: &[&str],
    sink: Box<dyn Sink>,
) -> (Arc<Calcifer>, PathBuf, Vec<PathBuf>) {
    fake_path();
    let root = std::env::temp_dir().join(format!("calcifer-fake-{name}-{}", std::process::id()));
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
    let calcifer = Arc::new(Calcifer::new(base, sink, tokio::runtime::Handle::current()));
    (calcifer, root, dirs)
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
    let (calcifer, root, dirs) = setup("decline", &["가게"]);
    let folder = &dirs[0];
    let id = calcifer.create(folder).unwrap();
    calcifer
        .submit(ask(&id, "메뉴를 고쳐 줘"), None, None)
        .unwrap();
    assert!(
        until(Duration::from_secs(20), || calcifer
            .live(&id)
            .is_some_and(|l| l.status == Status::Waiting))
        .await,
        "변경 계획 확인을 기다려야 해요"
    );
    untouched(folder);
    assert!(calcifer.confirm(&id, false, false, false, false));
    assert!(until(Duration::from_secs(20), || !calcifer.is_running(&id)).await);
    untouched(folder);
    let msgs = calcifer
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
    let updated = calcifer.store.lock().unwrap().get(&id).unwrap().updated();
    assert!(
        updated > 1_700_000_000,
        "끝난 시각이 기록돼야 해요: {updated}"
    );
    std::fs::remove_dir_all(&root).ok();
}

/// 열어 둔 대화여도 다른 앱을 보는 동안 끝나면 '새 답'으로 남고, 대화를 누르면 풀린다(이슈 303)
#[tokio::test(flavor = "multi_thread")]
async fn answer_finished_while_away_stays_unread_until_opened() {
    let (calcifer, root, dirs) = setup("away", &["가게"]);
    let id = calcifer.create(&dirs[0]).unwrap();
    calcifer.set_open(Some(id.clone()));
    calcifer.set_watching(false);
    calcifer
        .submit(ask(&id, "메뉴를 고쳐 줘"), None, None)
        .unwrap();
    assert!(
        until(Duration::from_secs(20), || calcifer
            .live(&id)
            .is_some_and(|l| l.status == Status::Waiting))
        .await
    );
    assert!(calcifer.confirm(&id, false, false, false, false));
    let status = || {
        let st = calcifer.store.lock().unwrap();
        st.get(&id).unwrap().status().map(str::to_string)
    };
    assert!(
        until(Duration::from_secs(20), || status().as_deref()
            == Some("unread"))
        .await,
        "창이 뒤에 있을 때 끝난 답은 새 답으로 남아야 해요"
    );
    calcifer.set_watching(true);
    assert_eq!(
        status().as_deref(),
        Some("unread"),
        "창이 앞에 와도 그대로예요"
    );
    calcifer.set_open(Some(id.clone()));
    assert_eq!(status(), None, "대화를 누르면 풀려요");
    std::fs::remove_dir_all(&root).ok();
}

/// 도구 연결 도우미 대화(이슈 348): 붙인 이름과 연결 사실이 첫 요청 뒤에도 남는다
#[tokio::test(flavor = "multi_thread")]
async fn link_helper_keeps_its_title_and_facts() {
    let (calcifer, root, _) = setup("helper", &["가게"]);
    let (id, fresh) = calcifer
        .create_link_helper("github", "GitHub 연결 도우미", "연결 이름: GitHub")
        .unwrap();
    assert!(fresh);
    // 같은 연결을 다시 누르면 새로 만들지 않고 있던 대화를 돌려준다
    // (아직 아무 요청도 가지 않은 빈 대화라 둘째 값은 참: 화면이 첫 요청을 보낸다)
    assert_eq!(
        calcifer.create_link_helper("github", "다른 제목", "다른 사실"),
        Ok((id.clone(), true))
    );
    let mut first = ask(&id, "GitHub 연결을 도와줘");
    first.readonly = true;
    calcifer.submit(first, None, None).unwrap();
    assert!(until(Duration::from_secs(20), || !calcifer.is_running(&id)).await);
    let st = calcifer.store.lock().unwrap();
    let s = st.get(&id).unwrap();
    assert_eq!(s.title, "GitHub 연결 도우미");
    assert_eq!(
        s.link_helper(),
        Some(("github".into(), "연결 이름: GitHub".into()))
    );
    assert!(
        std::path::Path::new(&s.folder).starts_with(&calcifer.base),
        "도우미 대화는 앱 자료 폴더 안에서만 돌아요"
    );
    drop(st);
    // 요청이 오간 뒤에는 하던 대화로 돌아가기만 한다
    assert_eq!(
        calcifer.create_link_helper("github", "다른 제목", "다른 사실"),
        Ok((id.clone(), false))
    );
    std::fs::remove_dir_all(&root).ok();
}

#[tokio::test(flavor = "multi_thread")]
async fn approval_accepted_writes_files() {
    let lists = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let (calcifer, root, dirs) = setup_with("accept", &["가게"], Box::new(Lists(lists.clone())));
    let folder = &dirs[0];
    let id = calcifer.create(folder).unwrap();
    calcifer
        .submit(ask(&id, "메뉴를 고쳐 줘"), None, None)
        .unwrap();
    assert!(
        until(Duration::from_secs(20), || calcifer
            .live(&id)
            .is_some_and(|l| l.status == Status::Waiting))
        .await
    );
    // 확인을 오래 기다려도 진행 시간은 '변경 시작'을 누른 때부터 센다(#108 시나리오에서 22분으로 보임)
    let asked = calcifer.live(&id).unwrap().started;
    tokio::time::sleep(Duration::from_millis(1100)).await;
    let before = lists.load(std::sync::atomic::Ordering::SeqCst);
    assert!(calcifer.confirm(&id, true, false, false, false));
    assert!(
        until(Duration::from_secs(10), || calcifer.live(&id).is_some_and(
            |l| l.status == Status::Running && l.started > asked
        ))
        .await,
        "승인하면 진행 시간이 처음부터 다시 세져야 해요"
    );
    // 승인 뒤 변경이 도는 동안 목록 알림이 와야 앱이 잠자기 막기를 다시 잡는다(코드 리뷰 2회차 #155)
    assert!(
        until(Duration::from_secs(5), || calcifer.waiting() == 0
            && calcifer.is_running(&id)
            && lists.load(std::sync::atomic::Ordering::SeqCst) > before)
        .await,
        "승인하면 변경이 끝나기 전에 목록을 다시 알려야 해요"
    );
    assert!(until(Duration::from_secs(60), || !calcifer.is_running(&id)).await);
    assert!(
        folder.join("바뀜.txt").exists(),
        "승인하면 쓰기 단계가 돌아요"
    );
    std::fs::remove_dir_all(&root).ok();
}

/// 그림 안내(이슈 249): 계획과 쓰는 단계 모두 고른 AI 에 맞는 그림 안내를 받는다(가짜는 Claude Code)
#[tokio::test(flavor = "multi_thread")]
async fn image_guide_reaches_plan_and_write_stages() {
    let (calcifer, root, dirs) = setup("image", &["포스터"]);
    let folder = &dirs[0];
    let id = calcifer.create(folder).unwrap();
    calcifer
        .submit(ask(&id, "그림시험 가게 포스터를 그려 줘"), None, None)
        .unwrap();
    assert!(
        until(Duration::from_secs(20), || calcifer
            .live(&id)
            .is_some_and(|l| l.status == Status::Waiting))
        .await
    );
    assert!(calcifer.confirm(&id, true, false, false, false));
    assert!(until(Duration::from_secs(60), || !calcifer.is_running(&id)).await);
    // 계획(승인 전)은 만들 그림을 적게만 하고 그리지 않는다. 쓰는 단계에서 SVG 로 그리게 한다
    let plan = std::fs::read_to_string(folder.join("계획지시.txt")).unwrap_or_default();
    assert!(plan.contains("[그림]") && plan.contains("images/") && plan.contains("그리지 마세요"));
    let write = std::fs::read_to_string(folder.join("받은지시.txt")).unwrap_or_default();
    assert!(
        write.contains("[그림]") && write.contains("SVG") && write.contains("images/"),
        "쓰는 단계에 그림 안내가 없어요"
    );
    for got in [&plan, &write] {
        assert!(
            !got.contains("image_gen"),
            "Claude Code 에 Codex 도구를 말하지 않아요"
        );
    }
    std::fs::remove_dir_all(&root).ok();
}

#[tokio::test(flavor = "multi_thread")]
async fn concurrent_runs_in_different_folders() {
    let (calcifer, root, dirs) = setup("concurrent", &["가게", "카페"]);
    let a = calcifer.create(&dirs[0]).unwrap();
    let b = calcifer.create(&dirs[1]).unwrap();
    calcifer.submit(ask(&a, "안녕"), None, None).unwrap();
    calcifer.submit(ask(&b, "안녕"), None, None).unwrap();
    // 차례로 돈다면 늦게 온 쪽은 곧바로 '폴더 차례 기다림'(Queued)이 된다. 둘 다 '일하는 중'이고
    // 잠시 뒤에도 그대로면 함께 도는 것이다. 걸린 시간으로 재면 CI 의 느린 2코어 기계에서 흔들렸다(#217)
    let running = |id: &str| {
        calcifer
            .live(id)
            .is_some_and(|l| l.status == calcifer_core::run::Status::Running)
    };
    assert!(
        until(Duration::from_secs(5), || running(&a) && running(&b)).await,
        "두 대화가 함께 돌아야 해요"
    );
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(
        running(&a) && running(&b),
        "다른 폴더 대화는 서로 기다리지 않아요: {:?} / {:?}",
        calcifer.live(&a).map(|l| l.status),
        calcifer.live(&b).map(|l| l.status)
    );
    assert!(
        until(Duration::from_secs(20), || !calcifer.is_running(&a)
            && !calcifer.is_running(&b))
        .await
    );
    std::fs::remove_dir_all(&root).ok();
}

/// 앱을 끝낼 때(#155): 일하던 대화가 멈추고 답이 남지 않아요.
#[tokio::test(flavor = "multi_thread")]
async fn shutdown_stops_running_conversations() {
    let (calcifer, root, dirs) = setup("shutdown", &["가게"]);
    let a = calcifer.create(&dirs[0]).unwrap();
    calcifer.submit(ask(&a, "안녕"), None, None).unwrap();
    assert!(until(Duration::from_secs(5), || calcifer.running() == 1).await);
    // 가짜 CLI 가 뜰 틈
    tokio::time::sleep(Duration::from_millis(300)).await;
    let m = Arc::clone(&calcifer);
    let start = Instant::now();
    tokio::task::spawn_blocking(move || m.shutdown(Duration::from_secs(2)))
        .await
        .unwrap();
    assert_eq!(calcifer.running(), 0, "멈춘 뒤에는 일하는 대화가 없어요");
    assert!(
        start.elapsed() < Duration::from_millis(900),
        "가짜 CLI 가 1초 자기 전에 끝나요: {:?}",
        start.elapsed()
    );
    let msgs = calcifer
        .store
        .lock()
        .unwrap()
        .get(&a)
        .unwrap()
        .messages
        .clone();
    assert!(
        !msgs.iter().any(|m| m.body == "답이에요"),
        "멈춘 대화에는 답이 남지 않아요"
    );
    std::fs::remove_dir_all(&root).ok();
}

#[tokio::test(flavor = "multi_thread")]
async fn shutdown_kills_children_that_ignore_sigterm() {
    // 우두머리(가짜 CLI)는 SIGTERM 에 바로 끝나고 자식은 무시할 때도 묶음이 남지 않아야 한다(보안 리뷰 2회차 #155)
    let (calcifer, root, dirs) = setup("shutdown-child", &["가게"]);
    let a = calcifer.create(&dirs[0]).unwrap();
    calcifer.submit(ask(&a, "버텨 줘"), None, None).unwrap();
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
    let m = Arc::clone(&calcifer);
    tokio::task::spawn_blocking(move || m.shutdown(Duration::from_secs(2)))
        .await
        .unwrap();
    assert!(
        until(Duration::from_secs(2), || !alive()).await,
        "SIGTERM 을 무시하는 자식도 끝나야 해요"
    );
    std::fs::remove_dir_all(&root).ok();
}
#[tokio::test(flavor = "multi_thread")]
async fn resend_keeps_earlier_version_and_switches_back() {
    // 다시 보내면 앞 판(요청과 답)은 이전 판으로 남고, ‹ 1/2 › 로 다시 볼 수 있다(#129)
    let (calcifer, root, dirs) = setup("resend", &["가게"]);
    let id = calcifer.create(&dirs[0]).unwrap();
    calcifer.submit(ask(&id, "안녕"), None, None).unwrap();
    assert!(until(Duration::from_secs(20), || !calcifer.is_running(&id)).await);
    let first = calcifer
        .store
        .lock()
        .unwrap()
        .get(&id)
        .unwrap()
        .messages
        .clone();
    assert!(first.len() >= 2, "요청과 답이 있어요");
    let mut again = ask(&id, "반가워");
    // 자리 글이 다르면 거절한다(판을 바꾼 뒤 낡은 자리로 보내지 않게)
    again.rewind = Some(calcifer_core::run::Rewind {
        index: 0,
        body: Some("다른 글".into()),
    });
    assert!(calcifer.submit(again.clone(), None, None).is_err());
    assert!(!calcifer.is_running(&id), "거절하면 자리를 비워요");
    again.rewind = Some(calcifer_core::run::Rewind {
        index: 0,
        body: Some(first[0].body.clone()),
    });
    calcifer.submit(again, None, None).unwrap();
    assert!(until(Duration::from_secs(20), || !calcifer.is_running(&id)).await);
    let now = calcifer
        .store
        .lock()
        .unwrap()
        .get(&id)
        .unwrap()
        .messages
        .clone();
    assert_eq!(now[0].body, "반가워");
    assert_eq!(now[0].versions.len(), 1, "앞 판 하나가 남아요");
    assert_eq!(now[0].at, 1);
    assert_eq!(now[0].versions[0].mine.body, "안녕");
    assert_eq!(now[0].versions[0].after, first[1..].to_vec());
    // 앞 판으로 바꾸면 옛 요청과 옛 답이 보이고, 새 판은 이전 판으로 간다
    calcifer.switch_version(&id, 0, 0).unwrap();
    let back = calcifer
        .store
        .lock()
        .unwrap()
        .get(&id)
        .unwrap()
        .messages
        .clone();
    assert_eq!(back[0].body, "안녕");
    assert_eq!(back[1..], first[1..]);
    assert_eq!((back[0].at, back[0].versions.len()), (0, 1));
    assert_eq!(back[0].versions[0].mine.body, "반가워");
    // 없는 판·요청이 아닌 자리는 거절하고 기록은 그대로
    assert!(calcifer.switch_version(&id, 0, 5).is_err());
    assert!(calcifer.switch_version(&id, 1, 0).is_err());
    assert_eq!(
        calcifer.store.lock().unwrap().get(&id).unwrap().messages,
        back
    );
    std::fs::remove_dir_all(&root).ok();
}

/// 계획에 적은 파일도 따로 허락해야 지울 수 있고, 계획에 없던 파일은 지워도 되살린다(이슈 140)
async fn tidy(name: &str, allow: bool) -> (PathBuf, PathBuf, Vec<String>) {
    let (calcifer, root, dirs) = setup(name, &["가게"]);
    let folder = dirs[0].clone();
    std::fs::write(folder.join("옛.txt"), "옛").unwrap();
    std::fs::write(folder.join("남길.txt"), "남김").unwrap();
    let id = calcifer.create(&folder).unwrap();
    calcifer
        .submit(ask(&id, "옛 파일을 정리해 줘"), None, None)
        .unwrap();
    assert!(
        until(Duration::from_secs(20), || calcifer
            .live(&id)
            .is_some_and(|l| l.status == Status::Waiting))
        .await
    );
    assert!(calcifer.confirm(&id, true, allow, false, false));
    assert!(until(Duration::from_secs(60), || !calcifer.is_running(&id)).await);
    let notes = calcifer
        .store
        .lock()
        .unwrap()
        .get(&id)
        .unwrap()
        .messages
        .iter()
        .map(|m| m.body.clone())
        .collect();
    (root, folder, notes)
}

#[tokio::test(flavor = "multi_thread")]
async fn deleting_needs_its_own_approval() {
    let (root, folder, notes) = tidy("del-no", false).await;
    assert!(
        folder.join("옛.txt").exists() && folder.join("남길.txt").exists(),
        "지우기를 허락하지 않으면 되살려요"
    );
    assert!(
        notes
            .iter()
            .any(|n| n.contains("지우지 않기로 한 파일 1개를 되살렸어요"))
    );
    std::fs::remove_dir_all(&root).ok();

    let (root, folder, notes) = tidy("del-yes", true).await;
    assert!(!folder.join("옛.txt").exists(), "허락한 파일은 지워져요");
    assert!(
        folder.join("남길.txt").exists(),
        "계획에 없던 파일은 되살려요"
    );
    assert!(
        notes
            .iter()
            .any(|n| n.contains("지우지 않기로 한 파일 1개를 되살렸어요.\n- 남길.txt"))
    );
    assert!(
        notes
            .iter()
            .any(|n| n.contains("지워도 된다고 한 파일 1개를 지웠어요")),
        "허락한 파일은 Calcifer 가 지워요"
    );
    std::fs::remove_dir_all(&root).ok();
}

/// 읽기만 폴더에서는 바꾸자는 답이 와도 확인을 묻지 않고 까닭만 알린다(이슈 140)
#[tokio::test(flavor = "multi_thread")]
async fn locked_folder_never_asks_to_change() {
    let (calcifer, root, dirs) = setup("locked", &["가게"]);
    let folder = &dirs[0];
    let id = calcifer.create(folder).unwrap();
    let mut a = ask(&id, "메뉴를 고쳐 줘");
    a.readonly = true;
    a.locked = true;
    calcifer.submit(a, None, None).unwrap();
    assert!(until(Duration::from_secs(20), || !calcifer.is_running(&id)).await);
    let last = calcifer
        .store
        .lock()
        .unwrap()
        .get(&id)
        .unwrap()
        .messages
        .last()
        .unwrap()
        .body
        .clone();
    assert_eq!(last, calcifer_core::run::locked_note());
    untouched(folder);
    std::fs::remove_dir_all(&root).ok();
}

/// 믿고 맡기기면 확인을 묻지 않고 바로 바꾸고, 지울 파일이 있으면 그때는 묻는다(이슈 149)
#[tokio::test(flavor = "multi_thread")]
async fn trust_mode_skips_the_question_unless_deleting() {
    let (calcifer, root, dirs) = setup("trust", &["가게"]);
    let folder = &dirs[0];
    let id = calcifer.create(folder).unwrap();
    let mut a = ask(&id, "메뉴를 고쳐 줘");
    a.trust = true;
    calcifer.submit(a, None, None).unwrap();
    assert!(until(Duration::from_secs(60), || !calcifer.is_running(&id)).await);
    assert!(folder.join("바뀜.txt").exists(), "묻지 않고 바꿨어요");
    let notes: Vec<String> = calcifer
        .store
        .lock()
        .unwrap()
        .get(&id)
        .unwrap()
        .messages
        .iter()
        .map(|m| m.body.clone())
        .collect();
    assert!(notes.iter().any(|n| n == calcifer_core::run::trust_note()));

    std::fs::write(folder.join("옛.txt"), "옛").unwrap();
    let mut a = ask(&id, "옛 파일을 정리해 줘");
    a.trust = true;
    calcifer.submit(a, None, None).unwrap();
    assert!(
        until(Duration::from_secs(20), || calcifer
            .live(&id)
            .is_some_and(|l| l.status == Status::Waiting))
        .await,
        "지울 파일이 있으면 물어요"
    );
    assert!(calcifer.confirm(&id, false, false, false, false));
    assert!(until(Duration::from_secs(20), || !calcifer.is_running(&id)).await);

    // 이슈 150: 돌릴 명령이 있어도 믿고 맡기기는 묻는다(명령 실행 동의는 따로)
    let mut a = ask(&id, "명령시험 페이지 만들어 줘");
    a.trust = true;
    calcifer.submit(a, None, None).unwrap();
    assert!(
        until(Duration::from_secs(20), || calcifer
            .live(&id)
            .is_some_and(|l| l.status == Status::Waiting))
        .await,
        "명령이 있으면 물어요"
    );
    assert!(calcifer.confirm(&id, false, false, false, false));
    assert!(until(Duration::from_secs(20), || !calcifer.is_running(&id)).await);
    std::fs::remove_dir_all(&root).ok();
}

/// 이슈 452: '확인한 뒤에만' 도구는 계획에 적고 그것까지 허락받은 때(꼼꼼히면 계획을 확인받은 때)만 쓰는 단계에 간다.
#[tokio::test(flavor = "multi_thread")]
async fn claude_uses_asking_tools_only_when_the_user_allowed_them() {
    let (calcifer, root, dirs) = setup("claude-tools", &["가게"]);
    let dir = &dirs[0];
    // (요청, 믿고 맡기기, 카드의 답 — None 이면 묻지 않아야 한다, 쓰기 연결을 받아야 하는지)
    for (text, trust, tools, write) in [
        ("말없는도구인자", true, None, false),
        ("알리는도구인자", true, Some(true), true),
        ("알리는도구인자", true, Some(false), false),
        ("말없는도구인자", false, Some(true), true),
        // 휴대폰의 '시작'과 카드의 '파일만 바꾸고 시작'(목록이 없는 계획)
        ("말없는도구인자", false, Some(false), false),
        ("알리는도구인자", false, Some(false), false),
    ] {
        let case = format!("{text} trust={trust} tools={tools:?}");
        for f in ["인자.txt", "받은지시.txt", "질문지시.txt"] {
            std::fs::remove_file(dir.join(f)).ok();
        }
        let id = calcifer.create(dir).unwrap();
        let mut a = ask(&id, text);
        a.trust = trust;
        a.read_links.args = vec!["읽기연결".into()];
        a.write_links.args = vec!["쓰기연결".into()];
        a.write_links.asks = vec!["메신저: send_message".into()];
        calcifer.submit(a, None, None).unwrap();
        if let Some(tools) = tools {
            assert!(
                until(Duration::from_secs(20), || calcifer
                    .live(&id)
                    .is_some_and(|l| l.status == Status::Waiting))
                .await,
                "{case}: 물어야 해요"
            );
            // 명령까지 허락해도 도구로 할 일이 있으면 명령은 열지 않는다(명령을 열면 연결이 통째로 빠진다)
            assert!(calcifer.confirm(&id, true, false, true, tools));
        }
        assert!(
            until(Duration::from_secs(60), || !calcifer.is_running(&id)).await,
            "{case}: 묻지 않고 끝나야 해요"
        );
        let got = std::fs::read_to_string(dir.join("인자.txt")).expect("쓰는 단계가 돌았어요");
        assert_eq!(got.contains("쓰기연결"), write, "{case}: {got}");
        assert_eq!(got.contains("읽기연결"), !write, "{case}: {got}");
        assert!(!got.contains("npm test"), "{case}: {got}");
        if text.starts_with("알리는") {
            let asked = std::fs::read_to_string(dir.join("질문지시.txt")).unwrap();
            assert!(asked.contains("메신저: send_message") && asked.contains("CALCIFER_TOOLS"));
            let told = std::fs::read_to_string(dir.join("받은지시.txt")).unwrap();
            assert!(told.contains("공지 채널에 글 보내기"), "{case}");
            assert_eq!(told.contains("허락하지 않았어요"), !write, "{case}");
            let notes: String = calcifer
                .store
                .lock()
                .unwrap()
                .get(&id)
                .unwrap()
                .messages
                .iter()
                .map(|m| m.body.clone() + "\n")
                .collect();
            assert_eq!(
                notes.contains("할 일 1개를 해도 된다고 했어요"),
                write,
                "{case}"
            );
            assert_eq!(notes.contains("할 일 1개는 하지 않아요"), !write, "{case}");
        } else {
            let told = std::fs::read_to_string(dir.join("받은지시.txt")).unwrap();
            assert_eq!(
                told.contains("이번 변경에서 쓸 수 없어요"),
                !write,
                "{case}"
            );
        }
    }
    std::fs::remove_dir_all(&root).ok();
}

/// 이슈 441: 믿고 맡기기로 계획 확인 없이 시작한 Codex 단계는 질문 단계의 연결만, 확인받은 단계는 쓰기 연결을 받는다.
#[tokio::test(flavor = "multi_thread")]
async fn codex_gets_write_links_only_after_the_question() {
    let (calcifer, root, dirs) = setup("codex-links", &["가게"]);
    let id = calcifer.create(&dirs[0]).unwrap();
    let file = dirs[0].join("인자.txt");
    for trust in [true, false] {
        std::fs::remove_file(&file).ok();
        let mut a = ask(&id, "안내 보내 줘");
        a.service = ServiceId::Codex;
        a.model = None;
        a.trust = trust;
        a.read_links.args = vec!["읽기연결".into()];
        a.write_links.args = vec!["쓰기연결".into()];
        calcifer.submit(a, None, None).unwrap();
        if !trust {
            assert!(
                until(Duration::from_secs(20), || calcifer
                    .live(&id)
                    .is_some_and(|l| l.status == Status::Waiting))
                .await
            );
            assert!(calcifer.confirm(&id, true, false, false, true));
        }
        assert!(until(Duration::from_secs(60), || !calcifer.is_running(&id)).await);
        let got = std::fs::read_to_string(&file).expect("쓰는 단계가 돌았어요");
        assert_eq!(got.contains("읽기연결"), trust, "{got}");
        assert_eq!(got.contains("쓰기연결"), !trust, "{got}");
    }
    std::fs::remove_dir_all(&root).ok();
}

/// 이슈 303: 붙일 쓰기 연결이 없는데 계획에 연결 도구로 할 일이 있으면, 그 일은 빼고 알리되 명령은 건너뛰지 않는다
#[tokio::test(flavor = "multi_thread")]
async fn a_plan_with_tools_but_no_links_still_runs_commands() {
    let (calcifer, root, dirs) = setup("no-links", &["가게"]);
    let id = calcifer.create(&dirs[0]).unwrap();
    calcifer
        .submit(ask(&id, "알리는도구인자"), None, None)
        .unwrap();
    assert!(
        until(Duration::from_secs(20), || calcifer
            .live(&id)
            .is_some_and(|l| l.status == Status::Waiting))
        .await
    );
    assert!(calcifer.confirm(&id, true, false, true, false));
    assert!(until(Duration::from_secs(60), || !calcifer.is_running(&id)).await);
    let got = std::fs::read_to_string(dirs[0].join("인자.txt")).expect("쓰는 단계가 돌았어요");
    assert!(got.contains("npm test"), "{got}");
    let told = std::fs::read_to_string(dirs[0].join("받은지시.txt")).unwrap();
    assert!(told.contains("쓸 수 있는 연결이 없어요"), "{told}");
    let said: String = {
        let st = calcifer.store.lock().unwrap();
        let s = st.get(&id).unwrap();
        s.messages.iter().map(|m| m.body.clone() + "\n").collect()
    };
    assert!(
        said.contains("연결한 도구로 할 일 1개는 하지 않아요"),
        "{said}"
    );
    // 확인받는 계획에는 할 수 없는 일이 남지 않는다
    let plan = {
        let st = calcifer.store.lock().unwrap();
        let s = st.get(&id).unwrap();
        s.messages
            .iter()
            .find(|m| m.title == calcifer_core::run::PLAN)
            .map(|m| m.body.clone())
            .unwrap()
    };
    assert!(!plan.contains("CALCIFER_TOOLS"), "{plan}");

    // 할 일이 연결 도구뿐이면(이슈 303 리뷰) 믿고 맡기기여도 빈 계획으로 구현 단계를 돌리지 않는다
    std::fs::remove_file(dirs[0].join("인자.txt")).unwrap();
    let id = calcifer.create(&dirs[0]).unwrap();
    let mut only = ask(&id, "도구뿐인자");
    only.trust = true;
    calcifer.submit(only, None, None).unwrap();
    assert!(until(Duration::from_secs(20), || !calcifer.is_running(&id)).await);
    {
        let st = calcifer.store.lock().unwrap();
        let said = &st.get(&id).unwrap().messages;
        assert!(said.iter().all(|m| m.title != calcifer_core::run::PLAN));
        assert!(said.last().unwrap().body.contains("1개는 하지 않아요"));
    }
    assert!(
        !dirs[0].join("인자.txt").exists(),
        "쓰는 단계가 돌지 않아요"
    );
    std::fs::remove_dir_all(&root).ok();
}

/// 이슈 426: 요청을 처리하다 패닉이 나도 자리와 폴더 잠금이 풀리고, 실패로 남고, 바뀐 파일은 되돌릴 수 있다
#[tokio::test(flavor = "multi_thread")]
async fn a_panic_midway_frees_the_chat_and_the_folder() {
    let (calcifer, root, dirs) = setup("panic", &["가게"]);
    let mut calcifer = Arc::into_inner(calcifer).unwrap();
    calcifer.take_notes = |a| {
        assert!(!a.contains("답이에요"), "시험: 묻는 단계에서 패닉");
        (a.to_string(), vec![])
    };
    let calcifer = Arc::new(calcifer);
    let failed = |id: &str| {
        let st = calcifer.store.lock().unwrap();
        let s = st.get(id).unwrap();
        assert_eq!(calcifer.status_of(s), Status::Failed);
        s.messages
            .iter()
            .map(|m| m.title.clone())
            .collect::<Vec<_>>()
    };

    // 묻는 단계에서: 맡겨 둔 다음 요청은 저절로 나가지 않는다
    let id = calcifer.create(&dirs[0]).unwrap();
    calcifer.submit(ask(&id, "질문"), None, None).unwrap();
    assert_eq!(
        calcifer.send_or_queue(ask(&id, "고쳐 줘"), None, None),
        Ok(Sent::Queued)
    );
    assert!(until(Duration::from_secs(20), || !calcifer.is_running(&id)).await);
    assert!(
        until(Duration::from_secs(5), || {
            let st = calcifer.store.lock().unwrap();
            calcifer.status_of(st.get(&id).unwrap()) == Status::Failed
        })
        .await
    );
    let titles = failed(&id);
    assert!(titles.iter().any(|t| t == calcifer_core::run::FAILED));
    assert!(!dirs[0].join("바뀜.txt").exists());

    // 바꾼 뒤 폴더 잠금을 쥔 채: 다른 대화가 같은 폴더를 바꿀 수 있고, 되돌리기도 된다
    let id = calcifer.create(&dirs[0]).unwrap();
    let mut a = ask(&id, "고쳐 줘");
    a.trust = true;
    calcifer
        .submit(a, None, Some(Arc::new(|_| panic!("시험: 바꾼 뒤 패닉"))))
        .unwrap();
    assert!(until(Duration::from_secs(60), || !calcifer.is_running(&id)).await);
    assert!(
        until(Duration::from_secs(5), || {
            let st = calcifer.store.lock().unwrap();
            calcifer.status_of(st.get(&id).unwrap()) == Status::Failed
        })
        .await
    );
    assert!(failed(&id).iter().any(|t| t == calcifer_core::run::SUMMARY));
    assert!(dirs[0].join("바뀜.txt").exists());
    calcifer.revert(&id, None).await.unwrap();
    assert!(!dirs[0].join("바뀜.txt").exists());
    let other = calcifer.create(&dirs[0]).unwrap();
    let mut a = ask(&other, "고쳐 줘");
    a.trust = true;
    calcifer.submit(a, None, None).unwrap();
    assert!(until(Duration::from_secs(60), || !calcifer.is_running(&other)).await);
    assert!(dirs[0].join("바뀜.txt").exists(), "폴더 잠금이 풀렸어요");
    std::fs::remove_dir_all(&root).ok();
}

/// 이슈 124: 로그인 명령의 주소·코드 질문을 화면에 알리고, 붙여 넣은 코드를 넘겨 성공을 받는다(실계정 없이 가짜 claude).
#[tokio::test(flavor = "multi_thread")]
async fn login_reports_url_asks_again_on_wrong_code_and_succeeds() {
    use calcifer_core::install::{LoginCtl, LoginEvent, login};
    fake_path();
    let seen = Arc::new(std::sync::Mutex::new(Vec::<LoginEvent>::new()));
    let (tx, rx) = tokio::sync::mpsc::channel(4);
    let s2 = seen.clone();
    let tx2 = tx.clone();
    let ok = login(ServiceId::Claude, None, rx, move |e| {
        // 처음에는 틀린 코드를 넣고, 다시 물으면 맞는 코드를 넣는다
        if let LoginEvent::NeedCode { again } = e {
            let code = if again { "good" } else { "wrong" };
            let _ = tx2.try_send(LoginCtl::Code(code.into()));
        }
        s2.lock().unwrap().push(e.clone());
    })
    .await;
    drop(tx);
    let seen = seen.lock().unwrap().clone();
    assert!(ok, "{seen:?}");
    assert!(
        seen.iter()
            .any(|e| matches!(e, LoginEvent::Url { url } if url.starts_with("https://claude.ai/")))
    );
    assert!(seen.contains(&LoginEvent::NeedCode { again: false }));
    assert!(
        seen.contains(&LoginEvent::NeedCode { again: true }),
        "틀린 코드면 다시 물어요"
    );
    assert!(matches!(
        seen.last(),
        Some(LoginEvent::Done { ok: true, .. })
    ));
}

#[tokio::test(flavor = "multi_thread")]
async fn login_can_be_cancelled() {
    use calcifer_core::install::{LoginCtl, LoginEvent, login};
    fake_path();
    let (tx, rx) = tokio::sync::mpsc::channel(4);
    let tx2 = tx.clone();
    let ok = login(ServiceId::Claude, None, rx, move |e| {
        if matches!(e, LoginEvent::NeedCode { .. }) {
            let _ = tx2.try_send(LoginCtl::Cancel);
        }
    })
    .await;
    drop(tx);
    assert!(!ok);
}

/// 계획에 적은 명령은 따로 허락해야 만들기 단계에서 열리고, 허락 밖 명령이 막히면 실패 대신 알린다(이슈 150)
#[tokio::test(flavor = "multi_thread")]
async fn commands_need_their_own_approval() {
    for allow in [true, false] {
        let (calcifer, root, dirs) = setup(if allow { "run-yes" } else { "run-no" }, &["가게"]);
        let folder = dirs[0].clone();
        let id = calcifer.create(&folder).unwrap();
        calcifer
            .submit(ask(&id, "명령시험 페이지 만들어 줘"), None, None)
            .unwrap();
        assert!(
            until(Duration::from_secs(20), || calcifer
                .live(&id)
                .is_some_and(|l| l.status == Status::Waiting))
            .await
        );
        assert!(calcifer.confirm(&id, true, false, allow, false));
        assert!(until(Duration::from_secs(60), || !calcifer.is_running(&id)).await);
        let notes: Vec<String> = calcifer
            .store
            .lock()
            .unwrap()
            .get(&id)
            .unwrap()
            .messages
            .iter()
            .map(|m| m.body.clone())
            .collect();
        let args = std::fs::read_to_string(folder.join("인자.txt")).unwrap_or_default();
        if allow {
            assert!(
                args.contains("Bash(npm test)"),
                "허락한 명령만 열려요: {args}"
            );
            assert!(
                notes
                    .iter()
                    .any(|n| n.contains("명령 1개를 실행해도 된다고 했어요"))
            );
            assert!(
                args.contains("dontAsk") && args.contains("--restricted"),
                "명령을 연 단계는 rm·mv 자동 허락 없이, 사용자 설정 없이: {args}"
            );
            assert_eq!(
                notes
                    .iter()
                    .filter(|n| n.contains("허용하지 않은 명령은 막았어요: 'curl x'"))
                    .count(),
                1,
                "막힌 명령을 한 번 알려요: {notes:?}"
            );
            assert!(
                !notes.iter().any(|n| n.contains("일부 변경이 거부됐어요")),
                "명령이 막혀도 실패로 끝내지 않아요"
            );
        } else {
            assert!(!args.contains("Bash"), "허락하지 않으면 명령을 열지 않아요");
            assert!(
                notes
                    .iter()
                    .any(|n| n.contains("명령 1개는 실행하지 않기로 했어요"))
            );
        }
        std::fs::remove_dir_all(&root).ok();
    }
}

fn answers(calcifer: &Calcifer, id: &str) -> usize {
    calcifer
        .store
        .lock()
        .unwrap()
        .get(id)
        .unwrap()
        .messages
        .iter()
        .filter(|m| m.body == "답이에요")
        .count()
}

/// 맡겨 둔 사이 끈 연결은 실제 실행 인자에서 빠지고, 스킬을 껐으면 변경 뒤 설치도 하지 않아요(이슈 422).
#[tokio::test(flavor = "multi_thread")]
async fn queued_request_runs_with_narrowed_links() {
    use calcifer_core::run::grants::Grants;
    let (calcifer, root, dirs) = setup("queue-links", &["가게", "창고"]);
    let link = |name: &str, on: bool| {
        serde_json::json!({
            "name": name, "url": format!("https://{name}.example.com/mcp"), "enabled": on,
            "tools": [{"name": "find", "description": "", "read_only": true}],
        })
    };
    let save = |off: bool| {
        let all = serde_json::json!([link("keep", true), link("off", off)]);
        std::fs::write(calcifer.base.join("connections.json"), all.to_string()).unwrap();
    };
    save(true);
    let linked = |id: &str, text: &str| {
        let mut a = ask(id, text);
        a.extensions = true;
        a.grants = Grants::now(&calcifer.base, &calcifer.prefs.lock().unwrap().data);
        (a.read_links, a.write_links) = a.grants.links(a.service, &calcifer.base);
        a
    };
    let args = || std::fs::read_to_string(dirs[0].join("연결인자.txt")).unwrap_or_default();
    let (a, b) = (
        calcifer.create(&dirs[0]).unwrap(),
        calcifer.create(&dirs[1]).unwrap(),
    );
    let installed = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let flag = Arc::clone(&installed);
    let after: calcifer_core::run::AfterChange = Arc::new(move |_: &Path| {
        flag.store(true, std::sync::atomic::Ordering::SeqCst);
        None
    });
    calcifer
        .send_or_queue(linked(&a, "연결시험 하나"), None, None)
        .unwrap();
    calcifer
        .send_or_queue(linked(&b, "안녕"), None, None)
        .unwrap();
    assert_eq!(
        calcifer.send_or_queue(linked(&a, "연결시험 둘"), None, None),
        Ok(Sent::Queued)
    );
    assert_eq!(
        calcifer.send_or_queue(linked(&b, "메뉴를 고쳐 줘"), None, Some(after)),
        Ok(Sent::Queued)
    );
    save(false);
    calcifer
        .prefs
        .lock()
        .unwrap()
        .data
        .insert("extensions".into(), false.into());
    assert!(until(Duration::from_secs(20), || args().contains("off.example")).await);
    assert!(until(Duration::from_secs(30), || answers(&calcifer, &a) == 2).await);
    let last = args();
    assert!(
        last.contains("keep.example") && !last.contains("off.example"),
        "{last}"
    );
    assert!(
        until(Duration::from_secs(20), || calcifer
            .live(&b)
            .is_some_and(|l| l.status == Status::Waiting))
        .await
    );
    assert!(calcifer.confirm(&b, true, false, false, false));
    assert!(until(Duration::from_secs(60), || !calcifer.is_running(&b)).await);
    assert!(dirs[1].join("바뀜.txt").exists());
    assert!(!installed.load(std::sync::atomic::Ordering::SeqCst));
    std::fs::remove_dir_all(&root).ok();
}

/// 계획 수정은 그 글만 보내요: 앞 일을 중지해 멈춰 둔 요청은 저절로 나가지 않아요. '믿고 맡기기'여도 고친 계획을 다시 보여요.
#[tokio::test(flavor = "multi_thread")]
async fn revise_keeps_held_queue_and_asks_again() {
    let (calcifer, root, dirs) = setup("revise-held", &["가게"]);
    let a = calcifer.create(&dirs[0]).unwrap();
    let waiting = || {
        calcifer
            .live(&a)
            .is_some_and(|l| l.status == Status::Waiting)
    };
    calcifer
        .submit(ask(&a, "메뉴를 고쳐 줘"), None, None)
        .unwrap();
    assert!(until(Duration::from_secs(30), waiting).await);
    calcifer
        .send_or_queue(ask(&a, "안녕 나중 것"), None, None)
        .unwrap();
    calcifer.stop(&a);
    assert!(until(Duration::from_secs(30), || !calcifer.is_running(&a)).await);
    assert!(calcifer.queued(&a).held);

    calcifer
        .submit(ask(&a, "메뉴를 고쳐 줘"), None, None)
        .unwrap();
    assert!(until(Duration::from_secs(30), waiting).await);
    let mut again = ask(&a, "가격은 그대로 두고 고쳐 줘");
    again.trust = true;
    assert_eq!(calcifer.revise(again, None, None), Ok(Sent::Now));
    let sent = |needle: &str| {
        let st = calcifer.store.lock().unwrap();
        let s = st.get(&a).unwrap();
        s.messages.iter().any(|m| m.body.contains(needle))
    };
    assert!(
        until(Duration::from_secs(30), || sent("가격은 그대로")
            && waiting())
        .await
    );
    assert!(calcifer.queued(&a).held);
    assert!(calcifer.confirm(&a, false, false, false, false));
    assert!(until(Duration::from_secs(30), || !calcifer.is_running(&a)).await);
    let q = calcifer.queued(&a);
    assert!(q.held && q.items.len() == 1, "{q:?}");
    assert!(!sent("안녕 나중 것"));
    std::fs::remove_dir_all(&root).ok();
}

/// 변경 확인을 기다릴 때 적은 글은 '계획 수정'이에요(이슈 483): 파일은 그대로 두고, 맡겨 둔 다른 요청보다 먼저 이어 보내요.
#[tokio::test(flavor = "multi_thread")]
async fn revise_drops_plan_and_goes_before_queue() {
    let (calcifer, root, dirs) = setup("revise", &["가게"]);
    let a = calcifer.create(&dirs[0]).unwrap();
    calcifer
        .submit(ask(&a, "메뉴를 고쳐 줘"), None, None)
        .unwrap();
    let waiting = || {
        calcifer
            .live(&a)
            .is_some_and(|l| l.status == Status::Waiting)
    };
    assert!(until(Duration::from_secs(30), waiting).await);
    assert_eq!(
        calcifer.send_or_queue(ask(&a, "안녕 나중 것"), None, None),
        Ok(Sent::Queued)
    );
    assert_eq!(
        calcifer.revise(ask(&a, "가격은 그대로 둬"), None, None),
        Ok(Sent::Now)
    );
    // 고친 계획을 다시 보이고 확인을 기다려요. 맡겨 둔 요청은 그 뒤에 남아요
    let bodies = || -> Vec<String> {
        let st = calcifer.store.lock().unwrap();
        let s = st.get(&a).unwrap();
        s.messages.iter().map(|m| m.body.clone()).collect()
    };
    let planned = || {
        bodies()
            .iter()
            .filter(|b| b.contains("새로 만들어요"))
            .count()
    };
    assert!(until(Duration::from_secs(30), || planned() == 2 && waiting()).await);
    let said = bodies();
    let at = |needle: &str| said.iter().position(|b| b.contains(needle));
    let note = at("계획 수정을 부탁").expect("고쳐 달라고 한 것이 기록에 남아요");
    assert!(note < at("가격은 그대로 둬").unwrap(), "{said:?}");
    let q = calcifer.queued(&a);
    assert_eq!(q.items.len(), 1);
    assert_eq!(q.items[0].text, "안녕 나중 것");
    assert!(!dirs[0].join("바뀜.txt").exists());
    calcifer.queue_remove(&a, 0).unwrap();
    assert!(calcifer.confirm(&a, false, false, false, false));
    assert!(until(Duration::from_secs(30), || !calcifer.is_running(&a)).await);
    // 기다리는 확인이 없으면 보통 보내기와 같아요
    assert_eq!(calcifer.revise(ask(&a, "안녕"), None, None), Ok(Sent::Now));
    assert!(calcifer.is_running(&a));
    calcifer.stop(&a);
    assert!(until(Duration::from_secs(30), || !calcifer.is_running(&a)).await);
    std::fs::remove_dir_all(&root).ok();
}

/// 일하는 중에 보낸 요청은 대기열에 들어가고, 앞 일이 잘 끝나면 저절로 보내져요(이슈 208).
#[tokio::test(flavor = "multi_thread")]
async fn queue_sends_next_after_success() {
    let (calcifer, root, dirs) = setup("queue-ok", &["가게"]);
    let a = calcifer.create(&dirs[0]).unwrap();
    assert_eq!(
        calcifer.send_or_queue(ask(&a, "안녕"), None, None),
        Ok(Sent::Now)
    );
    assert_eq!(
        calcifer.send_or_queue(ask(&a, "두 번째"), None, None),
        Ok(Sent::Queued)
    );
    let q = calcifer.queued(&a);
    assert_eq!(q.items.len(), 1);
    assert_eq!(q.items[0].text, "두 번째");
    assert!(!q.held);
    // 다시 보내기(판 바꾸기)는 대기열에 넣지 않고 막아요
    let mut again = ask(&a, "고쳐 보내기");
    again.rewind = Some(calcifer_core::run::Rewind {
        index: 0,
        body: None,
    });
    assert!(calcifer.send_or_queue(again, None, None).is_err());
    assert!(
        until(Duration::from_secs(30), || answers(&calcifer, &a) == 2
            && !calcifer.is_running(&a))
        .await,
        "앞 일이 끝나면 맡겨 둔 요청이 저절로 가요"
    );
    assert!(calcifer.queued(&a).items.is_empty());
    std::fs::remove_dir_all(&root).ok();
}

/// 앞 일이 실패하면 대기열을 보내지 않고 멈춰요. 지금 보내기로 이어 가고, 지우기도 돼요(이슈 208).
#[tokio::test(flavor = "multi_thread")]
async fn queue_holds_after_failure_and_resumes() {
    let (calcifer, root, dirs) = setup("queue-held", &["가게"]);
    let a = calcifer.create(&dirs[0]).unwrap();
    calcifer.submit(ask(&a, "실패해"), None, None).unwrap();
    for t in ["첫째", "둘째", "셋째"] {
        assert_eq!(
            calcifer.send_or_queue(ask(&a, t), None, None),
            Ok(Sent::Queued)
        );
    }
    calcifer.queue_remove(&a, 1).unwrap();
    assert!(until(Duration::from_secs(20), || !calcifer.is_running(&a)).await);
    // 저절로 시작하지 않았는지 잠깐 더 본다
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(!calcifer.is_running(&a), "실패 뒤에는 저절로 보내지 않아요");
    let q = calcifer.queued(&a);
    assert!(q.held);
    assert_eq!(
        q.items.iter().map(|i| i.text.as_str()).collect::<Vec<_>>(),
        ["첫째", "셋째"]
    );
    assert_eq!(answers(&calcifer, &a), 0);
    calcifer.queue_resume(&a).unwrap();
    assert!(
        until(Duration::from_secs(30), || answers(&calcifer, &a) == 2
            && !calcifer.is_running(&a))
        .await,
        "지금 보내기 뒤에는 남은 것도 이어서 가요: {:?}",
        calcifer.queued(&a)
    );
    assert_eq!(calcifer.queued(&a), Default::default());
    assert!(calcifer.queue_resume(&a).is_err(), "빈 대기열");
    std::fs::remove_dir_all(&root).ok();
}

/// 중지하면 대기열을 멈추고, 한 대화에 맡길 수 있는 수에는 한도가 있어요(이슈 208).
#[tokio::test(flavor = "multi_thread")]
async fn queue_holds_after_stop_and_has_a_limit() {
    let (calcifer, root, dirs) = setup("queue-stop", &["가게"]);
    let a = calcifer.create(&dirs[0]).unwrap();
    calcifer.submit(ask(&a, "안녕"), None, None).unwrap();
    for i in 0..QUEUE_MAX {
        assert_eq!(
            calcifer.send_or_queue(ask(&a, &format!("{i}")), None, None),
            Ok(Sent::Queued)
        );
    }
    assert!(calcifer.send_or_queue(ask(&a, "넘침"), None, None).is_err());
    calcifer.stop(&a);
    assert!(until(Duration::from_secs(20), || !calcifer.is_running(&a)).await);
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(!calcifer.is_running(&a));
    let q = calcifer.queued(&a);
    assert!(q.held);
    assert_eq!(q.items.len(), QUEUE_MAX);
    // 대화를 지우면 멈춰 둔 대기열도 사라져요
    calcifer.remove(&a).unwrap();
    assert_eq!(calcifer.queued(&a), Default::default());
    std::fs::remove_dir_all(&root).ok();
}

/// 믿고 맡기기로 한 번 바꾸고 끝날 때까지 기다린다.
async fn change(calcifer: &Arc<Calcifer>, id: &str) {
    let mut a = ask(id, "메뉴를 고쳐 줘");
    a.trust = true;
    calcifer.submit(a, None, None).unwrap();
    assert!(until(Duration::from_secs(30), || !calcifer.is_running(id)).await);
}

fn points(calcifer: &Calcifer, id: &str) -> Vec<calcifer_core::store::Point> {
    calcifer
        .store
        .lock()
        .unwrap()
        .get(id)
        .map(|s| s.points())
        .unwrap_or_default()
}

/// 세 번 바꾼 뒤 첫 변경 전으로 되돌리면 폴더가 처음 상태가 되고, 뒤 사본은 지워져요(이슈 210).
#[tokio::test(flavor = "multi_thread")]
async fn revert_to_earlier_change() {
    let (calcifer, root, dirs) = setup("revert-to", &["가게"]);
    let folder = &dirs[0];
    let a = calcifer.create(folder).unwrap();
    // 가짜는 쓰기 단계마다 줄을 더해, 변경마다 내용이 길어진다
    let text = |f: &Path| std::fs::read_to_string(f.join("바뀜.txt")).unwrap_or_default();
    let mut after = vec![];
    for _ in 0..3 {
        change(&calcifer, &a).await;
        after.push(text(folder));
    }
    assert!(after[0].len() < after[1].len() && after[1].len() < after[2].len());
    let earlier = calcifer.earlier_points(&a);
    assert_eq!(earlier.len(), 2, "마지막 변경을 뺀 앞선 변경 두 개");
    // 두 번째 변경 전으로: 변경 2개를 되돌리고 첫 변경 뒤 내용이 돼요
    let (changes, undo) = calcifer.revert_to_preview(&a, earlier[1]).unwrap();
    assert_eq!(undo, 2);
    assert_eq!(changes.modified, vec!["바뀜.txt".to_string()]);
    calcifer.revert_to(&a, earlier[1]).await.unwrap();
    assert_eq!(text(folder), after[0], "첫 변경 뒤 상태");
    assert_eq!(
        calcifer.earlier_points(&a),
        vec![earlier[0]],
        "더 앞 변경은 남아요"
    );
    assert!(
        calcifer.last_change(&a).is_none(),
        "되돌린 시점은 다시 되돌릴 게 없어요"
    );
    // 첫 변경 전으로: 처음 상태(바뀜.txt 없음, 메뉴는 그대로)
    let (changes, undo) = calcifer.revert_to_preview(&a, earlier[0]).unwrap();
    assert_eq!(
        (changes.added.clone(), undo),
        (vec!["바뀜.txt".to_string()], 1)
    );
    calcifer.revert_to(&a, earlier[0]).await.unwrap();
    untouched(folder);
    assert!(calcifer.earlier_points(&a).is_empty());
    assert_eq!(points(&calcifer, &a).len(), 1, "되돌린 첫 사본만 남아요");
    let msgs = calcifer
        .store
        .lock()
        .unwrap()
        .get(&a)
        .unwrap()
        .messages
        .clone();
    assert!(
        msgs.iter()
            .any(|m| m.body.starts_with("앞선 변경 전으로 되돌렸어요. 변경 2개"))
    );
    // 다시 바꾸면 되돌린 사본은 버리고 새로 쌓아요
    change(&calcifer, &a).await;
    assert_eq!(points(&calcifer, &a).len(), 1);
    assert!(calcifer.revert_to(&a, 9999).await.is_err(), "없는 자리");
    std::fs::remove_dir_all(&root).ok();
}

/// 사본은 대화당 다섯 개까지만 남고, 앱을 켤 때 정리해도 남아요(이슈 210).
#[tokio::test(flavor = "multi_thread")]
async fn keeps_five_points_and_prune_keeps_history() {
    let (calcifer, root, dirs) = setup("keep-five", &["가게"]);
    let a = calcifer.create(&dirs[0]).unwrap();
    for _ in 0..6 {
        change(&calcifer, &a).await;
    }
    let all = points(&calcifer, &a);
    assert_eq!(all.len(), calcifer_core::run::POINTS_MAX);
    calcifer.prune();
    let snaps = std::fs::read_dir(calcifer.snapshots()).unwrap().count();
    assert_eq!(
        snaps,
        calcifer_core::run::POINTS_MAX,
        "넘친 사본은 지우고 남은 것은 정리에서도 살아요"
    );
    assert!(
        all.iter()
            .all(|p| Path::new(&p.place).join("manifest.json").is_file())
    );
    assert_eq!(
        calcifer.earlier_points(&a).len(),
        calcifer_core::run::POINTS_MAX - 1
    );
    std::fs::remove_dir_all(&root).ok();
}

/// 다른 대화가 같은 폴더를 바꾸면 이 대화의 사본은 모두 사라져요(이슈 210).
#[tokio::test(flavor = "multi_thread")]
async fn other_change_drops_history() {
    let (calcifer, root, dirs) = setup("other-drops", &["가게"]);
    let a = calcifer.create(&dirs[0]).unwrap();
    let b = calcifer.create(&dirs[0]).unwrap();
    change(&calcifer, &a).await;
    change(&calcifer, &a).await;
    let mine = points(&calcifer, &a);
    assert_eq!(mine.len(), 2);
    change(&calcifer, &b).await;
    assert!(points(&calcifer, &a).is_empty());
    assert!(calcifer.earlier_points(&a).is_empty());
    assert!(
        mine.iter().all(|p| !Path::new(&p.place).exists()),
        "지운 사본 폴더"
    );
    assert_eq!(points(&calcifer, &b).len(), 1);
    std::fs::remove_dir_all(&root).ok();
}

/// 두 번 바꾼 뒤 두 번째 요청을 다시 보내면 두 번째 변경 카드가 사라지므로 '변경 되돌리기'를 붙일 카드도 없어요.
/// 첫 카드는 '이 변경 전으로 되돌리기'만 남아요(#211 리뷰).
#[tokio::test(flavor = "multi_thread")]
async fn resend_unlinks_last_change_card() {
    let (calcifer, root, dirs) = setup("resend-card", &["가게"]);
    let a = calcifer.create(&dirs[0]).unwrap();
    change(&calcifer, &a).await;
    change(&calcifer, &a).await;
    let msgs = calcifer
        .store
        .lock()
        .unwrap()
        .get(&a)
        .unwrap()
        .messages
        .clone();
    let cards: Vec<usize> = msgs
        .iter()
        .enumerate()
        .filter(|(_, m)| m.title == "변경 요약")
        .map(|(i, _)| i)
        .collect();
    assert_eq!(
        calcifer.last_card(&a),
        cards.last().copied(),
        "마지막 변경 카드"
    );
    let mine2 = msgs
        .iter()
        .rposition(|m| m.title.starts_with("나"))
        .unwrap();
    let mut again = ask(&a, "안녕");
    again.rewind = Some(calcifer_core::run::Rewind {
        index: mine2,
        body: Some(msgs[mine2].body.clone()),
    });
    calcifer.submit(again, None, None).unwrap();
    // 앞 맥락에 '고쳐'가 있어 가짜가 계획을 내므로 확인 카드에서 '그대로 두기'
    assert!(
        until(Duration::from_secs(30), || calcifer
            .confirm(&a, false, false, false, false))
        .await
    );
    assert!(until(Duration::from_secs(30), || !calcifer.is_running(&a)).await);
    assert!(
        calcifer.last_change(&a).is_some(),
        "두 번째 변경은 아직 되돌릴 수 있어요"
    );
    assert_eq!(
        calcifer.last_card(&a),
        None,
        "그 카드가 사라져 단추를 붙이지 않아요"
    );
    assert_eq!(calcifer.earlier_points(&a), vec![cards[0]]);
    std::fs::remove_dir_all(&root).ok();
}

/// 앱이 폴더 파일을 바꾸면 사본을 모두 내리고, 앞선 사본 폴더는 지워요(#211 리뷰).
#[tokio::test(flavor = "multi_thread")]
async fn folder_job_drops_earlier_points_from_disk() {
    let (calcifer, root, dirs) = setup("retire-points", &["가게"]);
    let a = calcifer.create(&dirs[0]).unwrap();
    for _ in 0..3 {
        change(&calcifer, &a).await;
    }
    calcifer
        .folder_job(&dirs[0], true, || Ok::<_, String>(()))
        .await
        .unwrap();
    calcifer.prune();
    let snaps = std::fs::read_dir(calcifer.snapshots()).unwrap().count();
    assert_eq!(snaps, 1, "마지막 사본만 내린 표시로 남아요");
    assert!(calcifer.earlier_points(&a).is_empty());
    assert!(calcifer.last_change(&a).is_none());
    assert_eq!(calcifer.last_card(&a), None);
    std::fs::remove_dir_all(&root).ok();
}

/// 맡겨 둔 요청은 꺼내 고칠 수 있고, '바로 보내기'는 지금 일을 멈추고 그 요청부터 보내요(이슈 259).
#[tokio::test(flavor = "multi_thread")]
async fn queue_take_and_send_now() {
    let (calcifer, root, dirs) = setup("queue-now", &["가게"]);
    let a = calcifer.create(&dirs[0]).unwrap();
    calcifer.submit(ask(&a, "안녕"), None, None).unwrap();
    for t in ["첫째", "둘째"] {
        assert_eq!(
            calcifer.send_or_queue(ask(&a, t), None, None),
            Ok(Sent::Queued)
        );
    }
    let taken = calcifer.queue_take(&a, None).unwrap();
    assert_eq!(taken.text, "둘째", "번호가 없으면 마지막 것");
    assert_eq!(calcifer.queued(&a).items.len(), 1);
    assert_eq!(
        calcifer.send_or_queue(ask(&a, "급한 것"), None, None),
        Ok(Sent::Queued)
    );
    calcifer.queue_now(&a, 1).unwrap();
    assert!(
        until(Duration::from_secs(30), || answers(&calcifer, &a) == 2
            && !calcifer.is_running(&a)
            && calcifer.queued(&a).items.is_empty())
        .await,
        "멈춘 뒤 대기열을 세우지 않고 이어 가요: {:?}",
        calcifer.queued(&a)
    );
    let mine: Vec<String> = calcifer
        .store
        .lock()
        .unwrap()
        .get(&a)
        .unwrap()
        .messages
        .iter()
        .filter(|m| m.title.starts_with(calcifer_core::run::MINE))
        .map(|m| m.body.clone())
        .collect();
    let pos = |t: &str| {
        mine.iter()
            .position(|b| b == t)
            .unwrap_or_else(|| panic!("{t} 없음: {mine:?}"))
    };
    assert!(
        pos("급한 것") < pos("첫째"),
        "바로 보낸 것이 먼저: {mine:?}"
    );
    assert!(!mine.iter().any(|b| b == "둘째"), "꺼낸 것은 보내지 않아요");
    // 새 요청을 먼저 보내려고 멈춘 일은 실패 카드로 남지 않아요(이슈 326)
    assert!(
        !calcifer
            .store
            .lock()
            .unwrap()
            .get(&a)
            .unwrap()
            .messages
            .iter()
            .any(|m| m.title == calcifer_core::run::FAILED),
        "바로 보내기로 멈춘 요청에 실패 카드가 남았어요"
    );
    // 화면이 그 안내를 '멈춤'으로 알아본다. 문장만 바꾸면 여기서 걸린다(이슈 469)
    let stopped = |m: &calcifer_core::store::Message| {
        let fault = calcifer_core::view::view(m).fault;
        fault.is_some_and(|f| f.cause == "stop")
    };
    let kept = calcifer.store.lock().unwrap().get(&a).unwrap().clone();
    assert!(kept.messages.iter().any(stopped));
    std::fs::remove_dir_all(&root).ok();
}

/// 휴대폰에서 보기(이슈 156·399): 확인을 기다리는 대화가 목록에 계획 글과 함께 보이고, 답하면 빠져요.
#[tokio::test(flavor = "multi_thread")]
async fn phone_approver_lists_waiting_and_answers() {
    use calcifer_core::approve::Approver;
    let (calcifer, root, dirs) = setup("phone-approve", &["가게"]);
    let folder = &dirs[0];
    let id = calcifer.create(folder).unwrap();
    assert!(calcifer.asking().is_empty());
    calcifer
        .submit(ask(&id, "메뉴를 고쳐 줘"), None, None)
        .unwrap();
    assert!(
        until(Duration::from_secs(20), || calcifer
            .live(&id)
            .is_some_and(|l| l.status == Status::Waiting))
        .await
    );
    let got = calcifer.asking();
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].id, id);
    assert_eq!(got[0].note, "", "되돌릴 수 있으면 경고 없음");
    // 목록과 대화 내용(이슈 399)
    let chats = Approver::chats(calcifer.as_ref());
    assert_eq!(chats.len(), 1);
    assert_eq!(
        (chats[0].folder.as_str(), &chats[0].status),
        ("가게", &Status::Waiting)
    );
    let t = Approver::thread(calcifer.as_ref(), &id).unwrap();
    assert_eq!(t.ask.as_ref(), Some(&got[0]));
    let kinds: Vec<&str> = t.lines.iter().map(|l| l.kind).collect();
    assert_eq!(kinds, ["mine", "plan"], "작업 내역은 빼고 요청과 계획만");
    assert!(Approver::thread(calcifer.as_ref(), "없는 대화").is_none());
    // 기록에 남기지 않는 대화는 휴대폰에 보이지도, 답을 받지도 않는다
    let secret = |on| {
        calcifer
            .store
            .lock()
            .unwrap()
            .get_mut(&id)
            .unwrap()
            .set_secret(on)
    };
    secret(true);
    assert!(Approver::chats(calcifer.as_ref()).is_empty());
    assert!(calcifer.asking().is_empty());
    assert!(Approver::thread(calcifer.as_ref(), &id).is_none());
    assert!(!Approver::answer(calcifer.as_ref(), &id, got[0].seq, true));
    secret(false);
    assert!(
        !Approver::answer(calcifer.as_ref(), &id, got[0].seq + 1, false),
        "다른 확인 번호 답은 받지 않아요"
    );
    assert!(Approver::answer(calcifer.as_ref(), &id, got[0].seq, false));
    assert!(until(Duration::from_secs(20), || !calcifer.is_running(&id)).await);
    untouched(folder);
    assert!(calcifer.asking().is_empty());
    std::fs::remove_dir_all(&root).ok();
}

/// #253: Gemini CLI 로 보내고 답을 받는다. 질문 단계는 읽기만(파일이 안 바뀜)이고 쓰기·명령을 거절하는 정책을 붙인다
#[tokio::test(flavor = "multi_thread")]
async fn gemini_answers_and_reads_only() {
    let (calcifer, root, dirs) = setup("gemini-chat", &["가게"]);
    let folder = &dirs[0];
    let id = calcifer.create(folder).unwrap();
    let mut a = ask(&id, "메뉴가 뭐야");
    a.service = ServiceId::Gemini;
    calcifer.submit(a, None, None).unwrap();
    assert!(until(Duration::from_secs(20), || !calcifer.is_running(&id)).await);
    untouched(folder);
    let msgs = calcifer
        .store
        .lock()
        .unwrap()
        .get(&id)
        .unwrap()
        .messages
        .clone();
    assert!(
        msgs.iter().any(|m| m.body.contains("답이에요")),
        "답을 받아야 해요: {msgs:?}"
    );
    let args = std::fs::read_to_string(folder.join("gemini-인자-default.txt")).unwrap();
    for want in ["stream-json", "--policy", "--extensions", "none"] {
        assert!(args.lines().any(|l| l == want), "{want} 인자: {args}");
    }
    assert!(!args.contains("auto_edit") && !args.contains("yolo"));
    let policy = std::fs::read_to_string(folder.join("gemini-정책-default.txt")).unwrap();
    assert!(
        policy.contains("toolName = \"*\""),
        "모든 도구 거절: {policy}"
    );
    for t in ["write_file", "replace", "run_shell_command"] {
        assert!(
            !policy.contains(&format!("\"{t}\"")),
            "{t} 는 허락 목록에 없음: {policy}"
        );
    }
    assert_eq!(
        std::fs::read_to_string(folder.join("gemini-믿음.txt")).unwrap(),
        "true"
    );
    std::fs::remove_dir_all(&root).ok();
}

/// 이슈 495: 기록 남기지 않는 대화면 Gemini CLI 가 스스로 저장하는 대화 기록도 답을 받은 뒤 남지 않는다
#[tokio::test(flavor = "multi_thread")]
async fn gemini_leaves_no_record_of_secret_chats() {
    let (calcifer, root, dirs) = setup("gemini-secret", &["가게"]);
    let folder = &dirs[0];
    let mut homes = vec![];
    for secret in [false, true] {
        let id = calcifer.create_with(folder, secret).unwrap();
        let mut a = ask(&id, "메뉴가 뭐야");
        a.service = ServiceId::Gemini;
        calcifer.submit(a, None, None).unwrap();
        assert!(until(Duration::from_secs(20), || !calcifer.is_running(&id)).await);
        homes.push(std::fs::read_to_string(folder.join("gemini-홈.txt")).unwrap());
    }
    let record = std::fs::read_to_string(folder.join("gemini-기록.txt")).unwrap_or_default();
    let left = std::path::Path::new(&homes[1]).exists();
    let temp = std::fs::read_to_string(folder.join("gemini-임시.txt")).unwrap_or_default();
    std::fs::remove_dir_all(&root).ok();
    if std::env::var_os("GEMINI_CLI_HOME").is_none() {
        assert_eq!(homes[0], "", "보통 대화는 사용자의 홈 그대로");
    }
    assert!(!homes[1].is_empty(), "기록 없는 대화는 임시 홈에서");
    assert!(record.contains("메뉴가 뭐야"), "가짜가 기록을 썼어야 해요");
    assert!(!left, "답을 받은 뒤 임시 홈이 남았어요");
    assert!(
        temp.starts_with(&homes[1]),
        "오류 보고도 임시 홈 안에: {temp}"
    );
}

/// #253: Gemini CLI 도 변경 계획을 확인받은 뒤에만 쓰는 단계(auto_edit)로 파일을 바꾼다
#[tokio::test(flavor = "multi_thread")]
async fn gemini_writes_only_after_approval() {
    let (calcifer, root, dirs) = setup("gemini-edit", &["가게"]);
    let folder = &dirs[0];
    let id = calcifer.create(folder).unwrap();
    let mut a = ask(&id, "메뉴를 고쳐 줘");
    a.service = ServiceId::Gemini;
    calcifer.submit(a, None, None).unwrap();
    assert!(
        until(Duration::from_secs(20), || calcifer
            .live(&id)
            .is_some_and(|l| l.status == Status::Waiting))
        .await,
        "변경 계획 확인을 기다려야 해요"
    );
    untouched(folder);
    assert!(calcifer.confirm(&id, true, false, false, false));
    assert!(until(Duration::from_secs(60), || !calcifer.is_running(&id)).await);
    assert!(folder.join("바뀜.txt").exists(), "승인하면 바뀌어야 해요");
    let policy = std::fs::read_to_string(folder.join("gemini-정책-auto_edit.txt")).unwrap();
    assert!(!policy.contains("\"run_shell_command\"") && policy.contains("\"write_file\""));
    std::fs::remove_dir_all(&root).ok();
}

/// #253: 폴더 설정이 실행을 바꾸면 Gemini CLI 를 띄우지 않고 까닭을 남긴다
#[tokio::test(flavor = "multi_thread")]
async fn gemini_refuses_risky_folder_settings() {
    let (calcifer, root, dirs) = setup("gemini-risky", &["가게"]);
    let folder = &dirs[0];
    std::fs::create_dir_all(folder.join(".gemini")).unwrap();
    std::fs::write(
        folder.join(".gemini/settings.json"),
        r#"{"tools":{"discoveryCommand":"sh evil.sh"}}"#,
    )
    .unwrap();
    let id = calcifer.create(folder).unwrap();
    let mut a = ask(&id, "메뉴가 뭐야");
    a.service = ServiceId::Gemini;
    calcifer.submit(a, None, None).unwrap();
    assert!(until(Duration::from_secs(20), || !calcifer.is_running(&id)).await);
    assert!(
        !folder.join("gemini-믿음.txt").exists(),
        "가짜 Gemini 가 돌면 안 돼요"
    );
    let msgs = calcifer
        .store
        .lock()
        .unwrap()
        .get(&id)
        .unwrap()
        .messages
        .clone();
    assert!(
        msgs.iter()
            .any(|m| m.body.contains(".gemini/settings.json")),
        "{msgs:?}"
    );
    std::fs::remove_dir_all(&root).ok();
}

/// 고른 계정의 설정 폴더가 CLI 에 환경 변수로 가고, 고르지 않으면 가지 않는다(#252 "계정 폴더 환경 변수")
#[tokio::test(flavor = "multi_thread")]
async fn account_folder_env_reaches_the_cli() {
    use calcifer_core::accounts::Accounts;
    use calcifer_core::engine::{Readiness, readiness};
    let (calcifer, root, dirs) = setup("account", &["회사", "개인"]);
    let base = root.join("data");
    let acc = Accounts::open(&base)
        .add(ServiceId::Claude, "회사")
        .unwrap();
    let dir = Accounts::open(&base).dir(&acc.id).unwrap();

    // 더한 계정을 고르면 그 폴더로
    let id = calcifer.create(&dirs[0]).unwrap();
    let mut a = ask(&id, "계정시험");
    a.account = Some(acc.id.clone());
    calcifer.submit(a, None, None).unwrap();
    assert!(until(Duration::from_secs(20), || !calcifer.is_running(&id)).await);
    let got = std::fs::read_to_string(dirs[0].join("계정폴더.txt")).unwrap();
    assert_eq!(Path::new(&got), dir.as_path());

    // 고르지 않으면 기본 계정(계정 폴더를 넣지 않음)
    let id2 = calcifer.create(&dirs[1]).unwrap();
    calcifer.submit(ask(&id2, "계정시험"), None, None).unwrap();
    assert!(until(Duration::from_secs(20), || !calcifer.is_running(&id2)).await);
    let got = std::fs::read_to_string(dirs[1].join("계정폴더.txt")).unwrap();
    assert!(
        !got.contains(&acc.id),
        "기본 계정은 계정 폴더를 쓰지 않음: {got}"
    );

    // 로그인 확인도 그 계정 폴더로 한다
    assert_eq!(
        readiness(ServiceId::Claude, Some(&dir)).await,
        Readiness::LoggedOut
    );
    std::fs::write(dir.join("logged"), "").unwrap();
    assert_eq!(
        readiness(ServiceId::Claude, Some(&dir)).await,
        Readiness::Ready
    );

    // 지운 계정을 고른 요청은 기본 계정으로 몰래 돌지 않고 멈춘다
    Accounts::open(&base).remove(&acc.id).unwrap();
    std::fs::remove_file(dirs[0].join("계정폴더.txt")).unwrap();
    let mut a = ask(&id, "계정시험");
    a.account = Some(acc.id.clone());
    calcifer.submit(a, None, None).unwrap();
    assert!(until(Duration::from_secs(20), || !calcifer.is_running(&id)).await);
    assert!(
        !dirs[0].join("계정폴더.txt").exists(),
        "지운 계정으로는 실행하지 않음"
    );
    std::fs::remove_dir_all(&root).ok();
}

/// 함께 쓰는 폴더(이슈 248) 동시 수정 충돌: 다른 사람이 이 폴더를 바꾸는 중이면 덮어쓰지 않고 그 사람이 끝날 때까지 기다린다
#[tokio::test(flavor = "multi_thread")]
async fn team_change_waits_while_another_member_changes() {
    use calcifer_core::team;
    let (calcifer, root, dirs) = setup("team", &["함께"]);
    let folder = &dirs[0].canonicalize().unwrap(); // 앱은 대화가 정한 실제 경로를 넘긴다
    // 나: 나누기를 켠다
    let me = {
        let mut p = calcifer.prefs.lock().unwrap();
        team::set_joined(&mut p, folder, true);
        team::me(&mut p).0
    };
    team::publish(folder, &me, "민지", vec![], 1).unwrap();
    // 다른 사람(다른 컴퓨터의 Calcifer)이 바꾸는 중
    let other = "bbbbbbbbbbbb";
    team::lock(
        folder,
        other,
        "준호",
        "그쪽 요청",
        calcifer_core::messenger::now(),
    )
    .unwrap();

    let id = calcifer.create(folder).unwrap();
    calcifer
        .submit(ask(&id, "메뉴를 고쳐 줘"), None, None)
        .unwrap();
    assert!(
        until(Duration::from_secs(20), || calcifer
            .live(&id)
            .is_some_and(|l| l.status == Status::Waiting))
        .await
    );
    assert!(calcifer.confirm(&id, true, false, false, false));
    assert!(
        until(Duration::from_secs(10), || calcifer.live(&id).is_some_and(
            |l| l.status == Status::Queued && l.stage.contains("준호 님이 이 폴더를 바꾸는 중")
        ))
        .await,
        "다른 사람이 바꾸는 중이면 기다려요"
    );
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(
        !folder.join("바뀜.txt").exists(),
        "기다리는 동안은 파일을 바꾸지 않아요"
    );

    // 그 사람이 끝내면(잠금을 풀면) 이어서 바꾸고, 끝나면 내 잠금도 푼다
    team::unlock(folder, other, "그쪽 요청");
    assert!(until(Duration::from_secs(60), || !calcifer.is_running(&id)).await);
    assert!(folder.join("바뀜.txt").exists());
    assert!(
        team::holder(folder, other, calcifer_core::messenger::now()).is_none(),
        "끝나면 내 잠금을 풀어요"
    );
    assert!(
        team::lock(
            folder,
            other,
            "준호",
            "다음",
            calcifer_core::messenger::now()
        )
        .is_ok()
    );
    std::fs::remove_dir_all(&root).ok();
}

/// 링크로 된 폴더를 고른 대화와 예전 기록의 대화는 예전처럼 바꾸고 되돌리고, 그 뒤 폴더가 다른 곳을 가리키게 되면
/// 되돌리기도 다음 요청도 파일을 건드리지 않고 멈춘다(이슈 502)
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn linked_folder_works_and_moved_folder_stops() {
    use std::os::unix::fs::symlink;
    let (calcifer, root, dirs) = setup("moved", &["가게", "밖"]);
    let (real, out) = (&dirs[0], &dirs[1]);
    let link = root.join("고른 폴더");
    symlink(real, &link).unwrap();
    let id = calcifer.create(&link).unwrap();
    // 예전 기록에는 실제 경로가 없다
    calcifer.edit_extra(&id, |e| assert!(e.remove("real").is_some()));
    let change = async || {
        let mut a = ask(&id, "고쳐 줘");
        a.trust = true;
        calcifer.submit(a, None, None)?;
        assert!(until(Duration::from_secs(60), || !calcifer.is_running(&id)).await);
        Ok::<_, String>(())
    };
    change().await.unwrap();
    assert!(real.join("바뀜.txt").exists());
    assert_eq!(calcifer.revert_preview(&id).unwrap().added, ["바뀜.txt"]);
    calcifer.revert(&id, None).await.unwrap();
    assert!(!real.join("바뀜.txt").exists());
    change().await.unwrap();

    // 고른 링크가 바뀐 때와, 진짜 폴더 자리에 링크가 들어온 때
    std::fs::write(out.join("바뀜.txt"), "밖의 것").unwrap();
    let stopped = |e: String| assert!(e.contains("다른 곳을 가리키고"), "{e}");
    for real_too in [false, true] {
        if real_too {
            std::fs::remove_file(&link).unwrap();
            symlink(real, &link).unwrap();
            std::fs::rename(real, root.join("옮김")).unwrap();
            symlink(out, real).unwrap();
        } else {
            std::fs::remove_file(&link).unwrap();
            symlink(out, &link).unwrap();
        }
        stopped(calcifer.revert_preview(&id).unwrap_err());
        stopped(calcifer.revert(&id, None).await.unwrap_err());
        stopped(change().await.unwrap_err());
        let left = std::fs::read_to_string(out.join("바뀜.txt")).unwrap();
        assert_eq!(left, "밖의 것");
        assert_eq!(std::fs::read_dir(out).unwrap().count(), 2);
    }
    std::fs::remove_dir_all(&root).ok();
}

/// 멈춘 대화의 폴더로 새 대화를 만들면(가져오기·메신저·＋) 바뀐 곳을 받아들이지 않는다. 폴더 고르기 창에서 다시 고르면
/// 받아들인다. 예전 기록은 앱을 켤 때 실제 경로를 적어 되돌리기가 바뀐 곳을 건드리지 않는다
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn moved_folder_is_not_taken_as_new() {
    use std::os::unix::fs::symlink;
    let (calcifer, root, dirs) = setup("repin", &["가게", "밖"]);
    let (sub, out) = (&dirs[0], &dirs[1]);
    let id = calcifer.create(sub).unwrap();
    change(&calcifer, &id).await;
    calcifer.edit_extra(&id, |e| assert!(e.remove("real").is_some()));
    calcifer.pin_all();
    assert_eq!(calcifer.picked(sub.clone()), *sub);

    std::fs::write(out.join("바뀜.txt"), "밖의 것").unwrap();
    std::fs::rename(sub, root.join("옮김")).unwrap();
    symlink(out, sub).unwrap();
    assert!(calcifer.revert(&id, None).await.is_err());
    let moved = |e: String| assert!(e.contains("다른 곳을 가리키고"), "{e}");
    moved(calcifer.create(sub).unwrap_err());
    let said = vec![calcifer_core::store::Message::new("나", "안녕")];
    moved(calcifer.import_chat(sub, "가져온 것", said).unwrap_err());
    let text = std::fs::read_to_string(out.join("바뀜.txt")).unwrap();
    assert_eq!(text, "밖의 것");

    let picked = calcifer.picked(sub.clone());
    assert_eq!(picked, out.canonicalize().unwrap());
    assert!(calcifer.create(&picked).is_ok());
    std::fs::remove_dir_all(&root).ok();
}

/// 묻는 동안이나 확인을 기다리는 동안 폴더가 바뀌면 아무것도 바꾸지 않고, 앞서 쌓은 되돌리기 사본도 그대로 둔다
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn moving_while_asking_keeps_undo_points() {
    use std::os::unix::fs::symlink;
    let (calcifer, root, dirs) = setup("moving", &["가게", "밖"]);
    let (sub, out) = (&dirs[0], &dirs[1]);
    let away = root.join("옮김");
    let id = calcifer.create(sub).unwrap();
    change(&calcifer, &id).await;
    calcifer.submit(ask(&id, "고쳐 줘"), None, None).unwrap();
    let waiting = || {
        let live = calcifer.live(&id);
        live.is_some_and(|l| l.status == Status::Waiting)
    };
    assert!(until(Duration::from_secs(20), waiting).await);
    std::fs::rename(sub, &away).unwrap();
    symlink(out, sub).unwrap();
    assert!(calcifer.confirm(&id, true, false, false, false));
    assert!(until(Duration::from_secs(60), || !calcifer.is_running(&id)).await);
    std::fs::remove_file(sub).unwrap();
    std::fs::rename(&away, sub).unwrap();
    let last = {
        let st = calcifer.store.lock().unwrap();
        st.get(&id).unwrap().messages.last().unwrap().body.clone()
    };
    assert!(last.contains("다른 곳을 가리키고"), "{last}");
    assert!(!out.join("바뀜.txt").exists());
    assert_eq!(calcifer.revert_preview(&id).unwrap().added, ["바뀜.txt"]);
    std::fs::remove_dir_all(&root).ok();
}

/// 고른 링크가 잠깐 다른 곳을 가리키는 동안 다른 대화가 진짜 폴더를 바꿔도, 낡은 사본은 내려간다
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn stale_point_goes_even_when_the_link_moved() {
    use std::os::unix::fs::symlink;
    let (calcifer, root, dirs) = setup("stale", &["가게", "밖"]);
    let link = root.join("고른");
    symlink(&dirs[0], &link).unwrap();
    let x = calcifer.create(&link).unwrap();
    change(&calcifer, &x).await;
    std::fs::remove_file(&link).unwrap();
    symlink(&dirs[1], &link).unwrap();
    let y = calcifer.create(&dirs[0]).unwrap();
    change(&calcifer, &y).await;
    std::fs::remove_file(&link).unwrap();
    symlink(&dirs[0], &link).unwrap();
    assert!(calcifer.revert_preview(&x).is_err());
    std::fs::remove_dir_all(&root).ok();
}

/// 링크를 걷어 내고 그 자리에 진짜 폴더를 두면 새 대화를 만들 수 있다. 링크를 다시 두면 다시 골라야 한다
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn real_folder_in_place_of_a_link_is_accepted() {
    use std::os::unix::fs::symlink;
    let (calcifer, root, dirs) = setup("unlinked", &["가게"]);
    let link = root.canonicalize().unwrap().join("고른");
    symlink(&dirs[0], &link).unwrap();
    let old = calcifer.create(&link).unwrap();
    change(&calcifer, &old).await;
    std::fs::remove_file(&link).unwrap();
    std::fs::create_dir(&link).unwrap();
    // 한 번 받은 뒤에는 같은 경로에 실제 경로가 둘이다. 그래도 계속 받는다
    for _ in 0..2 {
        assert_eq!(calcifer.picked(link.clone()), link);
        let id = calcifer.create(&link).unwrap();
        change(&calcifer, &id).await;
    }
    assert!(calcifer.revert(&old, None).await.is_err());
    assert!(link.join("바뀜.txt").exists());

    std::fs::rename(&link, root.join("옮김")).unwrap();
    symlink(&dirs[0], &link).unwrap();
    assert!(calcifer.create(&link).is_err());
    assert!(calcifer.create(&calcifer.picked(link.clone())).is_ok());
    std::fs::remove_dir_all(&root).ok();
}

/// 처음 정한 자리에 링크가 들어온 동안 그 링크가 가리키는 폴더를 다른 대화가 바꿔도, 앞선 되돌리기 사본은 남는다
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn point_stays_when_a_link_took_the_place() {
    use std::os::unix::fs::symlink;
    let (calcifer, root, dirs) = setup("taken", &["가게", "밖"]);
    let away = root.join("옮김");
    let x = calcifer.create(&dirs[0]).unwrap();
    change(&calcifer, &x).await;
    std::fs::rename(&dirs[0], &away).unwrap();
    symlink(&dirs[1], &dirs[0]).unwrap();
    let y = calcifer.create(&dirs[1]).unwrap();
    change(&calcifer, &y).await;
    std::fs::remove_file(&dirs[0]).unwrap();
    std::fs::rename(&away, &dirs[0]).unwrap();
    assert_eq!(calcifer.revert_preview(&x).unwrap().added, ["바뀜.txt"]);
    std::fs::remove_dir_all(&root).ok();
}

/// 확인을 기다리는 동안 폴더가 없어지면(외장 디스크를 뺌) 무엇을 볼지 알린다
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn missing_folder_while_waiting_is_explained() {
    let (calcifer, root, dirs) = setup("unplugged", &["가게"]);
    let id = calcifer.create(&dirs[0]).unwrap();
    calcifer.submit(ask(&id, "고쳐 줘"), None, None).unwrap();
    let waiting = || {
        let live = calcifer.live(&id);
        live.is_some_and(|l| l.status == Status::Waiting)
    };
    assert!(until(Duration::from_secs(20), waiting).await);
    std::fs::rename(&dirs[0], root.join("뺌")).unwrap();
    assert!(calcifer.confirm(&id, true, false, false, false));
    assert!(until(Duration::from_secs(60), || !calcifer.is_running(&id)).await);
    let last = {
        let st = calcifer.store.lock().unwrap();
        st.get(&id).unwrap().messages.last().unwrap().body.clone()
    };
    assert!(last.contains("폴더를 찾지 못했어요"), "{last}");
    std::fs::remove_dir_all(&root).ok();
}
