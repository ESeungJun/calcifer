//! AI 프로그램 설치·로그인 명령(이슈 124). 진행 상태는 서비스마다 여기 하나만 두고 "setup" 이벤트로 알린다.
//! 화면 부품이 탭 이동으로 다시 생겨도 setup_state 로 지금 상태를 읽어 이어 보인다(코드·사용자 리뷰).
//! 설치는 서비스마다 하나, 로그인은 (서비스, 계정)마다 하나다(#252).

use crate::commands::Core;
use calcifer_core::engine::ServiceId;
use calcifer_core::install::{self, LoginCtl, LoginEvent};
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
    /// 지금 단계에서 설치를 취소할 수 있는지. 설치 프로그램이 도는 동안은 거짓(이슈 246: 화면이 단계 글을 비교하지 않게)
    pub cancellable: bool,
    /// 끝난 뒤 문구
    pub message: String,
    pub failed: bool,
    pub cancelled: bool,
    /// '자세히'에 접어 둘 원문
    pub detail: Option<String>,
    /// 로그인 창 주소(다시 열기)
    pub url: Option<String>,
    pub need_code: bool,
    /// 넣은 코드가 맞지 않아 다시 물음
    pub code_wrong: bool,
    /// 이번 일이 시작된 시각(초). 오래 걸리면 화면이 안내를 더한다
    pub started: u64,
    /// 문구가 나온 일(install·login). 화면은 지금 준비 상태와 맞을 때만 문구를 보인다
    pub job: &'static str,
    /// 갱신 순번. 이벤트가 늦게 도착하면 화면이 오래된 것을 버린다
    pub seq: u64,
}

#[derive(Default)]
struct Entry {
    state: SetupState,
    login: Option<mpsc::Sender<LoginCtl>>,
    cancel: Option<Arc<AtomicBool>>,
}

/// 진행 상태 자리: 서비스와 계정(기본 계정은 None, #252)
#[derive(Clone, Debug, Hash, PartialEq, Eq)]
struct Slot {
    service: ServiceId,
    account: Option<String>,
}

impl Slot {
    fn new(service: ServiceId, account: Option<String>) -> Slot {
        Slot {
            service,
            account: account.filter(|a| !a.is_empty()),
        }
    }
}

#[derive(Default)]
pub struct Setups(Mutex<HashMap<Slot, Entry>>, std::sync::atomic::AtomicU64);

#[derive(Clone, Serialize)]
struct SetupMsg {
    service: ServiceId,
    account: Option<String>,
    state: SetupState,
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// 상태를 바꾸고 화면에 알린다.
fn update(app: &AppHandle, slot: &Slot, f: impl FnOnce(&mut Entry)) {
    let setups = app.state::<Setups>();
    let state = {
        let Ok(mut map) = setups.0.lock() else { return };
        let e = map.entry(slot.clone()).or_default();
        f(e);
        e.state.seq = setups.1.fetch_add(1, Ordering::Relaxed) + 1;
        e.state.clone()
    };
    let _ = app.emit(
        "setup",
        SetupMsg {
            service: slot.service,
            account: slot.account.clone(),
            state,
        },
    );
}

/// 새 일을 시작할 수 있으면 상태를 그 일로 바꾸고 true. 이미 다른 일이 돌고 있으면 false(같은 설치가 겹치지 않게).
fn begin(setups: &Setups, slot: &Slot, phase: Phase) -> bool {
    let Ok(mut map) = setups.0.lock() else {
        return false;
    };
    let e = map.entry(slot.clone()).or_default();
    if e.state.phase != Phase::Idle {
        return false;
    }
    e.state = SetupState {
        phase,
        started: now(),
        job: if phase == Phase::Installing {
            "install"
        } else {
            "login"
        },
        ..Default::default()
    };
    true
}

/// 작업이 끝 갱신 없이 빠져나가면(패닉) 상태를 되돌려 다시 누를 수 있게 한다(2회차 리뷰).
struct Guard {
    app: AppHandle,
    slot: Slot,
    job: &'static str,
    done: bool,
}

impl Drop for Guard {
    fn drop(&mut self) {
        if !self.done {
            let job = self.job;
            update(&self.app, &self.slot, |e| {
                e.login = None;
                e.cancel = None;
                e.state = SetupState {
                    job,
                    failed: true,
                    message: calcifer_core::tr!("예상하지 못한 문제로 멈췄어요. 다시 눌러 주세요.")
                        .into(),
                    ..Default::default()
                };
            });
        }
    }
}

#[tauri::command]
pub fn setup_state(
    setups: State<'_, Setups>,
    service: ServiceId,
    account: Option<String>,
) -> SetupState {
    let slot = Slot::new(service, account);
    setups
        .0
        .lock()
        .ok()
        .and_then(|m| m.get(&slot).map(|e| e.state.clone()))
        .unwrap_or_default()
}

#[tauri::command]
pub fn install_service(
    app: AppHandle,
    core: State<'_, Core>,
    setups: State<'_, Setups>,
    service: ServiceId,
) {
    let slot = Slot::new(service, None);
    if !begin(&setups, &slot, Phase::Installing) {
        return; // 이미 도는 중이면 그 결과를 함께 기다린다
    }
    let cancel = Arc::new(AtomicBool::new(false));
    update(&app, &slot, |e| {
        e.cancel = Some(cancel.clone());
        e.state.step = calcifer_core::tr!("준비하는 중이에요").into();
        e.state.cancellable = true;
    });
    let base = core.base.clone();
    tauri::async_runtime::spawn(async move {
        let mut guard = Guard {
            app: app.clone(),
            slot: slot.clone(),
            job: "install",
            done: false,
        };
        let a = app.clone();
        let step_slot = slot.clone();
        let step = move |s: String| {
            update(&a, &step_slot, |e| {
                e.state.cancellable = !install::is_installing(&s);
                e.state.step = s;
            })
        };
        let r = install::install(service, &base, cancel, step).await;
        guard.done = true;
        update(&app, &slot, |e| {
            e.cancel = None;
            e.state = SetupState {
                job: "install",
                ..Default::default()
            };
            match r {
                Ok(m) => e.state.message = m,
                Err(f) => {
                    e.state.failed = !f.cancelled;
                    e.state.cancelled = f.cancelled;
                    e.state.message = f.message;
                    e.state.detail = f.detail;
                }
            }
        });
    });
}

#[tauri::command]
pub fn install_cancel(setups: State<'_, Setups>, service: ServiceId) {
    if let Some(c) = setups.0.lock().ok().and_then(|m| {
        m.get(&Slot::new(service, None))
            .and_then(|e| e.cancel.clone())
    }) {
        c.store(true, Ordering::Relaxed);
    }
}

/// `account` 는 더한 계정 id(#252). 그 계정 폴더로 로그인한다
#[tauri::command]
pub fn login_start(
    app: AppHandle,
    core: State<'_, Core>,
    setups: State<'_, Setups>,
    service: ServiceId,
    account: Option<String>,
) {
    let slot = Slot::new(service, account);
    let dir = match calcifer_core::accounts::resolve(&core.base, service, slot.account.as_deref()) {
        Ok(d) => d,
        Err(message) => {
            // 자리 표에는 넣지 않고 알리기만 한다: 돌던 로그인 상태를 덮거나, 웹뷰가 준 아무 id 로 표가 커지지 않게
            let _ = app.emit(
                "setup",
                SetupMsg {
                    service: slot.service,
                    account: slot.account.clone(),
                    state: SetupState {
                        job: "login",
                        failed: true,
                        message,
                        seq: setups.1.fetch_add(1, Ordering::Relaxed) + 1,
                        ..Default::default()
                    },
                },
            );
            return;
        }
    };
    if !begin(&setups, &slot, Phase::Logging) {
        return; // 이미 도는 로그인이면 그 상태(주소·코드 칸)를 setup_state 로 이어 보인다
    }
    let (tx, rx) = mpsc::channel(4);
    update(&app, &slot, |e| e.login = Some(tx));
    tauri::async_runtime::spawn(async move {
        let mut guard = Guard {
            app: app.clone(),
            slot: slot.clone(),
            job: "login",
            done: false,
        };
        let a = app.clone();
        install::login(service, dir, rx, move |event| {
            update(&a, &slot, |e| match event {
                LoginEvent::Url { url } => e.state.url = Some(url),
                LoginEvent::NeedCode { again } => {
                    e.state.need_code = true;
                    e.state.code_wrong = again;
                }
                LoginEvent::CodeSent => {
                    e.state.need_code = false;
                    e.state.code_wrong = false;
                }
                LoginEvent::Done {
                    ok,
                    cancelled,
                    message,
                    detail,
                } => {
                    e.login = None;
                    e.state = SetupState {
                        job: "login",
                        message,
                        detail,
                        failed: !ok && !cancelled,
                        cancelled,
                        ..Default::default()
                    };
                }
            });
        })
        .await;
        guard.done = true;
    });
}

/// 그 (서비스, 계정) 자리에서 로그인이 도는 중인지(계정 지우기 전에 본다, #252)
pub fn busy(setups: &Setups, service: ServiceId, account: &str) -> bool {
    let slot = Slot::new(service, Some(account.to_string()));
    setups
        .0
        .lock()
        .ok()
        .and_then(|m| m.get(&slot).map(|e| e.state.phase != Phase::Idle))
        .unwrap_or(false)
}

fn send(setups: &Setups, slot: &Slot, msg: LoginCtl) {
    let tx = setups
        .0
        .lock()
        .ok()
        .and_then(|m| m.get(slot).and_then(|e| e.login.clone()));
    if let Some(tx) = tx {
        let _ = tx.try_send(msg);
    }
}

#[tauri::command]
pub fn login_code(
    setups: State<'_, Setups>,
    service: ServiceId,
    account: Option<String>,
    code: String,
) {
    send(&setups, &Slot::new(service, account), LoginCtl::Code(code)); // 코드 칸은 엔진이 실제로 넘긴 뒤(CodeSent) 닫힌다
}

#[tauri::command]
pub fn login_cancel(setups: State<'_, Setups>, service: ServiceId, account: Option<String>) {
    send(&setups, &Slot::new(service, account), LoginCtl::Cancel);
}
