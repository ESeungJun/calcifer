//! 함께 쓰는 작업 공간 명령(이슈 248). 나누기 켜기·끊기, 함께 쓰는 사람들의 대화 보기.
//! 파일 읽고 쓰기는 `calcifer_core::team` 이 하고, 여기서는 대화의 폴더를 찾아 이어 준다.
//! 화면은 대화 id 만 보낸다. 폴더 경로는 기록에서 찾는다(화면이 준 경로로 남의 폴더에 쓰지 않게).

use crate::commands::Core;
use calcifer_core::run::now_secs;
use calcifer_core::team::{self, Member};
use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager, State};

fn folder_of(core: &Core, id: &str) -> Result<PathBuf, String> {
    core.store
        .lock()
        .unwrap()
        .get(id)
        .map(|s| PathBuf::from(&s.folder))
        .ok_or_else(|| calcifer_core::tr!("대화를 찾지 못했어요.").to_string())
}

#[derive(Serialize)]
pub struct View {
    /// 폴더 이름(경로 끝)
    pub folder: String,
    /// 누군가 이 폴더에서 나누기를 켰나
    pub on: bool,
    /// 내가 나누기를 켰나
    pub joined: bool,
    /// 다른 사람에게 보이는 내 이름
    pub name: String,
    /// 지금 이 폴더를 바꾸는 다른 사람
    pub busy: Option<String>,
    pub others: Vec<Member>,
}

fn view(core: &Core, folder: &Path) -> View {
    let (me, name, joined) = {
        let p = core.prefs.lock().unwrap();
        (
            team::my_id(&p).unwrap_or_default(),
            team::my_name(&p),
            team::joined(&p, folder),
        )
    };
    let now = now_secs() as i64;
    View {
        folder: folder
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default(),
        on: team::is_on(folder),
        joined,
        name,
        busy: team::holder(folder, &me, now),
        others: team::others(folder, &me),
    }
}

/// 이 폴더의 내 대화를 함께 쓰는 폴더에 쓴다(이 컴퓨터에서 나누기를 켰을 때만).
/// 나눌 꼴로 줄이는 것만 기록 잠금 안에서 하고, 느릴 수 있는 쓰기(NAS 등)는 잠금 밖에서 한다
fn publish(core: &Core, folder: &Path) -> Result<(), String> {
    let (me, name) = {
        let p = core.prefs.lock().unwrap();
        match team::my_id(&p) {
            Some(me) if team::joined(&p, folder) => (me, team::my_name(&p)),
            _ => return Ok(()),
        }
    };
    let shared = team::shared_list(folder, core.store.lock().unwrap().sessions.iter());
    team::publish(folder, &me, &name, shared, now_secs() as i64)
}

/// 함께 쓰는 폴더 읽고 쓰기는 느릴 수 있어(NAS·맞추는 중인 폴더) 화면 스레드 밖에서 한다
async fn off<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| e.to_string())?
}

/// 대화가 끝나거나 지워질 때: 그 폴더를 함께 쓰는 중이면 내 대화 목록을 새로 쓴다
pub fn on_done(app: &AppHandle, id: &str) {
    let core = app.state::<Core>().inner().clone();
    if let Ok(folder) = folder_of(&core, id) {
        republish(&core, folder);
    }
}

/// 그 폴더의 내 대화 목록을 다시 쓴다(뒤에서)
pub fn republish(core: &Core, folder: PathBuf) {
    let core = core.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _ = publish(&core, &folder);
    });
}

#[tauri::command]
pub async fn team_get(core: State<'_, Core>, id: String) -> Result<View, String> {
    let core = core.inner().clone();
    off(move || {
        let folder = folder_of(&core, &id)?;
        Ok(view(&core, &folder))
    })
    .await
}

/// 나누기 켜기(이름 바꾸기 포함): 내 이름을 정하고 이 폴더의 내 대화를 쓴다
#[tauri::command]
pub async fn team_join(core: State<'_, Core>, id: String, name: String) -> Result<View, String> {
    let core = core.inner().clone();
    off(move || {
        let folder = folder_of(&core, &id)?;
        let name = team::clean_name(&name);
        if name.is_empty() {
            return Err(calcifer_core::tr!("다른 사람에게 보일 이름을 적어 주세요.").into());
        }
        if !folder.is_dir() {
            return Err(calcifer_core::tr!("이 대화의 폴더를 찾지 못했어요.").into());
        }
        {
            let mut p = core.prefs.lock().unwrap();
            p.data.insert("team_name".into(), name.clone().into());
            team::me(&mut p);
            team::set_joined(&mut p, &folder, true);
        }
        if let Err(e) = publish(&core, &folder) {
            // 쓰지 못했으면 켠 것으로 두지 않는다
            team::set_joined(&mut core.prefs.lock().unwrap(), &folder, false);
            return Err(e);
        }
        Ok(view(&core, &folder))
    })
    .await
}

/// 나누기 끊기: 이 컴퓨터 설정에서 빼고 내 파일을 지워 다른 사람에게 더는 보이지 않게 한다
#[tauri::command]
pub async fn team_leave(core: State<'_, Core>, id: String) -> Result<View, String> {
    let core = core.inner().clone();
    off(move || {
        let folder = folder_of(&core, &id)?;
        let me = {
            let mut p = core.prefs.lock().unwrap();
            team::set_joined(&mut p, &folder, false);
            team::my_id(&p)
        };
        if let Some(me) = me {
            team::leave(&folder, &me);
        }
        Ok(view(&core, &folder))
    })
    .await
}
