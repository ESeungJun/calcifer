//! 오른쪽 패널 '진행 상황' 칸(이슈 112). 할 일 목록은 `calcifer_core::progress` 가 저장하고,
//! 여기서는 대화의 폴더를 찾아 넘기고, 마지막 답에서 '다음에 할 만한 것' 제안을 뽑는다.

use crate::commands::Core;
use calcifer_core::gitview;
use calcifer_core::progress::{self, Board, Item, State as ItemState};
use serde::Serialize;
use std::sync::Mutex;
use tauri::State;

/// progress.json 을 읽고 고쳐 쓰는 동안 잡는다(두 창·빠른 클릭이 서로 덮어쓰지 않게)
static BOARD: Mutex<()> = Mutex::new(());

fn lock() -> std::sync::MutexGuard<'static, ()> {
    BOARD.lock().unwrap_or_else(|e| e.into_inner())
}

#[derive(Serialize)]
pub struct Progress {
    items: Vec<Item>,
    /// 마지막 답에서 뽑은 '다음에 할 만한 것'(이미 목록에 있는 것은 뺌)
    suggestions: Vec<String>,
}

/// 대화의 폴더와 마지막 답 글
fn folder_and_answer(core: &Core, id: &str) -> Result<(String, String), String> {
    let st = core.store.lock().unwrap();
    let s = st
        .get(id)
        .ok_or(calcifer_core::tr!("대화를 찾지 못했어요."))?;
    let answer = s
        .messages
        .iter()
        .rev()
        .find(|m| m.title == calcifer_core::run::ANSWER)
        .map(|m| m.body.clone())
        .unwrap_or_default();
    Ok((s.folder.clone(), answer))
}

fn view(core: &Core, id: &str) -> Result<Progress, String> {
    let (folder, answer) = folder_and_answer(core, id)?;
    let items = Board::open(&core.base).items(&folder).to_vec();
    let suggestions = progress::suggest(&answer, &items);
    Ok(Progress { items, suggestions })
}

#[tauri::command]
pub fn progress_get(core: State<Core>, id: String) -> Result<Progress, String> {
    view(&core, &id)
}

#[tauri::command]
pub fn progress_add(core: State<Core>, id: String, text: String) -> Result<Progress, String> {
    let (folder, _) = folder_and_answer(&core, &id)?;
    {
        let _held = lock();
        let now = now();
        Board::open(&core.base).add(&folder, uuid::Uuid::new_v4().to_string(), &text, now)?;
    }
    view(&core, &id)
}

#[tauri::command]
pub fn progress_move(
    core: State<Core>,
    id: String,
    item: String,
    state: ItemState,
) -> Result<Progress, String> {
    let (folder, _) = folder_and_answer(&core, &id)?;
    {
        let _held = lock();
        Board::open(&core.base).set_state(&folder, &item, state)?;
    }
    view(&core, &id)
}

#[tauri::command]
pub fn progress_remove(core: State<Core>, id: String, item: String) -> Result<Progress, String> {
    let (folder, _) = folder_and_answer(&core, &id)?;
    {
        let _held = lock();
        Board::open(&core.base).remove(&folder, &item)?;
    }
    view(&core, &id)
}

#[tauri::command]
pub fn progress_clear_done(core: State<Core>, id: String) -> Result<Progress, String> {
    let (folder, _) = folder_and_answer(&core, &id)?;
    {
        let _held = lock();
        Board::open(&core.base).clear_done(&folder)?;
    }
    view(&core, &id)
}

/// GitHub 열린 이슈(읽기만). gh 가 없거나 로그인 전이면 그 상태를 돌려준다
#[tauri::command]
pub async fn git_issues(core: State<'_, Core>, id: String) -> Result<gitview::Issues, String> {
    let f = crate::commands::folder_of(&core, &id)?;
    Ok(gitview::issues(&f).await)
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}
