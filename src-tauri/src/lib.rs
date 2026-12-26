//! Tauri 앱 진입점. 화면이 부르는 명령과 창만 둔다. 일은 calcifer-core 가 한다(설계서 S1).

mod cloud;
mod commands;
mod deeplink;
mod extras;
mod handoff;
mod hotkey;
mod importer;
mod keep;
mod lan;
mod messenger;
mod notify;
mod pdf;
mod phone;
mod prereq;
mod preview;
mod progress;
mod routes;
mod runs;
/// 화면 밖 캡처용 장면 자료(examples/scene_dump.rs 가 씀)
pub mod scene;
mod schedules;
mod settings;
mod setup;
mod team;
mod teampack;
mod updater;
mod workspaces;

use std::sync::Arc;
use std::sync::Mutex;
use tauri::webview::NewWindowResponse;
use tauri::{Manager, RunEvent, Url, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_opener::OpenerExt;

/// 앱 정보. 화면 왼쪽 아래 버전 표시와 기록 폴더 확인에 쓴다. 파일을 바꾸지 않는다.
#[derive(serde::Serialize)]
struct AppInfo {
    version: String,
    data_dir: Option<String>,
    /// 문제 알리기 글에 붙인다(이슈 160)
    os: &'static str,
    arch: &'static str,
    /// 예기치 않게 꺼진 최근 기록(이슈 459)
    crashes: Vec<calcifer_core::crash::Crash>,
}

/// 기록 잠금. 앱이 끝날 때(RunEvent::Exit) 일을 멈춘 뒤 놓는다. 앱은 끝날 때 관리 상태를
/// 놓지 않아 Drop 에 기대지 않는다(보안 리뷰 #155).
struct LockGuard(Mutex<Option<calcifer_core::store::Lock>>);

/// 앱이 끝날 때 정리: 일하던 AI 프로그램을 멈추고, 실행 칸의 개발 서버를 끄고(이슈 151), 기록 잠금을 놓는다.
/// 끝나는 길이 둘이라 한곳에 둔다: 보통 종료(RunEvent::Exit)와, Windows 업데이트 설치본이 앱을 곧바로
/// 끝낼 때(updater 의 on_before_exit, 이슈 251 코드 리뷰). 두 번 불려도 된다.
pub(crate) fn shutdown(app: &tauri::AppHandle) {
    keep::on_exit(app);
    if let Some(runs) = app.try_state::<runs::Runs>() {
        runs.runner.stop_all();
    }
    if let Some(guard) = app.try_state::<LockGuard>() {
        drop(guard.0.lock().unwrap().take());
    }
}

/// 버전은 앱 묶음과 같은 값(tauri.conf.json → package.json 한 곳)을 쓴다.
#[tauri::command]
fn app_info(app: tauri::AppHandle) -> AppInfo {
    let data =
        calcifer_core::paths::default_base().map(|base| calcifer_core::paths::current(&base));
    AppInfo {
        version: app.package_info().version.to_string(),
        crashes: data
            .as_deref()
            .map(|d| calcifer_core::crash::recent(d, 5))
            .unwrap_or_default(),
        data_dir: data.map(|d| d.display().to_string()),
        os: std::env::consts::OS,
        arch: std::env::consts::ARCH,
    }
}

/// 창 안에서 열어도 되는 주소인지. 앱 자체 화면만 허용한다(보안 리뷰 #102).
/// AI 답의 링크를 눌러 Calcifer 창이 바깥 사이트(로그인 흉내 등)로 바뀌지 않게 한다.
pub(crate) fn is_app_url(url: &Url, dev: bool) -> bool {
    match (url.scheme(), url.host_str()) {
        ("tauri", Some("localhost")) => true, // macOS·Linux 출시본
        ("http" | "https", Some("tauri.localhost")) => true, // Windows 출시본
        ("http", Some("localhost" | "127.0.0.1")) => dev && url.port() == Some(1420), // pnpm tauri dev
        _ => false,
    }
}

/// 창 밖 주소는 https·http 만 기본 브라우저로 연다(설계서: 링크는 http·https 만).
/// 확인용(개발 버전만): `CALCIFER_OFFSCREEN=1` 이면 창을 화면 밖에 포커스 없이 띄운다.
/// 사용자 화면·마우스를 쓰지 않고 접근성 동작과 창 캡처로만 확인하려고 둔다(docs/도구.md).
pub(crate) fn offscreen() -> bool {
    cfg!(debug_assertions) && std::env::var_os("CALCIFER_OFFSCREEN").is_some()
}

/// [`offscreen`] 이면 창을 화면 밖 자리에, 포커스 없이 만든다.
pub(crate) fn place<'a, R: tauri::Runtime, M: Manager<R>>(
    b: WebviewWindowBuilder<'a, R, M>,
) -> WebviewWindowBuilder<'a, R, M> {
    if offscreen() {
        b.position(-20000.0, -20000.0).focused(false)
    } else {
        b
    }
}

/// [`offscreen`] 이면 뜬 창을 다시 화면 밖으로 민다. macOS 는 처음 띄울 때 창 끝을 화면에 걸쳐 두기 때문이다.
pub(crate) fn push_away<R: tauri::Runtime>(w: &tauri::WebviewWindow<R>) {
    if offscreen() {
        let _ = w.set_position(tauri::LogicalPosition::new(-20000.0, -20000.0));
    }
}

fn open_outside<R: tauri::Runtime>(app: &tauri::AppHandle<R>, url: &Url) {
    if matches!(url.scheme(), "https" | "http") {
        let _ = app.opener().open_url(url.as_str(), None::<&str>);
    }
}

/// 개발 버전은 앱 묶음이 아니라 Dock 에 기본 그림이 보인다. 켤 때 Calcifer 로고를 넣는다.
#[cfg(all(target_os = "macos", debug_assertions))]
fn dev_dock_icon() {
    use objc2::{AllocAnyThread, MainThreadMarker};
    use objc2_app_kit::{NSApplication, NSImage};
    use objc2_foundation::NSData;
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let data = NSData::with_bytes(include_bytes!("../icons/icon.png"));
    let Some(image) = NSImage::initWithData(NSImage::alloc(), &data) else {
        return;
    };
    // 안전: 메인 스레드(setup)에서 부르고, 이미지는 None 이 아니다
    unsafe { NSApplication::sharedApplication(mtm).setApplicationIconImage(Some(&image)) };
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // 두 번째로 켜면 있던 창을 앞으로. 플러그인 중 맨 먼저 둔다.
        // argv·cwd 는 다른 프로그램이 보낼 수 있으니 믿지 않는다(쓰게 되면 검증 먼저, 보안 리뷰 #102).
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            keep::show(app);
        }))
        // calcifer:// 링크(이슈 160). 윈도우·리눅스는 위 single-instance 가 두 번째 실행의 링크를 넘겨준다
        .plugin(tauri_plugin_deep_link::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(updater::plugin())
        .plugin(hotkey::plugin())
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::Focused(on) = event {
                if *on {
                    notify::on_focus(window.app_handle());
                }
                // 다른 앱을 보는 동안 끝난 답은 열어 둔 대화여도 '새 답'으로 남긴다(이슈 303)
                if window.label() == "main"
                    && let Some(core) = window.app_handle().try_state::<commands::Core>()
                {
                    core.set_watching(*on);
                }
            }
        })
        .setup(|app| {
            app.manage(notify::Notified::default());
            #[cfg(all(target_os = "macos", debug_assertions))]
            dev_dock_icon();
            // 예전 기록 폴더(Moru·MoruStudio) 옮기기는 켤 때 한 번만 한다(#179).
            let base = calcifer_core::paths::default_base().ok_or(calcifer_core::tr!("홈 폴더를 찾지 못했어요"))?;
            calcifer_core::paths::migrate(&base);
            let data = calcifer_core::paths::current(&base);
            std::fs::create_dir_all(&data)?;
            calcifer_core::crash::install(data.clone(), app.package_info().version.to_string());
            // 엔진 글 언어도 화면 설정을 따른다(이슈 246). 잠금 안내·기억 열기 안내보다 먼저 정한다.
            // Prefs::open 안이 아니라 여기서 정해 시험끼리 전역 값을 다투지 않게
            let lang = calcifer_core::store::Prefs::open(data.join("ui.json")).data.get("lang").and_then(|v| v.as_str()).unwrap_or("ko").to_string();
            calcifer_core::i18n::set(&lang);
            // 1.x 와 같은 잠금 파일. 1.x(또는 다른 Calcifer)가 기록을 쓰고 있으면 알리고 끝낸다
            match calcifer_core::store::Lock::acquire(&data.join("sessions.json")) {
                Ok(lock) => {
                    app.manage(LockGuard(Mutex::new(Some(lock))));
                }
                Err(calcifer_core::store::LockError::Held(_)) => {
                    use tauri_plugin_dialog::DialogExt;
                    app.dialog()
                        .message(calcifer_core::tr!("다른 Calcifer(또는 예전 Moru)가 대화 기록을 쓰고 있어요. 그 앱을 닫은 뒤 다시 켜 주세요."))
                        .title(calcifer_core::tr!("Calcifer 를 켤 수 없어요"))
                        .blocking_show();
                    std::process::exit(0);
                }
                Err(calcifer_core::store::LockError::Io(e)) => return Err(e.into()),
            }
            // 지난번에 갑자기 꺼지며 남은 임시 파일(이슈 303)
            calcifer_core::store::sweep_temps(&data);
            let book = calcifer_core::memory::Book::open(data.join(calcifer_core::memory::FILE));
            let book: extras::Memory = Arc::new(std::sync::Mutex::new(book));
            app.manage(book.clone());
            app.manage(runs::Runs::open(&data));
            // 예전 키 넣기(이슈 158·253)는 없앴다: 넣어 둔 키는 쓰지 않고 파일도 지운다(이슈 324)
            app.manage(settings::KeysRetired(calcifer_core::apikeys::retire(&data).into()));
            let mut calcifer = calcifer_core::run::Calcifer::new(
                data,
                Box::new(commands::AppSink(app.handle().clone())),
                tauri::async_runtime::handle().inner().clone(),
            );
            calcifer.take_notes = extras::take_notes;
            calcifer.memory = Some(book);
            let core = Arc::new(calcifer);
            core.prune();
            let old = core.clone();
            std::thread::spawn(move || {
                messenger::pin(&old);
                old.pin_all();
            });
            // 기록·설정을 읽지 못했으면 알린다(이슈 303). 창이 뜨는 것은 막지 않는다
            let notice = core.store.lock().unwrap().notice.clone();
            if !notice.is_empty() {
                use tauri_plugin_dialog::DialogExt;
                app.dialog().message(notice).title("Calcifer").show(|_| {});
            }
            let phone = calcifer_core::approve::Approve::new(core.base.clone());
            app.manage(core);
            keep::setup(app.handle());
            app.manage(setup::Setups::default());
            app.manage(prereq::GhLogin::default());
            app.manage(prereq::NodeInstall::default());
            app.manage(prereq::GhInstall::default());
            app.manage(calcifer_core::lan::Lan::default());
            app.manage(phone);
            app.manage(teampack::Opened::default());
            app.manage(calcifer_core::preview::Previews::default());
            app.manage(preview::Owner::default());
            schedules::start(app.handle().clone());
            messenger::start(app.handle().clone());
            app.manage(settings::LoginStop::default());
            workspaces::prune(&app.state::<commands::Core>());
            app.manage(deeplink::Pending::default());
            {
                use tauri_plugin_deep_link::DeepLinkExt;
                let urls = |u: Vec<tauri::Url>| u.iter().map(|x| x.to_string()).collect::<Vec<_>>();
                if let Ok(Some(start)) = app.deep_link().get_current() {
                    deeplink::handle(app.handle(), &urls(start));
                }
                let h = app.handle().clone();
                app.deep_link().on_open_url(move |e| deeplink::handle(&h, &urls(e.urls())));
            }
            hotkey::start(app.handle(), &app.state::<commands::Core>());
            // Tauri 가 개발 주소를 앱 안 주소로 보는 기준(cfg(dev))과 맞춘다(보안 리뷰)
            let dev = tauri::is_dev();
            let nav = app.handle().clone();
            let popup = app.handle().clone();
            place(WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into())))
                .title("Calcifer")
                .inner_size(1280.0, 800.0)
                .min_inner_size(890.0, 600.0)
                .on_navigation(move |url| {
                    let ok = is_app_url(url, dev);
                    if !ok {
                        open_outside(&nav, url);
                    }
                    ok
                })
                .on_new_window(move |url, _features| {
                    open_outside(&popup, &url);
                    NewWindowResponse::Deny
                })
                .build()
                .map(|w| push_away(&w))?;
            Ok(())
        })
        // 창을 닫아도 일하는 동안은 메뉴 막대에 남는다(#155)
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event
                && window.label() == "main"
            {
                keep::on_close(window.app_handle(), api);
            }
            // 메인 창이 정말 닫히면 미리보기 창도 닫는다. 남아 있으면 앱이 꺼지지 않고 메인 창을 다시 띄울 길도 없다(코드 리뷰)
            if window.label() == "main"
                && matches!(event, WindowEvent::Destroyed)
                && let Some(p) = window.app_handle().get_webview_window(preview::LABEL)
            {
                let _ = p.destroy();
            }
            // 메인을 숨긴 채 미리보기만 보다가 닫으면, 일이 없을 때 저절로 끝낼지 다시 본다
            if window.label() == preview::LABEL && matches!(event, WindowEvent::Destroyed) {
                keep::recheck(window.app_handle());
            }
        })
        .invoke_handler(tauri::generate_handler![
            app_info,
            commands::list,
            commands::live_now,
            commands::desktop_installed,
            commands::desktop_migrate,
            commands::desktop_supported,
            notify::notify_test,
            commands::conversation,
            commands::set_open,
            commands::pick_folder,
            commands::check_folder,
            commands::make_folder,
            commands::create,
            commands::dictate,
            commands::rename,
            commands::remove,
            commands::save_draft,
            commands::send,
            commands::stop,
            commands::switch_version,
            commands::search,
            commands::confirm,
            handoff::handoff,
            handoff::handoff_targets,
            handoff::chat_ai_clear,
            commands::revert_preview,
            commands::change_diff,
            commands::queue_remove,
            commands::queue_resume,
            commands::queue_take,
            commands::queue_now,
            commands::revert_to_preview,
            commands::revert_to,
            commands::revert,
            commands::readiness,
            commands::whoami,
            setup::setup_state,
            setup::install_service,
            setup::install_cancel,
            setup::login_start,
            setup::login_code,
            setup::login_cancel,
            prereq::prereq_status,
            prereq::git_install_start,
            prereq::node_install,
            prereq::node_install_cancel,
            prereq::gh_install,
            prereq::gh_update,
            prereq::gh_update_check,
            prereq::gh_installable,
            prereq::gh_install_cancel,
            prereq::installs_running,
            prereq::gh_login_state,
            prereq::gh_login_start,
            prereq::gh_login_cancel,
            commands::models,
            commands::services,
            commands::efforts,
            commands::prefs,
            commands::policy_get,
            commands::set_pref,
            commands::tree,
            commands::git_summary,
            commands::git_commit_files,
            commands::git_prs,
            progress::progress_get,
            progress::progress_add,
            progress::progress_move,
            progress::progress_remove,
            progress::progress_clear_done,
            progress::git_issues,
            commands::git_start,
            commands::git_record,
            commands::git_restore_preview,
            commands::git_restore,
            commands::git_branch,
            commands::git_sync,
            commands::git_pr_create,
            commands::git_pr_checks,
            commands::git_pr_merge,
            commands::image,
            commands::open_file,
            commands::file_peek,
            commands::reveal,
            commands::open_url,
            commands::export,
            commands::pick_files,
            commands::set_attaching,
            settings::memory_get,
            settings::memory_add,
            settings::memory_edit,
            settings::memory_remove,
            settings::memory_clear,
            settings::memory_turn,
            settings::usage_get,
            settings::usage_refresh,
            settings::links_get,
            settings::link_add,
            teampack::pack_choices,
            teampack::pack_make,
            teampack::pack_open,
            teampack::pack_apply,
            settings::accounts_get,
            settings::account_add,
            settings::account_rename,
            settings::account_remove,
            settings::keys_retired,
            settings::link_mode,
            schedules::schedule_list,
            schedules::schedule_save,
            schedules::schedule_remove,
            workspaces::workspace_start,
            workspaces::workspace_plan,
            workspaces::workspace_apply,
            workspaces::workspace_discard,
            workspaces::workspace_split,
            workspaces::split_list,
            routes::folders_get,
            routes::folders_add,
            routes::folders_remove,
            routes::route_send,
            routes::route_list,
            cloud::cloud_state,
            cloud::cloud_send,
            cloud::cloud_branches,
            cloud::cloud_take,
            lan::lan_preview,
            lan::lan_get,
            lan::lan_start,
            lan::lan_stop,
            lan::remote_get,
            lan::remote_start,
            lan::remote_stop,
            lan::remote_code,
            lan::remote_forget,
            deeplink::link_pending,
            importer::import_list,
            importer::import_chat,
            importer::desktop_sync,
            settings::link_import,
            settings::link_remove,
            settings::link_enable,
            settings::link_fill,
            settings::link_helper_start,
            settings::link_fill_check,
            settings::link_probe,
            settings::link_login,
            settings::link_login_cancel,
            settings::ext_list,
            settings::ext_toggle,
            settings::ext_trash,
            settings::ext_checkup,
            settings::ext_advise,
            settings::shop_list,
            settings::shop_install,
            settings::share_list,
            settings::folder_guide_get,
            settings::folder_guide_set,
            settings::folder_guide_preview,
            settings::share_zip,
            settings::update_check,
            updater::update_can_install,
            updater::update_install,
            updater::update_prepare,
            updater::update_ready_version,
            updater::update_discard,
            preview::page_preview,
            runs::run_panel,
            runs::run_save,
            runs::run_start,
            runs::run_stop,
            messenger::messenger_get,
            messenger::messenger_connect,
            messenger::messenger_code,
            messenger::messenger_folder,
            messenger::messenger_alert,
            messenger::messenger_disconnect,
            team::team_get,
            team::team_join,
            team::team_leave,
            phone::phone_list,
            phone::phone_shot,
        ])
        .build(tauri::generate_context!())
        .expect("Calcifer 창을 띄우지 못했어요")  // i18n-ok: 패닉 글
        .run(|app, event| match event {
            // 창을 숨긴 채 Dock 아이콘을 누르면 다시 연다
            #[cfg(target_os = "macos")]
            RunEvent::Reopen { .. } => keep::show(app),
            // 정말 끝날 때: 일하던 AI 프로그램을 멈춘 뒤 기록 잠금을 놓는다
            RunEvent::Exit => shutdown(app),
            _ => {}
        });
}

#[cfg(test)]
mod tests {
    use super::is_app_url;
    use tauri::Url;

    fn u(s: &str) -> Url {
        Url::parse(s).unwrap()
    }

    #[test]
    fn app_pages_stay_in_window() {
        assert!(is_app_url(&u("tauri://localhost/index.html"), false));
        assert!(is_app_url(&u("http://tauri.localhost/"), false));
        assert!(is_app_url(&u("http://localhost:1420/"), true));
    }

    #[test]
    fn outside_pages_leave_window() {
        assert!(!is_app_url(&u("https://evil.example/login"), false));
        assert!(!is_app_url(&u("https://evil.example/login"), true));
        assert!(!is_app_url(&u("http://localhost:1420/"), false)); // 출시본에서 개발 서버 금지
        assert!(!is_app_url(&u("http://localhost:8080/"), true));
        assert!(!is_app_url(&u("file:///etc/passwd"), true));
        assert!(!is_app_url(
            &u("http://tauri.localhost.evil.example/"),
            false
        ));
    }
}
