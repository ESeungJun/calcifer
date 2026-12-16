//! 어디서나 부르는 단축키(이슈 160). 설정에서 켜면 다른 앱을 쓰다가도 ⌘⇧Space(윈도우·리눅스는 Ctrl+Shift+Space)로
//! Calcifer 를 앞으로 가져오고 입력창에 커서를 둔다. 다른 앱의 단축키를 가로채지 않게 기본은 끔.

use tauri::{AppHandle, Emitter};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

pub const KEY: &str = "CommandOrControl+Shift+Space";

/// 플러그인: 누르면 창을 앞으로 가져오고 화면에 입력창으로 가라고 알린다
pub fn plugin() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri_plugin_global_shortcut::Builder::new()
        .with_handler(|app, _shortcut, event| {
            if event.state() == ShortcutState::Pressed {
                crate::keep::show(app);
                let _ = app.emit("quick-input", ());
            }
        })
        .build()
}

/// 설정대로 단축키를 걸거나 푼다. 다른 앱이 이미 쓰면 걸지 못한 까닭을 돌려준다
pub fn apply(app: &AppHandle, on: bool) -> Result<(), String> {
    let g = app.global_shortcut();
    let held = g.is_registered(KEY);
    if on && !held {
        g.register(KEY).map_err(|_| {
            calcifer_core::tr!("다른 앱이 이미 이 단축키를 쓰고 있어 걸지 못했어요.").to_string()
        })?;
    } else if !on && held {
        let _ = g.unregister(KEY);
    }
    Ok(())
}

/// 켤 때 설정을 읽어 건다
pub fn start(app: &AppHandle, core: &crate::commands::Core) {
    let on = core
        .prefs
        .lock()
        .unwrap()
        .data
        .get("quick_key")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false);
    if on && let Err(e) = apply(app, true) {
        eprintln!("{e}");
    }
}
