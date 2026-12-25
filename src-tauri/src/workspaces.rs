//! 따로 된 작업 공간(이슈 144). 같은 요청을 폴더 사본 여러 개에서 동시에 돌려 '여러 안'을 받고,
//! 마음에 드는 안의 바뀐 것을 원래 폴더에 넣거나 버린다. 사본 뜨기·비교·넣기는 `calcifer_core::workspace`.

use crate::commands::{Core, SendInput};
use calcifer_core::engine::ServiceId;
use calcifer_core::folders;
use calcifer_core::workspace::{MAX_COPIES, MAX_PARTS, PlanFile, Workspace};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use tauri::State;

#[derive(Deserialize)]
pub struct StartInput {
    /// 이어받을 대화
    id: String,
    /// 안 수(2~3)
    count: usize,
    text: String,
    service: ServiceId,
    model: Option<String>,
    model_label: String,
    effort: String,
}

/// 대화의 작업 공간(그 대화가 작업 공간 대화가 아니면 오류)
fn workspace_of(core: &Core, id: &str) -> Result<Workspace, String> {
    let ws = core
        .store
        .lock()
        .unwrap()
        .get(id)
        .and_then(|s| s.workspace())
        .ok_or(calcifer_core::tr!("따로 된 작업 공간의 대화가 아니에요."))?;
    Workspace::open(&core.base, &ws.0)
        .ok_or_else(|| calcifer_core::tr!("작업 공간을 찾지 못했어요. 지웠을 수 있어요.").into())
}

/// 고른 AI·모델·생각할 시간(화면 입력창에서 고른 것)
struct Choice {
    service: ServiceId,
    model: Option<String>,
    model_label: String,
    effort: String,
}

/// 원래 대화에서 작업 공간을 만들 수 있는지 보고 그 폴더를 돌려준다
fn origin_of(core: &Core, id: &str) -> Result<std::path::PathBuf, String> {
    let site = {
        let st = core.store.lock().unwrap();
        let s = st
            .get(id)
            .ok_or(calcifer_core::tr!("대화를 찾지 못했어요."))?;
        if s.workspace().is_some() {
            return Err(calcifer_core::tr!(
                "작업 공간 안에서는 다시 나눌 수 없어요. 원래 대화에서 해 주세요."
            )
            .into());
        }
        // 도구 연결 도우미 대화(이슈 348)는 안내만 한다: 가지를 치면 안내·읽기만이 빠진 보통 대화가 된다
        if s.link_helper().is_some() {
            return Err(calcifer_core::tr!(
                "연결 도우미 대화에서는 작업 공간을 만들 수 없어요. 보통 대화에서 해 주세요."
            )
            .into());
        }
        s.site()
    };
    let (origin, place) = (site.folder.clone(), site.place()?);
    if folders::Guides::open(core.base.join(folders::FILE)).readonly_for(&origin) {
        return Err(calcifer_core::tr!(
            "'읽기만' 폴더라 따로 된 작업 공간을 만들 수 없어요. 폴더 지침에서 바꿀 수 있어요."
        )
        .into());
    }
    Ok(place)
}

/// 일마다(이름, 보낼 글) 사본을 하나씩 만들어 이어받은 대화로 보낸다. 새 대화 id 들을 돌려준다
async fn spawn(
    core: &Core,
    memory: &crate::extras::Memory,
    id: &str,
    jobs: Vec<(String, String)>,
    choice: Choice,
) -> Result<Vec<String>, String> {
    let from = origin_of(core, id)?;
    // 사본 뜨기는 디스크를 많이 읽으니 화면 스레드 밖에서
    let base = core.base.clone();
    let work_root = calcifer_core::workspace::default_work_root()
        .ok_or(calcifer_core::tr!("홈 폴더를 찾지 못했어요."))?;
    let count = jobs.len();
    let spaces = tauri::async_runtime::spawn_blocking(move || {
        let mut made: Vec<Workspace> = vec![];
        for _ in 0..count {
            match Workspace::create(&base, &work_root, &from, &|| false) {
                Ok(w) => made.push(w),
                Err(e) => {
                    for w in &made {
                        let _ = w.discard();
                    }
                    return Err(e);
                }
            }
        }
        Ok(made)
    })
    .await
    .map_err(|e| e.to_string())??;
    let mut ids = vec![];
    for (ws, (label, text)) in spaces.iter().zip(jobs) {
        let new = match core.branch_into(id, &ws.work_dir(), &ws.id, &label) {
            Ok(n) => n,
            Err(e) => {
                let _ = ws.discard();
                return Err(e);
            }
        };
        let send = SendInput::plain(
            new.clone(),
            text,
            choice.service,
            choice.model.clone(),
            choice.model_label.clone(),
            choice.effort.clone(),
            false,
        );
        crate::commands::send_with(core, memory, send).await?;
        ids.push(new);
    }
    Ok(ids)
}

/// 같은 요청을 사본 `count` 개에서 동시에 돌린다. 새 대화 id 들을 돌려준다
#[tauri::command]
pub async fn workspace_start(
    core: State<'_, Core>,
    memory: State<'_, crate::extras::Memory>,
    input: StartInput,
) -> Result<Vec<String>, String> {
    let text = input.text.trim().to_string();
    if text.is_empty() {
        return Err(calcifer_core::tr!("맡길 일을 적어 주세요.").into());
    }
    if !(2..=MAX_COPIES).contains(&input.count) {
        return Err(calcifer_core::tr!(
            "안은 2~{max}개까지 받을 수 있어요.",
            max = MAX_COPIES
        ));
    }
    let jobs = (1..=input.count)
        .map(|i| (calcifer_core::tr!("안 {i}", i), text.clone()))
        .collect();
    let choice = Choice {
        service: input.service,
        model: input.model,
        model_label: input.model_label,
        effort: input.effort,
    };
    spawn(&core, &memory, &input.id, jobs, choice).await
}

/// 나눠 맡길 일 하나(이슈 145)
#[derive(Clone, Deserialize, Serialize)]
pub struct Part {
    title: String,
    task: String,
}

#[derive(Deserialize)]
pub struct SplitInput {
    id: String,
    /// 나눈 계획이 든 답의 기록 자리
    at: usize,
    parts: Vec<Part>,
    service: ServiceId,
    model: Option<String>,
    model_label: String,
    effort: String,
}

/// 나눠 맡긴 일과 그 대화(원래 대화의 `splits` 칸, 답 자리마다)
#[derive(Clone, Deserialize, Serialize)]
pub struct SplitJob {
    title: String,
    chat: String,
}

/// 나눈 계획마다 맡길 글: 이 부분만 하라고 알린다
fn split_text(part: &Part, all: &[Part]) -> String {
    let others: Vec<String> = all
        .iter()
        .filter(|p| p.title != part.title)
        .map(|p| format!("- {}", p.title))
        .collect();
    // i18n-ok-begin: AI 에게 보내는 지시
    format!(
        "나눠 맡긴 일 중 '{}' 부분만 해 주세요.\n\n{}\n\n다른 부분은 다른 AI 가 따로 맡고 있어요. 겹치지 않게 아래 일에는 손대지 마세요.\n{}",
        part.title,
        part.task,
        others.join("\n")
    )
    // i18n-ok-end
}

/// 나눈 계획의 일마다 따로 된 작업 공간에 맡긴다(이슈 145). 새 대화 id 들을 돌려준다
#[tauri::command]
pub async fn workspace_split(
    core: State<'_, Core>,
    memory: State<'_, crate::extras::Memory>,
    input: SplitInput,
) -> Result<Vec<String>, String> {
    let parts: Vec<Part> = input
        .parts
        .into_iter()
        .map(|p| Part {
            title: p.title.trim().chars().take(40).collect(),
            task: p.task.trim().chars().take(2000).collect(),
        })
        .filter(|p| !p.title.is_empty() && !p.task.is_empty())
        .collect();
    if !(2..=MAX_PARTS).contains(&parts.len()) {
        return Err(calcifer_core::tr!(
            "나눈 일은 2~{max}개를 골라 주세요.",
            max = MAX_PARTS
        ));
    }
    if split_list(core.clone(), input.id.clone())?.contains_key(&input.at.to_string()) {
        return Err(calcifer_core::tr!("이 계획은 이미 나눠 맡겼어요.").into());
    }
    let jobs = parts
        .iter()
        .map(|p| (p.title.clone(), split_text(p, &parts)))
        .collect();
    let choice = Choice {
        service: input.service,
        model: input.model,
        model_label: input.model_label,
        effort: input.effort,
    };
    let ids = spawn(&core, &memory, &input.id, jobs, choice).await?;
    let done: Vec<SplitJob> = parts
        .iter()
        .zip(&ids)
        .map(|(p, chat)| SplitJob {
            title: p.title.clone(),
            chat: chat.clone(),
        })
        .collect();
    core.edit_extra(&input.id, |extra| {
        let mut map = extra
            .get("splits")
            .and_then(|v| v.as_object().cloned())
            .unwrap_or_default();
        map.insert(input.at.to_string(), serde_json::json!(done));
        extra.insert("splits".into(), serde_json::Value::Object(map));
    });
    Ok(ids)
}

/// 이 대화에서 나눠 맡긴 계획들: 답 자리 → 일과 그 대화
#[tauri::command]
pub fn split_list(
    core: State<'_, Core>,
    id: String,
) -> Result<std::collections::BTreeMap<String, Vec<SplitJob>>, String> {
    let st = core.store.lock().unwrap();
    let s = st
        .get(&id)
        .ok_or(calcifer_core::tr!("대화를 찾지 못했어요."))?;
    Ok(s.extra
        .get("splits")
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default())
}

#[derive(Serialize)]
pub struct PlanView {
    files: Vec<PlanFile>,
    origin_name: String,
}

/// 원래 폴더에 넣을 것 목록
#[tauri::command]
pub async fn workspace_plan(core: State<'_, Core>, id: String) -> Result<PlanView, String> {
    let ws = workspace_of(&core, &id)?;
    let origin_name = ws
        .origin
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let files = tauri::async_runtime::spawn_blocking(move || ws.plan())
        .await
        .map_err(|e| e.to_string())??;
    Ok(PlanView { files, origin_name })
}

/// 바뀐 것을 원래 폴더에 넣는다. `mine`: 겹친 파일 중 사본 것으로 넣을 것
#[tauri::command]
pub async fn workspace_apply(
    core: State<'_, Core>,
    id: String,
    mine: Vec<String>,
) -> Result<calcifer_core::workspace::Applied, String> {
    if core.is_running(&id) {
        return Err(calcifer_core::tr!("아직 작업 중이에요. 끝난 뒤 넣어 주세요.").into());
    }
    let ws = workspace_of(&core, &id)?;
    let origin = ws.origin.clone();
    let mine: HashSet<String> = mine.into_iter().collect();
    // 원래 폴더에서 AI 가 일하는 중이면 거절하고, 넣는 동안 폴더를 잠근다(되돌리기 사본도 맞춰 내린다)
    core.folder_job(&origin, true, move || ws.apply(&mine))
        .await
}

/// 작업 공간과 그 대화를 지운다
#[tauri::command]
pub fn workspace_discard(core: State<Core>, id: String) -> Result<(), String> {
    let ws = workspace_of(&core, &id)?;
    core.remove(&id)?;
    ws.discard()
}

/// 대화의 작업 공간(없으면 None). 대화를 지울 때 사본도 지우려고 쓴다(commands::remove)
pub fn lookup(core: &Core, id: &str) -> Option<Workspace> {
    workspace_of(core, id).ok()
}

/// 앱을 켤 때 주인 대화가 없는 작업 공간을 지운다(기록 남기지 않는 대화는 앱을 끄면 사라져 사본만 남는다)
pub fn prune(core: &Core) {
    let owned: HashSet<String> = {
        let st = core.store.lock().unwrap();
        // 대화 기록이 깨져 일부만 읽었으면 주인을 다 모르므로 지우지 않는다
        if st.broken {
            return;
        }
        st.sessions
            .iter()
            .filter_map(|s| s.workspace().map(|w| w.0))
            .collect()
    };
    let Ok(dir) = std::fs::read_dir(core.base.join(calcifer_core::workspace::DIR)) else {
        return;
    };
    for e in dir.flatten() {
        let id = e.file_name().to_string_lossy().to_string();
        if owned.contains(&id) {
            continue;
        }
        if let Some(ws) = Workspace::open(&core.base, &id) {
            let _ = ws.discard();
        }
    }
}
