//! 가짜 CLI 로 일을 끝까지 돌리는 시험 도구. `handoff.rs`(이슈 481)와 `cross_check.rs`(이슈 482)가 함께 쓴다.
//!
//! 가짜 CLI 셋은 같은 스크립트다. 부를 때마다 받은 글을 `ctl/<이름>-받음-<번호>.txt` 로 남기고,
//! `ctl/<이름>` 의 같은 번호 줄에 적힌 대로 움직인다(줄이 없으면 그냥 답한다):
//! `한도` · `실패` · `계획` · `쓰기 <파일>` · `지우고쓰기 <파일>`(메뉴.txt 를 지움) · `말 <답>`(줄바꿈은 `\n`)
//! · `쓰다한도 <파일>`(명령도 하나 돌린 것으로 알림) · `기다려`

#![allow(dead_code)] // 시험 파일마다 쓰는 것이 다르다

use calcifer_core::engine::ServiceId;
use calcifer_core::run::handoff::{Card, Handoff, Mark};
use calcifer_core::run::{Ask, Calcifer, Event, HANDOFF, LIMIT, Sink, Status};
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
printf '%s\n' "$@" > "$ctl/$me-인자-$n.txt"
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
  지우고쓰기*) rm 메뉴.txt; echo "$me" >> "$file"; text='바꿨어요' ;;
  말*) text=$file ;;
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

pub fn fake_path() {
    static ONCE: OnceLock<()> = OnceLock::new();
    ONCE.get_or_init(|| {
        use std::os::unix::fs::PermissionsExt;
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("bench-cli-{}-{nanos}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        for name in ["claude", "codex", "gemini"] {
            let exe = dir.join(name);
            std::fs::write(&exe, FAKE).unwrap();
            std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let old = std::env::var_os("PATH").unwrap_or_default();
        // SAFETY: 아래 PATH 와 같다. 이 컴퓨터 사용자의 CLI 설정을 읽지 않게 빈 자리를 준다
        unsafe { std::env::set_var("CODEX_HOME", dir.join("codex-home")) };
        // SAFETY: 위와 같다
        unsafe { std::env::set_var("CLAUDE_CONFIG_DIR", dir.join("claude-home")) };
        // SAFETY: 위와 같다
        unsafe { std::env::set_var("GEMINI_CLI_HOME", dir.join("gemini-home")) };
        // SAFETY: 위와 같다. 로그인도 이 컴퓨터 것을 보지 않는다: 빈 홈에 가짜 키를 주면 Gemini 는 늘 준비됨이다
        unsafe { std::env::set_var("HOME", dir.join("home")) };
        // SAFETY: 위와 같다
        unsafe { std::env::set_var("GEMINI_API_KEY", "fake") };
        let mut dirs = vec![dir];
        dirs.extend(std::env::split_paths(&old));
        // SAFETY: 시험 시작 때 한 번, 엔진이 실행 파일을 찾기 전에만 바꾼다
        unsafe { std::env::set_var("PATH", std::env::join_paths(dirs).unwrap()) };
    });
}

#[derive(Clone, Default)]
pub struct Seen(pub Arc<Mutex<Vec<String>>>);
impl Sink for Seen {
    fn send(&self, event: Event) {
        self.0.lock().unwrap().push(event.kind.to_string());
    }
}

/// 대화 하나와 그 가짜 CLI 들
pub struct Bench {
    pub core: Arc<Calcifer>,
    pub id: String,
    pub root: PathBuf,
    pub folder: PathBuf,
    pub seen: Seen,
}

pub const ASK: &str = "가게 안내 페이지를 만들어 줘";

impl Bench {
    /// `lines`: (CLI 이름, 부를 때마다 할 일)
    pub fn new(name: &str, lines: &[(&str, &str)]) -> Bench {
        fake_path();
        let root =
            std::env::temp_dir().join(format!("calcifer-bench-{name}-{}", std::process::id()));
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
    pub fn reset_at(&self, at: Option<i64>) {
        let text = at.map(|t| format!("|{t}")).unwrap_or_default();
        std::fs::write(self.root.join("ctl/풀림"), text).unwrap();
    }
    pub fn pref(&self, key: &str, value: serde_json::Value) {
        let mut p = self.core.prefs.lock().unwrap();
        p.data.insert(key.into(), value);
    }
    /// '믿고 맡기기'로 보낸 요청. 이어받은 차례는 그래도 물어야 한다
    pub fn ask(&self, service: ServiceId, text: &str) -> Ask {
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
    pub fn hand(&self, service: ServiceId) -> Ask {
        let card = self.core.resume(&self.id).expect("이어받을 수 있어요").card;
        Ask {
            handoff: Some(Handoff { card, auto: false }),
            ..self.ask(service, "")
        }
    }
    pub async fn idle(&self) {
        let ok = until(|| !self.core.is_running(&self.id)).await;
        assert!(ok, "끝나야 해요: {:?}", self.core.live(&self.id));
    }
    pub async fn waiting(&self) {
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
    pub async fn first(&self) {
        self.core
            .submit(self.ask(ServiceId::Claude, ASK), None, None)
            .unwrap();
        self.pass().await;
    }
    /// 끝날 때까지, 물으면 허락한다(지울 파일은 허락하지 않음)
    pub async fn pass(&self) {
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
    pub fn msgs(&self) -> Vec<Message> {
        let st = self.core.store.lock().unwrap();
        st.get(&self.id).unwrap().messages.clone()
    }
    pub fn titles(&self) -> Vec<String> {
        let line = |m: &Message| {
            let body: String = m.body.chars().take(60).collect();
            format!("{} | {body}", m.title)
        };
        self.msgs().iter().map(line).collect()
    }
    pub fn count(&self, title: &str) -> usize {
        self.msgs().iter().filter(|m| m.title == title).count()
    }
    pub fn mark(&self) -> Mark {
        let msgs = self.msgs();
        let m = msgs.iter().rfind(|m| m.title == HANDOFF).expect("표시");
        serde_json::from_str(&m.body).unwrap()
    }
    pub fn card(&self) -> Card {
        let msgs = self.msgs();
        let m = msgs.iter().rfind(|m| m.title == LIMIT).expect("한도 카드");
        serde_json::from_str(&m.body).unwrap()
    }
    /// `cli` 가 `n` 번째로 받은 글
    pub fn got(&self, cli: &str, n: usize) -> String {
        let p = self.root.join(format!("ctl/{cli}-받음-{n}.txt"));
        std::fs::read_to_string(&p).unwrap_or_else(|_| panic!("{cli} 를 {n}번 부르지 않았어요"))
    }
    pub fn stage(&self, cli: &str, n: usize) -> String {
        std::fs::read_to_string(self.root.join(format!("ctl/{cli}-단계-{n}.txt")))
            .unwrap_or_default()
    }
    /// `cli` 를 `n` 번째로 부른 인자
    pub fn args(&self, cli: &str, n: usize) -> String {
        std::fs::read_to_string(self.root.join(format!("ctl/{cli}-인자-{n}.txt")))
            .unwrap_or_default()
    }
    /// `cli` 를 부른 횟수
    pub fn calls(&self, cli: &str) -> usize {
        let there = |n: &usize| self.root.join(format!("ctl/{cli}-받음-{n}.txt")).exists();
        (1..).take_while(there).count()
    }
    pub fn file(&self, name: &str) -> String {
        std::fs::read_to_string(self.folder.join(name)).unwrap_or_default()
    }
}

impl Drop for Bench {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.root).ok();
    }
}

pub fn now() -> i64 {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    t.unwrap().as_secs() as i64
}

pub async fn until(mut f: impl FnMut() -> bool) -> bool {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(40) {
        if f() {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(30)).await;
    }
    false
}
