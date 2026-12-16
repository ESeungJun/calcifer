//! 미리보기 창(이슈 141). 만든 웹페이지를 Calcifer 안 따로 된 창에 띄운다.
//! - 창 이름은 "preview". capabilities 에 넣지 않아 권한이 없고, 주소가 앱 밖(http)이라 앱 명령도 막힌다.
//! - 이 컴퓨터 안 주소(127.0.0.1·localhost·[::1])만 머문다. 바깥 사이트·앱 자체 주소·파일 주소·data: 로는
//!   옮겨 가지 않는다. 페이지 내용이 바깥으로 나가는 길을 막으려는 것(서버 응답의 CSP 와 짝).
//! - 페이지에 넣은 도구줄(pick.js)이 calcifer-pick:// · calcifer-open:// 로 이동하려 하면 여기서 막고 내용을 받는다.
//!   도구줄만 아는 열쇠(앱을 켤 때 만듦)가 맞고, 미리보기 창이 앞에 있고, 1초에 한 번일 때만 받는다.
//! - 열쇠는 겹겹 방어의 한 겹이다: 도구줄이 페이지 안에 있어 페이지 스크립트가 이동을 엿보면 열쇠를 볼 수 있다(#193 ③).
//!   그래서 열쇠를 알아도 얻는 게 없게 한다. '브라우저로 열기'는 페이지가 보낸 값을 쓰지 않고 창의 지금 주소를 원래 파일
//!   (file://)로 되돌려 연다(브라우저가 다른 로컬 파일 읽기를 막는다, #193 ②). '고르기'는 입력칸에 넣기만 하고 보내기는 사용자다.

use crate::commands::{Core, folder_of, resolve};
use calcifer_core::preview::{Previews, pick_note};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};
use tauri::webview::NewWindowResponse;
use tauri::{AppHandle, Emitter, Manager, State, Url, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_opener::OpenerExt;

pub const LABEL: &str = "preview";
const TOOLS: &str = include_str!("pick.js");
/// 모든 틀에서 WebRTC 를 끈다. STUN·TURN 연결은 CSP 의 connect-src 를 거치지 않아 바깥으로 내용을 보낼 수 있다(보안 검사)
const NO_RTC: &str = r#"(() => {
  for (const k of ["RTCPeerConnection", "webkitRTCPeerConnection", "RTCDataChannel", "RTCIceCandidate", "RTCSessionDescription", "RTCRtpSender", "RTCRtpReceiver"]) {
    try { Object.defineProperty(window, k, { value: undefined, writable: false, configurable: false }); } catch (_) {}
  }
})();"#;
/// 도구줄에 넣는 열쇠. 페이지 스크립트는 도구줄 안쪽 변수를 읽을 수 없다
static KEY: LazyLock<String> = LazyLock::new(|| uuid::Uuid::new_v4().simple().to_string());
/// 도구줄 요청 사이 최소 간격
const GAP: Duration = Duration::from_secs(1);

/// 지금 미리보기 창이 어느 대화 것인지(고른 곳을 그 대화 입력칸에 넣으려고)와 마지막 도구줄 요청 시각.
#[derive(Default)]
pub struct Owner {
    id: Mutex<String>,
    last: Mutex<Option<Instant>>,
    /// 지금 미리보기 중인 출처. 창은 이 출처 밖으로 옮겨 가지 않는다(다른 폴더 서버·이 컴퓨터의 다른 서비스로 못 감)
    origin: Mutex<Option<String>>,
}

impl Owner {
    /// 간격이 지났으면 지금을 남기고 true.
    fn pass(&self) -> bool {
        let mut last = self.last.lock().unwrap();
        if last.is_some_and(|t| t.elapsed() < GAP) {
            return false;
        }
        *last = Some(Instant::now());
        true
    }
}

fn loopback(url: &Url) -> bool {
    matches!(url.scheme(), "http" | "https")
        && matches!(url.host_str(), Some("127.0.0.1" | "localhost" | "[::1]"))
}

/// 도구줄이 보낸 이동 주소의 d= 값(JSON). 열쇠가 맞을 때만.
fn message(url: &Url, key: &str) -> Option<serde_json::Value> {
    let d = url.query_pairs().find(|(k, _)| k == "d")?.1;
    if d.len() > 8 * 1024 {
        return None;
    }
    let v: serde_json::Value = serde_json::from_str(&d).ok()?;
    (v.get("k")?.as_str()? == key).then_some(v)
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
        "calcifer-pick" => Go::Pick,
        "calcifer-open" => Go::Open,
        "http" | "https" if loopback(url) && !app_host => Go::Stay,
        // 출처 확인은 route 가 한다(Owner::origin)
        // 페이지 안 틀(srcdoc)과 페이지가 만든 blob 은 그 페이지 규칙(CSP)을 따른다. data: 는 규칙이 없어 막는다
        "about" | "blob" => Go::Stay,
        _ => Go::Block,
    }
}

/// '브라우저로 열기'로 열 파일: 창이 지금 보여 주는 주소를 원래 파일로 되돌린다(이 앱이 내준 폴더 안 파일만).
fn open_target(app: &AppHandle, current: &Url) -> Option<std::path::PathBuf> {
    if !loopback(current) {
        return None;
    }
    app.state::<Previews>().file_of(current.as_str())
}

/// 도구줄 요청을 받아도 되는지: 미리보기 창이 앞에 있고 간격이 지났을 때만.
fn tool_ok(app: &AppHandle) -> Option<tauri::WebviewWindow> {
    let w = app.get_webview_window(LABEL)?;
    (w.is_focused().unwrap_or(false) && app.state::<Owner>().pass()).then_some(w)
}

/// 창 안 이동을 정한다. true 면 그대로 이동한다.
fn route(app: &AppHandle, url: &Url) -> bool {
    let dev = tauri::is_dev();
    match decide(url, dev) {
        Go::Pick => {
            if let Some(v) = message(url, &KEY)
                && tool_ok(app).is_some()
            {
                let s = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
                let text = pick_note(&s("page"), &s("tag"), &s("sel"), &s("text"), &s("want"));
                let id = app.state::<Owner>().id.lock().unwrap().clone();
                let _ = app.emit_to(
                    "main",
                    "page-pick",
                    serde_json::json!({ "id": id, "text": text }),
                );
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.unminimize();
                    if !crate::offscreen() {
                        let _ = w.set_focus();
                    }
                }
            }
            false
        }
        Go::Open => {
            if message(url, &KEY).is_some()
                && let Some(w) = tool_ok(app)
                && let Ok(current) = w.url()
                && let Some(file) = open_target(app, &current)
            {
                let _ = app
                    .opener()
                    .open_path(file.display().to_string(), None::<&str>);
            }
            false
        }
        Go::Stay => same_origin(app, url),
        Go::Block => false,
    }
}

/// http 이동은 지금 미리보기 중인 출처 안에서만. about:·blob: 은 그 페이지 규칙을 따르므로 둔다.
fn same_origin(app: &AppHandle, url: &Url) -> bool {
    if !matches!(url.scheme(), "http" | "https") {
        return true;
    }
    let want = app.state::<Owner>().origin.lock().unwrap().clone();
    want.is_some_and(|o| o == url.origin().ascii_serialization())
}

/// 이 대화의 미리보기 창이 열려 있으면 다시 읽는다. AI 가 파일을 바꾼 뒤 옛 화면이 남지 않게(사용자 리뷰).
///
/// 빌드 전에 연 웹앱 첫 화면(빈 화면)이면, 빌드가 끝난 뒤 빌드 결과로 옮긴다(#180 코드 리뷰). 빌드 결과는 다른 주소
/// (포트)에서 보여 주므로 창 주인의 주소도 바꾼다. 창을 앞으로 가져오지는 않는다(새로 고침일 뿐이라)
pub fn refresh(app: &AppHandle, id: &str) {
    let Some(w) = owned_window(app, id) else {
        return;
    };
    let built = w
        .url()
        .ok()
        .and_then(|u| open_target(app, &u))
        .and_then(|file| {
            let folder = folder_of(&app.state::<Core>(), id).ok()?;
            let (page, _) = calcifer_core::preview::web_app_page(&folder, &file);
            (page != file).then_some((folder, page))
        });
    let Some((folder, page)) = built else {
        let _ = w.reload();
        return;
    };
    let app = app.clone();
    let id = id.to_string();
    tauri::async_runtime::spawn(async move {
        let Ok(url) = app.state::<Previews>().page_url(&folder, &page).await else {
            let _ = w.reload();
            return;
        };
        let Ok(target) = url.parse::<Url>() else {
            return;
        };
        // 그사이 다른 대화가 창을 가져갔으면 건드리지 않는다
        if owned_window(&app, &id).is_none() {
            return;
        }
        *app.state::<Owner>().origin.lock().unwrap() = Some(target.origin().ascii_serialization());
        let _ = w.navigate(target);
    });
}

/// 이 대화의 미리보기 창을 닫는다(대화를 지울 때). 고른 곳을 받을 대화가 없어지기 때문이다(사용자 리뷰).
pub fn forget(app: &AppHandle, id: &str) {
    if let Some(w) = owned_window(app, id) {
        let _ = w.destroy();
    }
}

/// 그 대화가 연 미리보기 창. 주인 잠금은 비교한 뒤 바로 놓는다(창 함수가 이동 손잡이를 불러 같은 잠금을 잡아도 멈추지 않게).
fn owned_window(app: &AppHandle, id: &str) -> Option<tauri::WebviewWindow> {
    let owner = app.state::<Owner>().id.lock().unwrap().clone();
    if owner != id {
        return None;
    }
    app.get_webview_window(LABEL)
}

/// 창 제목: 어느 대화의 어느 페이지인지(창이 하나라 다른 대화에서 열면 바뀐다, 사용자 리뷰).
fn window_title(chat: &str, page: &str) -> String {
    let chat: String = chat.split_whitespace().collect::<Vec<_>>().join(" ");
    let chat: String = chat.chars().take(40).collect();
    if chat.is_empty() {
        calcifer_core::tr!("미리보기 ({page})", page)
    } else {
        calcifer_core::tr!("미리보기 — {chat} ({page})", chat, page)
    }
}

/// 미리보기 창을 열거나, 열려 있으면 그 주소로 옮기고 앞으로 가져온다.
fn show(app: &AppHandle, id: &str, url: &str, title: &str) -> Result<(), String> {
    let target: Url = url
        .parse()
        .map_err(|_| calcifer_core::tr!("주소가 올바르지 않아요.").to_string())?;
    if decide(&target, tauri::is_dev()) != Go::Stay || !loopback(&target) {
        return Err(calcifer_core::tr!("이 컴퓨터 안 주소만 미리 볼 수 있어요.").into());
    }
    let owner = app.state::<Owner>();
    *owner.id.lock().unwrap() = id.to_string();
    *owner.origin.lock().unwrap() = Some(target.origin().ascii_serialization());
    if let Some(w) = app.get_webview_window(LABEL) {
        w.navigate(target)
            .map_err(|e| calcifer_core::tr!("미리보기 창을 옮기지 못했어요: {e}", e = e))?;
        let _ = w.set_title(title);
        let _ = w.unminimize();
        if !crate::offscreen() {
            let _ = w.set_focus();
        }
        return Ok(());
    }
    let nav = app.clone();
    crate::place(WebviewWindowBuilder::new(
        app,
        LABEL,
        WebviewUrl::External(target),
    ))
    .title(title)
    .inner_size(1100.0, 760.0)
    .min_inner_size(420.0, 360.0)
    .initialization_script_for_all_frames(NO_RTC)
    .initialization_script(TOOLS.replace("__CALCIFER_KEY__", &KEY))
    .on_navigation(move |u| route(&nav, u))
    // 새 창(window.open·target=_blank)은 열지 않는다. 바깥으로 내용을 실어 보내는 길이 된다
    .on_new_window(|_, _| NewWindowResponse::Deny)
    .build()
    .map(|w| crate::push_away(&w))
    .map_err(|e| calcifer_core::tr!("미리보기 창을 열지 못했어요: {e}", e = e))?;
    Ok(())
}

/// 대화 폴더의 웹페이지를 미리보기 창에 띄운다. 웹앱 첫 화면이면 빌드 결과를 띄우고, 안내 글이 있으면 돌려준다(#180).
#[tauri::command]
pub async fn page_preview(
    app: AppHandle,
    core: State<'_, Core>,
    previews: State<'_, Previews>,
    id: String,
    path: String,
) -> Result<Option<String>, String> {
    let folder = folder_of(&core, &id)?;
    let file = resolve(&core, &id, &path)?;
    // 웹앱 첫 화면이면 빌드 결과로 바꾸고, 빌드 전이면 안내를 붙인다(#180)
    let (file, note) = calcifer_core::preview::web_app_page(&folder, &file);
    let url = previews.page_url(&folder, &file).await?;
    let chat = core
        .store
        .lock()
        .unwrap()
        .get(&id)
        .map(|s| s.title.clone())
        .unwrap_or_default();
    let page = file
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    show(&app, &id, &url, &window_title(&chat, &page))?;
    Ok(note.map(str::to_string))
}

#[cfg(test)]
mod tests {
    use super::{Go, Owner, decide, loopback, message, window_title};
    use tauri::Url;

    fn u(s: &str) -> Url {
        Url::parse(s).unwrap()
    }

    fn enc(s: &str) -> String {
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
    fn only_this_computer_stays_in_preview() {
        for ok in [
            "http://127.0.0.1:5173/",
            "http://localhost:3000/a",
            "http://[::1]:8080/",
        ] {
            assert!(loopback(&u(ok)), "{ok}");
            assert_eq!(decide(&u(ok), false), Go::Stay, "{ok}");
        }
        for bad in [
            "https://evil.example/",
            "http://127.0.0.1.evil.example/",
            "https://www.youtube.com/embed/x",
            "file:///etc/passwd",
            "data:text/html,<script>fetch('https://evil')</script>",
            "tauri://localhost/index.html",
            "http://tauri.localhost/",
            "http://ipc.localhost/x",
            "asset://localhost/x",
        ] {
            assert_eq!(decide(&u(bad), false), Go::Block, "{bad}");
        }
        assert_eq!(
            decide(&u("http://localhost:1420/"), true),
            Go::Block,
            "개발 버전 화면 주소"
        );
        for ok in ["about:blank", "about:srcdoc", "blob:http://127.0.0.1:9/x"] {
            assert_eq!(decide(&u(ok), false), Go::Stay, "{ok}");
        }
        assert_eq!(decide(&u("calcifer-pick://x?d=1"), false), Go::Pick);
    }

    #[test]
    fn tool_messages_need_the_key() {
        let v = message(
            &u(&format!(
                "calcifer-pick://x?d={}",
                enc(r#"{"k":"K","tag":"h1"}"#)
            )),
            "K",
        )
        .unwrap();
        assert_eq!(v["tag"], "h1");
        // 페이지가 꾸며 보낸 요청(열쇠 없음·틀림)은 버린다
        let forged = format!("calcifer-pick://x?d={}", enc(r#"{"tag":"h1"}"#));
        assert!(message(&u(&forged), "K").is_none());
        let wrong = format!("calcifer-pick://x?d={}", enc(r#"{"k":"X"}"#));
        assert!(message(&u(&wrong), "K").is_none());
        assert!(message(&u("calcifer-pick://x?d=not-json"), "K").is_none());
        let big = format!("calcifer-pick://x?d={}", "a".repeat(9000));
        assert!(message(&u(&big), "K").is_none());
    }

    #[test]
    fn tool_requests_are_spaced() {
        let o = Owner::default();
        assert!(o.pass());
        assert!(!o.pass(), "1초 안의 두 번째 요청은 버린다");
    }

    #[test]
    fn window_title_names_the_chat_and_page() {
        assert_eq!(
            window_title("카페 소개 페이지", "index.html"),
            "미리보기 — 카페 소개 페이지 (index.html)"
        );
        assert_eq!(window_title("", "a.html"), "미리보기 (a.html)");
        let long = "가".repeat(60);
        assert_eq!(
            window_title(&format!("줄\n바꿈 {long}"), "b.html")
                .chars()
                .count(),
            "미리보기 — ".chars().count() + 40 + " (b.html)".chars().count()
        );
    }
}
