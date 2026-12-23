//! 같은 와이파이로 보여 주기(이슈 142): 화면이 부르는 명령. 서버는 calcifer_core::lan
use crate::commands::Core;
use calcifer_core::approve::{Approve, View};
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

/// 휴대폰에서 보기(이슈 156·399): 켜 둔 주소·묶기 코드·묶은 휴대폰
#[tauri::command]
pub fn remote_get(phone: State<'_, Approve>) -> View {
    phone.view()
}

/// 켜기(이미 켰으면 그대로)
#[tauri::command]
pub async fn remote_start(
    core: State<'_, Core>,
    phone: State<'_, Approve>,
) -> Result<View, String> {
    let approver: std::sync::Arc<dyn calcifer_core::approve::Approver> = core.inner().clone();
    phone.start(approver).await
}

#[tauri::command]
pub fn remote_stop(phone: State<'_, Approve>) -> View {
    phone.stop();
    phone.view()
}

/// 휴대폰을 묶을 새 코드(QR)
#[tauri::command]
pub fn remote_code(phone: State<'_, Approve>) -> View {
    phone.new_code()
}

/// 묶은 휴대폰 끊기
#[tauri::command]
pub fn remote_forget(phone: State<'_, Approve>, id: String) -> Result<View, String> {
    phone.forget(&id)
}
