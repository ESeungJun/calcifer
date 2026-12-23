//! 기능마다 미리 있어야 하는 프로그램을 앱 안에서 준비하는 명령(이슈 404). 일은 calcifer_core::prereq 가 한다.
//! GitHub 로그인 진행은 "gh-login" 이벤트로 알린다(코드·주소 → 끝).

use crate::commands::Core;
use calcifer_core::prereq::{self, GhEvent, Status};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::sync::mpsc;

/// 도는 GitHub 로그인(하나만). 취소 통로와 마지막으로 알린 코드(화면이 다시 생겨도 이어 보이게)
#[derive(Default)]
pub struct GhLogin(Mutex<Option<(mpsc::Sender<()>, Option<GhEvent>)>>);

/// 도는 Node.js 받기(하나만)의 취소 깃발. 설정과 입력창 띠 두 곳에서 눌러도 한 번만 받는다
#[derive(Default)]
pub struct NodeInstall(Mutex<Option<Arc<AtomicBool>>>);

/// 도는 gh 받기(하나만)의 취소 깃발(이슈 414)
#[derive(Default)]
pub struct GhInstall(Mutex<Option<Arc<AtomicBool>>>);

/// 작업이 어떻게 끝나든(패닉 포함) 자기 자리를 비운다
struct Release<F: FnMut()>(F);
impl<F: FnMut()> Drop for Release<F> {
    fn drop(&mut self) {
        (self.0)()
    }
}

#[tauri::command]
pub async fn prereq_status() -> Status {
    tauri::async_runtime::spawn_blocking(prereq::status)
        .await
        .unwrap_or(Status {
            node: None,
            node_major: 0,
            chrome: false,
            node_installable: false,
            git_installable: false,
            gh_installable: false,
        })
}

#[tauri::command]
pub fn git_install_start() -> Result<(), String> {
    prereq::start_git_install()
}

/// Node.js LTS 를 받아 확인하고 설치 창을 띄운다. 끝난 글을 돌려준다. 이미 받고 있으면 시작하지 않는다
#[tauri::command]
pub async fn node_install(
    app: AppHandle,
    core: State<'_, Core>,
    st: State<'_, NodeInstall>,
) -> Result<String, String> {
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let mut g = st.0.lock().map_err(|_| busy_text())?;
        if g.is_some() {
            return Err(calcifer_core::tr!(
                "이미 Node.js 를 받고 있어요. 끝날 때까지 기다려 주세요."
            )
            .into());
        }
        *g = Some(cancel.clone());
    }
    let mine = cancel.clone();
    let _release = Release(move || {
        if let Ok(mut g) = app.state::<NodeInstall>().0.lock()
            && g.as_ref().is_some_and(|c| Arc::ptr_eq(c, &mine))
        {
            *g = None;
        }
    });
    let base = core.base.clone();
    tauri::async_runtime::spawn_blocking(move || prereq::install_node(&base, &cancel))
        .await
        .map_err(|_| busy_text())?
}

/// 이 컴퓨터에서 앱이 gh 를 받아 둘 수 있는지(맥·윈도). 가벼운 물음이라 따로 둔다
#[tauri::command]
pub fn gh_installable() -> bool {
    prereq::gh_file("2.0.0").is_some()
}

/// gh 를 받아 확인하고 내 폴더에 둔다(이슈 414). 끝난 글을 돌려주고, 취소했으면 None. 이미 받고 있으면 시작하지 않는다
#[tauri::command]
pub async fn gh_install(
    app: AppHandle,
    st: State<'_, GhInstall>,
    core: State<'_, Core>,
) -> Result<Option<String>, String> {
    let base = core.base.clone();
    fetch_gh(app, st, move |cancel| prereq::install_gh(&base, cancel)).await
}

/// 앱이 받아 둔 gh 보다 새 버전이 있는지(이슈 417). 앱이 두지 않은 gh 면 null
#[tauri::command]
pub async fn gh_update_check(core: State<'_, Core>) -> Result<Option<prereq::GhUpdate>, String> {
    let base = core.base.clone();
    tauri::async_runtime::spawn_blocking(move || prereq::gh_update(&base))
        .await
        .map_err(|_| busy_text())?
}

/// 앱이 받아 둔 gh 를 새 버전으로 바꾼다. 취소·겹침은 `gh_install` 과 함께 본다
#[tauri::command]
pub async fn gh_update(
    app: AppHandle,
    st: State<'_, GhInstall>,
    core: State<'_, Core>,
) -> Result<Option<String>, String> {
    let base = core.base.clone();
    fetch_gh(app, st, move |cancel| prereq::update_gh(&base, cancel)).await
}

async fn fetch_gh(
    app: AppHandle,
    st: State<'_, GhInstall>,
    work: impl FnOnce(&AtomicBool) -> Result<String, String> + Send + 'static,
) -> Result<Option<String>, String> {
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let mut g = st.0.lock().map_err(|_| busy_text())?;
        if g.is_some() {
            return Err(
                calcifer_core::tr!("이미 gh 를 받고 있어요. 끝날 때까지 기다려 주세요.").into(),
            );
        }
        *g = Some(cancel.clone());
    }
    let mine = cancel.clone();
    let _release = Release(move || {
        if let Ok(mut g) = app.state::<GhInstall>().0.lock()
            && g.as_ref().is_some_and(|c| Arc::ptr_eq(c, &mine))
        {
            *g = None;
        }
    });
    let flag = cancel.clone();
    let r = tauri::async_runtime::spawn_blocking(move || work(&cancel))
        .await
        .map_err(|_| busy_text())?;
    match r {
        Err(_) if flag.load(Ordering::Relaxed) => Ok(None),
        other => other.map(Some),
    }
}

#[tauri::command]
pub fn gh_install_cancel(st: State<'_, GhInstall>) {
    if let Some(c) = st.0.lock().ok().and_then(|g| g.clone()) {
        c.store(true, Ordering::Relaxed);
    }
}

/// 지금 받는 중인 것. 화면이 새로 불러와져 진행을 잊었을 때 이어 보이게 한다(이슈 428)
#[derive(serde::Serialize)]
pub struct Running {
    gh: bool,
    node: bool,
}

#[tauri::command]
pub fn installs_running(gh: State<'_, GhInstall>, node: State<'_, NodeInstall>) -> Running {
    let on = |m: &Mutex<Option<Arc<AtomicBool>>>| m.lock().is_ok_and(|g| g.is_some());
    Running {
        gh: on(&gh.0),
        node: on(&node.0),
    }
}

fn busy_text() -> String {
    calcifer_core::tr!("설치를 시작하지 못했어요. 다시 눌러 주세요.").into()
}

#[tauri::command]
pub fn node_install_cancel(st: State<'_, NodeInstall>) {
    if let Some(c) = st.0.lock().ok().and_then(|g| g.clone()) {
        c.store(true, Ordering::Relaxed);
    }
}

/// 도는 로그인이 있으면 그 코드를 돌려준다(화면이 다시 생겼을 때)
#[tauri::command]
pub fn gh_login_state(st: State<'_, GhLogin>) -> Option<GhEvent> {
    st.0.lock()
        .ok()
        .and_then(|g| g.as_ref().and_then(|(_, e)| e.clone()))
}

/// 로그인을 시작한다. 이미 돌고 있으면 새로 띄우지 않고 그 코드(있으면)를 돌려준다
#[tauri::command]
pub fn gh_login_start(app: AppHandle, st: State<'_, GhLogin>) -> Option<GhEvent> {
    let (tx, rx) = mpsc::channel(1);
    {
        let Ok(mut g) = st.0.lock() else { return None };
        if let Some((_, last)) = g.as_ref() {
            return last.clone(); // 이미 도는 로그인의 코드를 함께 본다
        }
        *g = Some((tx.clone(), None));
    }
    tauri::async_runtime::spawn(async move {
        let a = app.clone();
        let r = app.clone();
        let _release = Release(move || {
            if let Ok(mut g) = r.state::<GhLogin>().0.lock()
                && g.as_ref().is_some_and(|(t, _)| t.same_channel(&tx))
            {
                *g = None;
            }
        });
        prereq::gh_login(rx, move |ev| {
            if let Ok(mut g) = a.state::<GhLogin>().0.lock() {
                match &ev {
                    GhEvent::Done { .. } => *g = None,
                    GhEvent::Code { .. } => {
                        if let Some((_, last)) = g.as_mut() {
                            *last = Some(ev.clone());
                        }
                    }
                }
            }
            let _ = a.emit("gh-login", ev);
        })
        .await;
    });
    None
}

#[tauri::command]
pub fn gh_login_cancel(st: State<'_, GhLogin>) {
    if let Some(tx) =
        st.0.lock()
            .ok()
            .and_then(|g| g.as_ref().map(|(t, _)| t.clone()))
    {
        let _ = tx.try_send(());
    }
}
