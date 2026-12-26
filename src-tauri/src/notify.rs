//! 컴퓨터 알림과 Dock 숫자(#122). 무엇을 띄울지는 `calcifer_core::notice` 가 정하고 여기서는 띄우기만 한다.

use crate::commands::Core;
use calcifer_core::notice::{self, NoticePrefs};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

/// 마지막으로 알린 대화. 데스크톱 알림은 누르면 앱을 앞으로 가져올 뿐 어느 알림인지 알려 주지 않아서,
/// 알린 뒤 창이 앞으로 오면 이 대화를 연다. 오래된 것(30분)은 버린다.
#[derive(Default)]
pub struct Notified(Mutex<Option<(String, Instant)>>);

const FRESH: Duration = Duration::from_secs(30 * 60);

fn window_focused(app: &AppHandle) -> bool {
    app.get_webview_window("main")
        .and_then(|w| w.is_focused().ok())
        .unwrap_or(false)
}

/// 설정 › 일반의 알림 스위치. 저장한 적 없으면 켜짐.
fn prefs(core: &Core) -> NoticePrefs {
    let p = core.prefs.lock().unwrap();
    let on = |k: &str| p.data.get(k).and_then(|v| v.as_bool()).unwrap_or(true);
    NoticePrefs {
        done: on("notify_done"),
        ask: on("notify_ask"),
        name: on("notify_name"),
    }
}

fn show(app: &AppHandle, title: &str, body: &str) -> bool {
    app.notification()
        .builder()
        .title(title)
        .body(body)
        .show()
        .is_ok()
}

/// 엔진이 알린 끝남("done")·확인 필요("ask")·자동으로 넘김("handed", 이슈 481). `replied` 는 그 답을 이미 텔레그램으로 보냈는지
pub fn on_event(app: &AppHandle, id: &str, kind: &str, replied: bool) {
    let Some(core) = app.try_state::<Core>() else {
        return;
    };
    let to = core.auto_outcome(id);
    let to = to.as_deref();
    let (title, status, secret) = {
        let st = core.store.lock().unwrap();
        let Some(s) = st.get(id) else {
            return;
        };
        (s.title.clone(), core.status_of(s), s.secret())
    };
    let (focused, prefs) = (window_focused(app), prefs(&core));
    // 텔레그램 알림(이슈 399)은 컴퓨터 알림 스위치와 따로 켜고 끈다. 창을 앞에 둔 채 자리를 비웠을 수 있어 창과 상관없이 보낸다.
    // 기록에 남기지 않는 대화는 밖으로 보내지 않는다
    if !replied && !secret {
        let all = NoticePrefs {
            done: true,
            ask: true,
            ..prefs
        };
        if let Some(mut n) = notice::notice(kind, &title, status.clone(), false, all, to) {
            // 텔레그램에 답장하면 새 일이 되므로 답할 곳을 적는다
            if kind == "ask" {
                n.body = format!("{} {}", n.body, crate::lan::where_to_answer(app));
            }
            crate::messenger::alert(app, &n);
        }
    }
    let Some(n) = notice::notice(kind, &title, status, focused, prefs, to) else {
        return;
    };
    if show(app, &n.title, &n.body)
        && let Some(last) = app.try_state::<Notified>()
    {
        *last.0.lock().unwrap() = Some((id.to_string(), Instant::now()));
    }
}

/// Dock 숫자를 지금 상태로(확인 대기·새 답·실패 대화 수). Windows 는 지원하지 않아 조용히 넘어간다.
pub fn refresh_badge(app: &AppHandle) {
    let Some(core) = app.try_state::<Core>() else {
        return;
    };
    let n = {
        let st = core.store.lock().unwrap();
        notice::badge(st.sessions.iter().map(|s| core.status_of(s)))
    };
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.set_badge_count((n > 0).then_some(n));
    }
}

/// 창이 앞으로 왔을 때: 알림을 보고 돌아온 것이면 그 대화를 연다.
pub fn on_focus(app: &AppHandle) {
    let Some(last) = app.try_state::<Notified>() else {
        return;
    };
    let taken = last.0.lock().unwrap().take();
    if let Some((id, at)) = taken
        && at.elapsed() < FRESH
    {
        let _ = app.emit("open-chat", id);
    }
}

/// 설정의 "시험 알림 보내기".
#[tauri::command]
pub fn notify_test(app: AppHandle) -> Result<(), String> {
    if show(
        &app,
        "Calcifer",
        calcifer_core::tr!("알림이 이렇게 와요. 답이 끝나거나 확인이 필요할 때 보여 드려요."),
    ) {
        Ok(())
    } else {
        Err(
            calcifer_core::tr!("알림을 보내지 못했어요. 시스템 설정 › 알림에서 Calcifer 가 허용돼 있는지 확인해 주세요.")
                .into(),
        )
    }
}
