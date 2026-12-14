//! AI 프로그램 설치·로그인 명령(이슈 124). 엔진(moru-core::install)을 부르고, 로그인 진행은 "login" 이벤트로 알린다.

use crate::commands::Core;
use moru_core::engine::ServiceId;
use moru_core::install::{self, LoginCtl, LoginEvent};
use serde::Serialize;
use std::collections::HashMap;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, State};
use tokio::sync::mpsc;

/// 서비스마다 돌고 있는 로그인 하나
#[derive(Default)]
pub struct Logins(Mutex<HashMap<ServiceId, mpsc::Sender<LoginCtl>>>);

#[derive(Clone, Serialize)]
struct LoginMsg {
    service: ServiceId,
    #[serde(flatten)]
    event: LoginEvent,
}

#[tauri::command]
pub async fn install_service(core: State<'_, Core>, service: ServiceId) -> Result<String, String> {
    let base = core.base.clone();
    install::install(service, &base).await
}

#[tauri::command]
pub fn login_start(
    app: AppHandle,
    logins: State<'_, Logins>,
    service: ServiceId,
) -> Result<(), String> {
    let (tx, rx) = mpsc::channel(4);
    {
        let mut map = logins
            .0
            .lock()
            .map_err(|_| "로그인을 시작하지 못했어요.".to_string())?;
        if map.get(&service).is_some_and(|t| !t.is_closed()) {
            return Ok(()); // 이미 도는 중이면 그대로 둔다
        }
        map.insert(service, tx);
    }
    tauri::async_runtime::spawn(async move {
        let emit = app.clone();
        install::login(service, rx, move |event| {
            let _ = emit.emit("login", LoginMsg { service, event });
        })
        .await;
    });
    Ok(())
}

fn send(logins: &Logins, service: ServiceId, msg: LoginCtl) {
    let tx = logins.0.lock().ok().and_then(|m| m.get(&service).cloned());
    if let Some(tx) = tx {
        let _ = tx.try_send(msg);
    }
}

#[tauri::command]
pub fn login_code(logins: State<'_, Logins>, service: ServiceId, code: String) {
    send(&logins, service, LoginCtl::Code(code));
}

#[tauri::command]
pub fn login_cancel(logins: State<'_, Logins>, service: ServiceId) {
    send(&logins, service, LoginCtl::Cancel);
}
