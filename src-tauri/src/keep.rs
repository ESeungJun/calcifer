//! 창을 닫아도 계속 일하기, 일하는 동안 잠들지 않기, 일하는 중에 끝낼 때 묻기(#155).
//! 엔진은 일하는 대화 수(`Calcifer::running`)만 알려 주고, 창·메뉴 막대 아이콘·잠자기는 여기서 맡는다.
//! 창과 메뉴 막대, 잠자기 막기(윈도는 스레드에 묶임)는 모두 메인 스레드에서 바꾼다.
//! 밖에서 부르는 함수(show·refresh)는 메인 스레드로 넘기기만 하고 기다리지 않는다. 메인 스레드를
//! 기다리며 잠금을 쥐는 일이 없게, 메뉴 막대 아이콘은 잠금에 담지 않고 id 로 찾는다(코드 리뷰 #155).

use crate::commands::Core;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{TrayIcon, TrayIconBuilder};

/// 메뉴 막대 아이콘 id
const TRAY: &str = "calcifer";
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};

/// 창 닫기를 눌렀을 때 할 일(설정 `close_mode`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CloseMode {
    /// 일하는 대화가 있을 때만 메뉴 막대에 남는다(기본값, 2026-12-14 사용자)
    Auto,
    /// 늘 메뉴 막대에 남는다
    Tray,
    /// 바로 끝낸다(일하는 대화가 있으면 묻는다)
    Quit,
}

impl CloseMode {
    pub fn parse(v: Option<&str>) -> CloseMode {
        match v {
            Some("tray") => CloseMode::Tray,
            Some("quit") => CloseMode::Quit,
            _ => CloseMode::Auto,
        }
    }
}

/// 창 닫기를 눌렀을 때 숨길지(끝내지 않을지).
pub fn hide_on_close(mode: CloseMode, running: usize) -> bool {
    match mode {
        CloseMode::Tray => true,
        CloseMode::Auto => running > 0,
        CloseMode::Quit => false,
    }
}

/// 창을 숨긴 채로 일이 다 끝났을 때 Calcifer 도 끝낼지.
pub fn quit_when_idle(mode: CloseMode, hidden: bool, running: usize) -> bool {
    mode == CloseMode::Auto && hidden && running == 0
}

/// 메뉴 막대 아이콘 메뉴의 첫 줄. waiting 은 그중 변경 확인을 기다리는 수.
pub fn status_text(running: usize, waiting: usize) -> String {
    match (running, waiting) {
        (0, _) => calcifer_core::tr!("일하는 대화가 없어요").into(),
        (n, w) if w >= n => calcifer_core::tr!("{n}개 대화가 확인을 기다려요", n),
        (n, 0) => calcifer_core::tr!("{n}개 대화가 일하는 중이에요", n),
        (n, w) => calcifer_core::tr!("{n}개 대화가 일하는 중이에요(확인 기다림 {w}개)", n, w),
    }
}

/// 앱 상태를 맞출 때 보는 것: (일하는 수, 확인 기다리는 수, 창 숨김, 닫기 방식).
type Seen = (usize, usize, bool, CloseMode);

/// 지난번과 같아 맞출 일이 없는지. 잠자기 막기도 이미 원하는 대로(일하는 대화가 확인 기다림보다 많고
/// 설정이 켜져 있을 때만 잡음)여야 한다.
pub fn nothing_to_do(last: Option<Seen>, now: Seen, awake_held: bool, awake_on: bool) -> bool {
    let (n, w, _, _) = now;
    last == Some(now) && awake_held == (n > w && awake_on)
}

/// 끝내기 전에 물을 말.
pub fn quit_question(running: usize) -> String {
    calcifer_core::tr!(
        "{n}개 대화가 아직 일하는 중이에요. 끝내면 하던 일이 멈춰요.",
        n = running
    )
}

/// 아이콘이 있는 곳 이름.
fn place() -> &'static str {
    if cfg!(target_os = "macos") {
        calcifer_core::tr!("메뉴 막대")
    } else {
        calcifer_core::tr!("작업 표시줄 오른쪽 아래")
    }
}

/// 숨긴 뒤 일이 끝나면 Calcifer 를 끝내기 전에 기다리는 시간. 끝났다는 알림(#122)이 나갈 틈이다.
const IDLE_QUIT_DELAY: Duration = Duration::from_secs(3);

/// 지금 언어의 메뉴 글을 만드는 함수
type Label = fn() -> &'static str;

#[derive(Default)]
pub struct Keeper {
    /// 아이콘 메뉴 첫 줄(한 번 만들고 바뀌지 않는 손잡이)
    status: OnceLock<MenuItem<tauri::Wry>>,
    /// 글이 언어를 따라 바뀌는 메뉴 항목과 그 글을 만드는 함수(이슈 246: 언어를 바꾸면 다시 씀)
    labels: Mutex<Vec<(MenuItem<tauri::Wry>, Label)>>,
    /// 잠자기 막기. 메인 스레드에서만 잡고 놓는다
    awake: Mutex<Option<keepawake::KeepAwake>>,
    /// 마지막으로 맞춘 (일하는 수, 확인 기다리는 수, 숨김, 닫기 방식). 같으면 다시 맞추지 않는다.
    /// 숨김·방식도 넣는다: 수는 그대로인데 숨겼거나 방식을 바꿨을 때 저절로 끝내기를 다시 봐야 한다
    last: Mutex<Option<Seen>>,
    hidden: AtomicBool,
    /// 사용자가 끝내기를 골랐다. 이 뒤의 창 닫기는 막지 않는다
    quitting: AtomicBool,
    /// 끝낼지 묻는 창이 떠 있다. ⌘Q 를 또 눌러도 하나만 띄운다
    asking: AtomicBool,
    /// 처음 숨김 안내가 떠 있다. 이때 끝내기를 누르면 물음을 겹쳐 띄우지 않고 안내 뒤로 미룬다
    /// (한 창에 시트 두 개를 겹치면 안내가 따로 된 창으로 남았다)
    hinting: AtomicBool,
    /// 안내가 떠 있는 동안 끝내기를 눌렀다. '알겠어요' 뒤에 물음을 띄운다
    quit_after_hint: AtomicBool,
}

fn mode(app: &AppHandle) -> CloseMode {
    let core = app.state::<Core>();
    let p = core.prefs.lock().unwrap();
    CloseMode::parse(p.data.get("close_mode").and_then(|v| v.as_str()))
}

fn awake_on(app: &AppHandle) -> bool {
    let core = app.state::<Core>();
    let p = core.prefs.lock().unwrap();
    p.data
        .get("keep_awake")
        .and_then(|v| v.as_bool())
        .unwrap_or(true)
}

fn running(app: &AppHandle) -> usize {
    app.state::<Core>().running()
}

fn tray(app: &AppHandle) -> Option<TrayIcon> {
    app.tray_by_id(TRAY)
}

/// 켤 때 한 번: 메뉴 막대 아이콘(숨긴 채로)과 ⌘Q 를 묻는 끝내기로 바꾼 앱 메뉴.
/// 아이콘을 못 만들어도 앱은 켜지고, 창을 닫으면 예전처럼 끝난다(코드 리뷰 #155).
pub fn setup(app: &AppHandle) {
    app.manage(Keeper::default());
    if let Err(e) = build_tray(app) {
        eprintln!("메뉴 막대 아이콘을 만들지 못했어요: {e}"); // i18n-ok: 로그
    }
    #[cfg(target_os = "macos")]
    if let Err(e) = app_menu(app) {
        eprintln!("앱 메뉴를 바꾸지 못했어요: {e}"); // i18n-ok: 로그
    }
    app.on_menu_event(|app, event| match event.id().as_ref() {
        "keep_open" => show(app),
        "keep_quit" => request_quit(app),
        _ => {}
    });
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let status = MenuItem::with_id(app, "keep_status", status_text(0, 0), false, None::<&str>)?;
    let open_text: Label = || calcifer_core::tr!("Calcifer 열기");
    let quit_text: Label = || calcifer_core::tr!("끝내기");
    let open = MenuItem::with_id(app, "keep_open", open_text(), true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "keep_quit", quit_text(), true, None::<&str>)?;
    let menu = Menu::with_items(
        app,
        &[&status, &PredefinedMenuItem::separator(app)?, &open, &quit],
    )?;
    let labels = &app.state::<Keeper>().labels;
    labels
        .lock()
        .unwrap()
        .extend([(open, open_text), (quit, quit_text)]);
    let mut builder = TrayIconBuilder::with_id(TRAY)
        .menu(&menu)
        .tooltip("Calcifer");
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?.set_visible(false)?;
    let _ = app.state::<Keeper>().status.set(status);
    Ok(())
}

/// 기본 앱 메뉴의 '끝내기'(⌘Q)는 OS 가 바로 끝내서 물을 틈이 없다. 같은 자리에 묻는 '끝내기'를 둔다.
#[cfg(target_os = "macos")]
fn app_menu(app: &AppHandle) -> tauri::Result<()> {
    let menu = Menu::default(app)?;
    if let Some(first) = menu.items()?.first()
        && let Some(sub) = first.as_submenu()
        && let Some(last) = sub.items()?.last()
    {
        sub.remove(last)?;
        let quit_text: Label = || calcifer_core::tr!("Calcifer 끝내기");
        let quit = MenuItem::with_id(app, "keep_quit", quit_text(), true, Some("CmdOrCtrl+Q"))?;
        sub.append(&quit)?;
        app.state::<Keeper>()
            .labels
            .lock()
            .unwrap()
            .push((quit, quit_text));
    }
    app.set_menu(menu)?;
    Ok(())
}

/// 창을 다시 보이고 메뉴 막대 아이콘을 거둔다(아이콘·Dock·두 번째 실행).
/// 두 번째 실행 알림은 다른 스레드에서 오므로 메인 스레드로 넘긴다.
pub fn show(app: &AppHandle) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || show_now(&handle));
}

fn show_now(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        // 화면 밖 확인 모드에서는 앞으로 가져오지 않는다(사용자 키보드를 뺏지 않게)
        if !crate::offscreen() {
            let _ = window.set_focus();
        }
    }
    let Some(keeper) = app.try_state::<Keeper>() else {
        return;
    };
    keeper.hidden.store(false, Ordering::SeqCst);
    if let Some(t) = tray(app) {
        let _ = t.set_visible(false);
    }
}

/// 처음 숨길 때는 창 위에 안내를 먼저 띄우고, '알겠어요'를 누르면 숨긴다.
/// 안내를 창에 붙여야 앱이 끝날 때 함께 사라진다(창 없이 띄우면 시스템 알림 창이 되어 남는다).
fn hide(app: &AppHandle) {
    let Some(text) = first_hint(app) else {
        hide_now(app);
        return;
    };
    let Some(window) = app.get_webview_window("main") else {
        hide_now(app);
        return;
    };
    app.state::<Keeper>().hinting.store(true, Ordering::SeqCst);
    let handle = app.clone();
    app.dialog()
        .message(text.1)
        .title(text.0)
        .kind(MessageDialogKind::Info)
        .buttons(MessageDialogButtons::OkCustom(
            calcifer_core::tr!("알겠어요").into(),
        ))
        .parent(&window)
        .show(move |_| {
            let h = handle.clone();
            let _ = handle.run_on_main_thread(move || {
                let k = h.state::<Keeper>();
                k.hinting.store(false, Ordering::SeqCst);
                // 안내가 떠 있는 동안 끝내기를 눌렀으면 창을 숨기지 않고 이제 묻는다
                if k.quit_after_hint.swap(false, Ordering::SeqCst) {
                    request_quit(&h);
                    return;
                }
                if k.quitting.load(Ordering::SeqCst) {
                    return;
                }
                hide_now(&h);
            });
        });
}

fn hide_now(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.hide();
    }
    app.state::<Keeper>().hidden.store(true, Ordering::SeqCst);
    if let Some(t) = tray(app) {
        let _ = t.set_visible(true);
    }
    refresh(app);
}

/// 처음 숨길 때 한 번만: 어디서 다시 여는지 알리는 (제목, 본문). 이미 봤으면 None.
fn first_hint(app: &AppHandle) -> Option<(String, String)> {
    let core = app.state::<Core>();
    let mut p = core.prefs.lock().unwrap();
    if p.data.get("close_hint_seen").and_then(|v| v.as_bool()) == Some(true) {
        return None;
    }
    p.data
        .insert("close_hint_seen".into(), serde_json::Value::Bool(true));
    let _ = p.save();
    drop(p);
    let end = match mode(app) {
        CloseMode::Auto => calcifer_core::tr!("일이 다 끝나면 Calcifer 도 저절로 끝나요."),
        _ => calcifer_core::tr!("완전히 끝내려면 아이콘 메뉴의 '끝내기'를 눌러요."),
    };
    Some(hint_text(place(), end))
}

/// 처음 숨길 때 안내의 (제목, 본문).
pub fn hint_text(place: &str, end: &str) -> (String, String) {
    (
        calcifer_core::tr!("Calcifer 가 {place}에서 계속 일해요", place),
        calcifer_core::tr!(
            "창을 닫아도 하던 일은 멈추지 않아요. {place}의 Calcifer 아이콘을 눌러 다시 열 수 있어요. {end}",
            place,
            end
        ),
    )
}

/// 창 닫기를 눌렀을 때. 숨기거나, 물어보거나, 그대로 닫게 둔다(닫히면 앱이 끝난다).
pub fn on_close(app: &AppHandle, api: &tauri::CloseRequestApi) {
    if app.state::<Keeper>().quitting.load(Ordering::SeqCst) {
        return;
    }
    let n = running(app);
    // 아이콘이 없으면 숨겼다가 다시 열 길이 없다: 예전처럼 닫는다
    if tray(app).is_some() && hide_on_close(mode(app), n) {
        api.prevent_close();
        hide(app);
    } else if n > 0 {
        api.prevent_close();
        request_quit(app);
    }
}

/// ⌘Q·아이콘 메뉴의 '끝내기'. 일하는 대화가 있으면 한 번 묻는다.
pub fn request_quit(app: &AppHandle) {
    let n = running(app);
    if n == 0 {
        quit(app);
        return;
    }
    let keeper = app.state::<Keeper>();
    if keeper.hinting.load(Ordering::SeqCst) {
        keeper.quit_after_hint.store(true, Ordering::SeqCst);
        return;
    }
    // 창을 보이고 그 위에 묻는다: 창에 붙은 물음은 앱과 함께 사라지고, 무엇이 일하는지도 보인다.
    show_now(app);
    if keeper.asking.swap(true, Ordering::SeqCst) {
        return;
    }
    let Some(window) = app.get_webview_window("main") else {
        keeper.asking.store(false, Ordering::SeqCst);
        return;
    };
    let handle = app.clone();
    app.dialog()
        .message(quit_question(n))
        .title(calcifer_core::tr!("Calcifer 를 끝낼까요?"))
        .kind(MessageDialogKind::Warning)
        .buttons(MessageDialogButtons::OkCancelCustom(
            calcifer_core::tr!("끝내기").into(),
            calcifer_core::tr!("계속 일하기").into(),
        ))
        .parent(&window)
        .show(move |yes| {
            handle
                .state::<Keeper>()
                .asking
                .store(false, Ordering::SeqCst);
            if yes {
                quit(&handle);
            }
        });
}

/// 앱이 정말 끝날 때(끝내기·⌘Q·OS 종료): 일하던 AI 프로그램을 멈춘다(보안 리뷰 #155).
pub fn on_exit(app: &AppHandle) {
    if let Some(core) = app.try_state::<Core>() {
        core.shutdown(Duration::from_secs(2));
    }
}

fn quit(app: &AppHandle) {
    app.state::<Keeper>().quitting.store(true, Ordering::SeqCst);
    app.exit(0);
}

/// 일하는 대화 수가 바뀌었을 수 있을 때(목록 알림·설정 바꿈). 아이콘 글자, 잠자기 막기,
/// 숨긴 채로 일이 다 끝났으면 Calcifer 끝내기를 맞춘다.
/// 늘 다음 차례로 미룬다: 메인 스레드에서 불려도 그 자리에서 돌지 않아, 엔진이 잠금을 쥔 채
/// 알림을 보내도 멈추지 않는다(코드 리뷰 #155).
/// 메인 창을 숨겼고 미리보기 창도 보이지 않는지. 미리보기를 보고 있으면 저절로 끝내지 않는다(#184 코드 리뷰).
fn nothing_shown(app: &AppHandle) -> bool {
    let hidden = app
        .try_state::<Keeper>()
        .is_some_and(|k| k.hidden.load(Ordering::SeqCst));
    let preview = app
        .get_webview_window(crate::preview::LABEL)
        .is_some_and(|w| w.is_visible().unwrap_or(false));
    hidden && !preview
}

/// 일하는 수가 그대로여도 다시 맞춘다(보이는 창이 바뀌었을 때).
pub fn recheck(app: &AppHandle) {
    if let Some(k) = app.try_state::<Keeper>() {
        *k.last.lock().unwrap() = None;
    }
    refresh(app);
}

/// 언어를 바꾼 뒤 메뉴 막대·앱 메뉴 글과 상태 줄을 새 언어로 다시 쓴다(이슈 246)
pub fn relabel(app: &AppHandle) {
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        let again = handle.clone();
        let _ = handle.run_on_main_thread(move || {
            let keeper = again.state::<Keeper>();
            for (item, text) in keeper.labels.lock().unwrap().iter() {
                let _ = item.set_text(text());
            }
            // 상태 줄은 수가 같으면 다시 쓰지 않으므로 지난 값을 비워 apply 가 새로 쓰게 한다
            keeper.last.lock().unwrap().take();
            apply(&again);
        });
    });
}

pub fn refresh(app: &AppHandle) {
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        let again = handle.clone();
        let _ = handle.run_on_main_thread(move || apply(&again));
    });
}

/// 컴퓨터가 스스로 잠들지 않게 잡는다(화면은 꺼져도 됨). 돌려준 값을 놓으면 풀린다.
fn hold_awake() -> Option<keepawake::KeepAwake> {
    keepawake::Builder::default()
        .idle(true)
        .reason(AWAKE_REASON)
        .app_name("Calcifer")
        .app_reverse_domain("io.github.eseungjun.calcifer")
        .create()
        .ok()
}

/// 잠자기 막기 이름(맥 `pmset -g assertions` 에 보인다). pmset 이 한글을 빈칸으로 보여 영문 식별자로 둔다.
const AWAKE_REASON: &str = "Calcifer AI work in progress";

fn apply(app: &AppHandle) {
    // 켜는 중(setup 전)에 온 알림이면 아직 할 일이 없다
    let Some(keeper) = app.try_state::<Keeper>() else {
        return;
    };
    let n = running(app);
    let w = app.state::<Core>().waiting();
    let awake_wanted = awake_on(app);
    // 메인 창만이 아니라 미리보기 창까지 안 보일 때를 '숨김'으로 본다(#184)
    let hidden = nothing_shown(app);
    let close = mode(app);
    {
        let mut last = keeper.last.lock().unwrap();
        let now = (n, w, hidden, close);
        let before = last.replace(now);
        // 진행 알림은 자주 온다. 같고 잠자기 설정대로면 할 일이 없다
        let held = keeper.awake.lock().unwrap().is_some();
        if nothing_to_do(before, now, held, awake_wanted) {
            return;
        }
    }
    let text = status_text(n, w);
    if let Some(status) = keeper.status.get() {
        let _ = status.set_text(&text);
    }
    if let Some(t) = tray(app) {
        let _ = t.set_tooltip(Some(format!("Calcifer: {text}")));
        #[cfg(target_os = "macos")]
        let _ = t.set_title(if n > 0 { Some(n.to_string()) } else { None });
    }
    // 사람이 확인해 주기를 기다리는 동안은 잠자기를 막지 않는다(밤새 깨어 있지 않게)
    let want = n > w && awake_wanted;
    let mut awake = keeper.awake.lock().unwrap();
    if want && awake.is_none() {
        *awake = hold_awake();
    } else if !want {
        // 놓으면 잠자기 막기가 풀린다
        *awake = None;
    }
    drop(awake);
    if quit_when_idle(close, hidden, n) {
        let handle = app.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(IDLE_QUIT_DELAY).await;
            let again = handle.clone();
            let _ = handle.run_on_main_thread(move || {
                // 그사이 창을 다시 열었거나 새 일이 시작됐으면 끝내지 않는다
                if quit_when_idle(mode(&again), nothing_shown(&again), running(&again)) {
                    quit(&again);
                }
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 창을_닫으면_설정과_일하는_대화로_숨길지_정한다() {
        assert!(hide_on_close(CloseMode::Auto, 1));
        assert!(!hide_on_close(CloseMode::Auto, 0));
        assert!(hide_on_close(CloseMode::Tray, 0));
        assert!(!hide_on_close(CloseMode::Quit, 2));
        assert_eq!(CloseMode::parse(None), CloseMode::Auto);
        assert_eq!(CloseMode::parse(Some("이상한 값")), CloseMode::Auto);
        assert_eq!(CloseMode::parse(Some("tray")), CloseMode::Tray);
    }

    #[test]
    fn 숨긴_채로_일이_끝나면_기본값에서만_끝낸다() {
        assert!(quit_when_idle(CloseMode::Auto, true, 0));
        assert!(!quit_when_idle(CloseMode::Auto, true, 1));
        assert!(!quit_when_idle(CloseMode::Auto, false, 0));
        assert!(!quit_when_idle(CloseMode::Tray, true, 0));
        assert_eq!(status_text(2, 0), "2개 대화가 일하는 중이에요");
        assert_eq!(status_text(1, 1), "1개 대화가 확인을 기다려요");
        assert_eq!(
            status_text(3, 1),
            "3개 대화가 일하는 중이에요(확인 기다림 1개)"
        );
    }

    #[test]
    fn 수가_같아도_숨기거나_방식을_바꾸면_다시_맞춘다() {
        let a = CloseMode::Auto;
        // 안내가 떠 있는 동안 일이 끝나 (0,0,안숨김) 으로 맞춘 뒤 '알겠어요'로 숨기면 저절로 끝내기를 다시 봐야 한다
        assert!(!nothing_to_do(
            Some((0, 0, false, a)),
            (0, 0, true, a),
            false,
            true
        ));
        assert!(!nothing_to_do(
            Some((0, 0, true, CloseMode::Tray)),
            (0, 0, true, a),
            false,
            true
        ));
        // 진행 알림처럼 아무것도 안 바뀌면 건너뛴다
        assert!(nothing_to_do(
            Some((1, 0, true, a)),
            (1, 0, true, a),
            true,
            true
        ));
        // 잠자기 막기가 원하는 대로가 아니면 다시 맞춘다
        assert!(!nothing_to_do(
            Some((1, 0, true, a)),
            (1, 0, true, a),
            false,
            true
        ));
    }

    #[test]
    fn 안내_문구는_조사를_붙여_쓴다() {
        let (title, body) = hint_text("메뉴 막대", "끝.");
        assert_eq!(title, "Calcifer 가 메뉴 막대에서 계속 일해요");
        assert!(body.contains("메뉴 막대의 Calcifer 아이콘"), "{body}");
    }

    /// 실제로 잠자기 막기를 잡는다(맥, 손으로 돌림). 잡은 동안 `pmset -g assertions` 에
    /// 'Calcifer AI work in progress' 가 보이고 놓으면 사라지는지는 시나리오 SC-16 에서 눈으로 본다(S2: 앱은 프로세스를 띄우지 않음).
    /// `cargo test -p calcifer-app keep::tests -- --include-ignored`
    #[cfg(target_os = "macos")]
    #[test]
    #[ignore]
    fn 잠자기_막기를_잡고_놓는다() {
        let held = hold_awake().expect("잠자기 막기를 잡지 못했어요");
        drop(held);
    }
}
