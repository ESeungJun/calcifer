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
    let f = crate::commands::work_folder(&core, &id)?;
    lan.start(&id, &f).await
}

/// 링크를 끈다
#[tauri::command]
pub fn lan_stop(lan: State<'_, Lan>, id: String) {
    lan.stop(&id);
}

/// 묶은 휴대폰을 적는 동안 잠금을 쥘 수 있어 화면 스레드 밖에서 기다린다(이슈 421)
async fn remote<T: Send + 'static>(
    phone: &State<'_, Approve>,
    f: impl FnOnce(Approve) -> T + Send + 'static,
) -> Result<T, String> {
    let p = phone.inner().clone();
    tauri::async_runtime::spawn_blocking(move || f(p))
        .await
        .map_err(|e| e.to_string())
}

/// 휴대폰에서 보기(이슈 156·399): 켜 둔 주소·묶기 코드·묶은 휴대폰
#[tauri::command]
pub async fn remote_get(phone: State<'_, Approve>) -> Result<View, String> {
    remote(&phone, |p| p.view()).await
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
pub async fn remote_stop(phone: State<'_, Approve>) -> Result<View, String> {
    remote(&phone, |p| {
        p.stop();
        p.view()
    })
    .await
}

/// 휴대폰을 묶을 새 코드(QR) 띄우기·거두기
#[tauri::command]
pub async fn remote_code(phone: State<'_, Approve>, on: bool) -> Result<View, String> {
    remote(&phone, move |p| p.code(on)).await
}

/// 묶은 휴대폰 끊기
#[tauri::command]
pub async fn remote_forget(phone: State<'_, Approve>, id: String) -> Result<View, String> {
    remote(&phone, move |p| p.forget(&id)).await?
}

/// 텔레그램 확인 알림에 붙이는, 답할 수 있는 곳
pub fn where_to_answer(app: &tauri::AppHandle) -> &'static str {
    use tauri::Manager;
    let phone = app.try_state::<Approve>().is_some_and(|p| p.has_phone());
    if phone {
        calcifer_core::tr!("컴퓨터나 같은 와이파이의 휴대폰 화면에서 답해 주세요.")
    } else {
        calcifer_core::tr!("컴퓨터에서 답해 주세요.")
    }
}
