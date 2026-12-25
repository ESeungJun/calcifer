//! 클라우드로 넘기기(이슈 157): 화면이 부르는 명령. 엔진은 calcifer_core::cloud, 갈래 받기는 gitview::sync
use crate::commands::{Core, folder_of, work_folder};
use calcifer_core::cloud::{self, Handoff};
use calcifer_core::engine::executable;
use calcifer_core::gitview::{self, sync::CloudBranch};
use serde::Serialize;
use tauri::State;

#[derive(Serialize)]
pub struct CloudState {
    /// 넘기기 전에 남은 준비(비었으면 넘길 수 있음)
    pub problems: Vec<String>,
    /// 남은 준비를 저장 기록 칸에서 할 수 있는지(그 칸을 여는 버튼)
    pub record: bool,
    /// 로그인 방식이 남은 준비인지(설정을 여는 버튼)
    pub login: bool,
    /// 지금 갈래
    pub branch: Option<String>,
    /// GitHub 저장소 주소
    pub web: Option<String>,
    /// 이 대화에서 넘긴 기록(최근 것부터)
    pub list: Vec<Handoff>,
}

fn handoffs(core: &Core, id: &str) -> Vec<Handoff> {
    core.store
        .lock()
        .unwrap()
        .get(id)
        .map(|s| cloud::list(&s.extra))
        .unwrap_or_default()
}

async fn check(core: &Core, id: &str) -> Result<(gitview::Summary, cloud::Ready), String> {
    let f = folder_of(core, id)?;
    let summary = tauri::async_runtime::spawn_blocking(move || gitview::summary(&f))
        .await
        .map_err(|e| e.to_string())?;
    let auth = match executable("claude") {
        Some(exe) => cloud::auth_method(&exe).await,
        None => None,
    };
    let ready = cloud::ready(&summary, auth.as_deref());
    Ok((summary, ready))
}

/// 넘기기 전에: 남은 준비와 지금까지 넘긴 기록
#[tauri::command]
pub async fn cloud_state(core: State<'_, Core>, id: String) -> Result<CloudState, String> {
    let (s, ready) = check(&core, &id).await?;
    Ok(CloudState {
        problems: ready.problems,
        record: ready.record,
        login: ready.login,
        branch: s.branch,
        web: s.web,
        list: handoffs(&core, &id),
    })
}

/// 할 일을 클라우드로 넘긴다. 준비가 남았으면 하지 않는다.
#[tauri::command]
pub async fn cloud_send(
    core: State<'_, Core>,
    id: String,
    task: String,
) -> Result<Handoff, String> {
    let (s, ready) = check(&core, &id).await?;
    if let Some(p) = ready.problems.first() {
        return Err(p.clone());
    }
    let exe = executable("claude").ok_or(calcifer_core::tr!(
        "Claude Code 를 찾지 못했어요. 설정 → AI 서비스에서 설치해 주세요."
    ))?;
    let f = work_folder(&core, &id)?;
    let at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let h = cloud::start(&exe, &f, &task, at, s.branch.as_deref().unwrap_or("")).await?;
    let keep = h.clone();
    core.edit_extra(&id, move |extra| cloud::remember(extra, keep));
    Ok(h)
}

/// GitHub 에서 새 기록을 받고 클라우드가 올린 갈래(claude/…) 목록을 돌려준다
#[tauri::command]
pub async fn cloud_branches(core: State<'_, Core>, id: String) -> Result<Vec<CloudBranch>, String> {
    let f = folder_of(&core, &id)?;
    tauri::async_runtime::spawn_blocking(move || gitview::sync::cloud_branches(&f))
        .await
        .map_err(|e| e.to_string())?
}

/// 클라우드 갈래로 옮긴다(폴더 파일이 바뀐다). 같은 폴더에서 AI 가 일하는 중이면 하지 않는다.
#[tauri::command]
pub async fn cloud_take(core: State<'_, Core>, id: String, name: String) -> Result<String, String> {
    let f = work_folder(&core, &id)?;
    let g = f.clone();
    core.folder_job(&f, true, move || gitview::sync::take_cloud(&g, &name))
        .await
}
