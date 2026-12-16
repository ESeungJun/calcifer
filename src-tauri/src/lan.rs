//! 같은 와이파이로 보여 주기(이슈 142): 화면이 부르는 명령. 서버는 calcifer_core::lan
use crate::commands::Core;
use calcifer_core::lan::{self, Lan, Link, Preview};
use std::path::PathBuf;
use tauri::State;

fn folder(core: &Core, id: &str) -> Result<PathBuf, String> {
    core.store
        .lock()
        .unwrap()
        .get(id)
        .map(|s| PathBuf::from(&s.folder))
        .ok_or_else(|| calcifer_core::tr!("대화를 찾지 못했어요.").into())
}

/// 켜기 전에 보여 줄 것: 보일 파일 수·예시, 빼는 비밀값 파일, index.html 이 있는지
#[tauri::command]
pub async fn lan_preview(core: State<'_, Core>, id: String) -> Result<Preview, String> {
    let f = folder(&core, &id)?;
    tauri::async_runtime::spawn_blocking(move || lan::preview(&f))
        .await
        .map_err(|e| e.to_string())
}

/// 이 대화의 켜 둔 링크(없으면 null)
#[tauri::command]
pub fn lan_get(lan: State<'_, Lan>, id: String) -> Option<Link> {
    lan.get(&id)
}

/// 링크를 켠다(이미 켰으면 그 링크)
#[tauri::command]
pub async fn lan_start(
    core: State<'_, Core>,
    lan: State<'_, Lan>,
    id: String,
) -> Result<Link, String> {
    let f = folder(&core, &id)?;
    lan.start(&id, &f).await
}

/// 링크를 끈다
#[tauri::command]
pub fn lan_stop(lan: State<'_, Lan>, id: String) {
    lan.stop(&id);
}

/// 휴대폰으로 확인하기(이슈 156): 켜 둔 주소(없으면 null)
#[tauri::command]
pub fn approve_get(phone: State<'_, calcifer_core::approve::Approve>) -> Option<Link> {
    phone.get()
}

/// 휴대폰으로 확인하기 켜기(이미 켰으면 그 주소)
#[tauri::command]
pub async fn approve_start(
    core: State<'_, Core>,
    phone: State<'_, calcifer_core::approve::Approve>,
) -> Result<Link, String> {
    let approver: std::sync::Arc<dyn calcifer_core::approve::Approver> = core.inner().clone();
    phone.start(approver).await
}

/// 휴대폰으로 확인하기 끄기
#[tauri::command]
pub fn approve_stop(phone: State<'_, calcifer_core::approve::Approve>) {
    phone.stop();
}
