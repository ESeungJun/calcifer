//! AI 프로그램 설치·로그인 명령(이슈 124). 진행 상태는 서비스마다 여기 하나만 두고 "setup" 이벤트로 알린다.
//! 화면 부품이 탭 이동으로 다시 생겨도 setup_state 로 지금 상태를 읽어 이어 보인다(코드·사용자 리뷰).

use crate::commands::Core;
use moru_core::engine::ServiceId;
use moru_core::install::{self, LoginCtl, LoginEvent};
use serde::Serialize;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::sync::mpsc;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    #[default]
    Idle,
    Installing,
    Logging,
}

/// 화면이 보는 서비스 하나의 설치·로그인 상태
#[derive(Clone, Debug, Default, Serialize)]
pub struct SetupState {
    pub phase: Phase,
    /// 지금 단계(받는 중 45% 등)
    pub step: String,
    /// 끝난 뒤 문구
    pub message: String,
    pub failed: bool,
    /// '자세히'에 접어 둘 원문
    pub detail: Option<String>,
    /// 로그인 창 주소(다시 열기)
    pub url: Option<String>,
    pub need_code: bool,
    /// 넣은 코드가 맞지 않아 다시 물음
    pub code_wrong: bool,
    /// 이번 일이 시작된 시각(초). 오래 걸리면 화면이 안내를 더한다
    pub started: u64,
}

#[derive(Default)]
struct Entry {
    state: SetupState,
    login: Option<mpsc::Sender<LoginCtl>>,
    cancel: Option<Arc<AtomicBool>>,
}

#[derive(Default)]
pub struct Setups(Mutex<HashMap<ServiceId, Entry>>);

#[derive(Clone, Serialize)]
struct SetupMsg {
    service: ServiceId,
    state: SetupState,
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// 상태를 바꾸고 화면에 알린다.
fn update(app: &AppHandle, service: ServiceId, f: impl FnOnce(&mut Entry)) {
    let setups = app.state::<Setups>();
    let state = {
        let Ok(mut map) = setups.0.lock() else { return };
        let e = map.entry(service).or_default();
        f(e);
        e.state.clone()
    };
    let _ = app.emit("setup", SetupMsg { service, state });
}

/// 새 일을 시작할 수 있으면 상태를 그 일로 바꾸고 true. 이미 다른 일이 돌고 있으면 false(같은 설치가 겹치지 않게).
fn begin(setups: &Setups, service: ServiceId, phase: Phase) -> bool {
    let Ok(mut map) = setups.0.lock() else {
        return false;
    };
    let e = map.entry(service).or_default();
    if e.state.phase != Phase::Idle {
        return false;
    }
    e.state = SetupState {
        phase,
        started: now(),
        ..Default::default()
    };
    true
}

#[tauri::command]
pub fn setup_state(setups: State<'_, Setups>, service: ServiceId) -> SetupState {
    setups
        .0
        .lock()
        .ok()
        .and_then(|m| m.get(&service).map(|e| e.state.clone()))
        .unwrap_or_default()
}

#[tauri::command]
pub fn install_service(
    app: AppHandle,
    core: State<'_, Core>,
    setups: State<'_, Setups>,
    service: ServiceId,
) {
    if !begin(&setups, service, Phase::Installing) {
        return; // 이미 도는 중이면 그 결과를 함께 기다린다
    }
    let cancel = Arc::new(AtomicBool::new(false));
    update(&app, service, |e| {
        e.cancel = Some(cancel.clone());
        e.state.step = "준비하는 중이에요".into();
    });
    let base = core.base.clone();
    tauri::async_runtime::spawn(async move {
        let a = app.clone();
        let step = move |s: String| update(&a, service, |e| e.state.step = s);
        let r = install::install(service, &base, cancel, step).await;
        update(&app, service, |e| {
            e.cancel = None;
            e.state = SetupState::default();
            match r {
                Ok(m) => e.state.message = m,
                Err(f) => {
                    e.state.failed = !f.cancelled;
                    e.state.message = f.message;
                    e.state.detail = f.detail;
                }
            }
        });
    });
}

#[tauri::command]
pub fn install_cancel(setups: State<'_, Setups>, service: ServiceId) {
    if let Some(c) = setups
        .0
        .lock()
        .ok()
        .and_then(|m| m.get(&service).and_then(|e| e.cancel.clone()))
    {
        c.store(true, Ordering::Relaxed);
    }
}

#[tauri::command]
pub fn login_start(app: AppHandle, setups: State<'_, Setups>, service: ServiceId) {
    if !begin(&setups, service, Phase::Logging) {
        return; // 이미 도는 로그인이면 그 상태(주소·코드 칸)를 setup_state 로 이어 보인다
    }
    let (tx, rx) = mpsc::channel(4);
    update(&app, service, |e| e.login = Some(tx));
    tauri::async_runtime::spawn(async move {
        let a = app.clone();
        install::login(service, rx, move |event| {
            update(&a, service, |e| match event {
                LoginEvent::Url { url } => e.state.url = Some(url),
                LoginEvent::NeedCode { again } => {
                    e.state.need_code = true;
                    e.state.code_wrong = again;
                }
                LoginEvent::Done {
                    ok,
                    cancelled,
                    message,
                    detail,
                } => {
                    e.login = None;
                    e.state = SetupState {
                        message,
                        detail,
                        failed: !ok && !cancelled,
                        ..Default::default()
                    };
                }
            });
        })
        .await;
    });
}

fn send(setups: &Setups, service: ServiceId, msg: LoginCtl) {
    let tx = setups
        .0
        .lock()
        .ok()
        .and_then(|m| m.get(&service).and_then(|e| e.login.clone()));
    if let Some(tx) = tx {
        let _ = tx.try_send(msg);
    }
}

#[tauri::command]
pub fn login_code(app: AppHandle, setups: State<'_, Setups>, service: ServiceId, code: String) {
    send(&setups, service, LoginCtl::Code(code));
    update(&app, service, |e| {
        e.state.need_code = false;
        e.state.code_wrong = false;
    });
}

#[tauri::command]
pub fn login_cancel(setups: State<'_, Setups>, service: ServiceId) {
    send(&setups, service, LoginCtl::Cancel);
}
