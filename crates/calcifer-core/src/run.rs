//! 대화별 실행. 설계서 「실행 구조」.
//!
//! - [`Calcifer`] 가 기록(sessions.json)·화면 설정·지금 도는 실행([`Run`])을 함께 쥔다.
//! - 보내기는 tokio 작업 하나를 띄우고 바로 돌아온다. 같은 대화에서 다시 보내기는 끝날 때까지 막는다.
//! - 변경 확인은 대화 안 카드로 묻고 `oneshot` 을 기다린다. 앱을 끄면 "그대로 두기"로 끝난다.
//! - 쓰는 단계와 되돌리기는 폴더 잠금([`FolderLocks`])을 잡는다. 다른 대화가 같은 폴더를 쓰면 기다린다.
//! - 화면에는 작은 알림([`Event`])만 보내고, 화면은 필요한 내용을 다시 읽는다.

use crate::engine::{self, Activity, Role, ServiceId, StageRequest, Stop, Usage};
use crate::snapshot::{self, Snapshot};
use crate::spot::{Root, Spot};
use crate::store::{Message, Prefs, Session, Store};
use crate::tr;
use crate::view;

pub mod check;
pub mod grants;
pub mod handoff;
mod queue;
pub use check::OPINION;
pub use handoff::HANDOFF;
pub use queue::{QUEUE_MAX, QueueView, QueuedItem, Sent, Taken};
use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;
use tokio::sync::{Notify, oneshot};

pub const MINE: &str = "나"; // i18n-ok: 대화 기록 제목(저장·비교)
pub const ANSWER: &str = "답변"; // i18n-ok: 대화 기록 제목(저장·비교)
pub const PLAN: &str = "변경 계획"; // i18n-ok: 대화 기록 제목(저장·비교)
/// 읽기만 폴더에서 AI 가 바꾸자고 했을 때(이슈 140)
pub fn locked_note() -> &'static str {
    tr!(
        "이 폴더는 '읽기만'이라 파일을 바꾸지 않았어요. 바꾸려면 폴더 지침에서 끄고 다시 보내 주세요."
    )
}
pub const NOTE: &str = "안내"; // i18n-ok: 대화 기록 제목(저장·비교)
pub const LOG: &str = "작업 내역"; // i18n-ok: 대화 기록 제목(저장·비교)
pub const SUMMARY: &str = "변경 요약"; // i18n-ok: 대화 기록 제목(저장·비교)
pub const REVERT: &str = "되돌리기"; // i18n-ok: 대화 기록 제목(저장·비교)
pub const FAILED: &str = "요청 확인 실패"; // i18n-ok: 대화 기록 제목(화면이 비교)
pub const REMEMBERED: &str = "기억했어요: "; // i18n-ok: 저장된 안내 글을 starts_with 로 다시 찾음
/// AI 에게 참고로 넘긴 같은 폴더의 지난 대화(이슈 138). 본문은 줄마다 `id\t제목`
pub const RECALLED: &str = "참고한 대화"; // i18n-ok: 대화 기록 제목(저장·비교)
/// 사용량 한도 카드(#120 P1-5). 본문은 `handoff::Card`: {"service": 이름, "resets_at": 유닉스 초 또는 null, …}
pub const LIMIT: &str = "한도"; // i18n-ok: 대화 기록 제목(저장·비교)
/// 요청마다 AI 에게 넘기는 지난 기록의 끝 글자 수(이슈 131). 화면의 대화 상태 칸도 이 값으로 잰다(이슈 300)
pub const CONTEXT_CHARS: usize = 10_000;
const REPORT_CHARS: usize = 5_000;

/// 화면에 보이는 대화 상태(#96).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Idle,
    Running,
    /// 변경 확인 대기(물음표)
    Waiting,
    /// 같은 폴더를 다른 대화가 쓰는 중
    Queued,
    /// 끝났고 아직 안 봄(초록 체크)
    Unread,
    Failed,
}

/// 지금 도는 실행의 화면용 상태.
#[derive(Clone, Debug, Serialize)]
pub struct Live {
    pub status: Status,
    /// 지금 단계 이름("요청 확인", "구현" …)
    pub stage: String,
    /// 단계 번호(1부터)와 전체 단계 수. 질문만 할 때는 0
    pub step: usize,
    pub steps: usize,
    /// 지금 단계에서 쓴 도구
    pub activities: Vec<Activity>,
    /// 확인 카드에 붙일 말(사본을 못 만들었을 때 등)
    pub note: String,
    /// 변경 단계 이름들(확인 카드에 보임)
    pub plan: Vec<String>,
    /// 이 확인에서 시작을 고르면 '확인한 뒤에만' 연결 도구도 열리는지(꼼꼼히, 이슈 452). 확인 카드가 알린다
    pub tools: bool,
    /// 자동으로 넘기는 중이면 넘겨받을 AI 이름(이슈 481). 아직 아무것도 보내지 않았고 취소할 수 있다
    pub handing: Option<&'static str>,
    /// 만든 AI 가 아닌 AI 가 안전 점검을 하면(할 예정이면) 그 이름(이슈 482)
    pub checker: Option<&'static str>,
    /// 점검에서 나온 것을 만든 AI 에게 묻는 중이면 그 이름
    pub asking: Option<&'static str>,
    /// '믿고 맡기기'인데 계획을 보여 주는 까닭: 앞 점검에서 지적한 다른 AI 이름. 그 지적이 맥락으로 간다
    pub wary: Option<String>,
    pub started: u64,
}

impl Live {
    fn new() -> Self {
        Live {
            status: Status::Running,
            stage: "요청 확인".into(), // i18n-ok: 단계 이름(화면이 비교)
            step: 0,
            steps: 0,
            activities: vec![],
            note: String::new(),
            plan: vec![],
            tools: false,
            handing: None,
            checker: None,
            asking: None,
            wary: None,
            started: now_secs(),
        }
    }
}

pub fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// 변경 확인 카드의 답(이슈 140·150·452): 시작할지, 계획에 적힌 파일을 지워도 되는지, 적힌 명령을 돌려도 되는지,
/// 적힌 '연결한 도구로 할 일'까지 해도 되는지
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Answer {
    pub yes: bool,
    pub delete: bool,
    pub run: bool,
    pub tools: bool,
    /// 계획을 고쳐 달라는 글이 뒤따른다(이슈 483): 바꾸지 않고 끝내며 그렇게 남긴다
    pub revise: bool,
}

struct Run {
    stop: Stop,
    confirm: Option<oneshot::Sender<Answer>>,
    /// 지금 기다리는 확인의 번호(`TICKETS`). 휴대폰 답은 이 번호가 같을 때만 받는다(이슈 418)
    ticket: u64,
    /// 자동으로 넘길 AI 를 확인하는 동안 쥔 자리(이슈 481). 도는 작업은 없다
    handing: Option<handoff::Handing>,
    live: Live,
}

/// 확인 대기 번호. 앱이 켜진 동안 늘어나기만 해서, 같은 대화·같은 자리에 새 계획이 와도(고쳐 보내기) 번호가 다르다
static TICKETS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

impl Run {
    fn new() -> Run {
        Run {
            stop: Stop::new(),
            confirm: None,
            ticket: 0,
            handing: None,
            live: Live::new(),
        }
    }

    fn handing(h: handoff::Handing) -> Run {
        let mut run = Run::new();
        run.live.stage = "넘기기".into(); // i18n-ok: 단계 이름(화면이 비교)
        run.live.handing = Some(engine::service(h.service).name);
        run.handing = Some(h);
        run
    }
}

/// 화면으로 보내는 알림. kind: "live"(진행 상태만. 화면은 대화 전체를 다시 읽지 않는다, 이슈 421), "messages"(대화 내용·단추), "list"(목록), "usage"(요금제 한도 새 값),
/// "changed"(이번 요청이 폴더 파일을 바꿈. 앱이 그 대화의 미리보기 창을 새로 고친다, 이슈 141).
#[derive(Clone, Debug, Serialize)]
pub struct Event {
    pub id: String,
    pub kind: &'static str,
}

pub trait Sink: Send + Sync + 'static {
    fn send(&self, event: Event);
}

/// 도구 연결 한 벌(connections 가 만든다).
#[derive(Clone, Debug, Default)]
pub struct LinkSet {
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    pub paths: Vec<PathBuf>,
    /// 컴퓨터 앱 조작 연결이 있는 쓰기 단계의 (단계 표, 조작할 번들 ID). 이 연결 묶음으로 도는 단계 동안만
    /// 앱 조작 도우미에 등록해, 도우미가 "계획을 확인받은 단계"를 직접 가린다(이슈 310)
    pub desktop_stage: Option<(String, Vec<String>)>,
    /// 확인한 뒤에만 쓰는 도구("연결: 도구, 도구"). 쓰기 단계 묶음에만 담고, 질문 단계에서 AI 에게 알린다(이슈 452)
    pub asks: Vec<String>,
}

/// 다시 보낼 자리: 메시지 번호와 그 자리에 있어야 할 요청 글(주면 다를 때 거절).
#[derive(Clone, Debug)]
pub struct Rewind {
    pub index: usize,
    pub body: Option<String>,
}

/// 보내기 요청.
#[derive(Clone, Debug)]
pub struct Ask {
    pub id: String,
    pub text: String,
    pub service: ServiceId,
    pub model: Option<String>,
    /// 말풍선 아래 보일 이름("Opus 5.5", "기본 모델")
    pub model_label: String,
    pub effort: String,
    /// 보관한 첨부(경로, 사진인지)
    pub files: Vec<(PathBuf, bool)>,
    /// 첨부 사본 폴더
    pub dirs: Vec<PathBuf>,
    /// 첨부 안내 글(attach::describe)
    pub files_note: String,
    /// 이번 요청에만 붙는 안내(ADVISE·CHECKUP)
    pub guide: String,
    /// 답을 받기만 하고 바꾸지 않는다(스킬·에이전트 점검)
    pub readonly: bool,
    /// 기억한 취향(답변 단계에만 붙는다)
    pub taste: String,
    /// 답 말투(이슈 133)와 조사 안내(이슈 128). 기억과 따로 두어 기억을 꺼도 남는다(이슈 449)
    pub tone: String,
    /// 이 폴더 지침(folders::prompt, 이슈 137). 모든 단계 요청 맨 앞에 붙는다
    pub folder_note: String,
    /// 폴더 설정에서 '읽기만'으로 둔 폴더(이슈 140). 바꾸자는 답에 까닭을 알린다. 요청 자신의 제한인 readonly 와 섞지 않는다
    pub locked: bool,
    /// 확인 방식 '믿고 맡기기'(이슈 149): 계획 확인 없이 바로 바꾼다. 지울 파일·돌릴 명령·연결한 도구로 할 일이 있거나 되돌릴 사본이 없으면 그때만 묻는다
    pub trust: bool,
    /// 답에서 새 취향을 받을지
    pub remember: bool,
    /// 같은 폴더의 지난 대화를 찾아 참고로 넘길지(이슈 138, 기억이 켜져 있을 때)
    pub recall: bool,
    /// 이 요청을 보낼 때 허락돼 있던 연결·사이트·앱(이슈 422). 맡겨 둔 요청을 꺼낼 때 지금 허락과 견준다
    pub grants: grants::Grants,
    pub read_links: LinkSet,
    pub write_links: LinkSet,
    pub extensions: bool,
    /// 질문 단계에서 웹 검색(설정 › 일반, #127)
    pub web: bool,
    /// 이 자리의 내 요청부터 새 판으로 다시 보낸다. 그 뒤 기록은 이전 판으로 남는다(#129)
    pub rewind: Option<Rewind>,
    /// 확인 카드에서 허락한 명령(이슈 150). 보낼 때는 비어 있고, 허락을 받으면 바꾸는 단계에만 채워 넘긴다
    pub commands: Vec<String>,
    /// 고른 계정 id(#252). None 이면 기본 계정
    pub account: Option<String>,
    /// 한도로 멈춘 일을 이어받는 요청(이슈 481). 글과 첨부는 엔진이 기록에서 채운다
    pub handoff: Option<handoff::Handoff>,
    /// 바로 앞 계획을 고쳐 달라는 요청(이슈 483)
    pub revise: bool,
    /// 어디서 온 요청인지(이슈 481)
    pub source: handoff::Source,
}

impl Ask {
    /// 답만 하고 파일을 바꾸지 않는 요청인지
    pub fn reads_only(&self) -> bool {
        self.readonly || self.locked
    }
}

/// 기록한 요청을 돌리는 데 쓸 것
struct Recorded {
    folder: PathBuf,
    number: i64,
    ctx: String,
    /// 참고한 지난 대화가 없는 맥락(점검을 맡은 다른 AI 에게, 이슈 482)
    bare: String,
    /// [`Live::wary`]
    wary: Option<String>,
    /// 이어받은 차례면 AI 에게 넘길 참고 자료
    brief: Option<handoff::Brief>,
    /// 이 일의 설계를 앞에서 끝냈다: 설계 단계를 건너뛴다
    designed: bool,
}

/// `Calcifer::request` 가 도는 데 쓸 것
struct Job {
    number: i64,
    /// 질문 단계에 넘길 맥락
    ctx: String,
    bare: String,
    wary: Option<String>,
    /// 승인 뒤 단계에 넘길 맥락. 없으면 `ctx`
    write: Option<String>,
    designed: bool,
    /// 앞 차례의 변경을 지금 되돌릴 수 있는 이어받은 일: 새 사본을 못 뜨면 그것까지 잃는다고 알린다
    keeps: bool,
}

/// 답에서 받은 기억 줄을 저장하고 저장된 글을 돌려준다(memory 가 맡는다).
pub type Remember = Arc<dyn Fn(&[String]) -> Vec<String> + Send + Sync>;
/// 답 끝 기억 표식 줄을 떼어 (답, 기억 줄)로(memory::take).
pub type TakeNotes = fn(&str) -> (String, Vec<String>);
/// 승인한 변경이 끝난 뒤 폴더에서 할 일(스킬 설치 등). 대화에 남길 안내를 돌려준다.
pub type AfterChange = Arc<dyn Fn(&Path) -> Option<String> + Send + Sync>;

/// 같은 폴더(또는 서로 안에 든 폴더)를 쓰는 대화를 한 번에 하나로.
#[derive(Default)]
pub struct FolderLocks {
    held: Mutex<Vec<(PathBuf, String)>>,
    notify: Notify,
}

fn norm(p: &Path) -> PathBuf {
    std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf())
}

impl FolderLocks {
    /// 이름이 `prefix` 로 시작하는 잠금이 있는지(되돌리는 중인 대화 찾기)
    fn held_by(&self, prefix: &str) -> bool {
        self.held
            .lock()
            .unwrap()
            .iter()
            .any(|(_, who)| who.starts_with(prefix))
    }
    /// 기다리지 않고 잡아 본다. 돌려준 것을 놓으면(중간에 돌아가도) 잠금이 풀린다(이슈 426)
    fn hold(&self, folder: &Path, id: String) -> Option<Held<'_>> {
        self.try_take(folder, &id)
            .then_some(Held { locks: self, id })
    }
    fn try_take(&self, folder: &Path, id: &str) -> bool {
        let mut held = self.held.lock().unwrap();
        let f = norm(folder);
        if held
            .iter()
            .any(|(p, who)| who != id && snapshot::same_place(p, &f))
        {
            return false;
        }
        held.push((f, id.to_string()));
        true
    }
    /// 잠금을 잡을 때까지 기다린다. `waiting` 은 처음 막혔을 때 한 번 부른다.
    pub async fn take(
        &self,
        folder: &Path,
        id: &str,
        mut waiting: impl FnMut(),
        stop: &Stop,
    ) -> bool {
        let mut told = false;
        loop {
            let n = self.notify.notified();
            if self.try_take(folder, id) {
                return true;
            }
            if stop.is_stopped() {
                return false;
            }
            if !told {
                waiting();
                told = true;
            }
            tokio::select! { _ = n => {}, _ = stop.wait() => {} }
        }
    }
    pub fn release(&self, id: &str) {
        // 끝맺음(Drop)에서도 불리므로 여기서는 패닉을 내지 않는다
        self.held
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|(_, who)| who != id);
        self.notify.notify_waiters();
    }
}

/// `FolderLocks::hold` 로 잡은 잠금
struct Held<'a> {
    locks: &'a FolderLocks,
    id: String,
}

impl Drop for Held<'_> {
    fn drop(&mut self) {
        self.locks.release(&self.id);
    }
}

/// 잇따른 변경을 모아 한 번 쓰는 간격(이슈 429)
const SAVE_WAIT: std::time::Duration = std::time::Duration::from_millis(500);

/// 미뤄 둔 저장을 지금 쓴다. 파일을 쓰는 동안에는 기록 잠금을 쥐지 않는다
fn flush(store: &Mutex<Store>) {
    let Some(text) = store.lock().unwrap().take_dirty() else {
        return;
    };
    if text.write().is_err() {
        store.lock().unwrap().mark();
    }
}

/// 도는 요청 하나의 끝맺음을 맡는다(이슈 426). 잘 끝나면 `finish`, 도중에 끊기면(패닉) Drop 이 자리(`runs`)와 폴더 잠금을
/// 놓아 그 대화와 폴더가 '작업 중'으로 남지 않게 한다. 출시판은 패닉이면 앱이 꺼지므로(`panic = "abort"`) 이 길은 개발판에서만 돈다
struct RunGuard {
    me: Arc<Calcifer>,
    id: String,
    folder: PathBuf,
    /// 시작할 때 마지막 변경 사본. 끊겼을 때 이번 요청이 사본을 새로 떴는지 본다
    before: Option<PathBuf>,
    ended: bool,
}

impl RunGuard {
    fn finish(mut self, ok: bool) {
        self.ended = true;
        self.me.end(&self.id, &self.folder, ok);
    }
}

impl Drop for RunGuard {
    fn drop(&mut self) {
        if self.ended {
            return;
        }
        // 풀리는 중에 잠금을 잡다 또 패닉하면 앱이 꺼진다. 정리는 새 작업에 맡긴다
        let (me, id, folder) = (Arc::clone(&self.me), self.id.clone(), self.folder.clone());
        let before = self.before.take();
        self.me.rt.spawn(async move {
            me.stop_of(&id).kill(); // 남은 AI 프로세스
            me.wrote(&folder);
            me.push(
                &id,
                Message::new(
                    FAILED,
                    tr!("예기치 않은 문제로 멈췄어요. 다시 보내 보세요."),
                ),
            );
            // 바꾸던 중이었으면 무엇이 바뀌었는지와 되돌리기를 남긴다
            if me.newest_point(&id).map(|s| s.place) != before {
                me.summarize(&id, &folder);
            }
            me.end(&id, &folder, false);
        });
    }
}

/// 엔진 전체 상태. 앱은 이것 하나를 들고 명령에서 부른다.
pub struct Calcifer {
    pub base: PathBuf,
    pub store: Arc<Mutex<Store>>,
    /// 미뤄 둔 저장이 예약돼 있는지(이슈 429)
    saving: Arc<std::sync::atomic::AtomicBool>,
    pub prefs: Mutex<Prefs>,
    runs: Mutex<HashMap<String, Run>>,
    /// 일하는 중에 맡겨 둔 다음 요청(이슈 208). 잠글 때는 runs 다음에
    queue: Mutex<HashMap<String, queue::Waiting>>,
    /// 안전 점검을 맡겼다가 한도에 걸린 AI 와 풀리는 시각(이슈 482). 앱을 켜 둔 동안만 기억한다
    check_hits: Mutex<Vec<handoff::Hit>>,
    locks: FolderLocks,
    open: Mutex<Option<String>>,
    /// Calcifer 창이 앞에 있는지. 다른 앱을 보는 동안 끝난 답은 열어 둔 대화여도 '새 답'으로 남긴다(이슈 303)
    watching: std::sync::atomic::AtomicBool,
    sink: Box<dyn Sink>,
    pub take_notes: TakeNotes,
    /// 기억(memory.json). 맡겨 둔 요청을 꺼낼 때 다시 본다(이슈 449). 앱이 켤 때 넣는다
    pub memory: Option<Arc<Mutex<crate::memory::Book>>>,
    /// 실행을 띄울 런타임. 부르는 쪽 스레드의 맥락에 기대지 않게 들고 있다(Tauri 의 동기 명령은 런타임 밖에서 돈다, 코드 리뷰)
    rt: tokio::runtime::Handle,
    /// 폴더를 바꾼 기록(번호, 폴더). 확인 전에 뜬 사본이 그사이 다른 대화의 변경으로 낡았는지 본다(코드 리뷰)
    writes: Mutex<(u64, Vec<(u64, PathBuf)>)>,
}

/// 믿고 맡기기로 확인 없이 시작했을 때 남기는 안내(이슈 149)
pub fn trust_note() -> &'static str {
    tr!(
        "확인 방식이 '믿고 맡기기'라서 바로 바꿔요. 끝난 뒤 '변경 되돌리기'로 돌릴 수 있어요. 설정 › 일반 › 확인 방식에서 바꿀 수 있어요."
    )
}

/// 단계 계획: 0 이면 답만, 아니면 설계·구현(+세 번째마다 유지보수)·보안 검토(1.x plan).
pub fn plan(number: i64) -> Vec<Role> {
    if number == 0 {
        return vec![Role::Chat];
    }
    let mut v = vec![Role::Design, Role::Build];
    if number % 3 == 0 {
        v.push(Role::Care);
    }
    v.push(Role::Check);
    v
}

/// 내 요청 말풍선인지
fn is_mine(m: &Message) -> bool {
    m.title == MINE || m.title.starts_with(&format!("{MINE} "))
}

/// `index` 의 내 요청과 그 뒤 기록을 떼어 낸다. 돌려주는 것은 모든 판(지금 보이던 판을 제 순서 `at` 에
/// 끼운 목록)이고, messages 에는 그 앞까지만 남는다.
/// `body` 를 주면 그 자리 요청 글이 같을 때만 뗀다(판을 바꾼 뒤 낡은 자리로 엉뚱한 요청을 밀지 않게).
fn rewind(
    messages: &mut Vec<Message>,
    index: usize,
    body: Option<&str>,
) -> Result<Vec<crate::store::Version>, String> {
    let found = messages
        .get(index)
        .is_some_and(|m| is_mine(m) && body.is_none_or(|b| m.body == b));
    if !found {
        return Err(tr!("다시 보낼 요청을 찾지 못했어요. 대화가 바뀌었을 수 있어요.").into());
    }
    let mut tail = messages.split_off(index);
    let mut mine = tail.remove(0);
    let mut all = std::mem::take(&mut mine.versions);
    let at = mine.at.min(all.len());
    mine.at = 0;
    // 판 안에 판이 너무 깊어지면 기록을 읽지 못하므로 안쪽은 겹 한도까지만 남긴다
    crate::store::trim_nest(&mut tail, crate::store::MAX_NEST - 1);
    all.insert(at, crate::store::Version { mine, after: tail });
    Ok(all)
}

/// 참고로 넘길 지난 대화 하나(이슈 138)
#[derive(Debug, Clone, PartialEq)]
pub struct Recalled {
    pub id: String,
    pub title: String,
    /// AI 에게 넘길 글(그 대화의 요청과 가장 잘 맞는 답 앞부분)
    pub text: String,
}

const RECALL_MAX: usize = 2;
const RECALL_CHARS: usize = 600;
/// 낱말 겹침을 셀 때 뺄 흔한 말
// i18n-ok-begin: 사용자가 쓴 한국어 요청에서 낱말을 거르는 목록(검색)
const RECALL_SKIP: &[&str] = &[
    "해줘",
    "해 줘",
    "주세요",
    "해주세요",
    "이거",
    "그거",
    "저거",
    "지금",
    "다시",
    "그리고",
    "어떻게",
    "무엇",
    "뭐야",
    "알려",
    "있어",
    "없어",
    "좀",
    "만들어",
    "정리해",
    "써줘",
    "보여줘",
];
// i18n-ok-end

/// 요청 글에서 찾을 낱말: 두 글자 이상, 흔한 말 빼고, 끝 한 글자(조사)를 뗀 꼴도 함께 본다.
fn recall_words(text: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for w in text.split(|c: char| !c.is_alphanumeric()) {
        let w = w.to_lowercase();
        let n = w.chars().count();
        if n < 2 || RECALL_SKIP.contains(&w.as_str()) {
            continue;
        }
        // '메뉴판을' → '메뉴판'(한국어 조사), 영어·숫자는 그대로
        let stem: String = if n >= 3 && w.chars().last().is_some_and(|c| !c.is_ascii()) {
            w.chars().take(n - 1).collect()
        } else {
            w
        };
        if !out.contains(&stem) {
            out.push(stem);
        }
    }
    out
}

/// 같은 폴더의 다른 대화 중 요청 낱말이 잘 겹치는 것을 최대 두 개 고른다(AI 호출 없이, 이슈 138).
/// 기록 남기지 않는 대화는 고르지 않는다. 낱말이 둘 이상, 그리고 요청 낱말의 3분의 1 이상 겹쳐야 한다.
pub fn recall(sessions: &[Session], me: &str, folder: &str, text: &str) -> Vec<Recalled> {
    let words = recall_words(text);
    if words.len() < 2 {
        return vec![];
    }
    let need = 2.max(words.len().div_ceil(3));
    let mut scored: Vec<(usize, u64, Recalled)> = sessions
        .iter()
        .filter(|s| s.id != me && s.folder == folder && !s.secret() && !s.messages.is_empty())
        .filter_map(|s| {
            let said = |m: &Message| m.title == ANSWER || m.title.starts_with(MINE);
            let all: String = s
                .messages
                .iter()
                .filter(|m| said(m))
                .map(|m| m.body.to_lowercase())
                .collect::<Vec<_>>()
                .join("\n");
            let hits = words.iter().filter(|w| all.contains(w.as_str())).count();
            if hits < need {
                return None;
            }
            // 가장 잘 맞는 답과 그 앞 요청을 넘긴다
            let best = s
                .messages
                .iter()
                .enumerate()
                .filter(|(_, m)| m.title == ANSWER)
                .max_by_key(|(_, m)| {
                    let b = m.body.to_lowercase();
                    words.iter().filter(|w| b.contains(w.as_str())).count()
                })?;
            let asked = s.messages[..best.0]
                .iter()
                .rev()
                .find(|m| m.title.starts_with(MINE))
                .map(|m| m.body.chars().take(200).collect::<String>())
                .unwrap_or_default();
            let answer: String = best.1.body.chars().take(RECALL_CHARS).collect();
            Some((
                hits,
                s.updated(),
                Recalled {
                    id: s.id.clone(),
                    title: s.title.clone(),
                    text: format!("요청: {asked}\n답: {answer}"), // i18n-ok: AI 에게 보내는 글
                },
            ))
        })
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)));
    scored
        .into_iter()
        .take(RECALL_MAX)
        .map(|(_, _, r)| r)
        .collect()
}

/// '요약하고 이어가기'로 보내는 요청 글(이슈 131). 이 요청부터 뒤만 맥락으로 쓴다.
// i18n-ok: AI 에게 보내는 요청이자 기록에서 다시 찾는 글
pub const SUMMARY_ASK: &str = "지금까지 나눈 대화를 다음에 이어서 일할 수 있게 요약해 주세요. 정한 것, 만든 파일, 남은 일, 제 취향을 빠짐없이 짧은 목록으로 적어 주세요.";

/// 맥락에 넣는 기록: 마지막 '요약하고 이어가기' 요청부터(없으면 처음부터).
fn since_summary(messages: &[Message]) -> &[Message] {
    let at = messages
        .iter()
        .rposition(|m| is_mine(m) && m.body == SUMMARY_ASK)
        .unwrap_or(0);
    &messages[at..]
}

/// 지금 맥락으로 넘길 지난 기록의 글자 수(요약하고 이어가기 뒤부터, 이슈 300). `CONTEXT_CHARS` 를 넘으면 앞부분은 잘린다
pub fn context_used(messages: &[Message]) -> usize {
    context_lines(messages)
        .iter()
        .map(|l| l.chars().count() + 1)
        .sum()
}

/// 대화 길이 단계(이슈 131): 0 짧음, 1 길어지는 중(맥락 한도의 60% 넘음), 2 앞부분을 AI 가 못 봄.
pub fn context_level(messages: &[Message]) -> u8 {
    let n = context_used(messages);
    if n > CONTEXT_CHARS {
        2
    } else if n * 10 > CONTEXT_CHARS * 6 {
        1
    } else {
        0
    }
}

fn context_lines(messages: &[Message]) -> Vec<String> {
    let messages = since_summary(messages);
    let foreign = check::foreign(messages);
    messages
        .iter()
        .enumerate()
        .filter(|(_, m)| {
            m.title != LOG
                && m.title != LIMIT
                && m.title != RECALLED
                && m.title != HANDOFF
                && m.title != OPINION
                && !(m.title == NOTE && m.body.starts_with(REMEMBERED))
        })
        .filter_map(|(i, m)| {
            // 다른 AI 의 점검 보고서는 확인받지 않은 지적만 자료로 넘긴다(이슈 482)
            if let Some(f) = foreign.iter().find(|f| f.at == i) {
                return f.line();
            }
            let names: Vec<String> = m
                .files
                .iter()
                .filter_map(|f| {
                    Path::new(f)
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                })
                .collect();
            let att = if names.is_empty() {
                String::new()
            } else {
                format!(" (첨부: {})", names.join(", ")) // i18n-ok: AI 맥락
            };
            Some(format!("{} {}{att}", m.title, m.body))
        })
        .collect()
}

/// 이전 기록 → 요청 맥락(1.x 와 같은 꼴). 작업 내역과 기억 안내 줄은 넣지 않는다.
/// '요약하고 이어가기'를 했으면 그 요약부터만 넣는다(이슈 131).
pub fn context(messages: &[Message], text: &str, files_note: &str) -> String {
    // i18n-ok-begin: AI 맥락
    format!(
        "이전 기록\n{}\n현재 요청\n{text}{files_note}",
        history(messages)
    )
    // i18n-ok-end
}

/// 점검을 맡은 다른 AI 에게 줄 기록(이슈 482): 앞 차례의 허락이 이번 허락으로 읽히지 않게
/// 계획에서는 명령·지우기·연결 도구 목록을 떼고, 무엇을 허락했는지 적힌 안내는 뺀다
fn without_grants(messages: &[Message]) -> Vec<Message> {
    let kept = messages.iter().filter(|m| m.title != NOTE);
    kept.map(|m| {
        let mut m = m.clone();
        if m.title == PLAN {
            m.body = handoff::plan_only(&m.body);
        }
        m
    })
    .collect()
}

/// 맥락으로 넘길 지난 기록의 끝 `CONTEXT_CHARS` 글자
fn history(messages: &[Message]) -> String {
    let joined = context_lines(messages).join("\n");
    let cut = joined
        .char_indices()
        .rev()
        .nth(CONTEXT_CHARS - 1)
        .map(|(i, _)| i)
        .unwrap_or(0);
    joined[cut..].to_string()
}

/// 작업 내역 한 단계(기록에는 JSON 으로 남긴다).
#[derive(Clone, Debug, Serialize, serde::Deserialize, Default)]
pub struct StageLog {
    pub stage: String,
    pub seconds: u64,
    pub tokens: u64,
    pub cost: f64,
    pub items: Vec<Activity>,
    pub denied: Vec<String>,
    pub failed: bool,
    /// 이 단계에서 AI 가 읽어 낸 첨부(원본 경로, 이슈 139). 첨부가 없던 단계·예전 기록은 None
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read: Option<Vec<String>>,
    /// 안전 점검을 누가 했는지(이슈 482). 다른 단계·예전 기록은 None
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<check::By>,
}

impl StageLog {
    /// 같은 단계에서 더 쓴 시간·토큰·비용을 합친다
    fn add(&mut self, spent: &StageLog) {
        self.seconds += spent.seconds;
        self.tokens += spent.tokens;
        self.cost += spent.cost;
    }
}

/// 단계를 어떻게 돌릴지
#[derive(Clone, Copy, Debug)]
struct How {
    limit: std::time::Duration,
    /// Calcifer 가 주지 않은 도구 연결도 끊는다
    alone: bool,
}

impl Default for How {
    fn default() -> How {
        How {
            limit: engine::LIMIT,
            alone: false,
        }
    }
}

impl Calcifer {
    pub fn new(base: PathBuf, sink: Box<dyn Sink>, rt: tokio::runtime::Handle) -> Calcifer {
        let mut store = Store::open(base.join("sessions.json"));
        let prefs = Prefs::open(base.join("ui.json"));
        if crate::store::is_unread(&prefs.path) {
            if !store.notice.is_empty() {
                store.notice.push_str("\n\n");
            }
            store.notice += tr!(
                "설정 파일을 지금 읽지 못해 기본 설정으로 켰어요. 원래 설정은 그대로 있으니 앱을 다시 켜 주세요. 그전까지 바꾼 설정은 저장되지 않아요."
            );
        }
        Calcifer {
            base,
            store: Arc::new(Mutex::new(store)),
            saving: Arc::default(),
            prefs: Mutex::new(prefs),
            runs: Mutex::new(HashMap::new()),
            queue: Mutex::new(HashMap::new()),
            locks: FolderLocks::default(),
            check_hits: Mutex::default(),
            open: Mutex::new(None),
            watching: std::sync::atomic::AtomicBool::new(true),
            sink,
            take_notes: |a| (a.to_string(), vec![]),
            memory: None,
            rt,
            writes: Mutex::new((0, vec![])),
        }
    }

    pub fn snapshots(&self) -> PathBuf {
        self.base.join("snapshots")
    }

    fn emit(&self, id: &str, kind: &'static str) {
        self.sink.send(Event {
            id: id.to_string(),
            kind,
        });
    }

    /// 창이 앞에 왔는지·뒤로 갔는지. 앞에 와도 새 답 표시는 지우지 않는다(대화를 눌러야 풀린다).
    pub fn set_watching(&self, on: bool) {
        self.watching
            .store(on, std::sync::atomic::Ordering::Relaxed);
    }

    /// 화면이 지금 보는 대화. 열면 새 답·실패 표시를 지운다.
    pub fn set_open(&self, id: Option<String>) {
        if let Some(i) = &id {
            let mut st = self.store.lock().unwrap();
            if let Some(s) = st.get_mut(i)
                && s.status().is_some()
            {
                s.set_status(None);
                self.save_soon(&st);
                drop(st);
                self.emit(i, "list");
            }
        }
        *self.open.lock().unwrap() = id;
    }

    pub fn live(&self, id: &str) -> Option<Live> {
        self.runs.lock().unwrap().get(id).map(|r| r.live.clone())
    }

    /// 목록에 보일 상태: 도는 중이면 그 상태, 아니면 기록에 남은 새 답·실패.
    pub fn status_of(&self, s: &Session) -> Status {
        if let Some(l) = self.live(&s.id) {
            return l.status;
        }
        match s.status() {
            Some("unread") => Status::Unread,
            Some("failed") => Status::Failed,
            _ => Status::Idle,
        }
    }

    /// 지금까지 폴더를 바꾼 횟수(사본을 뜰 때 적어 둔다).
    fn write_mark(&self) -> u64 {
        self.writes.lock().unwrap().0
    }

    /// 이 폴더를 바꿨다고 적는다(쓰는 단계·되돌리기가 끝날 때).
    fn wrote(&self, folder: &Path) {
        let mut w = self.writes.lock().unwrap();
        w.0 += 1;
        let n = w.0;
        w.1.push((n, folder.to_path_buf()));
        if w.1.len() > 200 {
            w.1.remove(0);
        }
    }

    /// 이 폴더를 팀과 함께 쓰고 내가 나누기를 켰으면 (내 표시, 이름)
    fn team_me(&self, folder: &Path) -> Option<(String, String)> {
        let p = self.prefs.lock().unwrap();
        let me = crate::team::my_id(&p)?;
        crate::team::joined(&p, folder).then(|| (me, crate::team::my_name(&p)))
    }

    /// 함께 쓰는 폴더의 바꾸기 잠금을 잡을 때까지 기다린다. 중지하면 false
    async fn team_take(&self, folder: &Path, me: &str, name: &str, id: &str, stop: &Stop) -> bool {
        let mut told = false;
        loop {
            match crate::team::lock(folder, me, name, id, now_secs() as i64) {
                Ok(written) => {
                    if !written {
                        self.push(
                            id,
                            Message::new(
                                NOTE,
                                tr!("함께 쓰는 폴더에 '바꾸는 중' 표시를 남기지 못했어요. 이번 변경은 다른 사람의 변경과 겹칠 수 있어요."),
                            ),
                        );
                    }
                    return true;
                }
                Err(l) => {
                    if stop.is_stopped() {
                        return false;
                    }
                    if !told {
                        let who = if l.name.is_empty() {
                            tr!("다른 사람").to_string()
                        } else {
                            l.name.clone()
                        };
                        self.update_live(id, |x| {
                            x.status = Status::Queued;
                            x.stage = tr!("{who} 님이 이 폴더를 바꾸는 중이라 기다려요", who = who);
                        });
                        told = true;
                    }
                    tokio::select! {
                        _ = tokio::time::sleep(std::time::Duration::from_secs(5)) => {},
                        _ = stop.wait() => {},
                    }
                }
            }
        }
    }

    /// 요청이 끝나면 그 요청이 잡은 함께 쓰는 폴더 잠금을 푼다(잡지 않았으면 그대로)
    pub fn team_release(&self, folder: &Path, id: &str) {
        let me = crate::team::my_id(&self.prefs.lock().unwrap());
        if let Some(me) = me {
            crate::team::unlock(folder, &me, id);
        }
    }

    /// mark 뒤에 같은 폴더(안팎 포함)를 바꾼 적이 있는지.
    fn wrote_since(&self, folder: &Path, mark: u64) -> bool {
        let w = self.writes.lock().unwrap();
        // 기록이 잘려 나갔으면 바뀐 것으로 본다
        if w.1.first().is_some_and(|(n, _)| *n > mark + 1) && w.0 > mark {
            return true;
        }
        w.1.iter()
            .any(|(n, p)| *n > mark && snapshot::same_place(p, folder))
    }

    /// 지금 일하는 대화 수(창을 닫아도 계속, #155). 변경 확인을 기다리는 대화도 센다.
    pub fn running(&self) -> usize {
        self.runs.lock().unwrap().len()
    }

    /// 변경 확인을 기다리는 대화들(휴대폰에서 보기, 이슈 156): 계획에 든 되돌릴 수 없는 일과 확인 번호
    pub fn asking(&self) -> Vec<crate::approve::Asking> {
        let waiting: Vec<(String, u64, String)> = self
            .runs
            .lock()
            .unwrap()
            .iter()
            .filter(|(_, r)| r.confirm.is_some())
            .map(|(id, r)| (id.clone(), r.ticket, r.live.note.clone()))
            .collect();
        let st = self.store.lock().unwrap();
        let mut out: Vec<crate::approve::Asking> = waiting
            .into_iter()
            .filter_map(|(id, seq, note)| {
                // 기록에 남기지 않는 대화는 휴대폰에 보이지 않는다
                let s = st.get(&id).filter(|s| !s.secret())?;
                let plan = s.messages.iter().rev().find(|m| m.title == PLAN)?;
                let v = view::view(plan);
                Some(crate::approve::Asking {
                    deletes: v.deletes,
                    runs: v.runs.into_iter().map(|c| c.cmd).collect(),
                    outs: v.outs,
                    note,
                    id,
                    seq,
                })
            })
            .collect();
        out.sort_by(|a, b| a.id.cmp(&b.id));
        out
    }

    /// 그중 변경 확인을 기다리는 대화 수. 사람을 기다리는 동안은 잠자기를 막지 않는다(#155 코드 리뷰).
    pub fn waiting(&self) -> usize {
        self.runs
            .lock()
            .unwrap()
            .values()
            .filter(|r| r.confirm.is_some())
            .count()
    }

    /// 앱을 끝낼 때: 일하는 대화를 모두 멈추고, `wait` 안에 안 끝난 AI 프로그램 묶음은 바로 끝낸다.
    /// 앱은 끝날 때 관리 상태를 놓지 않아(kill_on_drop 이 돌지 않음) 여기서 직접 정리한다(#155 보안 리뷰).
    pub fn shutdown(&self, wait: std::time::Duration) {
        self.clear_queue();
        // 멈추기 전에 묶음 번호를 모은다: 우두머리(CLI)가 SIGTERM 에 먼저 끝나 기록에서 빠져도,
        // SIGTERM 을 무시하는 자식이 남은 묶음까지 끝내려고(보안 리뷰 2회차 #155)
        let (ids, groups): (Vec<String>, Vec<u32>) = {
            let runs = self.runs.lock().unwrap();
            (
                runs.keys().cloned().collect(),
                runs.values()
                    .map(|r| r.stop.group())
                    .filter(|g| *g != 0)
                    .collect(),
            )
        };
        for id in &ids {
            self.stop(id);
        }
        let start = Instant::now();
        // 되돌리는 중이면 끝나기를 기다린다: 사용자 파일을 옮기다가 앱이 꺼지지 않게(이슈 495)
        while (self.running() > 0 || self.locks.held_by("revert:")) && start.elapsed() < wait {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        // 남은 것은 바로 끝낸다. 윈도에서는 기다릴 수 있어 기록 잠금을 놓고 부른다
        let left: Vec<crate::engine::Stop> = self
            .runs
            .lock()
            .unwrap()
            .values()
            .map(|r| r.stop.clone())
            .collect();
        for s in &left {
            s.force();
        }
        #[cfg(unix)]
        for g in groups {
            crate::engine::kill_group_now(g);
        }
        #[cfg(not(unix))]
        let _ = groups;
        let _ = self.store.lock().unwrap().finish(); // 미뤄 둔 저장(이슈 429)
        self.drop_temps();
        self.drop_secret_points();
    }

    /// 앱을 끌 때: 기록 남기지 않는 대화의 변경 전 사본을 지운다(이슈 495). 되돌리는 중인 대화 것은 건드리지 않는다.
    /// 큰 폴더면 오래 걸려 잠깐만 기다리고, 못 지운 것은 다음에 켤 때 `prune` 이 지운다
    fn drop_secret_points(&self) {
        let gone: Vec<Snapshot> = {
            let mut st = self.store.lock().unwrap();
            st.sessions
                .iter_mut()
                .filter(|s| s.secret() && !self.locks.held_by(&format!("revert:{}:", s.id)))
                .flat_map(discard_points)
                .collect()
        };
        if gone.is_empty() {
            return;
        }
        let (done, wait) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            discard_all(gone);
            let _ = done.send(());
        });
        let _ = wait.recv_timeout(std::time::Duration::from_secs(2));
    }

    pub fn is_running(&self, id: &str) -> bool {
        self.runs.lock().unwrap().contains_key(id)
    }

    fn update_live(&self, id: &str, f: impl FnOnce(&mut Live)) {
        if let Some(r) = self.runs.lock().unwrap().get_mut(id) {
            f(&mut r.live);
        }
        self.emit(id, "live");
    }

    fn push(&self, id: &str, msg: Message) {
        let mut st = self.store.lock().unwrap();
        if let Some(s) = st.get_mut(id) {
            s.messages.push(msg);
        }
        self.save_soon(&st);
        drop(st);
        self.emit(id, "messages");
    }

    /// 곧 저장한다(이슈 429). 기록 전체를 다시 쓰는 일이라, 잇따른 변경(진행 안내·쓰던 글·첨부)은 `SAVE_WAIT` 동안
    /// 모아 한 번 쓴다. 사본 자리·승인·되돌리기·지우기·요청의 시작과 끝은 이것 대신 `Store::save` 로 바로 쓴다
    pub fn save_soon(&self, st: &Store) {
        use std::sync::atomic::Ordering::SeqCst;
        st.mark();
        if self.saving.swap(true, SeqCst) {
            return;
        }
        let (store, saving) = (Arc::clone(&self.store), Arc::clone(&self.saving));
        self.rt.spawn(async move {
            tokio::time::sleep(SAVE_WAIT).await;
            // 쓰기 전에 내린다: 이 뒤의 변경은 새로 예약한다
            saving.store(false, SeqCst);
            let _ = tokio::task::spawn_blocking(move || flush(&store)).await;
        });
    }

    fn with_session<T>(&self, id: &str, f: impl FnOnce(&mut Session) -> T) -> Option<T> {
        let mut st = self.store.lock().unwrap();
        let out = st.get_mut(id).map(f);
        let _ = st.save();
        out
    }

    /// 중지. 확인을 기다리던 중이면 "그대로 두기".
    pub fn stop(&self, id: &str) {
        if self.cancel_handing(id) {
            return;
        }
        // 끝내기(윈도에서는 기다릴 수 있음)는 잠금 밖에서 한다. 그동안 다른 대화의 진행 알림이 멈추지 않게(이슈 418)
        let taken = self
            .runs
            .lock()
            .unwrap()
            .get_mut(id)
            .map(|r| (r.stop.clone(), r.confirm.take()));
        if let Some((stop, confirm)) = taken {
            stop.cancel();
            if let Some(tx) = confirm {
                let _ = tx.send(Answer::default());
            }
        }
    }

    /// 변경 확인 카드의 답. delete: 계획에 적힌 지울 파일까지 허락하는지(이슈 140), run: 적힌 명령을 돌려도 되는지(이슈 150),
    /// tools: 적힌 '연결한 도구로 할 일'까지 해도 되는지(이슈 452)
    pub fn confirm(&self, id: &str, yes: bool, delete: bool, run: bool, tools: bool) -> bool {
        let tx = self
            .runs
            .lock()
            .unwrap()
            .get_mut(id)
            .and_then(|r| r.confirm.take());
        let answer = Answer {
            yes,
            delete,
            run,
            tools,
            revise: false,
        };
        tx.map(|t| t.send(answer).is_ok()).unwrap_or(false)
    }

    /// 보내기. 이미 도는 대화면 Err(일하는 중에 맡겨 두려면 `send_or_queue`).
    pub fn submit(
        self: &Arc<Self>,
        ask: Ask,
        remember: Option<Remember>,
        after: Option<AfterChange>,
    ) -> Result<(), String> {
        // 자리부터 잡는다. 도는 중인 대화에 보내면 말풍선·초안·첨부를 건드리기 전에 막는다(코드 리뷰)
        {
            let mut runs = self.runs.lock().unwrap();
            if runs.contains_key(&ask.id) {
                return Err(tr!("이 대화는 아직 작업 중이에요.").into());
            }
            runs.insert(ask.id.clone(), Run::new());
        }
        self.launch(ask, remember, after)
    }

    /// 자리(`runs`)를 잡은 뒤 실제로 보낸다. 기록하지 못하면 자리를 놓는다.
    fn launch(
        self: &Arc<Self>,
        mut ask: Ask,
        mut remember: Option<Remember>,
        after: Option<AfterChange>,
    ) -> Result<(), String> {
        let id = ask.id.clone();
        // 기록을 남기지 않는 대화는 기억에도 쓰지 않는다(이슈 136). 엔진 한 곳에서 막아 화면·명령 쪽이 빠뜨려도 새지 않게
        if self.is_secret(&id) {
            ask.remember = false;
            remember = None;
        }
        let rec = match self.record_ask(&mut ask) {
            Ok(v) => v,
            Err(e) => {
                self.runs.lock().unwrap().remove(&id);
                return Err(e);
            }
        };
        self.emit(&id, "messages");
        self.emit(&id, "list");
        let guard = RunGuard {
            before: self.newest_point(&id).map(|s| s.place),
            me: Arc::clone(self),
            folder: rec.folder.clone(),
            id,
            ended: false,
        };
        self.rt.spawn(async move {
            let ok = guard.me.begin(&ask, rec, remember, after).await;
            guard.finish(ok);
        });
        Ok(())
    }

    /// 기록한 요청을 돌린다. 이어받은 차례면 바뀐 파일을 견줘 참고 자료를 채우고, 보안 검토만 남았으면 그것만 돌린다
    async fn begin(
        &self,
        ask: &Ask,
        rec: Recorded,
        remember: Option<Remember>,
        after: Option<AfterChange>,
    ) -> bool {
        let folder = &rec.folder;
        let mut job = Job {
            number: rec.number,
            ctx: rec.ctx,
            bare: rec.bare,
            wary: rec.wary,
            write: None,
            designed: rec.designed,
            keeps: false,
        };
        if let Some(b) = rec.brief {
            let files = self.changed_files(&ask.id, folder, &b).await;
            let (question, write) = b.texts(&files);
            if b.check_only() {
                let stuff = check::Material::default();
                return self
                    .workflow(ask, folder, &[Role::Check], question, stuff)
                    .await;
            }
            job.ctx = question;
            job.bare = b.bare();
            job.write = Some(write);
            job.keeps = b.has_point();
        }
        self.request(ask, folder, job, remember, after).await
    }

    /// 요청 하나의 끝맺음: 폴더 잠금과 자리를 놓고, 상태를 적고, 맡겨 둔 다음 요청을 보낸다. `RunGuard` 만 부른다.
    /// 잠금·자리부터 놓는다: 뒤의 기록에서 잘못돼도 다른 대화가 막히지 않게
    fn end(self: &Arc<Self>, id: &str, folder: &Path, ok: bool) {
        self.locks.release(id);
        self.team_release(folder, id);
        // 자리를 놓으면서 맡겨 둔 다음 요청을 꺼낸다(잘 끝났을 때만, 이슈 208).
        // 중지했는지도 같은 잠금 안에서 읽어, 그 틈에 누른 중지가 다음 요청을 막게 한다
        // 방금 한도로 끝났고 설정에서 넘길 AI 를 골라 뒀으면 자리를 놓지 않고 '넘기는 중'으로 이어 잡는다(이슈 481)
        let auto = if ok { None } else { self.auto_next(id) };
        let hold = auto.as_ref().and_then(|a| a.as_ref().ok()).cloned();
        let (stopped, next) = self.end_run(id, ok, hold);
        if !stopped && let Some(Err((to, why))) = auto {
            self.note_auto_failed(id, to, why);
        }
        let handing = self.handing(id).is_some();
        let open = self.open.lock().unwrap().clone();
        let status = if handing {
            None // 결과가 정해질 때까지 실패로 적지 않는다
        } else if !ok && !stopped {
            Some("failed")
        } else if open.as_deref() != Some(id)
            || !self.watching.load(std::sync::atomic::Ordering::Relaxed)
        {
            Some("unread")
        } else {
            None
        };
        self.with_session(id, |s| {
            s.set_status(status);
            s.set_updated(now_secs());
        });
        self.emit(id, "live");
        self.emit(id, "messages");
        self.emit(id, "list");
        // 컴퓨터 알림(#122). 사용자가 직접 멈춘 것은 알리지 않는다
        if handing {
            self.emit(id, "handoff");
        } else if !stopped {
            self.emit(id, "done");
        }
        if let Some(next) = next {
            let _ = self.start_queued(id, next);
        }
    }

    /// 한도 오류면 풀리는 시각을 담은 한도 카드를 더한다(#120 P1-5).
    fn limit_card(&self, ask: &Ask, error: &engine::StageError, also: Vec<handoff::Hit>) {
        let Some(error) = error.limit() else {
            return;
        };
        let at = crate::usage::reset_time(
            &self.base,
            ask.service,
            ask.account.as_deref(),
            error,
            now_secs() as i64,
        );
        let card = handoff::Card {
            hit: handoff::Hit {
                service: engine::service(ask.service).name.into(),
                account: ask.account.clone(),
                resets_at: at,
            },
            card: uuid::Uuid::new_v4().simple().to_string(),
            source: ask.source,
            // 폴더 설정(`locked`)은 적지 않는다. 보낼 때마다 다시 본다
            readonly: ask.readonly,
            effort: ask.effort.clone(),
            auto_failed: None,
            auto_to: None,
            also,
        };
        let body = serde_json::to_string(&card).unwrap_or_default();
        self.push(&ask.id, Message::new(LIMIT, body));
    }

    /// 내 요청의 다른 판 보기(‹ 1/2 ›). 일하는 중에는 바꾸지 않는다(#129).
    pub fn switch_version(&self, id: &str, index: usize, k: usize) -> Result<(), String> {
        {
            let mut st = self.store.lock().unwrap();
            // 잠금 안에서 본다: 밖에서 보면 그사이 보내기가 기록을 바꿀 수 있다(코드 리뷰).
            // runs 를 쥔 채 store 를 잠그는 곳은 없어서 이 순서로 잡아도 엇갈리지 않는다
            if self.is_running(id) {
                return Err(tr!("이 대화가 작업 중이라 바꿀 수 없어요.").into());
            }
            let s = st.get_mut(id).ok_or(tr!("대화를 찾지 못했어요."))?;
            let total = s.messages.get(index).map_or(0, |m| m.versions.len() + 1);
            if k >= total {
                return Err(tr!("그 판을 찾지 못했어요.").into());
            }
            let mut all = rewind(&mut s.messages, index, None)?;
            unlink_points_from(s, index);
            let chosen = all.remove(k);
            let mut mine = chosen.mine;
            mine.versions = all;
            mine.at = k;
            s.messages.push(mine);
            s.messages.extend(chosen.after);
            st.save()
                .map_err(|e| tr!("대화 기록을 저장하지 못했어요: {e}", e))?;
        }
        self.emit(id, "messages");
        Ok(())
    }

    /// 내 말풍선을 기록하고 초안·첨부를 비운다. 이어받는 요청이면 글과 첨부를 기록에서 채운다.
    /// 저장하지 못하면 대화를 바꾸기 전으로 되돌린다
    fn record_ask(&self, ask: &mut Ask) -> Result<Recorded, String> {
        let id = ask.id.clone();
        let site = self.store.lock().unwrap().get(&id).map(Session::site);
        let mut site = site.ok_or(tr!("대화를 찾지 못했어요."))?;
        site.pin();
        let folder = site.place()?;
        // 예전에 홈 폴더 같은 넓은 폴더로 만든 대화도 보내기 전에 막는다(이슈 423). 메신저·예약도 이 길을 지난다
        crate::scope::check_send(&folder)?;
        {
            let mut st = self.store.lock().unwrap();
            let Some(s) = st.get_mut(&id) else {
                return Err(tr!("대화를 찾지 못했어요.").into());
            };
            // 이어받을 수 있는지와 넘길 내용은 뒤 기록을 밀기 전에, 같은 잠금 안에서 읽는다(이슈 481)
            let taking = handoff::taking(s, ask)?;
            let before = s.clone();
            let shown = taking.as_ref().map(|t| t.fit(s, ask));
            if let (None, Some(real)) = (s.real(), site.real()) {
                s.extra.insert("real".into(), real.into());
            }
            let fstr = s.folder.clone();
            let number = 1 + st
                .sessions
                .iter()
                .filter(|x| x.folder == fstr)
                .map(|x| x.count)
                .sum::<i64>();
            let s = st.get_mut(&id).expect("있음"); // i18n-ok: 개발자용 패닉 글
            // 다시 보내기·고쳐 보내기: 그 요청과 뒤 기록을 이전 판으로 옮기고 그 앞까지만 맥락으로 쓴다
            let own = ask.rewind.as_ref().map(|r| (r.index, r.body.clone()));
            let push = taking.as_ref().and_then(|t| t.rewind.map(|i| (i, None)));
            let earlier = match own.or(push) {
                Some((index, body)) => {
                    let all = rewind(&mut s.messages, index, body.as_deref())?;
                    unlink_points_from(s, index);
                    Some(all)
                }
                None => None,
            };
            let wary = check::unsettled(&s.messages).filter(|_| ask.trust);
            ask.trust &= wary.is_none();
            let mut ctx = context(&s.messages, &ask.text, &ask.files_note);
            let bare = context(&without_grants(&s.messages), &ask.text, &ask.files_note);
            let brief = taking.as_ref().and_then(|t| t.brief(s, ask));
            let designed = taking.as_ref().is_some_and(|t| t.designed(s));
            let resend = earlier.is_some();
            // 제목은 처음 보낼 때만 정한다(맨 앞 요청을 고쳐 보내도 대화 이름은 그대로)
            // 도구 연결 도우미 대화는 만들 때 붙인 이름을 그대로 둔다(이슈 348)
            if s.messages.is_empty() && !resend && s.link_helper().is_none() {
                s.title = ask
                    .text
                    .lines()
                    .next()
                    .unwrap_or("")
                    .chars()
                    .take(32)
                    .collect();
                if s.title.trim().is_empty() {
                    s.title = tr!("새 대화").into();
                }
            }
            let svc = engine::service(ask.service).name;
            let title = format!(
                "{MINE}   ·   {svc}   /   {}   /   {}",
                ask.model_label, ask.effort
            );
            let files: Vec<String> = shown.unwrap_or_else(|| {
                let own = ask.files.iter();
                own.map(|(p, _)| p.display().to_string()).collect()
            });
            let mut mine = Message::new(title, ask.text.clone()).with_files(files);
            if let Some(versions) = earlier {
                mine.at = versions.len();
                mine.versions = versions;
            }
            let at = s.messages.len();
            s.messages.push(mine);
            if !taking.as_ref().is_some_and(|t| t.mark.handed()) {
                handoff::forget_ai(s);
            }
            if let Some(t) = &taking {
                s.messages.push(t.message());
                if ask.handoff.is_some() {
                    t.set_ai(s, ask);
                }
            } else if let Some(limits) = handoff::limits_mark(ask, at) {
                s.messages.push(limits);
            }
            // 같은 폴더의 지난 대화를 참고로 넘기고, 무엇을 참고했는지 남긴다(이슈 138)
            if ask.recall {
                let found = recall(&st.sessions, &id, &fstr, &ask.text);
                if !found.is_empty() {
                    let refs: Vec<String> = found
                        .iter()
                        .map(|r| format!("[{}]\n{}", r.title, r.text))
                        .collect();
                    ctx = format!(
                        // i18n-ok: AI 맥락
                        "참고할 지난 대화(같은 폴더, 지금 요청과 관련 있을 때만 참고하세요)\n{}\n{ctx}",
                        refs.join("\n")
                    );
                    let lines: Vec<String> = found
                        .iter()
                        .map(|r| format!("{}\t{}", r.id, r.title))
                        .collect();
                    let s = st.get_mut(&id).expect("있음"); // i18n-ok: 개발자용 패닉 글
                    s.messages.push(Message::new(RECALLED, lines.join("\n")));
                }
            }
            let s = st.get_mut(&id).expect("있음"); // i18n-ok: 개발자용 패닉 글
            // 다시 보내기와 이어받기는 입력창 글을 쓰지 않으므로 쓰던 초안·첨부는 둔다(코드 리뷰)
            if !resend && ask.handoff.is_none() {
                s.draft.clear();
                s.set_attaching(&[]);
            }
            s.set_status(None);
            s.set_updated(now_secs());
            if let Err(e) = st.save() {
                *st.get_mut(&id).expect("있음") = before; // i18n-ok: 개발자용 패닉 글
                return Err(tr!("대화 기록을 저장하지 못했어요: {e}", e));
            }
            Ok(Recorded {
                folder,
                number,
                ctx,
                bare,
                wary,
                brief,
                designed,
            })
        }
    }

    /// '바로 보내기'로 멈춘 단계에 남길 글(이슈 326). 사용자가 끼워 넣은 일이라 실패처럼 말하지 않는다
    fn jump_note(&self, id: &str, error: &engine::StageError) -> Option<String> {
        (*error == engine::StageError::Stopped && self.jumping(id))
            .then(|| tr!("새 요청을 먼저 하려고 여기서 멈췄어요.").to_string())
    }

    fn stop_of(&self, id: &str) -> Stop {
        self.runs
            .lock()
            .unwrap()
            .get(id)
            .map(|r| r.stop.clone())
            .unwrap_or_default()
    }

    /// 단계를 돌리고 작업 내역을 남긴다
    async fn stage(
        &self,
        ask: &Ask,
        role: Role,
        folder: &Path,
        prompt: String,
        label: &str,
    ) -> Result<engine::StageResult, engine::StageError> {
        let how = How::default();
        let (log, result) = self.drive(ask, role, folder, prompt, label, how).await?;
        self.keep_log(&ask.id, &log);
        let r = result?;
        if !r.denied.is_empty() && role.writes() {
            // 이 단계의 막힌 명령은 workflow 가 모으지 못하므로 실패 글에 함께 남긴다(2회차 리뷰)
            let blocked = if r.blocked.is_empty() {
                String::new()
            } else {
                format!("\n\n{}", blocked_note(&r.blocked))
            };
            let denied = r.denied.join(", ");
            return Err(engine::StageError::Denied {
                note: tr!(
                    "일부 변경이 거부됐어요({denied}). 실제로 바뀐 파일을 확인해 주세요.{blocked}",
                    denied,
                    blocked
                ),
                said: r.text,
            });
        }
        Ok(r)
    }

    fn keep_log(&self, id: &str, log: &StageLog) {
        let body = serde_json::to_string(log).unwrap_or_default();
        self.push(id, Message::new(LOG, body));
    }

    /// 단계를 돌리기만 한다: 사용량은 쌓지만 작업 내역은 부르는 쪽이 남긴다(이슈 482). 시작하지 못하면 바깥 `Err`
    async fn drive(
        &self,
        ask: &Ask,
        role: Role,
        folder: &Path,
        prompt: String,
        label: &str,
        how: How,
    ) -> Result<(StageLog, Result<engine::StageResult, engine::StageError>), engine::StageError>
    {
        // 앞 단계가 도는 동안 작업 폴더가 다른 곳을 가리키게 됐으면 이어 가지 않는다(이슈 502)
        Root::open(folder).map_err(|e| e.to_string())?;
        let stop = self.stop_of(&ask.id);
        // 다듬기 단계에는 쓰기 연결을 주지 않는다: 구현 단계가 보낸 것을 한 번 더 보내지 않게(이슈 452)
        let links = if role.writes() && role != Role::Care {
            &ask.write_links
        } else {
            &ask.read_links
        };
        // 이 폴더 지침은 모든 단계 맨 앞에(이슈 137)
        let prompt = if ask.folder_note.is_empty() {
            prompt
        } else {
            format!("{}{prompt}", ask.folder_note)
        };
        // 기록 남기지 않는 대화면 Gemini CLI 가 스스로 쓰는 기록이 임시 홈에 생기고, 이 단계가 끝나면 지워진다(이슈 495)
        let private = if ask.service == ServiceId::Gemini && self.is_secret(&ask.id) {
            let home = crate::attach::temp_place(&self.attachments(), &ask.id)
                .and_then(crate::gemini::PrivateHome::new)
                .map_err(|e| tr!("기록을 남기지 않게 준비하지 못해서 시작하지 않았어요. 다시 보내 주세요. ({e})", e))?;
            Some(home)
        } else {
            None
        };
        let mut req = StageRequest {
            service: ask.service,
            role,
            folder: folder.to_path_buf(),
            model: ask.model.clone(),
            effort: engine::effort_value(&ask.effort),
            prompt,
            files: ask.files.clone(),
            dirs: ask.dirs.clone(),
            link_args: links.args.clone(),
            link_env: links.env.clone(),
            link_paths: links.paths.clone(),
            extensions: ask.extensions,
            web: ask.web,
            commands: ask.commands.clone(),
            data: Some(self.base.clone()),
            account: crate::accounts::resolve(&self.base, ask.service, ask.account.as_deref())?,
            private_home: private.as_ref().map(|h| h.path().to_path_buf()),
            limit: how.limit,
            alone: how.alone,
        };
        engine::seal_for_commands(&mut req);
        // 확인받은 단계를 앱 조작 도우미에 등록한다(이슈 310). 이 단계가 끝나 `_stage` 를 놓으면 등록도 풀린다.
        // 등록하지 못해도 단계는 돌린다: 도우미가 누르기·입력을 거절하고 AI 가 그 이유를 전한다
        let _stage = match (&links.desktop_stage, req.link_args.is_empty()) {
            (Some((token, apps)), false) => {
                let (token, apps) = (token.clone(), apps.clone());
                let wait = tokio::task::spawn_blocking(move || {
                    let exe = std::env::current_exe().ok()?;
                    crate::desktop_helper::register(&exe, &token, &apps).unwrap_or_else(|e| {
                        eprintln!("{e}");
                        None
                    })
                });
                // 도우미가 뜨기를 기다리는 동안에도 중지를 받는다. 늦게 끝난 등록은 그 자리에서 놓인다
                tokio::select! {
                    r = wait => r.ok().flatten(),
                    _ = stop.wait() => None,
                }
            }
            _ => None,
        };
        // 웹 검색을 여는 단계면 출처를 적으라는 안내를 붙인다(#127). 여는지는 engine::web_on 한 곳에서 정한다
        if engine::web_on(&req) {
            req.prompt = format!("{}\n\n{}", req.prompt, engine::WEB_NOTE);
        }
        let started = Instant::now();
        let mut items: Vec<Activity> = vec![];
        let id = ask.id.clone();
        // 첨부를 읽었는지는 자르기 전 도구 입력과 도구 결과로 일하는 중에 정한다(이슈 139, 코드 리뷰).
        // 결과가 따로 오는 도구는 성공한 것만, 결과가 함께 오는 명령(Codex)은 실패하지 않은 것만 읽음으로 친다
        let attached: Vec<&Path> = ask.files.iter().map(|(p, _)| p.as_path()).collect();
        let mut waiting: HashMap<String, Vec<usize>> = HashMap::new();
        let mut read: std::collections::BTreeSet<usize> = Default::default();
        let result = {
            let mut on = |a: Activity| {
                if a.kind == engine::DONE {
                    if let Some(hit) = waiting.remove(&a.call)
                        && !a.failed
                    {
                        read.extend(hit);
                    }
                } else if !a.raw.is_empty() {
                    let hit: Vec<usize> = (0..attached.len())
                        .filter(|&i| view::touches(&a.raw, attached[i]))
                        .collect();
                    if !hit.is_empty() {
                        if a.call.is_empty() {
                            if !a.failed {
                                read.extend(hit);
                            }
                        } else {
                            waiting.insert(a.call.clone(), hit);
                        }
                    }
                }
                // 끝남 알림은 줄로 남기지 않고 같은 호출의 줄을 끝남으로 바꾼다(#132)
                if a.kind == engine::DONE {
                    // 맞는 하위 에이전트 줄이 있을 때만 화면을 새로 고친다(다른 도구 결과마다 알리지 않게)
                    let hit = |x: &Activity| !x.id.is_empty() && x.id == a.id && !x.done;
                    if let Some(x) = items.iter_mut().find(|x| hit(x)) {
                        x.done = true;
                        self.update_live(&id, |l| {
                            if let Some(x) = l.activities.iter_mut().find(|x| hit(x)) {
                                x.done = true;
                            }
                        });
                    }
                    return;
                }
                // Codex 는 연결한 도구의 시작과 끝을 모두 알린다. 같은 호출은 한 줄만 남긴다(이슈 483)
                if a.kind == engine::LINK
                    && !a.call.is_empty()
                    && items.iter().any(|x| x.kind == a.kind && x.call == a.call)
                {
                    return;
                }
                items.push(a.clone());
                self.update_live(&id, |l| l.activities.push(a));
            };
            engine::run_stage(&req, &stop, &mut on).await
        };
        let mut log = StageLog {
            stage: label.to_string(),
            seconds: started.elapsed().as_secs(),
            items,
            read: (!attached.is_empty()).then(|| {
                read.iter()
                    .map(|&i| attached[i].display().to_string())
                    .collect()
            }),
            ..Default::default()
        };
        match &result {
            Ok(r) => {
                log.tokens = r.usage.total();
                log.cost = r.usage.cost;
                log.denied = r.denied.clone();
                crate::usage::record(&self.base, ask.service, &r.usage);
                if !r.limits.is_empty() {
                    crate::usage::save_limits(
                        &self.base,
                        ask.service,
                        ask.account.as_deref(),
                        &r.limits,
                    );
                    // 화면 아래 사용량 줄이 바로 바뀌게 알린다
                    self.emit(&ask.id, "usage");
                }
            }
            Err(_) => log.failed = true,
        }
        self.update_live(&ask.id, |l| l.activities.clear());
        Ok((log, result))
    }

    async fn request(
        &self,
        ask: &Ask,
        folder: &Path,
        job: Job,
        remember: Option<Remember>,
        after: Option<AfterChange>,
    ) -> bool {
        let ctx = &job.ctx;
        let guide = if ask.guide.is_empty() {
            String::new()
        } else {
            format!("\n{}", ask.guide)
        };
        let memory = if ask.remember {
            format!("\n{}", engine::MEMORY_GUIDE)
        } else {
            String::new()
        };
        // 바꿀 수 있는 요청이면 지울 파일을 계획 끝에 따로 적게 한다(이슈 140)
        let delete_guide = if ask.reads_only() {
            String::new()
        } else {
            format!(
                "\n{}\n{}\n{}\n{}",
                engine::DELETE_GUIDE,
                engine::RUN_GUIDE,
                Self::make_guide(true),
                engine::image_guide(ask.service, true)
            )
        };
        let tools_guide = if ask.reads_only() || ask.write_links.asks.is_empty() {
            String::new()
        } else {
            format!("\n{}", engine::tools_guide(&ask.write_links.asks))
        };
        let prompt = format!(
            "{}\n{}{delete_guide}{tools_guide}{memory}\n{}{}{ctx}{guide}",
            Role::Chat.prompt(),
            engine::CHOICE_GUIDE,
            ask.taste,
            ask.tone
        );
        let answer = match self
            .stage(ask, Role::Chat, folder, prompt, "요청 확인") // i18n-ok: 단계 이름(화면이 비교)
            .await
        {
            Ok(r) => r.text,
            Err(e) => {
                // 새 요청을 먼저 보내려고 멈춘 것은 오류 카드가 아니라 안내 한 줄로(이슈 326)
                match self.jump_note(&ask.id, &e) {
                    Some(n) => self.push(&ask.id, Message::new(NOTE, n)),
                    None => self.push(&ask.id, Message::new(FAILED, e.to_string())),
                }
                self.limit_card(ask, &e, vec![]);
                return false;
            }
        };
        let (answer, notes) = (self.take_notes)(&answer);
        let remembered = |me: &Calcifer| {
            if ask.remember
                && let Some(f) = &remember
            {
                for saved in f(&notes) {
                    me.push(
                        &ask.id,
                        Message::new(
                            NOTE,
                            format!(
                                "{REMEMBERED}{saved}{}",
                                tr!("\n설정 → 기억에서 수정하거나 지울 수 있어요.")
                            ),
                        ),
                    );
                }
            }
        };
        let trimmed = answer.trim();
        let (first, rest) = trimmed.split_once('\n').unwrap_or((trimmed, ""));
        if !crate::view::is_edit_mark(first) || ask.reads_only() {
            let shown = if crate::view::is_edit_mark(first) {
                rest.trim()
            } else {
                trimmed
            };
            if !shown.is_empty() {
                // 읽기만 폴더에서 온 계획 글은 '바꿀게요'로 읽히지 않게 시점을 바로잡는다(이슈 140)
                let shown = if ask.locked && crate::view::is_edit_mark(first) {
                    tr!(
                        "이렇게 바꿀 수 있어요(지금은 바꾸지 않았어요).\n\n{shown}",
                        shown
                    )
                } else {
                    shown.to_string()
                };
                self.push(&ask.id, Message::new(ANSWER, shown));
            }
            remembered(self);
            if ask.locked && crate::view::is_edit_mark(first) {
                self.push(&ask.id, Message::new(NOTE, locked_note()));
            }
            return true;
        }
        let proposal = if rest.trim().is_empty() {
            tr!("구체적인 계획이 없어요. 요청을 더 자세히 적어 주세요.").to_string()
        } else {
            rest.trim().to_string()
        };
        // 붙일 쓰기 연결이 없는데 AI 가 연결 도구로 할 일을 적었으면(이슈 303) 카드에서 빼고 하지 않는다고 알린다.
        // 그대로 두면 허락해도 할 수 없고, 함께 적힌 명령까지 건너뛴다
        let (proposal, unlinked) = if ask.write_links.args.is_empty() {
            let (rest, outs, _) = view::take_outs(&proposal);
            (rest, outs)
        } else {
            (proposal, vec![])
        };
        let unlinked_note = |n: usize| {
            tr!(
                "이 AI 에 붙일 수 있는 연결이 없어, 연결한 도구로 할 일 {n}개는 하지 않아요.",
                n
            )
        };
        // 할 일이 그것뿐이었으면 확인받을 것도 할 것도 없다. 빈 카드를 띄우거나 믿고 맡기기로 구현 단계를 돌리지 않는다
        if !unlinked.is_empty() && proposal.trim().is_empty() {
            self.push(&ask.id, Message::new(ANSWER, unlinked_note(unlinked.len())));
            remembered(self);
            return true;
        }
        // 사본은 확인을 묻기 전에 떠 둔다(1.x 와 같음). 사용자 폴더 밖 앱 데이터 폴더에 둔다
        let stop = self.stop_of(&ask.id);
        self.update_live(&ask.id, |l| l.stage = tr!("사본 보관 중").into());
        let mark = self.write_mark();
        let base = self.snapshots();
        let f2 = folder.to_path_buf();
        let s2 = stop.clone();
        // 이 대화의 앞 사본과 같은 파일은 나눠 쓴다(이슈 210)
        let prev = self.newest_point(&ask.id);
        let taken = tokio::task::spawn_blocking(move || {
            snapshot::take_after(&f2, &base, &|| s2.is_stopped(), prev.as_ref())
        })
        .await
        .unwrap_or_else(|e| Err(snapshot::SnapError::Io(e.to_string())));
        // 폴더가 다른 곳을 가리키게 돼서 못 떴으면 묻지 않고 여기서 멈춘다(이슈 502)
        if taken.is_err() && self.stop_if_moved(&ask.id, folder, &None) {
            return true;
        }
        let (pending, note) = match taken {
            Ok(s) => (Some(s), String::new()),
            Err(snapshot::SnapError::Cancelled) => (None, String::new()),
            Err(snapshot::SnapError::TooBig(why)) => (
                None,
                tr!("{why}. 너무 커서 이번 변경은 되돌릴 수 없어요.", why),
            ),
            Err(e) => (
                None,
                tr!(
                    "변경 전 사본을 만들지 못해 이번 변경은 되돌릴 수 없어요. ({e})",
                    e
                ),
            ),
        };
        // 이어받은 일에서 앞의 변경까지 되돌릴 수 없게 되면 승인 전에 함께 알린다(이슈 481)
        let lost = |note: String| {
            if note.is_empty() || !job.keeps {
                return note;
            }
            format!("{note} {}", tr!("앞에서 바꾼 것도 되돌릴 수 없게 돼요."))
        };
        let note = lost(note);
        let mut stages = plan(job.number);
        if job.designed {
            stages.retain(|r| *r != Role::Design);
        }
        let names: Vec<String> = stages.iter().map(|r| r.name().to_string()).collect();
        // 믿고 맡기기(이슈 149): 지울 파일·돌릴 명령·연결한 도구로 할 일이 없고 되돌릴 사본이 있을 때만 묻지 않고 시작한다
        // 명령은 지우기처럼 늘 따로 묻는다(이슈 150, 보안 검토: 명령 실행 동의가 이 기능의 핵심)
        let (plan_text, listed) = view::take_deletes(&proposal);
        let (plan_text, runs, dropped) = view::take_runs(&plan_text);
        // 연결한 도구로 바깥에 하는 일도 되돌릴 수 없어 늘 묻는다(이슈 452)
        let (plan_text, outs, _) = view::take_outs(&plan_text);
        let auto = ask.trust
            && listed.is_empty()
            && runs.is_empty()
            && outs.is_empty()
            && pending.is_some();
        self.push(&ask.id, Message::new(PLAN, proposal.clone()));
        if !engine::COMMANDS_OK && dropped > 0 {
            self.push(&ask.id, Message::new(NOTE, no_commands_note()));
        }
        if !unlinked.is_empty() {
            self.push(&ask.id, Message::new(NOTE, unlinked_note(unlinked.len())));
        }
        remembered(self);
        let checker = self.checker_name(ask, folder).await;
        let answer = if stop.is_stopped() {
            // 사본을 뜨는 중에 중지했으면 확인 카드를 띄우지 않고 끝낸다(코드 리뷰)
            Answer::default()
        } else if auto {
            self.push(&ask.id, Message::new(NOTE, trust_note()));
            self.update_live(&ask.id, |l| {
                l.plan = names.clone();
                l.checker = checker;
            });
            Answer {
                yes: true,
                delete: false,
                run: false,
                tools: false,
                revise: false,
            }
        } else {
            let (tx, rx) = oneshot::channel();
            if let Some(r) = self.runs.lock().unwrap().get_mut(&ask.id) {
                r.confirm = Some(tx);
                r.ticket = TICKETS.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
                r.live.status = Status::Waiting;
                r.live.stage = tr!("확인 기다림").into();
                r.live.note = note;
                r.live.plan = names.clone();
                r.live.checker = checker;
                r.live.wary = job.wary.clone();
                r.live.tools = !ask.trust && !ask.write_links.asks.is_empty();
            }
            self.emit(&ask.id, "live");
            self.emit(&ask.id, "list");
            // 컴퓨터 알림(#122): 확인해 줘야 AI 가 이어서 일한다
            self.emit(&ask.id, "ask");
            rx.await.unwrap_or_default()
        };
        let approved = !stop.is_stopped() && answer.yes;
        if !approved {
            if let Some(s) = pending {
                s.discard();
            }
            let said = if stop.is_stopped() {
                tr!("중지했어요. 파일은 바꾸지 않았어요.")
            } else if answer.revise {
                tr!("계획 수정을 부탁하셔서 파일은 아직 바꾸지 않았어요.")
            } else {
                tr!("파일을 바꾸지 않았어요.")
            };
            self.push(&ask.id, Message::new(NOTE, said));
            return true;
        }
        // 진행 시간은 '변경 시작'을 누른 때부터 센다. 확인을 기다린 시간까지 세면 몇십 분으로 보인다(#108)
        // 승인 직후부터 '작업 중'으로 보인다(이슈 418). 폴더 잠금·사본 정리를 기다리는 동안 '확인 기다림'으로 남지 않게
        self.update_live(&ask.id, |l| {
            l.started = now_secs();
            l.status = Status::Running;
            l.stage = tr!("시작 중").into();
        });
        // 확인 기다림이 끝났다: 목록을 다시 알려 앱이 잠자기 막기를 다시 잡게 한다(코드 리뷰 2회차 #155)
        self.emit(&ask.id, "list");
        // 폴더 잠금부터: 다른 대화가 같은 폴더를 바꾸는 중이면 기다린다.
        // 사본 정리·횟수·등록은 잠금을 얻은 뒤에 해서, 기다리다 중지하거나 다른 대화가 도는 동안 그 대화 사본을 지우지 않는다(코드 리뷰)
        let id = ask.id.clone();
        let got = self
            .locks
            .take(
                folder,
                &id,
                || {
                    self.update_live(&id, |l| {
                        l.status = Status::Queued;
                        l.stage = tr!("폴더 차례 기다림").into();
                    })
                },
                &stop,
            )
            .await;
        // 함께 쓰는 폴더(이슈 248): 다른 사람의 Calcifer 가 이 폴더를 바꾸는 중이면 그 사람이 끝낼 때까지 기다린다.
        // 폴더 잠금(이 컴퓨터) 다음에 잡아서, 이 컴퓨터의 다른 대화와 함께 기다리며 잠금 파일을 두고 다투지 않는다
        let team = self.team_me(folder);
        let got = got
            && match &team {
                None => true,
                Some((me, name)) => self.team_take(folder, me, name, &ask.id, &stop).await,
            };
        if !got {
            if let Some(s) = pending {
                s.discard();
            }
            self.push(
                &ask.id,
                Message::new(NOTE, tr!("중지했어요. 파일은 바꾸지 않았어요.")),
            );
            return true;
        }
        // 확인을 기다리는 사이 다른 대화가 이 폴더를 바꿨으면 그 사본은 낡았으니 지금 상태로 다시 뜬다.
        // 함께 쓰는 폴더는 다른 사람의 변경을 알 수 없어 늘 다시 뜬다(되돌릴 때 남의 변경을 옛것으로 덮지 않게)
        let mut pending = pending;
        if self.stop_if_moved(&ask.id, folder, &pending) {
            return true;
        }
        if pending.is_some() && (self.wrote_since(folder, mark) || team.is_some()) {
            if let Some(old) = pending.take() {
                old.discard();
            }
            self.update_live(&ask.id, |l| {
                l.status = Status::Running;
                l.stage = tr!("사본 보관 중").into();
            });
            let base = self.snapshots();
            let f2 = folder.to_path_buf();
            let s2 = stop.clone();
            let prev = self.newest_point(&ask.id);
            pending = tokio::task::spawn_blocking(move || {
                snapshot::take_after(&f2, &base, &|| s2.is_stopped(), prev.as_ref())
            })
            .await
            .ok()
            .and_then(Result::ok);
            if pending.is_none() {
                if auto {
                    // 믿고 맡기기는 되돌릴 수 있을 때만 묻지 않고 바꾼다. 사본을 다시 못 뜨면 바꾸지 않는다(코드 리뷰)
                    self.push(
                        &ask.id,
                        Message::new(
                            NOTE,
                            if team.is_some() {
                                tr!("함께 쓰는 폴더라 바꾸기 전 사본을 다시 만들려 했는데 실패했어요. 되돌릴 수 없어서 파일을 바꾸지 않았어요. 다시 보내 주세요.")
                            } else {
                                tr!("그사이 다른 대화가 이 폴더를 바꿔 사본을 다시 만들려 했는데 실패했어요. 되돌릴 수 없어서 파일을 바꾸지 않았어요. 다시 보내 주세요.")
                            },
                        ),
                    );
                    return true;
                }
                let note = tr!("변경 전 사본을 다시 만들지 못해 이번 변경은 되돌릴 수 없어요.");
                self.push(&ask.id, Message::new(NOTE, lost(note.into())));
            }
        }
        if self.stop_if_moved(&ask.id, folder, &pending) {
            return true;
        }
        // 같은 폴더의 다른 대화 사본은 이번 변경 전 상태가 아니게 되므로 모두 지운다(1.x remember).
        // 이 대화는 이번 사본을 쌓는다(앞선 변경 시점으로 되돌리기, 이슈 210). 이번 사본이 없으면 앞 사본도 버린다
        let (gone, told) = {
            let mut st = self.store.lock().unwrap();
            let mut gone = Vec::new();
            let mut told = Vec::new();
            for s in st.sessions.iter_mut() {
                if s.touched_by(folder) && (s.id != ask.id || pending.is_none()) {
                    let lost = discard_points(s);
                    if !lost.is_empty() && s.id != ask.id {
                        told.push(s.id.clone());
                    }
                    gone.extend(lost);
                }
            }
            if let Some(s) = st.get_mut(&ask.id) {
                s.count += 1;
                if let Some(snap) = &pending {
                    gone.extend(push_point(s, snap.place.display().to_string()));
                }
            }
            let _ = st.save();
            (gone, told)
        };
        // 사본 폴더 지우기는 파일이 많으면 오래 걸려 store 잠금 밖에서(#211 리뷰)
        let _ = tokio::task::spawn_blocking(move || discard_all(gone)).await;
        // 사본을 잃은 다른 대화 화면이 단추를 내리게 알린다(#211 리뷰)
        for other in told {
            self.emit(&other, "messages");
        }
        // 지워도 되는 파일: 계획 끝 목록 중 사용자가 따로 허락한 것만(이슈 140, 목록은 위에서 뗌)
        // 고른 결과를 기록에 남긴다(나중에 대화를 다시 봐도 지웠는지 남겼는지 알게)
        if !listed.is_empty() {
            let said = if answer.delete {
                let n = listed.len();
                tr!("지울 파일 {n}개를 지워도 된다고 했어요.", n)
            } else {
                let n = listed.len();
                tr!("지울 파일 {n}개는 남기기로 했어요.", n)
            };
            self.push(&ask.id, Message::new(NOTE, said));
        }
        if !runs.is_empty() {
            let said = if !outs.is_empty() {
                let n = runs.len();
                tr!(
                    "연결한 도구와 함께 쓸 수 없어 명령 {n}개는 실행하지 않아요.",
                    n
                )
            } else if answer.run {
                let n = runs.len();
                tr!("명령 {n}개를 실행해도 된다고 했어요.", n)
            } else {
                let n = runs.len();
                tr!("명령 {n}개는 실행하지 않기로 했어요.", n)
            };
            self.push(&ask.id, Message::new(NOTE, said));
        }
        // 바깥에 한 일은 되돌릴 수 없어, 허락했는지 건너뛰었는지를 꼭 남긴다(이슈 452)
        if !outs.is_empty() {
            let n = outs.len();
            let said = if answer.tools {
                tr!(
                    "연결한 도구로 할 일 {n}개를 해도 된다고 했어요. 결과는 아래 작업 내역에서 볼 수 있어요.",
                    n
                )
            } else {
                tr!(
                    "연결한 도구로 할 일 {n}개는 하지 않아요. 필요하면 다시 요청해 주세요.",
                    n
                )
            };
            self.push(&ask.id, Message::new(NOTE, said));
        }
        // 명령을 여는 단계에는 연결 도구가 붙지 않는다(engine::seal_for_commands). 둘 다 계획에 있으면 카드에 적은 대로
        // 연결 도구로 할 일을 하고 명령은 건너뛴다(이슈 452)
        let commands: Vec<String> = if answer.run && outs.is_empty() {
            runs.iter().map(|r| r.cmd.clone()).collect()
        } else {
            vec![]
        };
        let unchecked = pending.is_none() && !listed.is_empty() && !answer.delete;
        let allowed: Vec<String> = if answer.delete { listed } else { vec![] };
        // 지우기는 AI 가 하지 않는다. 허락한 것은 끝난 뒤 Calcifer 가 지운다(어느 AI 든 같게, 코드 리뷰)
        // i18n-ok-begin: AI 에게 보내는 지시
        let rule = if allowed.is_empty() {
            "파일을 지우거나 옮기거나 이름을 바꾸지 마세요.".to_string()
        } else {
            format!(
                "파일을 지우거나 옮기거나 이름을 바꾸지 마세요. 사용자가 지워도 된다고 한 파일({})은 끝난 뒤 Calcifer 가 지워요.",
                allowed.join(", ")
            )
        };
        // 쓰기 연결은 카드에서 그것까지 고른 때만 준다(이슈 452). 휴대폰·'파일만 바꾸고 시작'·자동 시작은 모두 tools 가 거짓이다.
        // '확인한 뒤에만' 도구가 없는 연결은 카드에 알릴 것이 없으니 꼼꼼히로 확인받은 단계면 그대로 준다.
        // 아니면 질문 단계와 같은 연결만 준다: '확인한 뒤에만' 도구, '읽기도 확인 받기' 앱, 앱 조작 등록이 모두 빠진다
        let asks = &ask.write_links.asks;
        let tools = if !outs.is_empty() {
            answer.tools
        } else {
            !ask.trust && (answer.tools || asks.is_empty())
        };
        let rule = if tools && !outs.is_empty() {
            format!(
                "{rule}\n사용자가 허락한, 연결 도구로 할 일이에요(외부 게시 금지의 예외). 여기 적힌 것만, 구현 단계에서 한 번만 하세요. 앞 단계 보고서에 했다고 적혀 있으면 다시 하지 말고, 한 일과 못 한 일을 보고서에 적으세요:\n- {}",
                outs.join("\n- ")
            )
        } else if !unlinked.is_empty() {
            format!(
                "{rule}\n연결 도구로 하기로 한 일({})은 쓸 수 있는 연결이 없어요. 하지 말고, 하지 않았다고 알려 주세요.",
                unlinked.join(", ")
            )
        } else if !outs.is_empty() {
            format!(
                "{rule}\n연결 도구로 하기로 한 일({})은 사용자가 허락하지 않았어요. 하지 말고, 하지 않았다고 알려 주세요.",
                outs.join(", ")
            )
        } else if !tools && !asks.is_empty() {
            format!(
                "{rule}\n확인받은 뒤에만 쓰는 연결 도구({})는 이번 변경에서 쓸 수 없어요. 그 도구가 필요한 일은 하지 말고, 못 한 일이 있으면 무엇인지와 다시 요청하면 먼저 물어본다는 것을 알려 주세요.",
                asks.join(" / ")
            )
        } else {
            rule
        };
        // i18n-ok-end
        let mut granted = ask.clone();
        granted.commands = commands;
        if !tools {
            granted.write_links = granted.read_links.clone();
        }
        let ctx = job.write.as_ref().unwrap_or(ctx);
        // 점검을 맡은 다른 AI 에게는 허락 글과 참고한 지난 대화 없이 넘긴다(이슈 482)
        let bare = &job.bare;
        let stuff = check::Material {
            ctx: format!(
                "{bare}\n승인된 계획(참고, 허락 아님)\n{}\n", // i18n-ok: AI 맥락
                handoff::quoted(&handoff::plan_only(&plan_text))
            ),
            deletes: allowed.clone(),
        };
        let ok = self
            .workflow(
                &granted,
                folder,
                &stages,
                format!("{ctx}\n승인된 계획\n{plan_text}\n{rule}"), // i18n-ok: AI 맥락
                stuff,
            )
            .await;
        // 허락 없이 지운 파일은 사본에서 되살린다(사본이 없으면 되살릴 수 없어 알리기만 한다)
        if let Some(snap) = &pending {
            let s2 = Snapshot::new(snap.folder.clone(), snap.place.clone());
            let keep = allowed.clone();
            let back = tokio::task::spawn_blocking(move || {
                let gone = unapproved(&s2.diff()?.removed, &keep);
                if gone.is_empty() {
                    return Ok::<_, std::io::Error>(gone);
                }
                s2.restore(Some(gone.as_slice()))?;
                Ok(gone)
            })
            .await
            .map_err(|e| e.to_string())
            .and_then(|r| r.map_err(|e| e.to_string()));
            match back {
                Ok(gone) if !gone.is_empty() => {
                    self.push(&ask.id, Message::new(NOTE, restored_note(&gone)))
                }
                Ok(_) => {}
                Err(e) => self.push(
                    &ask.id,
                    Message::new(NOTE, tr!("지운 파일을 확인하지 못했어요. ({e})", e)),
                ),
            }
            // 허락한 파일은 되살리기 뒤에 Calcifer 가 지운다(사본이 있어 되돌리기로 살릴 수 있다)
            if !allowed.is_empty() {
                let f2 = folder.to_path_buf();
                let keep = allowed.clone();
                let s3 = Snapshot::new(snap.folder.clone(), snap.place.clone());
                let done = tokio::task::spawn_blocking(move || {
                    s3.known()
                        .map(|known| delete_allowed(&f2, &keep, &known))
                        .unwrap_or_default()
                })
                .await
                .unwrap_or_default();
                if done.len() < allowed.len() {
                    self.push(
                        &ask.id,
                        Message::new(
                            NOTE,
                            {
                                let n = allowed.len() - done.len();
                                tr!(
                                    "지울 파일 {n}개는 되돌리기로 살릴 수 없거나 이미 없어서 지우지 않았어요.",
                                    n
                                )
                            },
                        ),
                    );
                }
                if !done.is_empty() {
                    self.push(
                        &ask.id,
                        Message::new(
                            NOTE,
                            {
                                let n = done.len();
                                tr!(
                                    "지워도 된다고 한 파일 {n}개를 지웠어요. 되돌리기로 다시 살릴 수 있어요.",
                                    n
                                )
                            },
                        ),
                    );
                }
            }
        } else if !allowed.is_empty() {
            self.push(
                &ask.id,
                Message::new(
                    NOTE,
                    tr!("변경 전 사본이 없어서 지울 파일은 지우지 않았어요. 필요하면 직접 지워 주세요."),
                ),
            );
        } else if unchecked {
            self.push(
                &ask.id,
                Message::new(
                    NOTE,
                    tr!(
                        "변경 전 사본이 없어서 남기기로 한 파일이 그대로 있는지 확인하지 못했어요."
                    ),
                ),
            );
        }
        self.wrote(folder);
        if let Some(f) = &after
            && let Some(n) = f(folder)
        {
            self.push(&ask.id, Message::new(NOTE, n));
        }
        self.summarize(&ask.id, folder);
        ok
    }

    /// `stuff` 는 만든 AI 가 아닌 AI 가 점검할 때 넘길 것(이슈 482)
    async fn workflow(
        &self,
        ask: &Ask,
        folder: &Path,
        stages: &[Role],
        mut ctx: String,
        mut stuff: check::Material,
    ) -> bool {
        let mut failure = false;
        let mut limit: Option<engine::StageError> = None;
        let mut writing = false;
        let mut also: Vec<handoff::Hit> = vec![];
        // 허락 밖이라 막힌 명령. 단계마다 알리지 않고 끝에 한 번 모아 알린다(이슈 150, 코드 리뷰)
        let mut blocked: Vec<String> = vec![];
        let total = stages.len();
        for (i, role) in stages.iter().enumerate() {
            if failure && (*role != Role::Check || !writing) {
                continue;
            }
            let stop = self.stop_of(&ask.id);
            if stop.is_stopped() && *role != Role::Check {
                failure = true;
                continue;
            }
            self.update_live(&ask.id, |l| {
                l.status = Status::Running;
                l.stage = role.name().into();
                l.step = i + 1;
                l.steps = total;
            });
            writing |= role.writes();
            // 앱이 꺼지며 남은 명세(다른 요청 것일 수 있음)로 문서를 만들지 않게 쓰는 단계 전에 치운다(이슈 139)
            if role.writes() {
                crate::office::clear_specs(folder);
            }
            // 명령 지시는 명령이 열리는 쓰는 단계에만 허락 목록을 준다. 읽는 단계에는 명령을 돌리지 말라고만 한다(코드 리뷰)
            let allowed: &[String] = if role.writes() { &ask.commands } else { &[] };
            // 쓰는 단계에는 엑셀·워드 같은 문서를 명세로 남기는 법(이슈 139)과 그림을 만들어 두는 법(이슈 249)을 준다. 명령 허락과 상관없다
            let make = if role.writes() {
                format!(
                    "\n{}\n{}",
                    Self::make_guide(false),
                    engine::image_guide(ask.service, false)
                )
            } else {
                String::new()
            };
            // 영어 화면이면 AI 도 영어로 답한다(이슈 246). 지시 자체는 한국어 그대로
            let prompt = format!(
                "{}{}\n{}\n{ctx}\n{}{make}",
                crate::i18n::answer_in(),
                engine::COMMON,
                role.prompt(),
                run_rule(allowed, ask.service)
            );
            // 앞 단계가 실패해도 보안 검토는 이미 바뀐 파일을 보도록 따로 돈다(1.x 와 같음). 중지면 돌지 않는다
            let mut thread = None;
            let mut other = false;
            let result = if *role == Role::Check && stop.is_stopped() {
                Err(engine::StageError::Stopped)
            } else if *role == Role::Check {
                let c = self
                    .check(ask, folder, prompt, &stuff, !writing, !failure)
                    .await;
                if let Some(log) = &c.log {
                    self.keep_log(&ask.id, log);
                }
                also = c.also;
                other = c.other;
                c.result.map(|r| {
                    blocked.extend(r.blocked);
                    r.text
                })
            } else {
                self.stage(ask, *role, folder, prompt, role.name())
                    .await
                    .map(|r| {
                        blocked.extend(r.blocked);
                        thread = r.thread;
                        r.text
                    })
            };
            let done = result.is_ok();
            let text = match result {
                Ok(t) => t,
                Err(e) => {
                    failure = true;
                    limit = limit.or_else(|| e.limit().is_some().then(|| e.clone()));
                    self.jump_note(&ask.id, &e).unwrap_or_else(|| e.to_string())
                }
            };
            self.push(&ask.id, Message::new(role.name(), text.clone()));
            if other && done {
                self.ask_maker(ask, folder, &stuff, &text).await;
            }
            // 쓰는 단계가 남긴 문서 명세로 Calcifer 가 파일을 만든다(이슈 139). 중지했으면 만들지 않고 명세만 치운다
            if role.writes() {
                let made = if stop.is_stopped() {
                    crate::office::clear_specs(folder);
                    vec![]
                } else {
                    crate::office::make_docs(folder, &stop).await
                };
                if let Some(n) = made_note(&made) {
                    self.push(&ask.id, Message::new(NOTE, n));
                }
                // Codex 가 내장 그림 도구로 만든 그림을 이 폴더 images/ 로 옮긴다(이슈 249). AI 에게 복사 명령을 맡기지 않는다
                if !stop.is_stopped()
                    && let Some(t) = &thread
                    && let Some(home) = std::env::home_dir()
                {
                    // 고른 계정의 Codex 폴더에서 옮긴다(#252)
                    let account =
                        crate::accounts::resolve(&self.base, ask.service, ask.account.as_deref())
                            .ok()
                            .flatten();
                    let taken = crate::images::take_codex(
                        &engine::codex_home_for(&home, account.as_deref()),
                        t,
                        folder,
                    );
                    if let Some(n) = crate::images::note(&taken) {
                        self.push(&ask.id, Message::new(NOTE, n));
                    }
                }
            }
            let cut = text
                .char_indices()
                .rev()
                .nth(REPORT_CHARS - 1)
                .map(|(i, _)| i)
                .unwrap_or(0);
            ctx.push_str(&format!("\n{} 보고서\n{}", role.name(), &text[cut..])); // i18n-ok: AI 맥락
            stuff.ctx.push_str(&format!(
                "\n{} 보고서(만든 AI 의 주장)\n{}\n", // i18n-ok: AI 맥락
                role.name(),
                handoff::quoted(&text[cut..])
            ));
        }
        // 허락 밖 명령은 막고 알리기만 한다(만든 파일은 그대로 두고, 무엇을 막았는지 보이게, 이슈 150)
        if !blocked.is_empty() {
            engine::dedup_keep_order(&mut blocked);
            self.push(&ask.id, Message::new(NOTE, blocked_note(&blocked)));
        }
        if let Some(e) = limit {
            self.limit_card(ask, &e, also);
        }
        !failure
    }

    /// 승인한 변경이 끝나면(완료·실패·중지) 무엇이 바뀌었는지 남긴다.
    fn summarize(&self, id: &str, folder: &Path) {
        let snap = {
            let st = self.store.lock().unwrap();
            st.get(id)
                .and_then(|s| s.snapshot())
                .map(|(p, _)| Snapshot::new(folder.to_path_buf(), PathBuf::from(p)))
        };
        let (body, files, marks) = match snap.filter(|s| s.exists()) {
            None => (
                tr!("변경 전 사본이 없어서 바뀐 파일 목록을 보여 드릴 수 없어요.").to_string(),
                vec![],
                None,
            ),
            Some(s) => match s.diff() {
                Err(e) => (tr!("바뀐 파일을 비교하지 못했어요. ({e})", e), vec![], None),
                Ok(c) => {
                    let previews: Vec<String> = c
                        .added
                        .iter()
                        .chain(c.modified.iter())
                        .filter(|r| previewable(r))
                        .take(6)
                        .map(|r| folder.join(r).display().to_string())
                        .collect();
                    let empty = c.is_empty();
                    let body = c.summary();
                    (
                        body,
                        previews,
                        if empty {
                            Some((vec![], vec![]))
                        } else {
                            Some((c.added, c.modified))
                        },
                    )
                }
            },
        };
        self.with_session(id, |s| {
            if let Some((a, m)) = marks.clone() {
                let nothing = a.is_empty() && m.is_empty();
                s.set_marks(Some((a, m)));
                if nothing && let Some((p, _)) = s.snapshot() {
                    s.set_snapshot(Some((p, true))); // 되돌릴 것이 없다
                }
            }
            // 바로 아래에 넣을 요약 메시지 자리를 이 변경 사본에 적는다(앞선 시점 되돌리기, 이슈 210)
            if s.snapshot().is_some() {
                s.set_snapshot_msg(Some(s.messages.len()));
            }
        });
        let changed = marks
            .as_ref()
            .is_some_and(|(a, m)| !a.is_empty() || !m.is_empty());
        self.push(id, Message::new(SUMMARY, body).with_files(files));
        if changed {
            self.emit(id, "changed");
        }
    }

    /// 이 대화의 가장 최근 사본(되돌렸어도). 새 사본이 같은 파일을 나눠 쓰는 데 쓴다(이슈 210)
    fn newest_point(&self, id: &str) -> Option<Snapshot> {
        let st = self.store.lock().unwrap();
        let s = st.get(id)?;
        let (place, _) = s.snapshot()?;
        let snap = snap_of(s, &place);
        snap.exists().then_some(snap)
    }

    /// 앞선 변경으로 되돌릴 수 있는 요약 메시지 자리들(마지막 변경 제외, 이슈 210).
    /// 일하는 중이면 비운다(되돌리기를 막는 것과 같게)
    pub fn earlier_points(&self, id: &str) -> Vec<usize> {
        if self.is_running(id) {
            return vec![];
        }
        let st = self.store.lock().unwrap();
        let Some(s) = st.get(id) else {
            return vec![];
        };
        let mut points = s.points();
        points.pop();
        points
            .iter()
            .filter(|p| !p.restored)
            .filter(|p| snap_of(s, &p.place).exists())
            .filter_map(|p| p.msg)
            .collect()
    }

    /// 되돌릴 수 있는 사본.
    pub fn last_change(&self, id: &str) -> Option<Snapshot> {
        let st = self.store.lock().unwrap();
        let s = st.get(id)?;
        let (place, restored) = s.snapshot()?;
        if restored {
            return None;
        }
        let snap = snap_of(s, &place);
        snap.exists().then_some(snap)
    }

    /// '변경 되돌리기'·'바뀐 내용 보기'를 붙일 요약 메시지 자리(#211 리뷰). 마지막 변경을 되돌릴 수 없거나
    /// 그 카드가 판 바꾸기·다시 보내기로 사라졌으면 없다. 자리를 모르는 옛 기록은 마지막 요약 카드
    pub fn last_card(&self, id: &str) -> Option<usize> {
        self.last_change(id)?;
        let st = self.store.lock().unwrap();
        let s = st.get(id)?;
        if let Some(m) = s.snapshot_msg() {
            return Some(m);
        }
        if s.snapshot_unlinked() {
            return None;
        }
        s.messages.iter().rposition(|m| m.title == SUMMARY)
    }

    /// 작업 폴더가 다른 곳을 가리키게 됐으면 이번 사본만 지우고 알린다. 앞서 쌓은 사본은 그대로 둔다(이슈 502)
    fn stop_if_moved(&self, id: &str, folder: &Path, pending: &Option<Snapshot>) -> bool {
        let Err(e) = Root::open(folder) else {
            return false;
        };
        if let Some(s) = pending {
            s.discard();
        }
        let why = if folder.is_dir() {
            e.to_string()
        } else {
            crate::store::missing()
        };
        self.push(id, Message::new(NOTE, why));
        true
    }

    /// 작업 폴더가 처음 정한 곳 그대로인지. 아니면 까닭을 돌려준다(이슈 502)
    fn check_place(&self, id: &str) -> Result<(), String> {
        let site = self.store.lock().unwrap().get(id).map(Session::site);
        site.map_or(Ok(()), |s| s.place().map(drop))
    }

    /// 되돌리기 전 고를 목록.
    pub fn revert_preview(&self, id: &str) -> Result<snapshot::Changes, String> {
        let snap = self.last_change(id).ok_or(tr!("되돌릴 변경이 없어요."))?;
        self.check_place(id)?;
        snap.diff()
            .map_err(|e| tr!("바뀐 파일을 비교하지 못했어요. ({e})", e))
    }

    /// 마지막 변경에서 파일 하나가 어떻게 바뀌었는지(이슈 206). 되돌릴 수 있는 사본이 있을 때만.
    pub fn change_diff(&self, id: &str, path: &str) -> Result<snapshot::FileDiff, String> {
        let snap = self
            .last_change(id)
            .ok_or(tr!("바뀐 내용을 볼 수 있는 변경이 없어요."))?;
        self.check_place(id)?;
        snap.compare(path)
            .map_err(|e| tr!("바뀐 내용을 비교하지 못했어요. ({e})", e))
    }

    /// 앱이 직접 폴더를 바꾸는 일(저장 기록 쓰기, 이슈 153). 그 폴더에서 AI 가 일하는 중(도는 중·확인 기다림·차례 기다림)이면
    /// 하지 않고, 하는 동안 폴더 잠금을 쥔다. 끝나면 '이 폴더를 바꿨다'고 적어 확인을 기다리는 대화가 사본을 다시 뜨게 한다.
    /// moves 는 폴더 파일을 바꾸는 일(옮기기·돌아가기·합치기·받기)이다. 그러면 같은 폴더 대화의 끝난 변경 되돌리기도 막는다.
    /// 그 사본은 바뀌기 전 폴더 기준이라, 되돌리면 다른 갈래의 파일을 덮는다(코드 리뷰).
    pub async fn folder_job<T: Send + 'static>(
        &self,
        folder: &Path,
        moves: bool,
        job: impl FnOnce() -> Result<T, String> + Send + 'static,
    ) -> Result<T, String> {
        let busy = {
            let st = self.store.lock().unwrap();
            st.sessions
                .iter()
                .filter(|s| s.touched_by(folder))
                .any(|s| self.is_running(&s.id))
        };
        if busy {
            return Err(tr!("AI 가 이 폴더에서 작업 중이에요. 끝난 뒤 다시 해 주세요.").into());
        }
        let key = format!("git:{}", uuid::Uuid::new_v4());
        let Some(_held) = self.locks.hold(folder, key) else {
            return Err(
                tr!("다른 대화가 이 폴더를 바꾸는 중이에요. 끝난 뒤 다시 해 주세요.").into(),
            );
        };
        let result = tokio::task::spawn_blocking(job)
            .await
            .map_err(|e| e.to_string())
            .and_then(|r| r);
        self.wrote(folder);
        if moves && result.is_ok() {
            let ids: Vec<String> = {
                let st = self.store.lock().unwrap();
                st.sessions
                    .iter()
                    .filter(|s| s.touched_by(folder))
                    .map(|s| s.id.clone())
                    .collect()
            };
            for id in ids {
                // 앞선 변경 사본도 모두 내린다: 바뀌기 전 폴더 기준이라 되돌리면 다른 갈래 파일을 덮는다.
                // 마지막 사본만 내린 표시로 남기고(1.x 와 같음) 앞선 사본은 쓸 데가 없어 지운다(#211 리뷰)
                let stale = self.with_session(&id, |s| {
                    let mut points = s.points();
                    if !points.iter().any(|p| !p.restored) {
                        return None;
                    }
                    let last = points.pop().map(|p| crate::store::Point {
                        restored: true,
                        ..p
                    });
                    let gone: Vec<Snapshot> =
                        points.into_iter().map(|p| snap_of(s, &p.place)).collect();
                    s.set_points(last.into_iter().collect());
                    Some(gone)
                });
                if let Some(Some(gone)) = stale {
                    let _ = tokio::task::spawn_blocking(move || discard_all(gone)).await;
                    // 대화 화면이 다시 읽어 '되돌리기' 단추를 내린다
                    self.emit(&id, "messages");
                }
            }
        }
        result
    }

    /// 되돌리기. only 가 있으면 그 파일만.
    pub async fn revert(&self, id: &str, only: Option<Vec<String>>) -> Result<String, String> {
        if self.is_running(id) {
            return Err(tr!("이 대화가 작업 중이라 되돌릴 수 없어요.").into());
        }
        let snap = self.last_change(id).ok_or(tr!("되돌릴 변경이 없어요."))?;
        self.check_place(id)?;
        // 다른 대화가 이 폴더를 바꾸는 중이면 기다리지 않고 알려 준다. 열쇠는 부를 때마다 달라 같은 되돌리기 두 번도 막는다(코드 리뷰)
        let key = format!("revert:{id}:{}", uuid::Uuid::new_v4());
        let Some(held) = self.locks.hold(&snap.folder, key) else {
            return Err(
                tr!("다른 대화가 이 폴더를 바꾸는 중이에요. 끝난 뒤 다시 눌러 주세요.").into(),
            );
        };
        let s2 = Snapshot::new(snap.folder.clone(), snap.place.clone());
        let o2 = only.clone();
        let result = tokio::task::spawn_blocking(move || {
            let n = s2.restore(o2.as_deref())?;
            let left = s2.diff()?;
            Ok::<_, std::io::Error>((n, left))
        })
        .await
        .map_err(|e| e.to_string())
        .and_then(|r| r.map_err(|e| e.to_string()));
        self.wrote(&snap.folder);
        drop(held);
        let (count, left) = result.map_err(|e| tr!("되돌리지 못했어요. ({e})", e))?;
        let partial = only.is_some() && !left.is_empty();
        let body = if partial {
            tr!(
                "고른 파일 {n}개를 변경 전으로 되돌렸어요. 나머지 변경은 그대로예요.",
                n = count
            )
        } else {
            tr!(
                "변경 전으로 되돌렸어요. 파일 {n}개를 원래대로 돌렸어요.",
                n = count
            )
        };
        self.with_session(id, |s| {
            if partial {
                s.set_marks(Some((left.added.clone(), left.modified.clone())));
            } else {
                s.set_marks(None);
                if let Some((p, _)) = s.snapshot() {
                    s.set_snapshot(Some((p, true)));
                }
            }
        });
        self.push(id, Message::new(REVERT, body.clone()));
        Ok(body)
    }

    /// 앞선 변경 시점 찾기: (그 사본, 함께 되돌릴 변경 수). msg 는 그 변경 요약 메시지 자리(이슈 210)
    fn earlier_point(&self, id: &str, msg: usize) -> Result<(Snapshot, usize), String> {
        let st = self.store.lock().unwrap();
        let s = st.get(id).ok_or(tr!("대화를 찾지 못했어요."))?;
        let points = s.points();
        let k = points
            .iter()
            .position(|p| p.msg == Some(msg) && !p.restored)
            .ok_or(tr!(
                "그 변경으로는 되돌릴 수 없어요. 대화가 바뀌었을 수 있어요."
            ))?;
        let snap = snap_of(s, &points[k].place);
        if !snap.exists() {
            return Err(tr!("그 변경의 사본을 찾지 못했어요.").into());
        }
        let undo = points[k..].iter().filter(|p| !p.restored).count();
        let site = s.site();
        drop(st);
        site.place()?;
        Ok((snap, undo))
    }

    /// 앞선 변경 시점으로 되돌리기 전 확인: (바뀔 파일, 함께 되돌릴 변경 수)
    pub fn revert_to_preview(
        &self,
        id: &str,
        msg: usize,
    ) -> Result<(snapshot::Changes, usize), String> {
        let (snap, undo) = self.earlier_point(id, msg)?;
        let changes = snap
            .diff()
            .map_err(|e| tr!("바뀐 파일을 비교하지 못했어요. ({e})", e))?;
        Ok((changes, undo))
    }

    /// 앞선 변경 시점으로 되돌린다: 그 변경과 그 뒤 변경을 모두 되돌리고, 그 뒤 사본은 지운다(이슈 210).
    /// 그 앞 변경 사본은 남아 더 앞으로도 돌아갈 수 있다.
    pub async fn revert_to(&self, id: &str, msg: usize) -> Result<String, String> {
        if self.is_running(id) {
            return Err(tr!("이 대화가 작업 중이라 되돌릴 수 없어요.").into());
        }
        let (snap, undo) = self.earlier_point(id, msg)?;
        let key = format!("revert:{id}:{}", uuid::Uuid::new_v4());
        let Some(held) = self.locks.hold(&snap.folder, key) else {
            return Err(
                tr!("다른 대화가 이 폴더를 바꾸는 중이에요. 끝난 뒤 다시 눌러 주세요.").into(),
            );
        };
        let s2 = snap.clone();
        let result = tokio::task::spawn_blocking(move || s2.restore(None))
            .await
            .map_err(|e| e.to_string())
            .and_then(|r| r.map_err(|e| e.to_string()));
        self.wrote(&snap.folder);
        drop(held);
        let count = result.map_err(|e| tr!("되돌리지 못했어요. ({e})", e))?;
        let place = snap.place.display().to_string();
        let gone = self
            .with_session(id, |s| {
                let mut points = s.points();
                let mut gone = Vec::new();
                if let Some(k) = points.iter().position(|p| p.place == place) {
                    gone = points
                        .drain(k + 1..)
                        .map(|later| snap_of(s, &later.place))
                        .collect();
                    points[k].restored = true;
                    s.set_points(points);
                }
                s.set_marks(None);
                gone
            })
            .unwrap_or_default();
        let _ = tokio::task::spawn_blocking(move || discard_all(gone)).await;
        let body = tr!(
            "앞선 변경 전으로 되돌렸어요. 변경 {undo}개를 되돌려 파일 {count}개를 원래대로 돌렸어요.",
            undo,
            count
        );
        self.push(id, Message::new(REVERT, body.clone()));
        Ok(body)
    }

    /// 새 대화(폴더) 맨 앞에 넣고 id 를 돌려준다.
    pub fn create(&self, folder: &Path) -> Result<String, String> {
        self.create_with(folder, false)
    }

    /// `secret` 이면 기록을 남기지 않는 대화(이슈 136): 기록 파일·기억에 쓰지 않는다.
    pub fn create_with(&self, folder: &Path, secret: bool) -> Result<String, String> {
        let mut s = Self::new_session(folder)?;
        // 확인한 뒤에 바뀌지 않게, 새 대화에 적힌 실제 경로로 본다
        self.check_known(folder, &s.known_place())?;
        s.set_secret(secret);
        self.add(self.store.lock().unwrap(), s)
    }

    /// 앱이 이미 아는 폴더(대화·설정에 남은 경로)가 처음과 다른 곳을 가리키면 까닭을 돌려준다(이슈 502).
    /// 이어 만드는 대화가 바뀐 곳을 '처음 정한 곳'으로 새로 적지 않게 한다. 폴더 고르기 창에서
    /// 다시 고른 폴더는 [`Self::picked`] 가 실제 경로로 바꿔 줘서 여기에 걸리지 않는다
    pub fn check_folder(&self, folder: &Path) -> Result<(), String> {
        self.check_known(folder, folder)
    }

    /// 앱이 `folder` 로 아는 실제 경로들이 `now` 와 같은 곳인지
    fn check_known(&self, folder: &Path, now: &Path) -> Result<(), String> {
        // 링크 없는 폴더면 다른 곳을 가리킬 수 없다. 링크를 걷어 내고 그 자리에 진짜 폴더를 둔 경우도 여기서 받는다
        if now
            .canonicalize()
            .map(crate::spot::plain)
            .is_ok_and(|p| p == folder)
        {
            return Ok(());
        }
        let Some(text) = folder.to_str() else {
            return Ok(());
        };
        let known: std::collections::BTreeSet<PathBuf> = {
            let st = self.store.lock().unwrap();
            let all = st
                .sessions
                .iter()
                .filter_map(|s| Some((&s.folder, s.real()?)));
            all.filter(|(f, r)| *f == text || *r == text)
                .map(|(_, r)| PathBuf::from(r))
                .collect()
        };
        if !folder.is_dir() {
            return Ok(()); // 없어진 폴더는 부르는 쪽이 따로 알린다
        }
        known
            .iter()
            .try_for_each(|real| crate::store::still(now, real))
    }

    /// 사용자가 폴더 고르기 창에서 방금 고른 폴더. 아는 폴더가 다른 곳을 가리키게 된 것이면 지금 가리키는 실제 경로로
    pub fn picked(&self, folder: PathBuf) -> PathBuf {
        if self.check_folder(&folder).is_ok() {
            return folder;
        }
        folder.canonicalize().map_or(folder, crate::spot::plain)
    }

    /// 실제 경로가 아직 없는 예전 기록에 지금 가리키는 곳을 적는다. 앱을 켤 때 뒤에서 한 번 부른다(이슈 502)
    pub fn pin_all(&self) {
        let folders: std::collections::BTreeSet<String> = {
            let st = self.store.lock().unwrap();
            let old = st.sessions.iter().filter(|s| s.real().is_none());
            old.map(|s| s.folder.clone()).collect()
        };
        // 네트워크 폴더는 오래 걸릴 수 있어 기록 잠금 밖에서 찾는다
        for folder in folders {
            let mut found = Session::new(folder.clone());
            found.pin();
            let Some(real) = found.real() else { continue };
            let mut st = self.store.lock().unwrap();
            for s in st.sessions.iter_mut() {
                if s.folder == folder && s.real().is_none() {
                    s.extra.insert("real".into(), real.into());
                }
            }
            self.save_soon(&st);
        }
    }

    /// 이 폴더의 빈 대화. 쓸 수 없는 폴더면 까닭을 돌려준다
    fn new_session(folder: &Path) -> Result<Session, String> {
        // 왼쪽 목록의 ＋ 는 대화에 남은 경로로 부른다: 그사이 옮기거나 이름을 바꾼 폴더면 무엇을 하면 되는지까지 알린다(이슈 367)
        if !folder.is_dir() {
            return Err(tr!("폴더를 찾지 못했어요. 옮겼거나 이름을 바꿨다면 '새 대화'에서 폴더를 다시 골라 주세요.").into());
        }
        // 홈·맨 위·비밀 폴더를 품은 폴더와 비밀 폴더 안은 대화 폴더로 쓰지 않는다(이슈 423)
        crate::scope::check_new(folder)?;
        let mut s = Session::new(folder.display().to_string());
        s.pin();
        Ok(s)
    }

    /// 대화를 목록 맨 앞에 넣고 저장한다. 저장하지 못하면 넣지 않은 것으로 되돌린다
    fn add(&self, mut st: MutexGuard<'_, Store>, s: Session) -> Result<String, String> {
        let id = s.id.clone();
        st.sessions.insert(0, s);
        if let Err(e) = st.save() {
            st.sessions.retain(|s| s.id != id);
            return Err(tr!("대화 기록을 저장하지 못했어요: {e}", e));
        }
        drop(st);
        self.emit(&id, "list");
        Ok(id)
    }

    /// 도구 연결 도우미 대화를 만든다(이슈 348). 폴더는 앱 자료 폴더 아래 전용 폴더라 사용자 파일이 없다.
    /// `facts` 는 화면이 정리한 그 연결의 사실(비밀 값 없음)이고 보낼 때마다 안내에 붙는다.
    /// 그 연결의 도우미 대화가 이미 있으면 새로 만들지 않고 그 대화를 돌려준다.
    /// 둘째 값은 대화가 비어 있는지: 화면이 첫 요청을 보낼지 정한다(첫 요청이 실패해 빈 채 남은 대화는 다시 보낸다).
    pub fn create_link_helper(
        &self,
        name: &str,
        title: &str,
        facts: &str,
    ) -> Result<(String, bool), String> {
        if let Some(s) = self
            .store
            .lock()
            .unwrap()
            .sessions
            .iter()
            .find(|s| s.link_helper().is_some_and(|(n, _)| n == name))
        {
            return Ok((s.id.clone(), s.messages.is_empty()));
        }
        let folder = self.base.join(tr!("연결 도우미"));
        std::fs::create_dir_all(&folder).map_err(|_| tr!("연결 도우미 폴더를 만들지 못했어요."))?;
        let mut s = Session::new(folder.display().to_string());
        s.pin();
        s.title = title.chars().take(60).collect();
        s.set_link_helper(name, &facts.chars().take(4000).collect::<String>());
        let id = s.id.clone();
        let mut st = self.store.lock().unwrap();
        st.sessions.insert(0, s);
        st.save()
            .map_err(|e| tr!("대화 기록을 저장하지 못했어요: {e}", e))?;
        drop(st);
        self.emit(&id, "list");
        Ok((id, true))
    }

    /// 따로 된 작업 공간(이슈 144)의 대화를 만든다: 지금까지의 대화를 이어받고, 폴더는 사본(`work`).
    /// `workspace` 는 작업 공간 id, `label` 은 제목 끝에 붙일 이름("안 1")
    pub fn branch_into(
        &self,
        id: &str,
        work: &Path,
        workspace: &str,
        label: &str,
    ) -> Result<String, String> {
        let mut new = Self::new_session(work)?;
        // 읽기부터 넣기까지 잠금 하나로 한다: 그 틈에 원래 대화를 닫으면 함께 쓰는 첨부 사본이 지워진다(이슈 487)
        let st = self.store.lock().unwrap();
        let from = st.get(id).ok_or(tr!("대화를 찾지 못했어요."))?;
        // 제목이 길면 앞(원래 대화 제목)만 줄여 꼬리 " (안 1)" 을 남긴다. 목록이 이 꼬리로 이름표를 알아본다(이슈 327)
        new.title = kid_title(&from.title, label);
        new.messages = from.messages.clone();
        for m in &mut new.messages {
            m.versions.clear();
            m.at = 0;
        }
        new.set_secret(from.secret());
        new.extra.insert(
            "workspace".into(),
            serde_json::json!({ "id": workspace, "origin": from.folder, "label": label, "parent": id }),
        );
        self.add(st, new)
    }

    /// 대화의 그 밖의 칸(`extra`)을 고치고 저장한 뒤 화면에 알린다(나눠 맡긴 계획 적기 등, 이슈 145)
    pub fn edit_extra(
        &self,
        id: &str,
        f: impl FnOnce(&mut serde_json::Map<String, serde_json::Value>),
    ) -> bool {
        let done = self.with_session(id, |s| f(&mut s.extra)).is_some();
        if done {
            self.emit(id, "messages");
        }
        done
    }

    /// 다른 도구에서 가져온 대화를 이 폴더의 새 대화로 둔다(이슈 160 '쓰던 도구의 대화 가져오기')
    pub fn import_chat(
        &self,
        folder: &Path,
        title: &str,
        messages: Vec<Message>,
    ) -> Result<String, String> {
        if messages.is_empty() {
            return Err(tr!("가져올 글이 없어요.").into());
        }
        let new = self.create_with(folder, false)?;
        let name: String = title.chars().take(80).collect();
        self.with_session(&new, |s| {
            s.title = name;
            s.messages = messages;
        })
        .ok_or(tr!("새 대화를 만들지 못했어요."))?;
        self.emit(&new, "list");
        Ok(new)
    }

    /// 데스크톱 앱 세션을 복사본으로 맞춘다(이슈 407). 손대지 않은 복사본만 따라가고,
    /// 한 번이라도 보낸 복사본은 사용자 대화로 남긴다. 무엇이든 바뀌었으면 true
    pub fn sync_desktop(&self, on: bool, home: &Path) -> bool {
        use crate::desktop_sessions as ds;
        let live = if on {
            ds::sessions(&ds::info_root(home), home)
        } else {
            vec![]
        };
        // 보냈거나, 글·제목이 바뀌었거나, 적다 만 글이 있으면 사용자 대화로 본다
        let untouched = |s: &Session, mark: &ds::Mark| {
            s.count == 0
                && s.messages.len() == mark.n
                && s.title == mark.title
                && s.draft.is_empty()
        };
        let copies: Vec<ds::Copy> = {
            let st = self.store.lock().unwrap();
            st.sessions
                .iter()
                .filter_map(|s| {
                    let mark = ds::Mark::from_value(s.extra.get(ds::MARK)?)?;
                    Some(ds::Copy {
                        chat: s.id.clone(),
                        touched: !untouched(s, &mark),
                        mark,
                    })
                })
                .collect()
        };
        let plan = ds::plan(on, &live, &copies);
        let mut changed = false;
        for id in &plan.remove {
            changed |= self.remove(id).is_ok();
        }
        for (id, d) in &plan.refresh {
            let msgs = ds::messages(d);
            if msgs.is_empty() {
                continue;
            }
            let title = ds::title(d, &msgs);
            let mark = ds::Mark {
                id: d.id.clone(),
                at: d.last,
                n: msgs.len(),
                title: title.clone(),
            };
            // 읽는 사이에 보냈으면 건드리지 않는다
            changed |= self
                .with_session(id, |x| {
                    ds::Mark::from_value(x.extra.get(ds::MARK)?).filter(|m| untouched(x, m))?;
                    x.title = title;
                    x.messages = msgs;
                    x.extra.insert(ds::MARK.into(), mark.to_value());
                    Some(())
                })
                .flatten()
                .is_some();
        }
        for d in &plan.add {
            let msgs = ds::messages(d);
            if msgs.is_empty() {
                continue;
            }
            let Ok(id) = self.create_with(Path::new(&d.cwd), false) else {
                continue; // 그 폴더가 없어짐
            };
            let title = ds::title(d, &msgs);
            let mark = ds::Mark {
                id: d.id.clone(),
                at: d.last,
                n: msgs.len(),
                title: title.clone(),
            };
            self.with_session(&id, |x| {
                x.title = title;
                x.messages = msgs;
                x.extra.insert(ds::MARK.into(), mark.to_value());
            });
            changed = true;
        }
        if changed {
            self.emit("", "list");
        }
        changed
    }

    /// 기록을 남기지 않는 대화인지(이슈 136).
    pub fn is_secret(&self, id: &str) -> bool {
        self.store
            .lock()
            .unwrap()
            .get(id)
            .is_some_and(Session::secret)
    }

    fn attachments(&self) -> PathBuf {
        self.base.join(crate::attach::FOLDER)
    }

    /// 보낼 첨부를 앱 데이터 폴더에 보관하고 사본 경로를 돌려준다.
    /// 기록을 남기지 않는 대화의 사본은 대화와 함께 지울 수 있게 따로 표시해 둔다(이슈 487)
    pub fn keep_files(&self, id: &str, files: &[String]) -> std::io::Result<Vec<String>> {
        let secret = self.store.lock().unwrap().get(id).map(Session::secret);
        // 이미 닫힌 대화면 보관하지 않는다: 어느 대화 것인지 몰라 보통 첨부로 남는다
        let closed = || std::io::Error::other(tr!("대화를 찾지 못했어요."));
        if !secret.ok_or_else(closed)? {
            return crate::attach::keep(files, &self.attachments());
        }
        let kept = crate::attach::keep_temp(files, &self.attachments(), id)?;
        // 복사하는 사이 탭을 닫았으면 `remove` 가 못 본 사본이 있을 수 있다. 예전 첨부는 갈래 대화가 아직 쓸 수 있다
        let used = {
            let st = self.store.lock().unwrap();
            if st.get(id).is_some() {
                return Ok(kept);
            }
            serde_json::to_string(&st.sessions)
        };
        if let Ok(used) = used {
            crate::attach::drop_temps(&self.attachments(), Some((id, "")), &used);
        }
        Err(closed())
    }

    /// 기록을 남기지 않는 대화의 첨부 사본을 모두 지운다(앱을 켜고 끌 때, 이슈 487). 이때 그런 대화는 남지 않으므로
    /// 기록에 남는 대화가 쓰는 것만 남긴다
    fn drop_temps(&self) {
        let used = {
            let st = self.store.lock().unwrap();
            let kept: Vec<&Session> = st.sessions.iter().filter(|s| !s.secret()).collect();
            serde_json::to_string(&kept)
        };
        // 기록을 글로 못 만들면 지우지 않는다(다음에 켤 때 다시 본다)
        if let Ok(used) = used {
            crate::attach::drop_temps(&self.attachments(), None, &used);
        }
    }

    /// 대화 지우기(도는 중이면 거절). 그 대화의 사본도 지운다.
    pub fn remove(&self, id: &str) -> Result<(), String> {
        if self.is_running(id) {
            return Err(tr!("작업 중인 대화는 지울 수 없어요. 먼저 중지해 주세요.").into());
        }
        // 되돌리는 동안 사본을 지우면 치워 둔 지금 파일(undone)까지 사라진다(#211 보안 리뷰)
        if self.locks.held_by(&format!("revert:{id}:")) {
            return Err(
                tr!("이 대화의 변경을 되돌리는 중이에요. 끝난 뒤 다시 지워 주세요.").into(),
            );
        }
        // 멈춰 둔 대기열도 같이 버린다(이슈 208)
        self.queue.lock().unwrap().remove(id);
        let mut st = self.store.lock().unwrap();
        let gone = st.get_mut(id).map(discard_points).unwrap_or_default();
        let secret = st.get(id).filter(|s| s.secret()).cloned();
        st.sessions.retain(|s| s.id != id);
        // 기록을 남기지 않는 대화면 첨부 사본도 함께 지운다. 갈래 대화가 아직 쓰는 것은 남긴다(이슈 487)
        let temps = secret.and_then(|s| {
            let closed = serde_json::to_string(&s).ok()?;
            let used = serde_json::to_string(&st.sessions).ok()?;
            Some((closed, used))
        });
        let saved = st.save();
        drop(st);
        // 이 대화는 기록 파일에 없으므로 저장하지 못했어도 사본은 지운다
        if let Some((closed, used)) = temps {
            crate::attach::drop_temps(&self.attachments(), Some((id, &closed)), &used);
        }
        saved.map_err(|e| e.to_string())?;
        // 동기 명령이라 사본 폴더는 뒤에서 지운다(파일이 많으면 오래 걸림, #211 리뷰)
        if !gone.is_empty() {
            self.rt.spawn_blocking(move || discard_all(gone));
        }
        self.emit(id, "list");
        Ok(())
    }

    pub fn rename(&self, id: &str, title: &str) -> Result<(), String> {
        let t: String = title.trim().chars().take(80).collect();
        if t.is_empty() {
            return Err(tr!("이름을 적어 주세요.").into());
        }
        self.with_session(id, |s| s.title = t)
            .ok_or(tr!("대화를 찾지 못했어요."))?;
        self.emit(id, "list");
        Ok(())
    }

    pub fn save_draft(&self, id: &str, draft: &str) {
        let mut st = self.store.lock().unwrap();
        if let Some(s) = st.get_mut(id) {
            s.draft = draft.to_string();
        }
        self.save_soon(&st);
    }

    /// 앱을 켤 때: 남은 사본 정리(기록을 다 읽었을 때만).
    pub fn prune(&self) {
        // 갑자기 꺼져 남은, 기록을 남기지 않는 대화의 첨부(이슈 487). 기록 파일에 없는 대화의 것이라 기록이 깨져도 지운다
        self.drop_temps();
        let st = self.store.lock().unwrap();
        if st.broken {
            return;
        }
        let keep: Vec<PathBuf> = st
            .sessions
            .iter()
            .flat_map(|s| s.points())
            .map(|p| PathBuf::from(p.place))
            .collect();
        let record = serde_json::to_string(&st.sessions).unwrap_or_default();
        drop(st);
        // 되돌리다가 꺼졌으면 옮겨 둔 파일부터 제자리로(이슈 495). 못 돌려놓은 것은 켤 때 안내 창으로 알린다
        let left = snapshot::recover_all(&self.snapshots());
        if !left.is_empty() {
            let place = left.iter().map(|p| p.display().to_string());
            let place = place.collect::<Vec<_>>().join("\n");
            let note = tr!(
                "지난번에 변경을 되돌리다 멈춰서 일부 파일을 제자리에 돌려놓지 못했어요. 파일은 아래에 남겨 뒀어요. 꺼내거나 지우면 더 알리지 않아요.\n{place}",
                place
            );
            let mut st = self.store.lock().unwrap();
            if !st.notice.is_empty() {
                st.notice += "\n\n";
            }
            st.notice += &note;
        }
        snapshot::prune(&self.snapshots(), &keep);
        // 쓰지 않는 첨부 사본(이슈 418: 지우는 길이 없어 계속 쌓였다). 기록을 글로 못 만들면 지우지 않는다
        if !record.is_empty() {
            crate::attach::prune(
                &self.attachments(),
                &record,
                std::time::Duration::from_secs(24 * 3600),
            );
        }
    }
}

/// 대화 하나에 남기는 변경 사본 수(마지막 변경 포함, 이슈 210)
pub const POINTS_MAX: usize = 5;

/// 대화의 변경 사본 하나
fn snap_of(s: &Session, place: &str) -> Snapshot {
    Snapshot::new(s.known_place(), place)
}

/// 대화의 변경 사본을 모두 지운다.
#[must_use = "돌려준 사본은 store 잠금 밖에서 discard_all 로 지운다"] // i18n-ok: 개발자용 경고 글
fn discard_points(s: &mut Session) -> Vec<Snapshot> {
    let gone = s
        .points()
        .into_iter()
        .map(|p| snap_of(s, &p.place))
        .collect();
    s.set_points(vec![]);
    gone
}

/// 사본 폴더를 지운다. 파일이 많으면 오래 걸리니 store 잠금 밖에서 부른다
fn discard_all(snaps: Vec<Snapshot>) {
    for snap in snaps {
        snap.discard();
    }
}

/// 판을 바꾸거나 다시 보내 `index` 뒤 기록이 옮겨지면, 그 뒤 요약을 가리키던 사본의 카드 연결을 끊는다.
/// 사본(폴더 상태)은 그대로 두지만, 같은 자리에 온 다른 요약 카드에 엉뚱한 단추가 붙지 않게 한다(이슈 210)
fn unlink_points_from(s: &mut Session, index: usize) {
    let points = s.points();
    let last_gone = points
        .last()
        .is_some_and(|p| p.msg.is_some_and(|m| m >= index));
    if points.iter().any(|p| p.msg.is_some_and(|m| m >= index)) {
        s.set_points(
            points
                .into_iter()
                .map(|p| crate::store::Point {
                    msg: p.msg.filter(|m| *m < index),
                    ..p
                })
                .collect(),
        );
    }
    if last_gone {
        s.set_snapshot_unlinked();
    }
}

/// 새 변경 사본을 쌓는다. 되돌린(쓸모없어진) 사본은 버리고, 한도를 넘으면 오래된 것부터 지운다.
#[must_use = "돌려준 사본은 store 잠금 밖에서 discard_all 로 지운다"] // i18n-ok: 개발자용 경고 글
fn push_point(s: &mut Session, place: String) -> Vec<Snapshot> {
    let mut keep = Vec::new();
    let mut gone = Vec::new();
    for p in s.points() {
        if p.restored || p.place == place {
            if p.place != place {
                gone.push(snap_of(s, &p.place));
            }
        } else {
            keep.push(p);
        }
    }
    keep.push(crate::store::Point {
        place,
        restored: false,
        msg: None,
    });
    while keep.len() > POINTS_MAX {
        let old = keep.remove(0);
        gone.push(snap_of(s, &old.place));
    }
    s.set_points(keep);
    gone
}

/// 되살린 파일 안내. 경로는 줄마다 하나씩, 5개가 넘으면 줄인다
pub fn restored_note(gone: &[String]) -> String {
    let n = gone.len();
    let mut s = tr!("지우지 않기로 한 파일 {n}개를 되살렸어요.", n);
    for p in gone.iter().take(5) {
        s.push_str(&format!("\n- {p}"));
    }
    if gone.len() > 5 {
        let n = gone.len() - 5;
        s.push_str(&tr!("\n- 외 {n}개", n));
    }
    s.push_str(tr!(
        "\n지우려면 다시 요청하고 '이 파일들을 지워도 돼요'를 체크해 주세요. 옮기거나 이름을 바꾼 파일이면 옛 파일이 함께 남아 있어요."
    ));
    s
}

/// 지워진 파일 중 허락 목록에 없는 것(이슈 140). 허락 목록이 폴더면 그 안의 파일도 허락한다.
/// 비교는 view::rel_key 로 한다(맥 한글 이름 NFD/NFC·대소문자 차이로 허락한 파일을 되살리지 않게)
pub fn unapproved(removed: &[String], allowed: &[String]) -> Vec<String> {
    let keys: Vec<String> = allowed.iter().map(|a| view::rel_key(a)).collect();
    removed
        .iter()
        .filter(|r| {
            let r = view::rel_key(r);
            !keys.iter().any(|a| {
                r == *a
                    || r.strip_prefix(a.as_str())
                        .is_some_and(|t| t.starts_with('/'))
            })
        })
        .cloned()
        .collect()
}

/// 명령을 안전하게 돌릴 수 없는 컴퓨터(`engine::COMMANDS_OK` 가 거짓)에서 계획에 명령이 있었을 때 안내
pub fn no_commands_note() -> &'static str {
    tr!("이 컴퓨터에서는 명령을 안전하게 실행할 수 없어서 명령 없이 파일만 바꿔요.")
}

impl Calcifer {
    /// 문서 만들기 안내(이슈 139). 도우미를 돌릴 수 있으면 명세 쓰는 법을(계획에는 만들 파일만), 아니면 대신 만들 것을 알린다
    fn make_guide(plan: bool) -> String {
        crate::office::make_guide(crate::office::python().is_some(), plan)
    }
}

/// 문서를 만든 결과 안내(이슈 139). 만든 것과 못 만든 것(까닭)을 한 줄로
pub fn made_note(made: &[crate::office::Made]) -> Option<String> {
    let ok: Vec<&str> = made
        .iter()
        .filter(|m| m.error.is_none())
        .map(|m| m.file.as_str())
        .collect();
    let bad: Vec<String> = made
        .iter()
        .filter_map(|m| m.error.as_ref().map(|e| format!("'{}'({e})", m.file)))
        .collect();
    let mut parts = vec![];
    if !ok.is_empty() {
        let n = ok.len();
        let files = ok.join(", ");
        parts.push(tr!("문서 {n}개를 만들었어요: {files}.", n, files));
    }
    if !bad.is_empty() {
        let files = bad.join(", ");
        parts.push(tr!(
            "{files} 는 만들지 못했어요. 다시 요청해 주세요.",
            files
        ));
    }
    (!parts.is_empty()).then(|| parts.join(" "))
}

/// 단계 프롬프트에 붙이는 명령 규칙(이슈 150). 허락한 명령이 없으면 명령을 돌리지 말라고 한다(셸이 있는 Codex 에 필요).
/// Claude Code 는 허락 목록 밖 명령을 실제로 막지만, Codex 는 막는 장치가 없어 지시로만 전한다(리뷰)
// i18n-ok-begin: AI 에게 보내는 지시
pub fn run_rule(commands: &[String], service: ServiceId) -> String {
    // Gemini CLI 는 명령을 열지 않는다(#253)
    if commands.is_empty() || service == ServiceId::Gemini {
        return "파일을 읽고 고치는 것 말고 다른 명령(설치·실행·시험 등)은 실행하지 마세요.".into();
    }
    let list: Vec<String> = commands.iter().map(|c| format!("`{c}`")).collect();
    let (others, net) = match service {
        ServiceId::Claude => ("다른 명령은 막혀요", "인터넷은 쓸 수 있어요"),
        // Codex 는 비밀 폴더가 아닌 폴더 밖 파일은 읽을 수 있어 인터넷을 열지 않는다(#214 보안 리뷰)
        ServiceId::Codex | ServiceId::Gemini => (
            "다른 명령은 실행하지 마세요",
            "인터넷은 쓸 수 없어 설치는 안 돼요",
        ),
    };
    format!(
        "사용자가 허용한 명령만, 적힌 글자 그대로(앞에 cd 를 붙이거나 인자를 더하지 말고) 실행하세요: {}. {others}. 명령은 이 폴더 안에서만 파일을 바꿀 수 있어요({net}). 다 만든 뒤 확인용 명령을 돌려 보고, 무엇을 확인했고 결과가 어땠는지(실패했으면 무엇이 실패했는지) 쉬운 말로 알려 주세요.",
        list.join(", ")
    )
}
// i18n-ok-end

/// 막힌 명령 안내(이슈 150). 안내는 마크다운이 아닌 글로 보여서 따옴표로 감싼다
pub fn blocked_note(blocked: &[String]) -> String {
    let shown: Vec<String> = blocked.iter().take(3).map(|c| format!("'{c}'")).collect();
    let more = if blocked.len() > 3 {
        let n = blocked.len() - 3;
        tr!(" 외 {n}개", n)
    } else {
        String::new()
    };
    let cmds = shown.join(", ");
    tr!(
        "허용하지 않은 명령은 막았어요: {cmds}{more}. 그 명령이 꼭 필요하면 다시 요청할 때 그 명령도 실행해 달라고 적고, 계획 카드에서 허용해 주세요.",
        cmds,
        more
    )
}

/// 허락받은 지울 파일을 Calcifer 가 지운다(이슈 140). AI 는 지우지 않게 하고, 사본이 있을 때만 부른다.
/// `known` 은 사본에 든 파일이다. 그 안에 든 일반 파일로만 이루어진 경로만 지워서 되돌리기로 반드시 살릴 수 있게 한다
/// (링크·사본에서 빠지는 폴더(.git 등)·UTF-8 이 아닌 이름이 섞이면 건너뜀, 보안 검토).
/// 폴더 밖을 가리키는 경로(.. · 절대 경로 · 바깥으로 가는 링크)도 건너뛴다. 돌려주는 값: 지운 경로
pub fn delete_allowed(
    folder: &Path,
    allowed: &[String],
    known: &std::collections::HashSet<String>,
) -> Vec<String> {
    let (Ok(root), Ok(real)) = (Root::open(folder), folder.canonicalize()) else {
        return vec![];
    };
    let mut done = vec![];
    for rel in allowed {
        if !view::safe_rel(rel) {
            continue;
        }
        let path = folder.join(rel);
        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            continue; // 이미 없음
        };
        let inside = path
            .parent()
            .and_then(|p| p.canonicalize().ok())
            .is_some_and(|p| p.starts_with(&real));
        if !inside || !covered(&path, &view::rel_key(rel), &meta, known) {
            continue;
        }
        // 확인한 뒤 상위 폴더가 링크로 바뀌어도 폴더 밖을 지우지 않게 자리를 열어 두고 지운다(이슈 500)
        if Spot::new(&root, &path).is_ok_and(|p| p.remove_tree().is_ok()) {
            done.push(rel.clone());
        }
    }
    done
}

/// 이 경로(파일이나 폴더)가 사본에 든 일반 파일로만 이루어졌는지. 빈 폴더는 지워도 잃는 것이 없어 참이다
fn covered(
    path: &Path,
    rel: &str,
    meta: &std::fs::Metadata,
    known: &std::collections::HashSet<String>,
) -> bool {
    let known_key = |r: &str| known.iter().any(|k| view::rel_key(k) == r);
    if meta.file_type().is_symlink() {
        return false;
    }
    if meta.is_file() {
        return known_key(rel);
    }
    let Ok(entries) = std::fs::read_dir(path) else {
        return false;
    };
    for e in entries {
        let Ok(e) = e else { return false };
        let Some(name) = e.file_name().to_str().map(str::to_owned) else {
            return false;
        };
        if snapshot::SKIP_DIRS.contains(&name.as_str()) {
            return false;
        }
        let Ok(m) = std::fs::symlink_metadata(e.path()) else {
            return false;
        };
        // .DS_Store 같은 시스템 파일은 사본에 없지만 잃어도 되는 것이라 넘긴다
        if m.is_file() && snapshot::SKIP_FILES.contains(&name.as_str()) {
            continue;
        }
        if !covered(&e.path(), &format!("{rel}/{name}"), &m, known) {
            return false;
        }
    }
    true
}

/// 변경 요약에서 바로 볼 수 있는 파일(사진·html).
pub fn previewable(rel: &str) -> bool {
    let low = rel.to_lowercase();
    [".png", ".jpg", ".jpeg", ".gif", ".webp", ".html", ".htm"]
        .iter()
        .any(|e| low.ends_with(e))
}

/// 사용량 합계 보조(화면용).
pub fn usage_total(u: &Usage) -> u64 {
    u.total()
}

/// 휴대폰에서 보기(이슈 156·399): 지우기·명령 허락은 주지 않는다
impl crate::approve::Approver for Calcifer {
    fn chats(&self) -> Vec<crate::approve::Chat> {
        crate::approve::chats_of(self)
    }
    fn thread(&self, id: &str) -> Option<crate::approve::Thread> {
        crate::approve::thread_of(self, id)
    }
    fn answer(&self, id: &str, seq: u64, yes: bool) -> bool {
        // 휴대폰에 보이지 않는 대화에는 답도 받지 않는다
        if self
            .store
            .lock()
            .unwrap()
            .get(id)
            .is_none_or(|s| s.secret())
        {
            return false;
        }
        // 번호 비교와 답 꺼내기를 한 잠금 안에서: 그사이 새 확인으로 바뀌면 답하지 않는다
        let tx = self
            .runs
            .lock()
            .unwrap()
            .get_mut(id)
            .filter(|r| r.ticket == seq)
            .and_then(|r| r.confirm.take());
        tx.map(|t| {
            t.send(Answer {
                yes,
                delete: false,
                run: false,
                tools: false,
                revise: false,
            })
            .is_ok()
        })
        .unwrap_or(false)
    }
}

/// 딸린 대화의 제목: "부모 제목 (이름표)". 길면 부모 제목만 줄여 꼬리를 남긴다(80자 안)
fn kid_title(title: &str, label: &str) -> String {
    let tail = format!(" ({label})");
    let room = 80usize.saturating_sub(tail.chars().count());
    title.chars().take(room).chain(tail.chars()).collect()
}

#[cfg(test)]
mod kid_title_tests {
    #[test]
    fn long_parent_title_keeps_the_label_tail() {
        assert_eq!(super::kid_title("메뉴판", "안 1"), "메뉴판 (안 1)");
        let long = super::kid_title(&"가".repeat(200), "안 2");
        assert_eq!(long.chars().count(), 80);
        assert!(long.ends_with(" (안 2)"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 이슈 429: 잇따른 변경은 한 번만 쓰고, 바로 저장과 앱 끝내기는 미뤄 둔 것까지 쓴다
    #[test]
    fn bursts_of_changes_are_written_once() {
        let base = std::env::temp_dir().join(format!("calcifer-burst-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let rt = tokio::runtime::Runtime::new().unwrap();
        let calcifer = Calcifer::new(base.clone(), Box::new(Quiet), rt.handle().clone());
        let id = calcifer.create(&base).unwrap();
        let writes = || calcifer.store.lock().unwrap().writes();
        let on_disk = || Store::open(base.join("sessions.json")).sessions[0].clone();
        let before = writes();
        for i in 0..50 {
            calcifer.save_draft(&id, &format!("쓰던 글 {i}"));
            calcifer.push(&id, Message::new(NOTE, i.to_string()));
        }
        assert_eq!(writes(), before, "바로 쓰지 않는다");
        let end = Instant::now() + SAVE_WAIT * 10;
        while writes() == before && Instant::now() < end {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        std::thread::sleep(SAVE_WAIT * 2);
        assert_eq!(writes(), before + 1, "100번 바뀌어도 한 번 쓴다");
        assert_eq!(
            (on_disk().draft.as_str(), on_disk().messages.len()),
            ("쓰던 글 49", 50)
        );

        // 바로 저장이 미뤄 둔 것까지 쓰고, 예약된 저장은 쓸 것이 없어 지나간다
        calcifer.save_draft(&id, "하나 더");
        calcifer.with_session(&id, |s| s.title = "가게".into());
        assert_eq!(on_disk().draft, "하나 더");
        std::thread::sleep(SAVE_WAIT * 2);
        assert_eq!(writes(), before + 2);

        calcifer.save_draft(&id, "끄기 직전");
        calcifer.shutdown(std::time::Duration::ZERO);
        assert_eq!(on_disk().draft, "끄기 직전");
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn made_note_lists_made_and_failed_documents() {
        use crate::office::Made;
        assert_eq!(made_note(&[]), None);
        let made = [
            Made {
                file: "표.xlsx".into(),
                error: None,
            },
            Made {
                file: "글.pdf".into(),
                error: None,
            },
            Made {
                file: "../밖.docx".into(),
                error: Some("이 폴더 밖에는 만들 수 없어요".into()),
            },
        ];
        assert_eq!(
            made_note(&made).unwrap(),
            "문서 2개를 만들었어요: 표.xlsx, 글.pdf. '../밖.docx'(이 폴더 밖에는 만들 수 없어요) 는 만들지 못했어요. 다시 요청해 주세요."
        );
    }

    struct Quiet;
    impl Sink for Quiet {
        fn send(&self, _: Event) {}
    }

    fn ask(id: &str) -> Ask {
        Ask {
            id: id.into(),
            text: "안녕".into(),
            service: crate::engine::ServiceId::Claude,
            model: None,
            model_label: "기본 모델".into(),
            effort: "자동".into(),
            files: vec![],
            dirs: vec![],
            files_note: String::new(),
            guide: String::new(),
            readonly: true,
            taste: String::new(),
            tone: String::new(),
            folder_note: String::new(),
            locked: false,
            trust: false,
            remember: false,
            recall: false,
            grants: Default::default(),
            read_links: Default::default(),
            write_links: Default::default(),
            extensions: false,
            web: false,
            commands: vec![],
            account: None,
            rewind: None,
            handoff: None,
            revise: false,
            source: Default::default(),
        }
    }

    /// 확인을 기다리는 사이 같은 폴더(안팎 포함)를 바꿨는지 가린다.
    #[test]
    fn writes_since_mark_cover_nested_folders() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let base = std::env::current_dir()
            .unwrap()
            .join("target")
            .join("run-test")
            .join(uuid::Uuid::new_v4().to_string());
        let a = base.join("가게");
        let b = base.join("다른");
        std::fs::create_dir_all(a.join("안")).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        let calcifer = Calcifer::new(base.clone(), Box::new(Quiet), rt.handle().clone());
        let mark = calcifer.write_mark();
        assert!(!calcifer.wrote_since(&a, mark));
        calcifer.wrote(&b);
        assert!(!calcifer.wrote_since(&a, mark), "다른 폴더 변경은 상관없다");
        calcifer.wrote(&a.join("안"));
        assert!(
            calcifer.wrote_since(&a, mark),
            "안쪽 폴더 변경도 낡은 사본으로 본다"
        );
        assert!(!calcifer.wrote_since(&a, calcifer.write_mark()));
        std::fs::remove_dir_all(&base).ok();
    }

    /// 맡겨 둔 요청은 보내기 직전의 '읽기만'·확인 방식을 따른다(이슈 418). 좁히기만 한다
    #[test]
    fn queued_ask_follows_settings_changed_after_queueing() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let base = std::env::current_dir()
            .unwrap()
            .join("target")
            .join("run-test")
            .join(uuid::Uuid::new_v4().to_string());
        let folder = base.join("가게");
        std::fs::create_dir_all(&folder).unwrap();
        let calcifer = Calcifer::new(base.clone(), Box::new(Quiet), rt.handle().clone());
        let id = calcifer.create(&folder).unwrap();
        let mut queued = ask(&id);
        queued.readonly = false;
        queued.trust = true;
        let same = calcifer.narrow_queued(queued.clone());
        assert!(
            !same.readonly && !same.trust,
            "확인 방식이 '믿고 맡기기'가 아니면 끈다"
        );
        calcifer
            .prefs
            .lock()
            .unwrap()
            .data
            .insert("confirm".into(), serde_json::json!("trust"));
        let kept = calcifer.narrow_queued(queued.clone());
        assert!(!kept.readonly && kept.trust);
        let mut guides = crate::folders::Guides::open(base.join(crate::folders::FILE));
        let folder_key = calcifer
            .store
            .lock()
            .unwrap()
            .get(&id)
            .unwrap()
            .folder
            .clone();
        guides
            .set(
                &folder_key,
                crate::folders::FolderGuide {
                    readonly: true,
                    ..Default::default()
                },
            )
            .unwrap();
        let locked = calcifer.narrow_queued(queued);
        assert!(
            locked.reads_only() && locked.locked,
            "맡긴 뒤 '읽기만'으로 바꾸면 따른다"
        );
        std::fs::remove_dir_all(&base).ok();
    }

    /// 맡겨 둔 요청의 연결·사이트·스킬·웹도 보내기 직전 설정으로 좁힌다. 새로 켠 것은 붙지 않는다(이슈 422)
    #[test]
    fn queued_ask_drops_links_turned_off_after_queueing() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let base = std::env::current_dir()
            .unwrap()
            .join("target")
            .join("run-test")
            .join(uuid::Uuid::new_v4().to_string());
        let folder = base.join("가게");
        std::fs::create_dir_all(&folder).unwrap();
        let calcifer = Calcifer::new(base.clone(), Box::new(Quiet), rt.handle().clone());
        let id = calcifer.create(&folder).unwrap();
        let link = |name: &str, on: bool| {
            serde_json::json!({
                "name": name, "url": format!("https://{name}.example.com/mcp"), "enabled": on,
                "tools": [{"name": "find", "description": "", "read_only": true}],
                "policy": {"find": "auto"},
            })
        };
        let set = |links: serde_json::Value, sites: &[&str], on: bool| {
            std::fs::write(base.join("connections.json"), links.to_string()).unwrap();
            let mut p = calcifer.prefs.lock().unwrap();
            p.data
                .insert("browse_sites".into(), serde_json::json!(sites));
            p.data.insert("web".into(), on.into());
            p.data.insert("extensions".into(), on.into());
        };
        let text = |a: &Ask| {
            [&a.read_links, &a.write_links]
                .map(|l| format!("{:?} {:?}", l.args, l.env))
                .join(" ")
        };
        let mut queued = ask(&id);
        (queued.web, queued.extensions) = (true, true);
        set(
            serde_json::json!([link("keep", true), link("off", true), link("later", false)]),
            &["naver.com", "daum.net"],
            true,
        );
        queued.grants = grants::Grants::now(&base, &calcifer.prefs.lock().unwrap().data);
        (queued.read_links, queued.write_links) = queued.grants.links(queued.service, &base);
        let before = text(&queued);
        assert!(before.contains("keep") && before.contains("off.example"));
        assert!(before.contains("naver.com") && !before.contains("later"));

        set(
            serde_json::json!([link("keep", true), link("off", false), link("later", true)]),
            &["daum.net", "google.com"],
            false,
        );
        let sent = calcifer.narrow_queued(queued.clone());
        let after = text(&sent);
        assert!(
            after.contains("keep") && after.contains("daum.net"),
            "{after}"
        );
        for gone in ["off.example", "later", "naver.com", "google.com"] {
            assert!(!after.contains(gone), "{gone}: {after}");
        }
        assert!(!sent.web && !sent.extensions);

        // 못 보내 대기열로 되돌아간 뒤 다시 켜도 넓어지지 않는다
        set(serde_json::json!([link("off", true)]), &["naver.com"], true);
        let again = calcifer.narrow_queued(sent);
        assert!(!text(&again).contains("example.com") && !text(&again).contains("naver"));
        assert!(!again.web && !again.extensions);

        // 조사 요청은 '웹 검색'을 꺼 두어도 웹을 쓴다(보낼 때와 같은 규칙)
        set(serde_json::json!([]), &[], false);
        queued.text = format!("{}빵 값", crate::engine::RESEARCH_PREFIX);
        assert!(calcifer.narrow_queued(queued.clone()).web);
        // 밖에서 온 요청처럼 허락 없이 맡긴 것은 끝까지 아무 연결도 없다
        set(
            serde_json::json!([link("keep", true)]),
            &["naver.com"],
            true,
        );
        queued.grants = Default::default();
        let none = calcifer.narrow_queued(queued);
        assert!(none.read_links.args.is_empty() && none.write_links.args.is_empty());
        std::fs::remove_dir_all(&base).ok();
    }

    /// 맡긴 뒤 기억을 끄거나 지우면 그 요청에도 붙지 않는다. 말투·조사 안내는 남는다(이슈 449)
    #[test]
    fn queued_ask_follows_memory_changed_after_queueing() {
        use crate::memory::{Book, By};
        let rt = tokio::runtime::Runtime::new().unwrap();
        let base = std::env::current_dir()
            .unwrap()
            .join("target")
            .join("run-test")
            .join(uuid::Uuid::new_v4().to_string());
        let folder = base.join("가게");
        std::fs::create_dir_all(&folder).unwrap();
        let mut calcifer = Calcifer::new(base.clone(), Box::new(Quiet), rt.handle().clone());
        let mut book = Book::open(base.join(crate::memory::FILE));
        for text in ["제목은 짧게 써요", "가격은 원 단위로 적어요"] {
            assert!(book.add(text, By::Me, None).is_some());
        }
        let book = Arc::new(Mutex::new(book));
        calcifer.memory = Some(Arc::clone(&book));
        let id = calcifer.create(&folder).unwrap();
        let mut queued = ask(&id);
        (queued.remember, queued.recall) = (true, true);
        queued.taste = book.lock().unwrap().prompt_for(None, false);
        queued.tone = "쉬운 말로".into();
        let same = calcifer.narrow_queued(queued.clone());
        assert!(same.remember && same.recall && same.taste == queued.taste);

        let at = book.lock().unwrap().find("제목은 짧게 써요").unwrap();
        book.lock().unwrap().remove(at);
        let less = calcifer.narrow_queued(queued.clone());
        assert!(!less.taste.contains("짧게") && less.taste.contains("원 단위"));

        // 밖에서 온 요청처럼 기억 없이 맡긴 것에는 나중에도 붙지 않는다
        let mut outside = queued.clone();
        (outside.remember, outside.recall) = (false, false);
        outside.taste = String::new();
        let outside = calcifer.narrow_queued(outside);
        assert!(!outside.remember && !outside.recall && outside.taste.is_empty());

        book.lock().unwrap().turn(false);
        let off = calcifer.narrow_queued(queued);
        assert!(!off.remember && !off.recall && off.taste.is_empty());
        assert_eq!(off.tone, "쉬운 말로");
        std::fs::remove_dir_all(&base).ok();
    }

    /// 데스크톱 앱 세션 복사본(이슈 407): 켜면 복사, 다시 맞춰도 그대로, 보낸 복사본은 끄거나 보관해도 남는다
    #[test]
    fn desktop_copies_follow_only_while_untouched() {
        use crate::desktop_sessions::{self as ds, tests::fake};
        let rt = tokio::runtime::Runtime::new().unwrap();
        let base = std::env::current_dir()
            .unwrap()
            .join("target")
            .join("run-test")
            .join(uuid::Uuid::new_v4().to_string());
        let home = base.join("home");
        let folder = base.join("카페");
        std::fs::create_dir_all(&folder).unwrap();
        fake(&home, "local_a.json", "aaaa-1", &folder, false, 1000);
        fake(&home, "local_b.json", "bbbb-2", &folder, false, 2000);
        let calcifer = Calcifer::new(base.clone(), Box::new(Quiet), rt.handle().clone());
        let copies = |c: &Calcifer| -> Vec<(String, String)> {
            c.store
                .lock()
                .unwrap()
                .sessions
                .iter()
                .filter_map(|s| {
                    let m = ds::Mark::from_value(s.extra.get(ds::MARK)?)?;
                    Some((m.id, s.title.clone()))
                })
                .collect()
        };
        assert!(calcifer.sync_desktop(true, &home));
        let mut got = copies(&calcifer);
        got.sort();
        assert_eq!(
            got,
            [
                ("aaaa-1".to_string(), "제목 aaaa-1".to_string()),
                ("bbbb-2".to_string(), "제목 bbbb-2".to_string())
            ]
        );
        assert!(!calcifer.sync_desktop(true, &home), "두 번 맞춰도 그대로");
        // a 복사본에서 보냈다고 치고, a 를 보관한 뒤 끈다
        let a_id = calcifer
            .store
            .lock()
            .unwrap()
            .sessions
            .iter()
            .find(|s| s.title == "제목 aaaa-1")
            .unwrap()
            .id
            .clone();
        calcifer.with_session(&a_id, |s| s.count += 1);
        fake(&home, "local_a.json", "aaaa-1", &folder, true, 3000);
        assert!(
            !calcifer.sync_desktop(true, &home),
            "보낸 복사본은 따라가지 않음"
        );
        assert_eq!(copies(&calcifer).len(), 2, "보낸 복사본은 보관해도 남음");
        fake(&home, "local_b.json", "bbbb-2", &folder, false, 5000);
        assert!(
            calcifer.sync_desktop(true, &home),
            "손대지 않은 복사본은 새 활동을 다시 읽음"
        );
        assert!(calcifer.sync_desktop(false, &home));
        assert_eq!(
            copies(&calcifer),
            [("aaaa-1".to_string(), "제목 aaaa-1".to_string())],
            "끄면 손대지 않은 b 만 빠짐"
        );
        std::fs::remove_dir_all(&base).ok();
    }

    /// 기록을 남기지 않는 대화(이슈 136): 기록 파일에 없고, 다시 켜면 사라져요
    #[test]
    fn secret_chat_is_not_kept() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let base = std::env::current_dir()
            .unwrap()
            .join("target")
            .join("run-test")
            .join(uuid::Uuid::new_v4().to_string());
        let folder = base.join("가게");
        std::fs::create_dir_all(&folder).unwrap();
        let calcifer = Calcifer::new(base.clone(), Box::new(Quiet), rt.handle().clone());
        let kept = calcifer.create(&folder).unwrap();
        let gone = calcifer.create_with(&folder, true).unwrap();
        assert!(calcifer.is_secret(&gone) && !calcifer.is_secret(&kept));
        let again = Calcifer::new(base.clone(), Box::new(Quiet), rt.handle().clone());
        let st = again.store.lock().unwrap();
        assert!(st.get(&kept).is_some());
        assert!(st.get(&gone).is_none(), "다시 켜면 사라져요");
        drop(st);
        std::fs::remove_dir_all(&base).ok();
    }

    /// 기록을 남기지 않는 대화의 첨부 사본(이슈 487): 탭을 닫거나, 앱을 끄거나, 갑자기 꺼진 뒤 다시 켜면 없다.
    /// 보통 대화의 사본과 사용자의 원본은 그대로다
    #[test]
    fn secret_chat_attachments_go_with_it() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let base = std::env::current_dir()
            .unwrap()
            .join("target")
            .join("run-test")
            .join(uuid::Uuid::new_v4().to_string());
        let folder = base.join("가게");
        std::fs::create_dir_all(&folder).unwrap();
        let mine = folder.join("메뉴.txt");
        std::fs::write(&mine, "라떼").unwrap();
        let mine = mine.display().to_string();
        let calcifer = Calcifer::new(base.clone(), Box::new(Quiet), rt.handle().clone());
        // 보관한 사본을 그 대화의 말에 붙인다(보낸 뒤 모양)
        let send = |c: &Calcifer, id: &str| {
            let kept = c.keep_files(id, std::slice::from_ref(&mine)).unwrap();
            c.with_session(id, |s| {
                let mut m = Message::new(MINE, "봐 줘");
                m.files = kept.clone();
                s.messages.push(m);
            });
            PathBuf::from(&kept[0])
        };
        let open = calcifer.create(&folder).unwrap();
        let normal = send(&calcifer, &open);

        // 1) 탭을 닫으면 없다. 보내지 못해 기록에 안 남은 사본도 함께 지운다
        let a = calcifer.create_with(&folder, true).unwrap();
        let other = calcifer.create_with(&folder, true).unwrap();
        let sent = send(&calcifer, &a);
        let unsent = calcifer
            .keep_files(&a, std::slice::from_ref(&mine))
            .unwrap();
        let theirs = send(&calcifer, &other);
        calcifer.remove(&a).unwrap();
        assert!(!sent.exists() && !Path::new(&unsent[0]).exists());
        assert!(!sent.parent().unwrap().exists(), "빈 폴더도 남기지 않아요");
        assert!(theirs.exists(), "열려 있는 다른 대화 것은 그대로");

        // 2) 갈래 대화가 아직 쓰는 사본은 남기고, 마지막 대화를 닫을 때 지운다
        let twin = calcifer.branch_into(&other, &folder, "w1", "안 1").unwrap();
        calcifer.remove(&other).unwrap();
        assert!(theirs.exists(), "갈래 대화가 아직 보여 줘요");
        calcifer.remove(&twin).unwrap();
        assert!(!theirs.exists());

        // 3) 앱을 끄면 없다
        let b = calcifer.create_with(&folder, true).unwrap();
        let quit = send(&calcifer, &b);
        calcifer.shutdown(std::time::Duration::ZERO);
        assert!(!quit.exists());

        // 4) 갑자기 꺼지면(정리 없이) 다음에 켤 때 막 만든 것도 지운다
        let c = calcifer.create_with(&folder, true).unwrap();
        let crashed = send(&calcifer, &c);
        assert!(crashed.exists());
        let again = Calcifer::new(base.clone(), Box::new(Quiet), rt.handle().clone());
        again.prune();
        assert!(!crashed.exists());

        assert!(normal.exists(), "보통 대화의 사본은 그대로");
        assert_eq!(std::fs::read_to_string(&mine).unwrap(), "라떼");
        // 보통 대화는 지워도 예전처럼 다음에 켤 때 정리한다
        again.remove(&open).unwrap();
        assert!(normal.exists());
        std::fs::remove_dir_all(&base).ok();
    }

    /// 닫히는 순간과 겹쳐도(이슈 487 리뷰): 닫힌 대화의 첨부는 보관하지 않고, 갓 만든 갈래의 첨부는 지우지 않고,
    /// 기록을 저장하지 못해도 첨부 사본은 지운다
    #[test]
    fn secret_attachments_when_closing_overlaps() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let base = std::env::current_dir()
            .unwrap()
            .join("target")
            .join("run-test")
            .join(uuid::Uuid::new_v4().to_string());
        let folder = base.join("가게");
        std::fs::create_dir_all(&folder).unwrap();
        let mine = folder.join("메뉴.txt");
        std::fs::write(&mine, "라떼").unwrap();
        let mine = [mine.display().to_string()];
        let calcifer = Calcifer::new(base.clone(), Box::new(Quiet), rt.handle().clone());
        let places = || std::fs::read_dir(calcifer.attachments()).map_or(0, |d| d.count());

        // 1) 보내자마자 닫혔으면 보통 첨부로 남기지 않는다
        let a = calcifer.create_with(&folder, true).unwrap();
        calcifer.remove(&a).unwrap();
        assert!(calcifer.keep_files(&a, &mine).is_err());
        assert_eq!(places(), 0);

        // 2) 갈래를 만드는 순간 원래 대화를 닫아도 갈래의 첨부는 남는다
        for i in 0..30u64 {
            let from = calcifer.create_with(&folder, true).unwrap();
            let kept = calcifer.keep_files(&from, &mine).unwrap();
            calcifer.with_session(&from, |s| {
                let mut m = Message::new(MINE, "봐 줘");
                m.files = kept.clone();
                s.messages.push(m);
            });
            let twin = std::thread::scope(|t| {
                let twin = t.spawn(|| calcifer.branch_into(&from, &folder, "w1", "안 1"));
                std::thread::sleep(std::time::Duration::from_micros(i * 30));
                calcifer.remove(&from).unwrap();
                twin.join().unwrap()
            });
            // 닫기가 먼저 끝났으면 갈래도 없다
            assert_eq!(Path::new(&kept[0]).exists(), twin.is_ok(), "{i}");
            if let Ok(twin) = twin {
                calcifer.remove(&twin).unwrap();
            }
        }
        assert_eq!(places(), 0);

        // 3) 기록을 저장하지 못해도 사본은 지운다. 저장하지 못한 갈래가 숨어 남아 사본을 붙잡지도 않는다
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let c = calcifer.create_with(&folder, true).unwrap();
            let kept = calcifer.keep_files(&c, &mine).unwrap();
            calcifer.with_session(&c, |s| {
                let mut m = Message::new(MINE, "봐 줘");
                m.files = kept;
                s.messages.push(m);
            });
            let data = calcifer.store.lock().unwrap().path.clone();
            let data = data.parent().unwrap();
            let mode = |m| std::fs::set_permissions(data, std::fs::Permissions::from_mode(m));
            mode(0o500).unwrap();
            let twin = calcifer.branch_into(&c, &folder, "w1", "안 1");
            let chats = calcifer.store.lock().unwrap().sessions.len();
            let closed = calcifer.remove(&c);
            mode(0o700).unwrap();
            assert_eq!(chats, if twin.is_ok() { 2 } else { 1 });
            if let Ok(twin) = twin {
                calcifer.remove(&twin).unwrap();
            }
            // 관리자 계정으로 돌리면 저장이 되어 버린다
            println!("닫기 결과: {closed:?}");
            assert_eq!(places(), 0);
        }
        std::fs::remove_dir_all(&base).ok();
    }

    /// 없는 폴더(옮기거나 이름을 바꿈)에서는 대화를 만들지 않고, 다시 고르라고 알린다(이슈 367)
    #[test]
    fn create_in_missing_folder_says_what_to_do() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let base = std::env::current_dir()
            .unwrap()
            .join("target")
            .join("run-test")
            .join(uuid::Uuid::new_v4().to_string());
        std::fs::create_dir_all(&base).unwrap();
        let calcifer = Calcifer::new(base.clone(), Box::new(Quiet), rt.handle().clone());
        let err = calcifer.create(&base.join("옮긴 가게")).unwrap_err();
        assert!(err.contains("다시 골라"), "{err}");
        assert!(
            calcifer.store.lock().unwrap().sessions.is_empty(),
            "대화를 만들지 않아요"
        );
        std::fs::remove_dir_all(&base).ok();
    }

    #[test]
    fn secret_snapshots_go_when_quitting() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let base = std::env::current_dir()
            .unwrap()
            .join("target")
            .join("run-test")
            .join(uuid::Uuid::new_v4().to_string());
        let folder = base.join("가게");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("메뉴.txt"), "라떼").unwrap();
        let calcifer = Calcifer::new(base.clone(), Box::new(Quiet), rt.handle().clone());
        let changed = |secret: bool| {
            let id = calcifer.create_with(&folder, secret).unwrap();
            let snap = snapshot::take(&folder, &calcifer.snapshots(), &|| false).unwrap();
            let place = snap.place.display().to_string();
            calcifer.with_session(&id, |s| {
                s.set_points(vec![crate::store::Point {
                    place,
                    restored: false,
                    msg: None,
                }])
            });
            (id, snap.place)
        };
        let (_, normal) = changed(false);
        let (_, secret) = changed(true);
        let (busy, reverting) = changed(true);
        let key = format!("revert:{busy}:시험");
        assert!(calcifer.locks.try_take(&folder, &key));
        calcifer.shutdown(std::time::Duration::ZERO);
        let left = [normal.exists(), secret.exists(), reverting.exists()];
        std::fs::remove_dir_all(&base).ok();
        assert_eq!(left, [true, false, true], "보통·기록 없는·되돌리는 중");
    }

    /// 되돌리는 동안에는 그 대화를 지우지 않는다(사본과 치워 둔 파일이 같이 사라지지 않게, #211)
    #[test]
    fn remove_waits_while_reverting() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let base = std::env::current_dir()
            .unwrap()
            .join("target")
            .join("run-test")
            .join(uuid::Uuid::new_v4().to_string());
        let folder = base.join("가게");
        std::fs::create_dir_all(&folder).unwrap();
        let calcifer = Calcifer::new(base.clone(), Box::new(Quiet), rt.handle().clone());
        let id = calcifer.create(&folder).unwrap();
        let key = format!("revert:{id}:시험");
        assert!(calcifer.locks.try_take(&folder, &key));
        assert!(
            calcifer.remove(&id).is_err(),
            "되돌리는 중에는 지우지 않아요"
        );
        calcifer.locks.release(&key);
        assert!(calcifer.remove(&id).is_ok());
        std::fs::remove_dir_all(&base).ok();
    }

    /// 일하는 중인 대화에 또 보내면 말풍선·초안을 건드리지 않고 거절한다.
    /// 런타임 밖 스레드(Tauri 동기 명령)에서 불러도 패닉 없이 돌아온다.
    #[test]
    fn busy_send_is_refused_before_recording_outside_runtime() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let base = std::env::current_dir()
            .unwrap()
            .join("target")
            .join("run-test")
            .join(uuid::Uuid::new_v4().to_string());
        let folder = base.join("가게");
        std::fs::create_dir_all(&folder).unwrap();
        let calcifer = Arc::new(Calcifer::new(
            base.clone(),
            Box::new(Quiet),
            rt.handle().clone(),
        ));
        let id = calcifer.create(&folder).unwrap();
        calcifer.with_session(&id, |s| s.draft = "쓰던 글".into());
        calcifer.runs.lock().unwrap().insert(id.clone(), Run::new());
        assert!(calcifer.submit(ask(&id), None, None).is_err());
        let st = calcifer.store.lock().unwrap();
        let s = st.get(&id).unwrap();
        assert!(s.messages.is_empty(), "말풍선을 남기지 않는다");
        assert_eq!(s.draft, "쓰던 글", "초안을 지우지 않는다");
        drop(st);
        // 없는 대화는 자리를 잡았다가 풀어 준다
        assert!(calcifer.submit(ask("없음"), None, None).is_err());
        assert!(!calcifer.is_running("없음"));
        std::fs::remove_dir_all(&base).ok();
    }

    /// 이슈 423: 홈 폴더(와 그 위)·디스크 맨 위는 대화 폴더로 만들 수 없다. AI 읽기 도구가 비밀 폴더·앱 데이터까지 읽게 된다
    #[test]
    fn home_or_root_cannot_be_a_chat_folder() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let base = std::env::current_dir()
            .unwrap()
            .join("target")
            .join("run-test")
            .join(uuid::Uuid::new_v4().to_string());
        let calcifer = Calcifer::new(base.clone(), Box::new(Quiet), rt.handle().clone());
        if let Some(home) = std::env::home_dir() {
            assert!(calcifer.create(&home).is_err(), "홈");
        }
        assert!(calcifer.create(Path::new("/")).is_err(), "맨 위");
        std::fs::create_dir_all(base.join("가게")).unwrap();
        assert!(calcifer.create(&base.join("가게")).is_ok());
        std::fs::remove_dir_all(&base).ok();
    }

    /// 휴대폰 답(이슈 418): 확인 번호가 지금 기다리는 확인과 같을 때만 넘긴다.
    /// 고쳐 보내기로 같은 대화에 새 확인이 생기면 옛 번호 답은 받지 않는다
    #[test]
    fn phone_answer_needs_the_current_ticket() {
        use crate::approve::Approver;
        let rt = tokio::runtime::Runtime::new().unwrap();
        let base = std::env::current_dir()
            .unwrap()
            .join("target")
            .join("run-test")
            .join(uuid::Uuid::new_v4().to_string());
        let calcifer = Calcifer::new(base.clone(), Box::new(Quiet), rt.handle().clone());
        let folder = base.join("가게");
        std::fs::create_dir_all(&folder).unwrap();
        let id = calcifer.create(&folder).unwrap();
        let wait = |c: &Calcifer| {
            let (tx, rx) = oneshot::channel();
            let mut runs = c.runs.lock().unwrap();
            let r = runs.entry(id.clone()).or_insert_with(Run::new);
            r.confirm = Some(tx);
            r.ticket = TICKETS.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
            (r.ticket, rx)
        };
        let (old, _old_rx) = wait(&calcifer);
        // 첫 확인이 끝나지 않은 채 같은 대화에 새 확인이 생긴 경우(고쳐 보내기)
        let (new, mut rx) = wait(&calcifer);
        assert_ne!(old, new);
        assert!(!calcifer.answer(&id, old, true), "옛 번호 답은 받지 않는다");
        assert!(rx.try_recv().is_err());
        assert!(calcifer.answer(&id, new, true));
        assert!(rx.try_recv().unwrap().yes);
        assert!(!calcifer.answer(&id, new, true), "한 번만 받는다");
        std::fs::remove_dir_all(&base).ok();
    }

    /// 앱이 폴더를 바꾸는 일(이슈 153·154): AI 가 도는 중이면 거절하고, 파일을 바꾸면 끝난 변경의 되돌리기를 내린다.
    #[test]
    fn folder_job_waits_for_ai_and_retires_old_undo() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let base = std::env::current_dir()
            .unwrap()
            .join("target")
            .join("run-test")
            .join(uuid::Uuid::new_v4().to_string());
        let folder = base.join("가게");
        std::fs::create_dir_all(&folder).unwrap();
        let calcifer = Calcifer::new(base.clone(), Box::new(Quiet), rt.handle().clone());
        let id = calcifer.create(&folder).unwrap();
        calcifer.runs.lock().unwrap().insert(id.clone(), Run::new());
        let err = rt
            .block_on(calcifer.folder_job(&folder.join("안"), true, || Ok(())))
            .unwrap_err();
        assert!(err.contains("AI 가"), "{err}");
        calcifer.runs.lock().unwrap().remove(&id);

        let snap = |restored| {
            calcifer.with_session(&id, |s| s.set_snapshot(Some(("사본".into(), restored))));
        };
        snap(false);
        rt.block_on(calcifer.folder_job(&folder, false, || Ok(())))
            .unwrap();
        assert_eq!(
            calcifer.with_session(&id, |s| s.snapshot()).flatten(),
            Some(("사본".into(), false)),
            "기록 남기기는 되돌리기를 그대로 둔다"
        );
        rt.block_on(calcifer.folder_job(&folder, true, || Ok(())))
            .unwrap();
        assert_eq!(
            calcifer.with_session(&id, |s| s.snapshot()).flatten(),
            Some(("사본".into(), true)),
            "파일을 바꾸면 예전 되돌리기를 내린다"
        );
        // 실패하거나 하는 일이 패닉해도 잠금을 놓는다
        snap(false);
        assert!(
            rt.block_on(calcifer.folder_job(&folder, true, || Err::<(), _>("실패".into())))
                .is_err()
        );
        assert_eq!(
            calcifer.with_session(&id, |s| s.snapshot()).flatten(),
            Some(("사본".into(), false)),
            "실패하면 그대로"
        );
        assert!(
            rt.block_on(
                calcifer.folder_job(&folder, false, || -> Result<(), String> {
                    panic!("시험")
                })
            )
            .is_err()
        );
        assert!(
            rt.block_on(calcifer.folder_job(&folder, false, || Ok(())))
                .is_ok(),
            "잠금이 풀려 있다"
        );
        std::fs::remove_dir_all(&base).ok();
    }

    /// 대화 화면의 단추·표시를 바꾸는 일은 "live" 가 아니라 "messages" 로 알린다. 화면은 "live" 에서 대화를 다시 읽지 않는다(이슈 421)
    #[test]
    fn changes_to_the_chat_are_told_as_messages() {
        struct Kinds(Arc<Mutex<Vec<(String, &'static str)>>>);
        impl Sink for Kinds {
            fn send(&self, e: Event) {
                self.0.lock().unwrap().push((e.id, e.kind));
            }
        }
        let rt = tokio::runtime::Runtime::new().unwrap();
        let base = std::env::current_dir()
            .unwrap()
            .join("target")
            .join("run-test")
            .join(uuid::Uuid::new_v4().to_string());
        let folder = base.join("가게");
        std::fs::create_dir_all(&folder).unwrap();
        let seen = Arc::new(Mutex::new(vec![]));
        let sink = Box::new(Kinds(Arc::clone(&seen)));
        let calcifer = Calcifer::new(base.clone(), sink, rt.handle().clone());
        let id = calcifer.create(&folder).unwrap();
        calcifer.with_session(&id, |s| s.set_snapshot(Some(("사본".into(), false))));
        seen.lock().unwrap().clear();
        rt.block_on(calcifer.folder_job(&folder, true, || Ok(())))
            .unwrap();
        assert!(seen.lock().unwrap().contains(&(id.clone(), "messages")));
        seen.lock().unwrap().clear();
        assert!(calcifer.edit_extra(&id, |_| ()));
        assert!(seen.lock().unwrap().contains(&(id.clone(), "messages")));
        std::fs::remove_dir_all(&base).ok();
    }

    #[test]
    fn plan_like_1x() {
        assert_eq!(plan(0), vec![Role::Chat]);
        assert_eq!(plan(1), vec![Role::Design, Role::Build, Role::Check]);
        assert_eq!(
            plan(3),
            vec![Role::Design, Role::Build, Role::Care, Role::Check]
        );
    }

    #[test]
    fn context_skips_logs_and_memory_notes() {
        let m = vec![
            Message::new("나   ·   Claude Code", "안녕").with_files(vec!["/a/사진.png".into()]),
            Message::new(LOG, "{\"stage\":\"x\"}"),
            Message::new(NOTE, format!("{REMEMBERED}짧게")),
            Message::new(ANSWER, "반가워요"),
        ];
        let c = context(&m, "다음 질문", "");
        assert!(
            c.starts_with("이전 기록\n나   ·   Claude Code 안녕 (첨부: 사진.png)\n답변 반가워요")
        );
        assert!(c.ends_with("현재 요청\n다음 질문"));
        assert!(!c.contains("stage"));
        assert!(!c.contains("짧게"));
    }

    #[test]
    fn context_starts_at_last_summary() {
        let mut m = vec![
            Message::new(MINE, "처음 요청"),
            Message::new(ANSWER, "가".repeat(7_000)),
        ];
        assert_eq!(context_level(&m), 1);
        m.push(Message::new(ANSWER, "나".repeat(4_000)));
        assert_eq!(context_level(&m), 2);
        m.push(Message::new(
            format!("{MINE}   ·   Claude Code"),
            SUMMARY_ASK,
        ));
        m.push(Message::new(ANSWER, "요약: 메뉴판을 만들기로 함"));
        assert_eq!(context_level(&m), 0, "요약 뒤로는 짧아진다");
        // 대화 상태 칸(이슈 300)의 글자 수도 같은 기준: 요약 요청과 그 답만 센다
        let used = context_used(&m);
        assert!(used > 0 && used < 200, "{used}");
        let c = context(&m, "이어서", "");
        assert!(!c.contains("처음 요청") && c.contains("요약: 메뉴판"));
        // 요약 요청이 아닌 같은 글자는 자르는 지점이 아니다
        let plain = vec![
            Message::new(ANSWER, SUMMARY_ASK),
            Message::new(MINE, "다음"),
        ];
        assert!(context(&plain, "q", "").contains("다음"));
        assert_eq!(context_level(&[]), 0);
    }

    #[test]
    fn recall_picks_matching_chats_in_same_folder() {
        let chat = |id: &str, folder: &str, title: &str, ask: &str, answer: &str| {
            let mut s = Session::new(folder);
            s.id = id.into();
            s.title = title.into();
            s.messages = vec![Message::new(MINE, ask), Message::new(ANSWER, answer)];
            s
        };
        let mut secret = chat(
            "숨김",
            "/가게",
            "숨긴 대화",
            "메뉴판 가격",
            "메뉴판 가격 표",
        );
        secret.set_secret(true);
        let all = vec![
            chat("지금", "/가게", "지금 대화", "메뉴판 가격", "-"),
            chat(
                "메뉴",
                "/가게",
                "메뉴판 만들기",
                "메뉴판 만들어 줘",
                "메뉴판에 라테 가격 4500원을 적었어요",
            ),
            chat("날씨", "/가게", "날씨", "오늘 날씨", "맑아요"),
            chat(
                "남의",
                "/다른",
                "다른 폴더",
                "메뉴판 가격",
                "메뉴판 가격 표",
            ),
            secret,
        ];
        let got = recall(&all, "지금", "/가게", "메뉴판에 라테 가격을 다시 알려 줘");
        assert_eq!(got.len(), 1, "{got:?}");
        assert_eq!(got[0].id, "메뉴");
        assert!(
            got[0].text.contains("4500원") && got[0].text.starts_with("요청: 메뉴판 만들어 줘")
        );
        // 낱말이 하나뿐이거나 겹침이 모자라면 고르지 않는다
        assert!(recall(&all, "지금", "/가게", "메뉴판").is_empty());
        assert!(recall(&all, "지금", "/가게", "강아지 산책 시간").is_empty());
    }

    #[test]
    fn context_keeps_last_chars() {
        let m = vec![Message::new(ANSWER, "가".repeat(20_000))];
        let c = context(&m, "q", "");
        assert!(c.chars().count() < 10_100);
    }

    #[tokio::test]
    async fn folder_locks_wait_for_each_other() {
        let dir = std::env::temp_dir().join(format!("calcifer-locks-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("in")).unwrap();
        let locks = Arc::new(FolderLocks::default());
        let stop = Stop::new();
        assert!(locks.take(&dir, "a", || {}, &stop).await);
        // 안에 든 폴더도 같은 잠금
        assert!(!locks.try_take(&dir.join("in"), "b"));
        let l2 = Arc::clone(&locks);
        let d2 = dir.join("in");
        let waited = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let w2 = Arc::clone(&waited);
        let h = tokio::spawn(async move {
            let s = Stop::new();
            l2.take(
                &d2,
                "b",
                || w2.store(true, std::sync::atomic::Ordering::SeqCst),
                &s,
            )
            .await
        });
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        assert!(waited.load(std::sync::atomic::Ordering::SeqCst));
        locks.release("a");
        assert!(h.await.unwrap());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn unapproved_ignores_spelling_differences() {
        let nfd = "\u{110B}\u{1168}\u{11BA}.txt"; // '옛.txt' 를 자모로 나눈 꼴(맥 Finder)
        // 맥(APFS)만 두 꼴을 같은 파일로 본다. 다른 OS 에서는 다른 파일이라 허락하지 않은 것으로 본다(이슈 217)
        assert_eq!(
            unapproved(&[nfd.into()], &["옛.txt".into()]).is_empty(),
            cfg!(target_os = "macos")
        );
        // 대소문자는 구분한다(다른 파일일 수 있어서 되살린다)
        assert_eq!(
            unapproved(&["Menu.txt".into()], &["menu.txt".into()]),
            ["Menu.txt"]
        );
        assert!(unapproved(&["사진/a.png".into()], &["./사진/".into()]).is_empty());
        assert_eq!(
            unapproved(&["사진2/a.png".into()], &["사진".into()]),
            ["사진2/a.png"]
        );
    }

    #[test]
    fn run_rule_lists_only_approved_commands() {
        assert!(run_rule(&[], ServiceId::Claude).contains("실행하지 마세요"));
        assert!(
            run_rule(&["npm test".into()], ServiceId::Codex)
                .contains("다른 명령은 실행하지 마세요")
        );
        let r = run_rule(&["npm test".into()], ServiceId::Claude);
        assert!(r.contains("`npm test`") && r.contains("폴더 안에서만"));
        let n = blocked_note(&["a".into(), "b".into(), "c".into(), "d".into()]);
        assert!(n.contains("'a'") && n.contains("외 1개") && !n.contains("'d'"));
    }

    /// 폴더가 다른 곳을 가리키게 되면 허락한 파일도 지우지 않는다(이슈 502)
    #[cfg(unix)]
    #[test]
    fn delete_allowed_does_not_follow_a_moved_folder() {
        let root = std::env::temp_dir().canonicalize().unwrap();
        let root = root.join(format!("calcifer-del-moved-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (folder, out) = (root.join("f"), root.join("밖"));
        std::fs::create_dir_all(&out).unwrap();
        std::fs::write(out.join("옛.txt"), "x").unwrap();
        std::os::unix::fs::symlink(&out, &folder).unwrap();
        let known = ["옛.txt".to_string()].into();
        assert!(delete_allowed(&folder, &["옛.txt".into()], &known).is_empty());
        assert!(out.join("옛.txt").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn delete_allowed_stays_inside_the_folder() {
        let root = std::env::temp_dir()
            .canonicalize()
            .unwrap()
            .join(format!("calcifer-del-{}", std::process::id()));
        let folder = root.join("f");
        std::fs::create_dir_all(folder.join("사진")).unwrap();
        std::fs::write(folder.join("옛.txt"), "x").unwrap();
        std::fs::write(folder.join("사진/a.png"), "x").unwrap();
        std::fs::write(root.join("밖.txt"), "x").unwrap();
        std::fs::create_dir_all(folder.join("앱/.git")).unwrap();
        std::fs::write(folder.join("앱/.git/HEAD"), "x").unwrap();
        std::fs::write(folder.join("앱/a.txt"), "x").unwrap();
        std::fs::write(folder.join("새.txt"), "x").unwrap();
        let known: std::collections::HashSet<String> = ["옛.txt", "사진/a.png", "앱/a.txt"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let done = delete_allowed(
            &folder,
            &[
                "옛.txt".into(),
                "사진".into(),
                "../밖.txt".into(),
                "없음.txt".into(),
                "앱".into(),
                "새.txt".into(),
            ],
            &known,
        );
        assert_eq!(
            done,
            ["옛.txt", "사진"],
            "사본에 없는 것(.git 이 든 폴더, 새 파일)은 지우지 않아요"
        );
        assert!(folder.join("앱/.git/HEAD").exists() && folder.join("새.txt").exists());
        assert!(root.join("밖.txt").exists(), "폴더 밖은 지우지 않아요");
        std::fs::remove_dir_all(&root).ok();
    }
}
