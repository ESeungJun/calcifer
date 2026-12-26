//! 정해진 시간마다 같은 요청 돌리기(이슈 159). 언제 돌릴지는 `calcifer_core::schedule` 이 정하고,
//! 여기서는 30초마다 살펴 차례가 된 예약을 그 대화에 '읽기만'으로 보낸다. 끝나면 평소처럼 완료 알림이 뜬다.
//! Calcifer 가 켜져 있을 때만 돈다(창을 닫아도 메뉴 막대에 남아 있으면 돈다).

use crate::commands::{Core, SendInput};
use calcifer_core::engine::ServiceId;
use calcifer_core::schedule::{Book, Job, Repeat};
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Manager, State};

const TICK: Duration = Duration::from_secs(30);

/// schedules.json 을 읽고 고쳐 쓰는 동안 잡는다. 화면의 저장과 30초 살피기가 겹쳐
/// 한쪽이 적은 '마지막으로 돈 때'를 다른 쪽이 덮어쓰지 않게
static BOOK: Mutex<()> = Mutex::new(());

fn lock() -> std::sync::MutexGuard<'static, ()> {
    BOOK.lock().unwrap_or_else(|e| e.into_inner())
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[derive(Serialize)]
pub struct JobView {
    #[serde(flatten)]
    job: Job,
    /// "평일 오전 9:00"
    when: String,
    /// 다음 차례(초)
    next: Option<i64>,
}

fn view(j: Job) -> JobView {
    JobView {
        when: j.when(),
        next: j.next(now()),
        job: j,
    }
}

/// 예약이 쓸 서비스·모델·생각할 시간·계정: 이 대화만 다른 AI 가 이어받고 있으면 그 AI 의 기본 모델과 그 계정(이슈 481)
fn choice_in(
    core: &Core,
    chat: &str,
) -> (ServiceId, Option<String>, String, String, Option<String>) {
    let (service, model, label, effort) = choice(core);
    let own = core.chat_ai(chat);
    match own.and_then(|a| Some((calcifer_core::engine::named(&a.service)?, a.account))) {
        // i18n-ok: 화면이 비교하는 모델 이름. 빈 계정은 기본 계정으로 고정한다
        Some((ai, account)) => {
            let account = Some(account.unwrap_or_default());
            (ai, None, "기본 모델".into(), effort, account) // i18n-ok: 위와 같음
        }
        None => (service, model, label, effort, None),
    }
}

/// 화면 밖에서 보내는 요청(예약·메신저)이 쓸 지금 설정의 서비스·모델·생각할 시간
pub(crate) fn choice(core: &Core) -> (ServiceId, Option<String>, String, String) {
    let p = core.prefs.lock().unwrap();
    let get = |k: &str| p.data.get(k).and_then(|v| v.as_str()).map(String::from);
    let service = match get("service").as_deref() {
        Some("Codex") => ServiceId::Codex,
        Some("Gemini CLI") => ServiceId::Gemini,
        _ => ServiceId::Claude,
    };
    let model = get("model").filter(|m| !m.is_empty());
    let label = model.clone().unwrap_or_else(|| "기본 모델".into()); // i18n-ok: 화면이 비교하는 모델 이름
    (
        service,
        model,
        label,
        get("effort").unwrap_or_else(|| "자동".into()), // i18n-ok: 화면이 비교하는 값
    )
}

/// 이 대화의 예약들
#[tauri::command]
pub fn schedule_list(core: State<Core>, id: String) -> Vec<JobView> {
    Book::open(&core.base)
        .jobs
        .into_iter()
        .filter(|j| j.chat == id)
        .map(view)
        .collect()
}

#[derive(Deserialize)]
pub struct JobInput {
    /// 비면 새로 만든다
    #[serde(default)]
    id: String,
    chat: String,
    text: String,
    repeat: Repeat,
    hour: u32,
    minute: u32,
    #[serde(default)]
    weekday: u32,
    #[serde(default = "yes")]
    on: bool,
}

fn yes() -> bool {
    true
}

#[tauri::command]
pub fn schedule_save(core: State<Core>, input: JobInput) -> Result<Vec<JobView>, String> {
    if core.store.lock().unwrap().get(&input.chat).is_none() {
        return Err(calcifer_core::tr!("대화를 찾지 못했어요.").into());
    }
    let _held = lock();
    let mut book = Book::open(&core.base);
    let id = if input.id.is_empty() {
        uuid::Uuid::new_v4().to_string()
    } else {
        input.id
    };
    book.put(Job {
        id,
        chat: input.chat.clone(),
        text: input.text,
        repeat: input.repeat,
        hour: input.hour,
        minute: input.minute,
        weekday: input.weekday,
        on: input.on,
        created: now(),
        last: None,
    })?;
    Ok(schedule_list(core, input.chat))
}

#[tauri::command]
pub fn schedule_remove(
    core: State<Core>,
    id: String,
    chat: String,
) -> Result<Vec<JobView>, String> {
    {
        let _held = lock();
        Book::open(&core.base).remove(&id)?;
    }
    Ok(schedule_list(core, chat))
}

/// 대화를 지우면 그 대화의 예약도 지운다
pub fn forget(base: &std::path::Path, chat: &str) {
    let _held = lock();
    Book::open(base).forget_chat(chat);
}

/// 앱이 켜질 때 한 번 부른다
pub fn start(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(TICK).await;
            tick(&app).await;
        }
    });
}

async fn tick(app: &AppHandle) {
    let core = app.state::<Core>().inner().clone();
    let memory = app.state::<crate::extras::Memory>().inner().clone();
    let t = now();
    let due: Vec<Job> = {
        let _held = lock();
        let mut book = Book::open(&core.base);
        let due: Vec<Job> = book.jobs.iter().filter(|j| j.due_now(t)).cloned().collect();
        if due.is_empty() {
            return;
        }
        // 먼저 돌린 때를 적어 두어 보내기가 실패해도 30초마다 다시 보내지 않는다
        for j in &mut book.jobs {
            if due.iter().any(|d| d.id == j.id) {
                j.last = Some(t);
            }
        }
        let _ = book.save();
        due
    };
    for j in due {
        let (service, model, model_label, effort, account) = choice_in(&core, &j.chat);
        if core.store.lock().unwrap().get(&j.chat).is_none() {
            forget(&core.base, &j.chat);
            continue;
        }
        let input = SendInput::scheduled(
            j.chat.clone(),
            j.text.clone(),
            service,
            model,
            model_label,
            effort,
            account,
        );
        if let Err(e) = crate::commands::send_with(&core, &memory, input).await {
            eprintln!("예약 요청을 보내지 못했어요({}): {e}", j.when()); // i18n-ok: 로그
        }
    }
}
