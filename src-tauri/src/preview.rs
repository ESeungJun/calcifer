//! 미리보기 창(이슈 141). 만든 웹페이지를 Moru 안 따로 된 창에 띄운다.
//! - 창 이름은 "preview". capabilities 에 넣지 않아 권한이 없고, 주소가 앱 밖(http)이라 앱 명령도 막힌다.
//! - 처음 여는 주소는 이 컴퓨터 안 주소(127.0.0.1·localhost·[::1])만 받는다.
//! - 창 안 이동은 페이지 안 틀(지도·영상)에서도 불린다. 그래서 바깥 사이트는 막지 않고, 앱 자체 주소
//!   (tauri://·*.localhost·개발 버전 화면)와 파일 주소만 막는다. 링크를 누르면 도구줄이 기본 브라우저로 보낸다.
//! - 페이지에 넣은 도구줄(pick.js)이 moru-pick:// · moru-open:// 로 이동하려 하면 여기서 막고 내용을 받는다.

use crate::commands::{Core, folder_of, resolve};
use moru_core::preview::{DevPlan, DevStatus, Previews, pick_note};
use std::sync::Mutex;
use tauri::webview::NewWindowResponse;
use tauri::{AppHandle, Emitter, Manager, State, Url, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_opener::OpenerExt;

const LABEL: &str = "preview";
const TOOLS: &str = include_str!("pick.js");

/// 지금 미리보기 창이 어느 대화 것인지(고른 곳을 그 대화 입력칸에 넣으려고).
#[derive(Default)]
pub struct Owner(Mutex<String>);

fn loopback(url: &Url) -> bool {
    matches!(url.scheme(), "http" | "https")
        && matches!(url.host_str(), Some("127.0.0.1" | "localhost" | "[::1]"))
}

/// 도구줄이 보낸 이동 주소의 d= 값(JSON).
fn message(url: &Url) -> Option<serde_json::Value> {
    let d = url.query_pairs().find(|(k, _)| k == "d")?.1;
    if d.len() > 8 * 1024 {
        return None;
    }
    serde_json::from_str(&d).ok()
}

/// 창 안 이동을 어떻게 할지.
#[derive(Debug, PartialEq, Eq)]
enum Go {
    Stay,
    Pick,
    Open,
    Block,
}

fn decide(url: &Url, dev: bool) -> Go {
    let app_host =
        crate::is_app_url(url, dev) || url.host_str().is_some_and(|h| h.ends_with(".localhost"));
    match url.scheme() {
        "moru-pick" => Go::Pick,
        "moru-open" => Go::Open,
        "http" | "https" if !app_host => Go::Stay,
        "about" | "data" | "blob" => Go::Stay,
        _ => Go::Block,
    }
}

/// 도구줄이 브라우저로 열어 달라고 보낸 주소. 바깥 웹 주소와 이 컴퓨터 안 주소만.
fn outside_target(url: &Url, dev: bool) -> Option<Url> {
    let u: Url = message(url)?.get("url")?.as_str()?.parse().ok()?;
    (decide(&u, dev) == Go::Stay && matches!(u.scheme(), "http" | "https")).then_some(u)
}

/// 창 안 이동을 정한다. true 면 그대로 이동한다.
fn route(app: &AppHandle, url: &Url) -> bool {
    let dev = cfg!(debug_assertions);
    match decide(url, dev) {
        Go::Pick => {
            if let Some(v) = message(url) {
                let s = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
                let text = pick_note(&s("page"), &s("tag"), &s("sel"), &s("text"), &s("want"));
                let id = app.state::<Owner>().0.lock().unwrap().clone();
                let _ = app.emit_to(
                    "main",
                    "page-pick",
                    serde_json::json!({ "id": id, "text": text }),
                );
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.set_focus();
                }
            }
            false
        }
        Go::Open => {
            if let Some(u) = outside_target(url, dev) {
                let _ = app.opener().open_url(u.as_str(), None::<&str>);
            }
            false
        }
        Go::Stay => true,
        Go::Block => false,
    }
}

/// 미리보기 창을 열거나, 열려 있으면 그 주소로 옮기고 앞으로 가져온다.
fn show(app: &AppHandle, id: &str, url: &str) -> Result<(), String> {
    let target: Url = url
        .parse()
        .map_err(|_| "주소가 올바르지 않아요.".to_string())?;
    if !loopback(&target) {
        return Err("이 컴퓨터 안 주소만 미리 볼 수 있어요.".into());
    }
    *app.state::<Owner>().0.lock().unwrap() = id.to_string();
    if let Some(w) = app.get_webview_window(LABEL) {
        w.navigate(target)
            .map_err(|e| format!("미리보기 창을 옮기지 못했어요: {e}"))?;
        let _ = w.unminimize();
        let _ = w.set_focus();
        return Ok(());
    }
    let nav = app.clone();
    let popup = app.clone();
    WebviewWindowBuilder::new(app, LABEL, WebviewUrl::External(target))
        .title("미리보기")
        .inner_size(1100.0, 760.0)
        .min_inner_size(420.0, 360.0)
        .initialization_script(TOOLS)
        .on_navigation(move |u| route(&nav, u))
        .on_new_window(move |u, _| {
            if decide(&u, cfg!(debug_assertions)) == Go::Stay
                && matches!(u.scheme(), "http" | "https")
            {
                let _ = popup.opener().open_url(u.as_str(), None::<&str>);
            }
            NewWindowResponse::Deny
        })
        .build()
        .map_err(|e| format!("미리보기 창을 열지 못했어요: {e}"))?;
    Ok(())
}

/// 대화 폴더의 웹페이지를 미리보기 창에 띄운다.
#[tauri::command]
pub async fn page_preview(
    app: AppHandle,
    core: State<'_, Core>,
    previews: State<'_, Previews>,
    id: String,
    path: String,
) -> Result<(), String> {
    let folder = folder_of(&core, &id)?;
    let file = resolve(&core, &id, &path)?;
    let url = previews.page_url(&folder, &file).await?;
    show(&app, &id, &url)
}

/// 이 대화 폴더에서 켤 수 있는 개발 서버(없으면 None).
#[tauri::command]
pub fn dev_plan(core: State<'_, Core>, id: String) -> Result<Option<DevPlan>, String> {
    Ok(moru_core::preview::dev_plan(&folder_of(&core, &id)?))
}

/// 개발 서버 켜기. 주소가 나오면 미리보기 창을 연다.
#[tauri::command]
pub async fn dev_start(
    app: AppHandle,
    core: State<'_, Core>,
    previews: State<'_, Previews>,
    id: String,
) -> Result<DevStatus, String> {
    let folder = folder_of(&core, &id)?;
    let st = previews.dev_start(&id, &folder).await?;
    if let Some(u) = &st.url {
        show(&app, &id, u)?;
    }
    Ok(st)
}

#[tauri::command]
pub fn dev_status(previews: State<'_, Previews>, id: String) -> Option<DevStatus> {
    previews.dev_status(&id)
}

#[tauri::command]
pub fn dev_stop(previews: State<'_, Previews>, id: String) {
    previews.dev_stop(&id);
}

/// 켜 둔 개발 서버 주소를 미리보기 창에 다시 띄운다.
#[tauri::command]
pub fn dev_open(app: AppHandle, previews: State<'_, Previews>, id: String) -> Result<(), String> {
    let url = previews
        .dev_status(&id)
        .and_then(|s| s.url)
        .ok_or("개발 서버가 아직 켜지지 않았어요.")?;
    show(&app, &id, &url)
}

#[cfg(test)]
mod tests {
    use super::{Go, decide, loopback, message, outside_target};
    use tauri::Url;

    fn u(s: &str) -> Url {
        Url::parse(s).unwrap()
    }

    #[test]
    fn only_this_computer_stays_in_preview() {
        for ok in [
            "http://127.0.0.1:5173/",
            "http://localhost:3000/a",
            "http://[::1]:8080/",
        ] {
            assert!(loopback(&u(ok)), "{ok}");
        }
        for bad in [
            "https://evil.example/",
            "http://127.0.0.1.evil.example/",
            "file:///etc/passwd",
            "tauri://localhost/",
            "moru-pick://x",
        ] {
            assert!(!loopback(&u(bad)), "{bad}");
        }
    }

    #[test]
    fn app_pages_never_load_in_preview() {
        for bad in [
            "tauri://localhost/index.html",
            "http://tauri.localhost/",
            "http://ipc.localhost/x",
            "file:///etc/passwd",
            "asset://localhost/x",
        ] {
            assert_eq!(decide(&u(bad), false), Go::Block, "{bad}");
        }
        assert_eq!(
            decide(&u("http://localhost:1420/"), true),
            Go::Block,
            "개발 버전 화면 주소"
        );
        // 페이지 안 지도·영상 틀은 그대로 뜬다
        for ok in [
            "https://www.youtube.com/embed/x",
            "http://127.0.0.1:5173/a",
            "about:blank",
            "about:srcdoc",
        ] {
            assert_eq!(decide(&u(ok), false), Go::Stay, "{ok}");
        }
        assert_eq!(decide(&u("moru-pick://x?d=1"), false), Go::Pick);
        let open = |t: &str| {
            outside_target(
                &u(&format!(
                    "moru-open://x?d={}",
                    urlencode(&format!("{{\"url\":\"{t}\"}}"))
                )),
                false,
            )
        };
        assert!(open("https://map.example/a").is_some());
        assert!(open("tauri://localhost/").is_none() && open("file:///etc/passwd").is_none());
    }

    fn urlencode(s: &str) -> String {
        s.bytes()
            .map(|b| {
                if b.is_ascii_alphanumeric() {
                    (b as char).to_string()
                } else {
                    format!("%{b:02X}")
                }
            })
            .collect()
    }

    #[test]
    fn reads_tool_message() {
        let v = message(&u("moru-pick://x?d=%7B%22tag%22%3A%22h1%22%7D")).unwrap();
        assert_eq!(v["tag"], "h1");
        assert!(message(&u("moru-pick://x?d=not-json")).is_none());
        let big = format!("moru-pick://x?d={}", "a".repeat(9000));
        assert!(message(&u(&big)).is_none());
    }
}
