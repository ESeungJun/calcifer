//! 대화를 PDF 로(이슈 143). 내보내기 HTML 을 숨긴 창에 그린 뒤 WebKit 의 PDF 만들기(createPDF)로 받는다.
//! - 창 이름은 "pdf". capabilities 에 넣지 않아 앱 명령을 부를 수 없고, 글은 data: 주소로 넣는다.
//!   글 안의 CSP(exportdoc::html)가 스크립트·바깥 불러오기를 막는다.
//! - 맥에서만 된다. 다른 운영체제는 웹페이지로 내보낸 뒤 브라우저에서 인쇄해 PDF 로 저장하도록 안내한다.

#[cfg(target_os = "macos")]
pub async fn make(app: &tauri::AppHandle, html: &str) -> Result<Vec<u8>, String> {
    use std::sync::mpsc;
    use std::time::Duration;
    use tauri::webview::PageLoadEvent;
    use tauri::{Manager, Url, WebviewUrl, WebviewWindowBuilder};

    const LABEL: &str = "pdf";
    if let Some(old) = app.get_webview_window(LABEL) {
        let _ = old.close();
    }
    let url = Url::parse(&format!("data:text/html;charset=utf-8,{}", percent(html)))
        .map_err(|e| e.to_string())?;
    let (tx, rx) = mpsc::channel::<Result<Vec<u8>, String>>();
    let tx = std::sync::Mutex::new(Some(tx));
    let win = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::External(url))
        .visible(false)
        // data: 글 밖으로 옮겨 가거나 새 창을 열지 않는다
        .on_navigation(|u| u.scheme() == "data")
        .on_new_window(|_, _| tauri::webview::NewWindowResponse::Deny)
        .inner_size(820.0, 1100.0)
        .on_page_load(move |w, p| {
            if p.event() != PageLoadEvent::Finished {
                return;
            }
            let Some(tx) = tx.lock().unwrap().take() else {
                return;
            };
            let done = tx.clone();
            let sent = w.with_webview(move |wv| capture(wv, done));
            if let Err(e) = sent {
                let _ = tx.send(Err(e.to_string()));
            }
        })
        .build()
        .map_err(|e| calcifer_core::tr!("PDF 창을 만들지 못했어요: {e}", e = e))?;
    let got =
        tauri::async_runtime::spawn_blocking(move || rx.recv_timeout(Duration::from_secs(30)))
            .await
            .map_err(|e| e.to_string())?;
    let _ = win.close();
    match got {
        Ok(r) => r,
        Err(_) => Err(calcifer_core::tr!(
            "PDF 를 만드는 데 너무 오래 걸려요. 웹페이지로 내보내 주세요."
        )
        .into()),
    }
}

#[cfg(target_os = "macos")]
fn capture(
    wv: tauri::webview::PlatformWebview,
    tx: std::sync::mpsc::Sender<Result<Vec<u8>, String>>,
) {
    use block2::RcBlock;
    use objc2_foundation::{NSData, NSError};
    use objc2_web_kit::WKWebView;
    let ptr = wv.inner() as *const WKWebView;
    // 안전: Tauri 가 맥에서 넘겨주는 inner() 는 살아 있는 WKWebView 이고, 이 함수는 메인 스레드에서 불린다
    let web = unsafe { &*ptr };
    let block = RcBlock::new(move |data: *mut NSData, err: *mut NSError| {
        let r = if !data.is_null() {
            // 안전: 완료 처리기가 넘긴 NSData 는 이 처리기 안에서 살아 있다
            Ok(unsafe { (*data).to_vec() })
        } else if !err.is_null() {
            // 안전: 위와 같음
            Err(calcifer_core::tr!(
                "PDF 를 만들지 못했어요: {reason}",
                reason = unsafe { (*err).localizedDescription() }
            ))
        } else {
            Err(calcifer_core::tr!("PDF 를 만들지 못했어요.").into())
        };
        let _ = tx.send(r);
    });
    // 안전: 설정 없음(None)은 '창 내용 전체'라는 뜻이다
    unsafe { web.createPDFWithConfiguration_completionHandler(None, &block) };
}

/// data: 주소에 넣을 수 있게 바꾼다(글자·숫자·몇 기호 밖은 %XX)
#[cfg(target_os = "macos")]
fn percent(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~ ".contains(&b) {
            out.push(if b == b' ' { ' ' } else { b as char });
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out.replace(' ', "%20")
}

#[cfg(not(target_os = "macos"))]
pub async fn make(_app: &tauri::AppHandle, _html: &str) -> Result<Vec<u8>, String> {
    Err(calcifer_core::tr!("PDF 로 바로 내보내기는 맥에서만 돼요. 웹페이지로 내보낸 뒤 브라우저에서 인쇄 → PDF 로 저장해 주세요.").into())
}
