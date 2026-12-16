//! 정해진 시간마다 같은 요청 돌리기(이슈 159). 언제 돌릴지는 `calcifer_core::schedule` 이 정하고,
//! 여기서는 30초마다 살펴 차례가 된 예약을 그 대화에 '읽기만'으로 보낸다. 끝나면 평소처럼 완료 알림이 뜬다.
//! Calcifer 가 켜져 있을 때만 돈다(창을 닫아도 메뉴 막대에 남아 있으면 돈다).

use crate::commands::{Core, SendInput};
use calcifer_core::engine::ServiceId;
use calcifer_core::schedule::{Book, Job, Repeat};
use serde::{Deserialize, Serialize};
use std::time::Duration;
use tauri::{AppHandle, Manager, State};

const TICK: Duration = Duration::from_secs(30);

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
        return Err("대화를 찾지 못했어요.".into());
    }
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
    Book::open(&core.base).remove(&id)?;
    Ok(schedule_list(core, chat))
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
    for j in due {
        let (service, model, model_label, effort) = {
            let p = core.prefs.lock().unwrap();
            let get = |k: &str| p.data.get(k).and_then(|v| v.as_str()).map(String::from);
            let service = match get("service").as_deref() {
                Some("Codex") => ServiceId::Codex,
                _ => ServiceId::Claude,
            };
            let model = get("model").filter(|m| !m.is_empty());
            let label = model.clone().unwrap_or_else(|| "기본 모델".into());
            (
                service,
                model,
                label,
                get("effort").unwrap_or_else(|| "자동".into()),
            )
        };
        if core.store.lock().unwrap().get(&j.chat).is_none() {
            Book::open(&core.base).forget_chat(&j.chat);
            continue;
        }
        let input = SendInput::scheduled(
            j.chat.clone(),
            j.text.clone(),
            service,
            model,
            model_label,
            effort,
        );
        if let Err(e) = crate::commands::send_with(&core, &memory, input).await {
            eprintln!("예약 요청을 보내지 못했어요({}): {e}", j.when());
        }
    }
}
