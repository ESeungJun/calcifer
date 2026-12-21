//! 쓰던 도구의 대화 가져오기(이슈 160). 찾기·읽기는 `calcifer_core::imports`.

use crate::commands::Core;
use calcifer_core::imports::{self, Found, Tool};
use std::path::PathBuf;
use tauri::State;

fn folder_of(core: &Core, id: &str) -> Result<PathBuf, String> {
    let st = core.store.lock().unwrap();
    let s = st
        .get(id)
        .ok_or(calcifer_core::tr!("대화를 찾지 못했어요."))?;
    Ok(PathBuf::from(&s.folder))
}

fn home() -> Result<PathBuf, String> {
    std::env::home_dir().ok_or_else(|| calcifer_core::tr!("홈 폴더를 찾지 못했어요.").into())
}

/// 이 대화 폴더에서 쓰던 Claude Code·Codex 대화 목록
#[tauri::command]
pub async fn import_list(core: State<'_, Core>, id: String) -> Result<Vec<Found>, String> {
    let folder = folder_of(&core, &id)?;
    let home = home()?;
    tauri::async_runtime::spawn_blocking(move || imports::list(&home, &folder))
        .await
        .map_err(|e| e.to_string())
}

/// 고른 대화를 새 대화로 가져온다. 화면이 준 경로는 믿지 않고, 이 폴더 목록에서 이름(key)으로 다시 찾는다
#[tauri::command]
pub async fn import_chat(
    core: State<'_, Core>,
    id: String,
    tool: Tool,
    key: String,
) -> Result<String, String> {
    let folder = folder_of(&core, &id)?;
    let home = home()?;
    let f = folder.clone();
    let (found, messages) = tauri::async_runtime::spawn_blocking(move || {
        let found = imports::list(&home, &f)
            .into_iter()
            .find(|x| x.tool == tool && x.key == key)?;
        let messages = imports::read_messages(tool, &found.path);
        Some((found, messages))
    })
    .await
    .map_err(|e| e.to_string())?
    .ok_or(calcifer_core::tr!(
        "그 대화를 찾지 못했어요. 지웠거나 옮겼을 수 있어요."
    ))?;
    let title = calcifer_core::tr!(
        "{title} ({tool}에서)",
        title = found.title,
        tool = tool.name()
    );
    core.import_chat(&folder, &title, messages)
}

/// 데스크톱 앱 세션을 복사본으로 맞춘다(이슈 407). 설정에서 끄면 손대지 않은 복사본을 뺀다.
/// 화면이 켤 때·창이 앞에 올 때·설정을 바꿀 때 부른다. 이미 도는 중이면 건너뛴다. 바뀌었으면 true
#[tauri::command]
pub async fn desktop_sync(core: State<'_, Core>) -> Result<bool, String> {
    use std::sync::atomic::{AtomicBool, Ordering};
    static BUSY: AtomicBool = AtomicBool::new(false);
    if BUSY.swap(true, Ordering::AcqRel) {
        return Ok(false);
    }
    let on = core
        .prefs
        .lock()
        .unwrap()
        .data
        .get("desktop_sessions")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(true);
    let c = core.inner().clone();
    let r = match home() {
        Ok(home) => tauri::async_runtime::spawn_blocking(move || c.sync_desktop(on, &home))
            .await
            .map_err(|e| e.to_string()),
        Err(e) => Err(e),
    };
    BUSY.store(false, Ordering::Release);
    r
}
