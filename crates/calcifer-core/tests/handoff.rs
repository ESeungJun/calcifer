//! 사용량 한도로 멈춘 일을 다른 AI 가 이어받는 흐름(이슈 481)을 가짜 CLI 로 끝까지 돌린다.
//!
//! 가짜 CLI 셋은 같은 스크립트다. 부를 때마다 받은 글을 `ctl/<이름>-받음-<번호>.txt` 로 남기고,
//! `ctl/<이름>` 의 같은 번호 줄에 적힌 대로 움직인다(줄이 없으면 그냥 답한다):
//! `한도` · `실패` · `계획` · `쓰기 <파일>` · `쓰다한도 <파일>`(명령도 하나 돌린 것으로 알림) · `기다려`

#![cfg(unix)]

use calcifer_core::engine::ServiceId;
use calcifer_core::run::handoff::{Card, Handoff, Kind, Mark, Source, State, Why};
use calcifer_core::run::{Ask, Calcifer, Event, HANDOFF, LIMIT, Rewind, Sent, Sink, Status};
use calcifer_core::store::Message;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

const FAKE: &str = r#"#!/bin/sh
me=$(basename "$0")
case "$1" in --version) echo "$me 0.200.0"; exit 0 ;; auth|login) exit 0 ;; esac
prompt=$(cat)
ctl="$PWD/../ctl"
n=1
while [ -f "$ctl/$me-받음-$n.txt" ]; do n=$((n+1)); done
printf '%s' "$prompt" > "$ctl/$me-받음-$n.txt"
stage=읽기
case "$*" in *Edit*|*:workspace*|*workspace-write*|*auto_edit*) stage=쓰기 ;; esac
printf '%s' "$stage" > "$ctl/$me-단계-$n.txt"
line=$(sed -n "${n}p" "$ctl/$me" 2>/dev/null)
file=${line#* }
limit() { echo "usage limit reached$(cat "$ctl/풀림" 2>/dev/null)" >&2; exit 1; }
text='답이에요'
case "$line" in
  한도) limit ;;
  실패) echo "가짜 실패" >&2; exit 1 ;;
  기다려) sleep 20 ;;
  계획) text='CALCIFER_EDIT\n파일을 만들어요\nCALCIFER_DELETE\n- 옛.txt\nCALCIFER_RUN\n- `npm test` — 확인' ;;
  쓰기*) echo "$me" >> "$file"; text='바꿨어요' ;;
  쓰다한도*)
    echo "$me" >> "$file"
    [ "$me" = claude ] && echo '{"type":"assistant","message":{"content":[{"type":"tool_use","id":"b1","name":"Bash","input":{"command":"npm publish"}}]}}'
    limit ;;
esac
case "$me" in
  claude) printf '{"type":"result","is_error":false,"result":"%s","usage":{"input_tokens":1,"output_tokens":1}}\n' "$text" ;;
  codex)
    text=$(printf '%s' "$text" | sed 's/\\n/\\\\n/g; s/\\\\n/\\n/g')
    printf '%s\n' "{\"type\":\"item.completed\",\"item\":{\"id\":\"i\",\"type\":\"agent_message\",\"text\":\"$text\"}}"
    echo '{"type":"turn.completed","usage":{"input_tokens":1,"output_tokens":1}}' ;;
  gemini)
    echo '{"type":"init","session_id":"s1","model":"gemini-test"}'
    printf '%s\n' "{\"type\":\"message\",\"role\":\"assistant\",\"content\":\"$text\",\"delta\":true}"
    echo '{"type":"result","status":"success","stats":{"input_tokens":3,"output_tokens":2}}' ;;
esac
"#;

fn fake_path() {
    static ONCE: OnceLock<()> = OnceLock::new();
    ONCE.get_or_init(|| {
        use std::os::unix::fs::PermissionsExt;
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("handoff-cli-{}-{nanos}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        for name in ["claude", "codex", "gemini"] {
            let exe = dir.join(name);
            std::fs::write(&exe, FAKE).unwrap();
            std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let old = std::env::var_os("PATH").unwrap_or_default();
        let mut dirs = vec![dir];
        dirs.extend(std::env::split_paths(&old));
        // SAFETY: 시험 시작 때 한 번, 엔진이 실행 파일을 찾기 전에만 바꾼다
        unsafe { std::env::set_var("PATH", std::env::join_paths(dirs).unwrap()) };
    });
}

#[derive(Clone, Default)]
struct Seen(Arc<Mutex<Vec<String>>>);
impl Sink for Seen {
    fn send(&self, event: Event) {
        self.0.lock().unwrap().push(event.kind.to_string());
    }
}

/// 대화 하나와 그 가짜 CLI 들
struct Bench {
    core: Arc<Calcifer>,
    id: String,
    root: PathBuf,
    folder: PathBuf,
    seen: Seen,
}

const ASK: &str = "가게 안내 페이지를 만들어 줘";

impl Bench {
    /// `lines`: (CLI 이름, 부를 때마다 할 일)
    fn new(name: &str, lines: &[(&str, &str)]) -> Bench {
        fake_path();
        let root =
            std::env::temp_dir().join(format!("calcifer-handoff-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let folder = root.join("가게");
        for d in [&root.join("data"), &root.join("ctl"), &folder] {
            std::fs::create_dir_all(d).unwrap();
        }
        std::fs::write(folder.join("메뉴.txt"), "아메리카노 3000원\n").unwrap();
        for (cli, body) in lines {
            std::fs::write(root.join("ctl").join(cli), body).unwrap();
        }
        let seen = Seen::default();
        let handle = tokio::runtime::Handle::current();
        let core = Arc::new(Calcifer::new(
            root.join("data"),
            Box::new(seen.clone()),
            handle,
        ));
        let id = core.create(&folder).unwrap();
        let b = Bench {
            core,
            id,
            root,
            folder,
            seen,
        };
        b.reset_at(Some(now() + 3600));
        b
    }
    fn reset_at(&self, at: Option<i64>) {
        let text = at.map(|t| format!("|{t}")).unwrap_or_default();
        std::fs::write(self.root.join("ctl/풀림"), text).unwrap();
    }
    fn pref(&self, key: &str, value: serde_json::Value) {
        let mut p = self.core.prefs.lock().unwrap();
        p.data.insert(key.into(), value);
    }
    /// '믿고 맡기기'로 보낸 요청. 이어받은 차례는 그래도 물어야 한다
    fn ask(&self, service: ServiceId, text: &str) -> Ask {
        Ask {
            id: self.id.clone(),
            text: text.into(),
            service,
            model: None,
            model_label: "모델표시글".into(),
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
            trust: true,
            commands: vec!["npm test".into()],
            account: None,
            rewind: None,
            handoff: None,
            revise: false,
            source: Default::default(),
        }
    }
    fn hand(&self, service: ServiceId) -> Ask {
        let card = self.core.resume(&self.id).expect("이어받을 수 있어요").card;
        Ask {
            handoff: Some(Handoff { card, auto: false }),
            ..self.ask(service, "")
        }
    }
    async fn idle(&self) {
        let ok = until(|| !self.core.is_running(&self.id)).await;
        assert!(ok, "끝나야 해요: {:?}", self.core.live(&self.id));
    }
    async fn waiting(&self) {
        let id = &self.id;
        let wait = || {
            let live = self.core.live(id);
            live.is_some_and(|l| l.status == Status::Waiting) || !self.core.is_running(id)
        };
        assert!(until(wait).await, "확인을 기다려야 해요");
        assert!(
            self.core.is_running(id),
            "묻지 않고 끝났어요: {:#?}",
            self.titles()
        );
    }
    /// 첫 요청을 '믿고 맡기기'로 보내고 멈출 때까지 기다린다. 계획에 지울 파일이 있어 한 번 묻는다
    async fn first(&self) {
        self.core
            .submit(self.ask(ServiceId::Claude, ASK), None, None)
            .unwrap();
        self.pass().await;
    }
    /// 끝날 때까지, 물으면 허락한다(지울 파일은 허락하지 않음)
    async fn pass(&self) {
        let id = &self.id;
        let step = || {
            let live = self.core.live(id);
            if live.is_some_and(|l| l.status == Status::Waiting) {
                self.core.confirm(id, true, false, false, false);
            }
            !self.core.is_running(id)
        };
        assert!(until(step).await, "끝나야 해요");
    }
    fn msgs(&self) -> Vec<Message> {
        let st = self.core.store.lock().unwrap();
        st.get(&self.id).unwrap().messages.clone()
    }
    fn titles(&self) -> Vec<String> {
        let line = |m: &Message| {
            let body: String = m.body.chars().take(60).collect();
            format!("{} | {body}", m.title)
        };
        self.msgs().iter().map(line).collect()
    }
    fn count(&self, title: &str) -> usize {
        self.msgs().iter().filter(|m| m.title == title).count()
    }
    fn mark(&self) -> Mark {
        let msgs = self.msgs();
        let m = msgs.iter().rfind(|m| m.title == HANDOFF).expect("표시");
        serde_json::from_str(&m.body).unwrap()
    }
    fn card(&self) -> Card {
        let msgs = self.msgs();
        let m = msgs.iter().rfind(|m| m.title == LIMIT).expect("한도 카드");
        serde_json::from_str(&m.body).unwrap()
    }
    /// `cli` 가 `n` 번째로 받은 글
    fn got(&self, cli: &str, n: usize) -> String {
        let p = self.root.join(format!("ctl/{cli}-받음-{n}.txt"));
        std::fs::read_to_string(&p).unwrap_or_else(|_| panic!("{cli} 를 {n}번 부르지 않았어요"))
    }
    fn stage(&self, cli: &str, n: usize) -> String {
        std::fs::read_to_string(self.root.join(format!("ctl/{cli}-단계-{n}.txt")))
            .unwrap_or_default()
    }
    fn file(&self, name: &str) -> String {
        std::fs::read_to_string(self.folder.join(name)).unwrap_or_default()
    }
}

impl Drop for Bench {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.root).ok();
    }
}

fn now() -> i64 {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    t.unwrap().as_secs() as i64
}

async fn until(mut f: impl FnMut() -> bool) -> bool {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(40) {
        if f() {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(30)).await;
    }
    false
}

/// 갈래 1: 계획 전에 멈췄으면 같은 요청을 다른 AI 에게 다시 보낸다. 멈춘 답은 이전 판으로 남는다
#[tokio::test(flavor = "multi_thread")]
async fn before_a_plan_the_same_request_goes_to_the_other_ai() {
    let b = Bench::new("resend", &[("claude", "한도\n"), ("codex", "계획\n")]);
    b.first().await;
    let r = b.core.resume(&b.id).unwrap();
    assert_eq!((r.kind, r.state), (Kind::Resend, State::Before));
    b.core.save_draft(&b.id, "쓰던 글");
    b.core.submit(b.hand(ServiceId::Codex), None, None).unwrap();
    b.waiting().await; // '믿고 맡기기'여도 묻는다
    let msgs = b.msgs();
    let mine = &msgs[0];
    assert!(mine.title.contains("Codex"), "{}", mine.title);
    assert_eq!((mine.body.as_str(), mine.versions.len()), (ASK, 1));
    assert_eq!(b.mark().kind, Kind::Resend);
    assert_eq!(b.mark().tried.len(), 1);
    let got = b.got("codex", 1);
    assert!(got.contains(ASK) && !got.contains("이어받은 일"), "{got}");
    let st = b.core.store.lock().unwrap();
    assert_eq!(st.get(&b.id).unwrap().draft, "쓰던 글", "초안은 그대로");
}

/// 갈래 3: 바꾸던 중이면 새 요청으로 잇고, 이미 바뀐 파일·앞 계획·돌린 명령을 알린다. 된 파일은 그대로다
#[tokio::test(flavor = "multi_thread")]
async fn midway_the_other_ai_gets_what_was_done_and_continues() {
    let b = Bench::new(
        "continue",
        &[
            ("claude", "계획\n답\n쓰다한도 가.txt\n"),
            ("codex", "계획\n쓰기 나.txt\n답\n"),
        ],
    );
    b.first().await;
    assert_eq!(b.file("가.txt"), "claude\n");
    let r = b.core.resume(&b.id).unwrap();
    assert_eq!((r.kind, r.state), (Kind::Continue, State::Changed));
    b.core.submit(b.hand(ServiceId::Codex), None, None).unwrap();
    b.waiting().await;
    let got = b.got("codex", 1);
    for part in [
        ASK,
        "앞 AI 의 계획(참고, 지금은 허락 아님)",
        "구현 여기서 멈춤",
        "npm publish",
        r#"새 파일 "가.txt""#,
        "남은 일만 계획하세요",
    ] {
        assert!(got.contains(part), "{part}\n---\n{got}");
    }
    // 앞 계획의 지울 파일·명령은 넘기지 않는다. 화면이 보낸 글도 들어가지 않는다(S7)
    let past = got.split("앞 AI 의 계획").nth(1).unwrap();
    for part in ["옛.txt", "npm test"] {
        assert!(!past.contains(part), "{part}\n---\n{got}");
    }
    assert!(!got.contains("모델표시글"), "{got}");
    let last = b.msgs().into_iter().rfind(|m| m.title.starts_with("나 "));
    assert_eq!(last.unwrap().body, "Codex 로 이어 하기");
    b.pass().await;
    assert_eq!(b.stage("codex", 2), "쓰기", "설계는 앞에서 끝나 건너뛴다");
    let write = b.got("codex", 2);
    assert!(
        write.contains(ASK) && !write.contains("앞 AI 의 계획"),
        "{write}"
    );
    assert_eq!(b.file("가.txt"), "claude\n", "된 파일은 그대로");
    assert_eq!(b.file("나.txt"), "codex\n");
    assert!(b.core.resume(&b.id).is_none(), "끝난 일은 이어받지 않는다");
}

/// 두 번 이어받아도 처음 요청과 첫 AI 가 바꾼 파일이 셋째 AI 에게 간다
#[tokio::test(flavor = "multi_thread")]
async fn a_third_ai_still_gets_the_first_request_and_files() {
    let b = Bench::new(
        "twice",
        &[
            ("claude", "계획\n답\n쓰다한도 가.txt\n"),
            ("codex", "계획\n쓰다한도 나.txt\n"),
            ("gemini", "계획\n"),
        ],
    );
    b.first().await;
    b.core.submit(b.hand(ServiceId::Codex), None, None).unwrap();
    b.pass().await;
    b.core
        .submit(b.hand(ServiceId::Gemini), None, None)
        .unwrap();
    b.waiting().await;
    let got = b.got("gemini", 1);
    for part in [ASK, r#""가.txt""#, r#""나.txt""#, "Claude Code", "Codex"] {
        assert!(got.contains(part), "{part}\n---\n{got}");
    }
    let m = b.mark();
    assert_eq!((m.origin, m.tried.len()), (0, 2));
    let ai = b.core.chat_ai(&b.id).unwrap();
    assert_eq!(
        (ai.service.as_str(), ai.from.as_str()),
        ("Gemini CLI", "Claude Code")
    );
}

/// 갈래 2: 보안 검토만 남았으면 검토만 돈다. 되돌릴 사본·변경 요약·변경 횟수는 그대로다
#[tokio::test(flavor = "multi_thread")]
async fn only_the_safety_check_runs_when_everything_else_is_done() {
    let b = Bench::new(
        "check",
        &[
            ("claude", "계획\n답\n쓰기 가.txt\n한도\n"),
            ("codex", "답\n"),
        ],
    );
    b.first().await;
    let r = b.core.resume(&b.id).unwrap();
    assert_eq!((r.kind, r.state), (Kind::Check, State::Check));
    let facts = || {
        let sums = b.count("변경 요약");
        let st = b.core.store.lock().unwrap();
        let s = st.get(&b.id).unwrap();
        (sums, s.count, s.points())
    };
    let before = facts();
    b.core.submit(b.hand(ServiceId::Codex), None, None).unwrap();
    b.idle().await;
    assert_eq!(facts(), before);
    assert_eq!(b.stage("codex", 1), "읽기");
    let got = b.got("codex", 1);
    assert!(
        got.contains("보안 검토만") && got.contains(r#""가.txt""#),
        "{got}"
    );
    assert!(
        !b.root.join("ctl/codex-받음-2.txt").exists(),
        "검토 한 번만"
    );
    assert!(b.core.resume(&b.id).is_none());
}

/// 이어받은 계획을 거절하면 앞 카드에서 다시 고를 수 있고, 그 차례는 이전 판이 된다
#[tokio::test(flavor = "multi_thread")]
async fn a_declined_plan_can_go_to_another_ai() {
    let b = Bench::new(
        "decline",
        &[
            ("claude", "계획\n답\n쓰다한도 가.txt\n"),
            ("codex", "계획\n"),
            ("gemini", "계획\n"),
        ],
    );
    b.first().await;
    let card = b.core.resume(&b.id).unwrap().card;
    b.core.submit(b.hand(ServiceId::Codex), None, None).unwrap();
    b.waiting().await;
    let busy = b.core.submit(
        Ask {
            handoff: Some(Handoff { card, auto: false }),
            ..b.ask(ServiceId::Gemini, "")
        },
        None,
        None,
    );
    assert!(busy.is_err(), "일하는 중에는 받지 않는다");
    b.core.confirm(&b.id, false, false, false, false);
    b.idle().await;
    assert_eq!(b.core.resume(&b.id).map(|r| r.card), Some(card));
    b.core
        .submit(b.hand(ServiceId::Gemini), None, None)
        .unwrap();
    b.waiting().await;
    let msgs = b.msgs();
    let mine = msgs.iter().rfind(|m| m.title.starts_with("나 ")).unwrap();
    assert_eq!(mine.versions.len(), 1, "거절한 차례는 이전 판");
    assert_eq!(b.count(HANDOFF), 1);
    assert_eq!(b.mark().kind, Kind::Continue);
}

/// 이어받은 계획을 고쳐 달라고 해도 표시가 남고, 사용자가 적은 글이 현재 요청에 간다
#[tokio::test(flavor = "multi_thread")]
async fn revising_the_plan_keeps_the_mark_and_asks_again() {
    let b = Bench::new(
        "revise",
        &[
            ("claude", "계획\n답\n쓰다한도 가.txt\n"),
            ("codex", "계획\n계획\n"),
        ],
    );
    b.first().await;
    b.core.submit(b.hand(ServiceId::Codex), None, None).unwrap();
    b.waiting().await;
    b.core
        .revise(b.ask(ServiceId::Codex, "제목은 파랗게 해 줘"), None, None)
        .unwrap();
    assert!(until(|| b.root.join("ctl/codex-받음-2.txt").exists()).await);
    b.waiting().await;
    let m = b.mark();
    assert!(
        m.revise && m.origin == 0 && m.kind == Kind::Continue,
        "{m:?}"
    );
    let got = b.got("codex", 2);
    let current = got.split("현재 요청").last().unwrap();
    assert!(current.contains("제목은 파랗게 해 줘"), "{got}");
    assert!(got.contains(ASK) && got.contains(r#""가.txt""#), "{got}");
}

/// 이어받은 차례를 다시 보내도 표시가 남고 확인을 받는다(S8)
#[tokio::test(flavor = "multi_thread")]
async fn resending_a_handed_turn_still_asks() {
    let b = Bench::new(
        "again",
        &[
            ("claude", "계획\n답\n쓰다한도 가.txt\n"),
            ("codex", "실패\n계획\n"),
        ],
    );
    b.first().await;
    b.core.submit(b.hand(ServiceId::Codex), None, None).unwrap();
    b.idle().await;
    let msgs = b.msgs();
    let index = msgs
        .iter()
        .rposition(|m| m.title.starts_with("나 "))
        .unwrap();
    let mut again = b.ask(ServiceId::Codex, "Codex 로 이어 하기");
    again.rewind = Some(Rewind { index, body: None });
    b.core.submit(again, None, None).unwrap();
    b.waiting().await;
    assert_eq!(b.mark().kind, Kind::Continue);
    assert!(b.got("codex", 2).contains(r#""가.txt""#));
}

/// 바꾼 것을 되돌린 뒤에는 되돌렸다고 알리고 처음 상태에서 다시 계획한다
#[tokio::test(flavor = "multi_thread")]
async fn after_an_undo_the_next_ai_knows_it() {
    let b = Bench::new(
        "undone",
        &[
            ("claude", "계획\n답\n쓰다한도 가.txt\n"),
            ("codex", "계획\n"),
        ],
    );
    b.first().await;
    b.core.revert(&b.id, None).await.unwrap();
    assert_eq!(b.file("가.txt"), "");
    let r = b.core.resume(&b.id).unwrap();
    assert_eq!((r.kind, r.state), (Kind::Continue, State::Reverted));
    b.core.submit(b.hand(ServiceId::Codex), None, None).unwrap();
    b.waiting().await;
    let got = b.got("codex", 1);
    assert!(got.contains("앞 변경을 되돌렸어요"), "{got}");
}

/// 같은 AI 로 이어 해도 남은 일만 한다. 이 대화의 AI 는 바뀌지 않는다
#[tokio::test(flavor = "multi_thread")]
async fn the_same_ai_continues_too() {
    let b = Bench::new(
        "same",
        &[("claude", "계획\n답\n쓰다한도 가.txt\n한도\n계획\n")],
    );
    b.first().await;
    b.core
        .submit(b.hand(ServiceId::Claude), None, None)
        .unwrap();
    b.waiting().await;
    assert!(b.got("claude", 5).contains(r#""가.txt""#));
    let last = b.msgs().into_iter().rfind(|m| m.title.starts_with("나 "));
    assert_eq!(last.unwrap().body, "이어 하기");
    assert!(b.core.chat_ai(&b.id).is_none());
}

/// 다른 자리의 카드는 받지 않고, 저장하지 못하면 대화가 그대로다
#[tokio::test(flavor = "multi_thread")]
async fn a_wrong_card_or_a_failed_save_changes_nothing() {
    use std::os::unix::fs::PermissionsExt;
    let b = Bench::new("refuse", &[("claude", "계획\n답\n쓰다한도 가.txt\n")]);
    b.first().await;
    let before = b.msgs();
    let mut wrong = b.hand(ServiceId::Codex);
    wrong.handoff = Some(Handoff {
        card: 0,
        auto: false,
    });
    assert!(b.core.submit(wrong, None, None).is_err());
    assert_eq!(b.msgs(), before);
    let data = b.root.join("data");
    let mode = |m| std::fs::set_permissions(&data, std::fs::Permissions::from_mode(m)).unwrap();
    mode(0o500);
    let failed = b.core.submit(b.hand(ServiceId::Codex), None, None);
    mode(0o700);
    assert!(failed.is_err());
    assert_eq!(b.msgs(), before);
    assert!(b.core.chat_ai(&b.id).is_none() && !b.core.is_running(&b.id));
}

/// 후보: 걸린 AI 와 이 일에서 걸린 AI 는 빼고, 메신저 일에는 Codex 를 내지 않는다
#[tokio::test(flavor = "multi_thread")]
async fn offers_skip_used_up_ais() {
    let b = Bench::new(
        "offers",
        &[
            ("claude", "계획\n답\n쓰다한도 가.txt\n"),
            ("codex", "한도\n"),
        ],
    );
    b.first().await;
    let ids = |b: &Bench| -> Vec<ServiceId> {
        b.core.offers(&b.id).into_iter().map(|(s, _)| s).collect()
    };
    assert_eq!(ids(&b), [ServiceId::Codex, ServiceId::Gemini]);
    b.core.submit(b.hand(ServiceId::Codex), None, None).unwrap();
    b.idle().await;
    assert_eq!(
        ids(&b),
        [ServiceId::Gemini],
        "Claude Code 도 아직 안 풀렸다"
    );
}

// ── 자동으로 넘기기 ─────────────────────────────────

fn auto(b: &Bench, card: usize) -> Ask {
    Ask {
        handoff: Some(Handoff { card, auto: true }),
        ..b.ask(ServiceId::Codex, "")
    }
}

/// 고른 AI 를 확인하는 동안 자리를 쥐고, 그동안 온 요청은 대기열에 선다. 넘긴 뒤 또 걸리면 다시 넘기지 않는다
#[tokio::test(flavor = "multi_thread")]
async fn auto_holds_the_place_and_happens_once() {
    let b = Bench::new(
        "auto",
        &[
            ("claude", "계획\n답\n쓰다한도 가.txt\n"),
            ("codex", "계획\n쓰다한도 나.txt\n"),
        ],
    );
    b.pref("auto_handoff", serde_json::json!("Codex"));
    b.core
        .submit(b.ask(ServiceId::Claude, ASK), None, None)
        .unwrap();
    let held = || {
        if b.core
            .live(&b.id)
            .is_some_and(|l| l.status == Status::Waiting)
        {
            b.core.confirm(&b.id, true, false, false, false);
        }
        b.core.handing(&b.id).is_some()
    };
    assert!(until(held).await, "{:#?}", b.titles());
    tokio::time::sleep(Duration::from_millis(300)).await;
    let h = b.core.handing(&b.id).unwrap();
    assert!(b.core.is_running(&b.id));
    assert_eq!(b.core.live(&b.id).unwrap().handing, Some("Codex"));
    assert!(!b.seen.0.lock().unwrap().iter().any(|k| k == "done"));
    let next = b
        .core
        .send_or_queue(b.ask(ServiceId::Claude, "다음 일"), None, None);
    assert!(matches!(next, Ok(Sent::Queued)));
    b.core
        .hand_over(&b.id, h.seq, Ok((auto(&b, h.card), None, None)));
    b.waiting().await;
    assert!(b.mark().auto && b.mark().autoed);
    let last = b.msgs().into_iter().rfind(|m| m.title.starts_with("나 "));
    assert_eq!(last.unwrap().body, "Codex 로 이어 하기 (자동)");
    b.pref("auto_handoff", serde_json::json!("Gemini CLI"));
    b.pass().await;
    assert_eq!(b.card().auto_failed, Some(Why::Once));
}

/// 확인 중에 취소하거나 설정을 바꾸면 넘기지 않는다. 늦게 온 확인 결과는 버린다
#[tokio::test(flavor = "multi_thread")]
async fn auto_stops_when_cancelled_or_changed() {
    for cancel in [true, false] {
        let b = Bench::new(
            if cancel { "cancel" } else { "changed" },
            &[("claude", "한도\n")],
        );
        b.pref("auto_handoff", serde_json::json!("Codex"));
        b.core
            .submit(b.ask(ServiceId::Claude, ASK), None, None)
            .unwrap();
        assert!(until(|| b.core.handing(&b.id).is_some()).await);
        let h = b.core.handing(&b.id).unwrap();
        if cancel {
            b.core.stop(&b.id);
            assert!(!b.core.is_running(&b.id));
        } else {
            b.pref("auto_handoff", serde_json::Value::Null);
        }
        b.core
            .hand_over(&b.id, h.seq, Ok((auto(&b, h.card), None, None)));
        assert!(!b.core.is_running(&b.id));
        assert_eq!(b.count(HANDOFF), 0);
        assert_eq!(b.card().auto_failed, None);
        assert!(b.core.resume(&b.id).is_some(), "카드에서 고를 수 있다");
    }
}

/// 연결이 끊겼으면 까닭을 카드에 남기고 실패로 알린다
#[tokio::test(flavor = "multi_thread")]
async fn auto_leaves_the_reason_when_it_cannot() {
    let b = Bench::new("gone", &[("claude", "한도\n")]);
    b.pref("auto_handoff", serde_json::json!("Codex"));
    b.core
        .submit(b.ask(ServiceId::Claude, ASK), None, None)
        .unwrap();
    assert!(until(|| b.core.handing(&b.id).is_some()).await);
    let h = b.core.handing(&b.id).unwrap();
    b.core.hand_over(&b.id, h.seq, Err(Why::Gone));
    assert_eq!(b.card().auto_failed, Some(Why::Gone));
    assert_eq!(b.card().auto_to.as_deref(), Some("Codex"));
    assert!(b.seen.0.lock().unwrap().iter().any(|k| k == "done"));
}

/// 메신저가 맡긴 일과 풀리는 시각을 모르는 한도는 자동으로 넘기지 않는다. 직접 넘기면 제한이 남는다
#[tokio::test(flavor = "multi_thread")]
async fn auto_never_takes_messenger_work_or_unknown_limits() {
    let b = Bench::new("messenger", &[("claude", "한도\n"), ("gemini", "답\n")]);
    b.pref("auto_handoff", serde_json::json!("Codex"));
    let mut a = b.ask(ServiceId::Claude, ASK);
    a.source = Source::Messenger;
    a.readonly = true;
    b.core.submit(a, None, None).unwrap();
    b.idle().await;
    assert_eq!(b.card().auto_failed, Some(Why::Source));
    assert!(b.card().readonly);
    assert!(b.core.submit(b.hand(ServiceId::Codex), None, None).is_err());
    let mut hand = b.hand(ServiceId::Gemini);
    hand.web = true;
    b.core.submit(hand, None, None).unwrap();
    b.idle().await;
    let m = b.mark();
    assert!(m.readonly && m.source == Source::Messenger, "{m:?}");

    let b = Bench::new("unknown", &[("claude", "한도\n")]);
    b.reset_at(None);
    b.pref("auto_handoff", serde_json::json!("Codex"));
    b.first().await;
    assert_eq!(b.card().auto_failed, Some(Why::Unknown));
}

/// 다시 보내기로도 메신저 일을 Codex 에 넘기지 못한다
#[tokio::test(flavor = "multi_thread")]
async fn messenger_work_never_reaches_codex_by_resending() {
    let b = Bench::new(
        "messenger-again",
        &[("claude", "한도\n"), ("gemini", "답\n")],
    );
    let mut a = b.ask(ServiceId::Claude, ASK);
    a.source = Source::Messenger;
    a.readonly = true;
    b.core.submit(a, None, None).unwrap();
    b.idle().await;
    b.core
        .submit(b.hand(ServiceId::Gemini), None, None)
        .unwrap();
    b.idle().await;
    let again = |service| Ask {
        rewind: Some(Rewind {
            index: 0,
            body: None,
        }),
        ..b.ask(service, ASK)
    };
    let before = b.titles();
    assert!(b.core.submit(again(ServiceId::Codex), None, None).is_err());
    assert_eq!(b.titles(), before);
    b.core.submit(again(ServiceId::Gemini), None, None).unwrap();
    b.idle().await;
    assert!(b.mark().readonly);
}

/// 요청에 붙은 제한은 한도로 끝나든 다른 오류로 끝나든 보통 다시 보내기 뒤에도 남는다
#[tokio::test(flavor = "multi_thread")]
async fn a_requests_limits_stay_however_it_ended() {
    for end in ["한도", "실패"] {
        for (source, readonly) in [
            (Source::Messenger, true),
            (Source::Schedule, true),
            (Source::Kid, false),
        ] {
            let b = Bench::new(
                &format!("limits-{end}-{source:?}"),
                &[("claude", &format!("{end}\n한도\n"))],
            );
            b.pref("auto_handoff", serde_json::json!("Codex"));
            let mut a = b.ask(ServiceId::Claude, ASK);
            a.source = source;
            a.readonly = readonly;
            // 예약은 자동으로 넘길 수 있는 일이라, 끄고 제한만 본다
            if source == Source::Schedule {
                b.pref("auto_handoff", serde_json::Value::Null);
            }
            b.core.submit(a, None, None).unwrap();
            b.idle().await;
            assert!(!b.mark().handed());
            let again = |service| Ask {
                rewind: Some(Rewind {
                    index: 0,
                    body: None,
                }),
                ..b.ask(service, ASK)
            };
            if source == Source::Messenger {
                let before = b.titles();
                assert!(b.core.submit(again(ServiceId::Codex), None, None).is_err());
                assert_eq!(b.titles(), before);
            }
            b.core.submit(again(ServiceId::Claude), None, None).unwrap();
            b.idle().await;
            let card = b.card();
            assert_eq!((card.source, card.readonly), (source, readonly));
            if source != Source::Schedule {
                assert_eq!(card.auto_failed, Some(Why::Source), "{end}");
            }
        }
    }
}

/// 풀리는 시각을 모른 채 넘긴 AI 는 그 일이 끝나면 다음 일에서 되살아나지 않는다
#[tokio::test(flavor = "multi_thread")]
async fn an_ai_for_one_job_does_not_come_back() {
    let b = Bench::new(
        "stale-ai",
        &[
            ("claude", "한도\n한도\n"),
            ("codex", "답\n"),
            ("gemini", "답\n"),
        ],
    );
    b.reset_at(None);
    b.core
        .submit(b.ask(ServiceId::Claude, ASK), None, None)
        .unwrap();
    b.idle().await;
    b.core.submit(b.hand(ServiceId::Codex), None, None).unwrap();
    b.idle().await;
    b.reset_at(Some(now() + 3600));
    b.core
        .submit(b.ask(ServiceId::Claude, "새 일"), None, None)
        .unwrap();
    assert_eq!(b.core.chat_ai(&b.id), None);
    b.idle().await;
    assert_eq!(b.core.chat_ai(&b.id), None);
    b.core
        .submit(b.hand(ServiceId::Gemini), None, None)
        .unwrap();
    b.idle().await;
    assert_eq!(b.core.chat_ai(&b.id).unwrap().service, "Gemini CLI");
}

/// 넘기는 중에 맡긴 요청은 넘기기를 그만두면 멈춘 채로 남아 '지금 보내기'가 보인다
#[tokio::test(flavor = "multi_thread")]
async fn work_queued_while_handing_waits_when_it_is_called_off() {
    for cancel in [true, false] {
        let b = Bench::new(&format!("held-{cancel}"), &[("claude", "한도\n")]);
        b.pref("auto_handoff", serde_json::json!("Codex"));
        b.core
            .submit(b.ask(ServiceId::Claude, ASK), None, None)
            .unwrap();
        assert!(until(|| b.core.handing(&b.id).is_some()).await);
        let h = b.core.handing(&b.id).unwrap();
        b.core
            .send_or_queue(b.ask(ServiceId::Claude, "다음 일"), None, None)
            .unwrap();
        if cancel {
            b.core.stop(&b.id);
        } else {
            b.core.hand_over(&b.id, h.seq, Err(Why::Gone));
        }
        assert!(!b.core.is_running(&b.id));
        assert!(b.core.queued(&b.id).held);
    }
}

/// 자동으로 이어받은 AI 가 다른 까닭으로 실패하면 '넘기지 못했다'고 하지 않는다
#[tokio::test(flavor = "multi_thread")]
async fn a_failure_after_taking_over_is_not_a_failed_handover() {
    for (end, limited) in [("실패", false), ("한도", true)] {
        let b = Bench::new(
            &format!("took-{limited}"),
            &[("claude", "한도\n"), ("codex", &format!("{end}\n"))],
        );
        b.pref("auto_handoff", serde_json::json!("Codex"));
        b.core
            .submit(b.ask(ServiceId::Claude, ASK), None, None)
            .unwrap();
        assert!(until(|| b.core.handing(&b.id).is_some()).await);
        let h = b.core.handing(&b.id).unwrap();
        let a = Ask {
            handoff: Some(Handoff {
                card: h.card,
                auto: true,
            }),
            ..b.ask(ServiceId::Codex, "")
        };
        b.core.hand_over(&b.id, h.seq, Ok((a, None, None)));
        b.idle().await;
        let got = b.core.auto_outcome(&b.id).unwrap();
        assert_eq!((got.took, got.limited), (true, limited));
        assert_eq!(
            (got.from.as_str(), got.ai.as_deref().unwrap()),
            ("Claude Code", "Codex")
        );
        if limited {
            // 같은 AI 라서가 아니라 이미 한 번 넘겨서다
            assert_eq!(b.card().auto_failed, Some(Why::Once));
            assert_eq!(b.core.resting(&b.id)[0].0, "Claude Code");
        }
    }
}

/// 먼저 멈춘 AI 가 풀리는 시각은 지금 고른 계정 것만: AI 마다 한 줄이고, 버튼이 나온 AI 는 뺀다
#[tokio::test(flavor = "multi_thread")]
async fn resting_follows_the_picked_account() {
    let b = Bench::new(
        "resting",
        &[("claude", "한도\n한도\n"), ("codex", "한도\n")],
    );
    let accounts = || calcifer_core::accounts::Accounts::open(&b.root.join("data"));
    let more = |name| accounts().add(ServiceId::Claude, name).unwrap().id.clone();
    let (second, third) = (more("둘째"), more("셋째"));
    b.core
        .submit(b.ask(ServiceId::Claude, ASK), None, None)
        .unwrap();
    b.idle().await;
    let mut h = b.hand(ServiceId::Claude);
    h.account = Some(second.clone());
    b.core.submit(h, None, None).unwrap();
    b.idle().await;
    b.core.submit(b.hand(ServiceId::Codex), None, None).unwrap();
    b.idle().await;
    let names = || -> Vec<String> {
        let got = b.core.resting(&b.id);
        got.into_iter().map(|r| r.0).collect()
    };
    assert_eq!(names(), ["Claude Code"]);
    b.pref("accounts", serde_json::json!({ "Claude Code": second }));
    assert_eq!(names(), ["Claude Code"]);
    b.pref("accounts", serde_json::json!({ "Claude Code": third }));
    assert!(names().is_empty());
    assert!(
        b.core
            .offers(&b.id)
            .iter()
            .any(|o| o.0 == ServiceId::Claude)
    );
}

/// 멈춘 대기열에 남은 계획 수정은 그사이 돈 예약의 제한을 물려받지 않는다
#[tokio::test(flavor = "multi_thread")]
async fn a_held_revision_does_not_take_another_requests_limits() {
    let b = Bench::new("held-revise", &[("claude", "답\n계획\n")]);
    let mut a = b.ask(ServiceId::Claude, "예약한 일");
    a.source = Source::Schedule;
    a.readonly = true;
    b.core.submit(a, None, None).unwrap();
    b.idle().await;
    let mut late = b.ask(ServiceId::Claude, "제목만 바꿔 줘");
    late.revise = true;
    b.core.submit(late, None, None).unwrap();
    b.waiting().await;
    assert_eq!(b.count(HANDOFF), 1, "예약에만 있어요: {:#?}", b.titles());
    b.core.stop(&b.id);
    b.idle().await;
}

/// 읽기만으로 보낸 요청은 읽기만 폴더에서 멈췄어도 그 제한이 남는다. 폴더 설정만이면 남기지 않는다
#[tokio::test(flavor = "multi_thread")]
async fn a_readonly_request_stays_readonly_after_the_folder_is_unlocked() {
    for own in [true, false] {
        let b = Bench::new(&format!("lock-{own}"), &[("claude", "한도\n")]);
        let mut a = b.ask(ServiceId::Claude, ASK);
        a.readonly = own;
        a.locked = true;
        b.core.submit(a, None, None).unwrap();
        b.idle().await;
        assert_eq!(b.card().readonly, own);
    }
}

/// 직접 넘겨받은 계획을 거절한 뒤에는 앞 카드로 저절로 넘어가지 않는다
#[tokio::test(flavor = "multi_thread")]
async fn auto_does_not_fire_after_a_declined_plan() {
    let b = Bench::new(
        "no-refire",
        &[
            ("claude", "계획\n답\n쓰다한도 가.txt\n"),
            ("codex", "계획\n"),
        ],
    );
    b.first().await;
    b.core.submit(b.hand(ServiceId::Codex), None, None).unwrap();
    b.waiting().await;
    b.pref("auto_handoff", serde_json::json!("Gemini CLI"));
    b.core.confirm(&b.id, false, false, false, false);
    b.idle().await;
    assert!(b.core.handing(&b.id).is_none());
    assert_eq!(b.card().auto_failed, None);
}
