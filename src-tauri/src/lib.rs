//! Tauri 앱 진입점. 화면이 부르는 명령과 창만 둔다. 일은 moru-core 가 한다(설계서 S1).

use tauri::Manager;

/// 앱 정보. 화면 왼쪽 아래 버전 표시와 기록 폴더 확인에 쓴다.
#[derive(serde::Serialize)]
struct AppInfo {
    version: &'static str,
    data_dir: Option<String>,
}

#[tauri::command]
fn app_info() -> AppInfo {
    AppInfo {
        version: env!("CARGO_PKG_VERSION"),
        data_dir: moru_core::paths::default_base()
            .map(|base| moru_core::paths::data_dir(&base).display().to_string()),
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // 두 번째로 켜면 있던 창을 앞으로(1.x 단일 실행 잠금). 플러그인 중 맨 먼저 둔다.
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![app_info])
        .run(tauri::generate_context!())
        .expect("Moru 창을 띄우지 못했어요");
}
