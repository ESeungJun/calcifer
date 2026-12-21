//! 앱 안 업데이트(이슈 251): 새 버전을 받아 서명을 확인하고 설치한 뒤 다시 켠다.
//!
//! - 받은 파일은 `updater.pub`(minisign 공개 키)로 서명을 확인한 뒤에만 설치한다. 확인은 tauri-plugin-updater 가 한다.
//! - 서명에 적힌 버전이 알려 준 버전과 같아야 한다(`requireSignedVersion`, tauri.conf.json). 목록(latest.json)은
//!   서명되지 않아서, 옛 버전 파일에 새 버전 번호를 붙여 내려가게 하는 길을 막는다.
//! - 공개 키가 비어 있으면(저장소 주인이 아직 키를 만들지 않음) 이 기능은 꺼져 있고, 화면은 예전처럼 릴리스 페이지를 연다.
//! - 다시 켜면 하던 일이 멈추므로, 일하는 중인 대화가 있으면 하지 않는다.
//! - 화면(JS)은 플러그인 명령을 직접 부르지 못한다(권한 목록에 넣지 않음). 이 파일의 명령만 쓴다.
use crate::commands::Core;
use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Error, Update, Updater, UpdaterExt};

/// 업데이트 서명 공개 키(`pnpm tauri signer generate` 의 .pub 내용). 비었으면 앱 안 업데이트를 끈다.
const PUBKEY: &str = include_str!("../updater.pub");

/// 받기·확인·설치에 한 번 실패하면 이번 실행 동안은 릴리스 페이지로 안내한다(같은 실패를 되풀이하지 않게)
static FAILED: AtomicBool = AtomicBool::new(false);

/// 뒤에서 받아 서명·버전까지 확인해 둔 새 버전(이슈 390). 디스크에 쓰지 않아 앱을 끄면 사라진다
/// (받아 둔 파일을 디스크에서 바꿔치기할 길을 만들지 않는다). 설치할 때 플러그인이 서명을 한 번 더 확인한다.
struct Ready {
    update: Update,
    bytes: Vec<u8>,
    /// 이 `Update` 를 만든 updater 의 끝날 때 정리가 돌았는지(Windows 설치본 실행 실패 처리)
    cleaned: Arc<AtomicBool>,
}
static READY: Mutex<Option<Ready>> = Mutex::new(None);
/// 미리 받기가 겹치지 않게(켤 때 확인과 '지금 확인'이 함께 올 수 있다)
static PREPARING: AtomicBool = AtomicBool::new(false);

fn ready() -> std::sync::MutexGuard<'static, Option<Ready>> {
    READY.lock().unwrap_or_else(|e| e.into_inner())
}

/// 받아 둔 버전을 화면이 본 버전에 써도 되는지. 화면이 버전을 모르면(옛 화면) 그대로 쓴다.
/// 다르면 받아 둔 것은 옛 버전이다: 버리고 새로 받는다(코드 리뷰: 1.3.0 단추로 1.2.0 이 깔림)
fn fits(ready: &str, expected: Option<&str>) -> bool {
    expected.is_none_or(|e| e == ready)
}

/// 받은 파일 자체가 잘못된 오류인지(서명·서명에 적힌 버전). 다시 받아도 같으므로 이번 실행에서는 멈춘다(보안 리뷰)
fn bad_file(e: &Error) -> bool {
    matches!(
        e,
        Error::Minisign(_)
            | Error::Base64(_)
            | Error::SignatureUtf8(_)
            | Error::SignedVersionMismatch { .. }
            | Error::MissingSignedVersion
    )
}

/// 미리 받기를 끝낼 때(오류·패닉 포함) '받는 중'을 푼다(코드 리뷰)
struct Preparing;
impl Drop for Preparing {
    fn drop(&mut self) {
        PREPARING.store(false, Ordering::SeqCst);
    }
}

pub fn pubkey() -> Option<&'static str> {
    let k = PUBKEY.trim();
    (!k.is_empty()).then_some(k)
}

/// 플러그인. 공개 키가 있을 때만 넣는다(없으면 설정의 빈 키로 남아 무엇도 설치하지 못한다).
pub fn plugin<R: tauri::Runtime>() -> tauri::plugin::TauriPlugin<R, tauri_plugin_updater::Config> {
    let b = tauri_plugin_updater::Builder::new();
    match pubkey() {
        Some(k) => b.pubkey(k),
        None => b,
    }
    .build()
}

/// 받는 중 알림(update-progress)
#[derive(Clone, Serialize)]
struct Progress {
    got: u64,
    total: Option<u64>,
}

/// 오류를 화면 글로. 서명·버전 문제는 설치하지 않았다고 분명히 알린다.
fn plain(e: &Error) -> String {
    match e {
        Error::Minisign(_) | Error::Base64(_) | Error::SignatureUtf8(_) => calcifer_core::tr!(
            "받은 파일의 서명이 맞지 않아 설치하지 않았어요. 릴리스 페이지에서 직접 받아 주세요."
        )
        .into(),
        Error::SignedVersionMismatch { .. } | Error::MissingSignedVersion => calcifer_core::tr!(
            "받은 파일이 알려 준 버전과 달라 설치하지 않았어요. 릴리스 페이지에서 직접 받아 주세요."
        )
        .into(),
        Error::Reqwest(_) | Error::Network(_) => {
            calcifer_core::tr!("새 버전을 받지 못했어요. 인터넷 연결을 확인하고 다시 해 주세요.")
                .into()
        }
        Error::ReleaseNotFound | Error::TargetNotFound(_) | Error::TargetsNotFound(_) => {
            calcifer_core::tr!(
                "이 컴퓨터에 맞는 업데이트 파일이 아직 없어요. 릴리스 페이지에서 직접 받아 주세요."
            )
            .into()
        }
        other => calcifer_core::tr!("업데이트하지 못했어요: {other}", other),
    }
}

/// 앱 안에서 업데이트할 수 있는지(공개 키가 있는지). 아니면 화면은 릴리스 페이지를 연다.
#[tauri::command]
pub fn update_can_install() -> bool {
    pubkey().is_some() && !FAILED.load(Ordering::Relaxed)
}

/// 받기·확인·설치 실패: 쉬운 말로 바꾸고, 화면이 다시 물으면 릴리스 페이지로 안내하게 한다
fn failed(e: Error) -> String {
    FAILED.store(true, Ordering::Relaxed);
    plain(&e)
}

/// 받기 한 번에 쓰는 시간 한도. 느린 연결에서도 앱 파일(수십 MB)을 받을 만큼 넉넉히 두되, 연결이 멈추면
/// 화면이 '받는 중'에 영영 머물지 않게 한다(코드 리뷰).
const LIMIT: Duration = Duration::from_secs(15 * 60);

fn busy_note(n: usize) -> String {
    calcifer_core::tr!(
        "{n}개 대화가 작업 중이에요. 다시 켜면 하던 일이 멈춰서, 끝난 뒤 업데이트해 주세요.",
        n
    )
}

/// 받은 바이트를 정수 %(모르면 1MB 단위)가 바뀔 때만 알린다. 조각마다 보내면 수천 번 화면에 간다(코드 리뷰).
fn step(got: u64, total: Option<u64>) -> u64 {
    match total {
        Some(t) if t > 0 => got.saturating_mul(100) / t,
        _ => got / (1024 * 1024),
    }
}

/// updater 를 만든다. 끝날 때 정리가 돌았는지를 함께 돌려준다.
/// Windows 는 설치본을 띄운 뒤 플러그인이 곧바로 process::exit 해서 RunEvent::Exit 가 오지 않는다.
/// 그 전에 보통 종료와 같은 정리를 돌려 기록 잠금이 남지 않게 한다(코드 리뷰: 다음 실행이 막힘)
/// 플러그인 기본값(cleanup_before_exit: 트레이 아이콘·창 정리)을 덮어쓰므로 함께 부른다(2회차 리뷰)
fn updater(app: &AppHandle) -> Result<(Updater, Arc<AtomicBool>), Error> {
    let h = app.clone();
    let cleaned = Arc::new(AtomicBool::new(false));
    let mark = cleaned.clone();
    let up = app
        .updater_builder()
        .timeout(LIMIT)
        .on_before_exit(move || {
            mark.store(true, Ordering::SeqCst);
            crate::shutdown(&h);
            h.cleanup_before_exit();
        })
        .build()?;
    Ok((up, cleaned))
}

/// 새 버전을 뒤에서 받아 서명·버전을 확인해 둔다(이슈 390). 받아 둔 버전을 돌려주고, 새 버전이 없거나
/// 앱 안 설치를 못 쓰면 None. 실패는 화면이 조용히 넘기고 FAILED 를 켜지 않는다(잠깐 끊긴 인터넷으로
/// 단추가 릴리스 페이지 안내로 바뀌지 않게). 진행 알림은 보내지 않는다(받는 중 단추를 막지 않게).
#[tauri::command]
pub async fn update_prepare(app: AppHandle) -> Result<Option<String>, String> {
    if pubkey().is_none() || FAILED.load(Ordering::Relaxed) {
        return Ok(None);
    }
    if PREPARING.swap(true, Ordering::SeqCst) {
        return Ok(None);
    }
    let _done = Preparing;
    // 네트워크 오류는 조용히 넘기고, 잘못된 파일이면 이번 실행 동안 다시 받지 않는다(보안 리뷰)
    prepare(&app)
        .await
        .map_err(|e| if bad_file(&e) { failed(e) } else { plain(&e) })
}

/// 받아 둔 버전(받지 않음). 설치를 거절당한 뒤 화면이 단추 글을 맞출 때 쓴다(코드 리뷰)
#[tauri::command]
pub fn update_ready_version() -> Option<String> {
    ready().as_ref().map(|r| r.update.version.clone())
}

/// 받아 둔 새 버전을 버린다('새 버전 미리 받아 두기'를 끌 때, 코드 리뷰)
#[tauri::command]
pub fn update_discard() {
    *ready() = None;
}

async fn prepare(app: &AppHandle) -> Result<Option<String>, Error> {
    let (up, cleaned) = updater(app)?;
    let Some(u) = up.check().await? else {
        return Ok(None);
    };
    let version = u.version.clone();
    if ready()
        .as_ref()
        .is_some_and(|r| r.update.version == version)
    {
        return Ok(Some(version));
    }
    // download 는 받은 파일의 서명·서명에 적힌 버전을 확인한 뒤에만 돌려준다
    let bytes = u.download(|_, _| {}, || {}).await?;
    *ready() = Some(Ready {
        update: u,
        bytes,
        cleaned,
    });
    Ok(Some(version))
}

/// 새 버전을 받아 서명을 확인하고 설치한 뒤 다시 켠다.
/// 받는 동안 새 대화가 시작될 수 있어(예약·보내기), 설치 직전에 한 번 더 확인한다(코드 리뷰).
/// `expected`: 화면이 보여 준 새 버전. 받아 둔 것과 다르면 받아 둔 것을 버리고 새로 받는다.
#[tauri::command]
pub async fn update_install(app: AppHandle, expected: Option<String>) -> Result<(), String> {
    pubkey().ok_or(calcifer_core::tr!(
        "이 버전은 앱 안 업데이트를 쓰지 않아요. 릴리스 페이지에서 받아 주세요."
    ))?;
    let busy = app.state::<Core>().running();
    if busy > 0 {
        return Err(busy_note(busy));
    }
    // 뒤에서 받는 중이면 끝나기를 기다려 이어서 쓴다: 같은 파일을 두 번 받지 않게(코드 리뷰)
    let start = std::time::Instant::now();
    while PREPARING.load(Ordering::SeqCst) && start.elapsed() < LIMIT {
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    // 미리 받아 둔 것이 화면의 버전과 같으면 받기를 건너뛴다(이슈 390)
    let kept = ready().take();
    if let Some(r) = kept
        && fits(&r.update.version, expected.as_deref())
    {
        return finish(&app, r.update, r.bytes, r.cleaned);
    }
    let (up, cleaned) = updater(&app).map_err(failed)?;
    let Some(u) = up.check().await.map_err(failed)? else {
        // 새 버전이 있다고 알렸는데 목록이 아니라고 하면 이번 실행에서는 릴리스 페이지로 넘긴다
        FAILED.store(true, Ordering::Relaxed);
        return Err(calcifer_core::tr!(
            "앱 안에서 받을 새 버전을 찾지 못했어요. 릴리스 페이지에서 받아 주세요."
        )
        .into());
    };
    let (mut got, mut last) = (0u64, u64::MAX);
    let tell = app.clone();
    let bytes = u
        .download(
            move |n, total| {
                got += n as u64;
                let now = step(got, total);
                if now != last {
                    last = now;
                    let _ = tell.emit("update-progress", Progress { got, total });
                }
            },
            || {},
        )
        .await
        .map_err(failed)?;
    finish(&app, u, bytes, cleaned)
}

/// 일하는 대화를 한 번 더 확인하고(받는 동안 예약·보내기로 시작됐을 수 있다, 코드 리뷰) 설치한 뒤 다시 켠다
fn finish(
    app: &AppHandle,
    u: Update,
    bytes: Vec<u8>,
    cleaned: Arc<AtomicBool>,
) -> Result<(), String> {
    let busy = app.state::<Core>().running();
    if busy > 0 {
        // 받은 파일은 버리지 않고 다시 둔다: 일이 끝나면 받지 않고 바로 설치한다
        *ready() = Some(Ready {
            update: u,
            bytes,
            cleaned,
        });
        return Err(busy_note(busy));
    }
    if let Err(e) = u.install(bytes) {
        // Windows: 정리(잠금 놓기·대화 멈춤)를 마친 뒤 설치본 실행이 실패했다. 이대로 쓰면 잠금 없이 기록을
        // 쓰게 되므로 알리고 끝낸다(2회차 리뷰). 다시 켜면 잠금을 새로 잡는다
        if cleaned.load(Ordering::SeqCst) {
            use tauri_plugin_dialog::DialogExt;
            app.dialog()
                .message(calcifer_core::tr!(
                    "{reason} Calcifer 를 다시 켜 주세요.",
                    reason = plain(&e)
                ))
                .title(calcifer_core::tr!("업데이트를 시작하지 못했어요"))
                .blocking_show();
            app.exit(0);
        }
        return Err(failed(e));
    }
    app.restart()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 받아 둔 버전은 화면이 본 버전과 같을 때만 쓴다(이슈 390 코드 리뷰)
    #[test]
    fn ready_must_match_shown_version() {
        assert!(fits("1.3.0", Some("1.3.0")));
        assert!(!fits("1.2.0", Some("1.3.0")));
        assert!(fits("1.2.0", None));
    }

    /// 잘못된 파일 오류만 이번 실행을 멈추고, 네트워크 오류는 넘긴다(보안 리뷰)
    #[test]
    fn only_bad_files_stop_preparing() {
        assert!(bad_file(&Error::MissingSignedVersion));
        assert!(!bad_file(&Error::ReleaseNotFound));
    }

    const TEST_PUB: &str = include_str!("../tests-data/updater/test.pub");
    const FIXTURE: &[u8] = include_bytes!("../tests-data/updater/fixture.bin");
    /// 시험용 일회 키로 fixture.bin 을 `--app-version 99.0.0` 으로 서명한 것(개인 키는 버렸다)
    const SIG: &str = include_str!("../tests-data/updater/fixture.bin.sig");

    fn update(version: &str) -> tauri_plugin_updater::Update {
        let mut ctx = tauri::test::mock_context(tauri::test::noop_assets());
        // 실제 설정(tauri.conf.json 의 plugins.updater)에 시험용 공개 키만 바꿔 넣는다
        let conf: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let mut updater = conf["plugins"]["updater"].clone();
        assert_eq!(
            updater["requireSignedVersion"], true,
            "버전 묶기를 꺼 두면 안 돼요"
        );
        updater["pubkey"] = TEST_PUB.trim().into();
        ctx.config_mut().plugins.0.insert("updater".into(), updater);
        let app = tauri::test::mock_builder()
            .plugin(tauri_plugin_updater::Builder::new().build())
            .build(ctx)
            .unwrap();
        let up = app.updater().unwrap();
        let mut platforms = serde_json::Map::new();
        for t in [
            "darwin-aarch64",
            "darwin-x86_64",
            "windows-x86_64",
            "linux-x86_64",
        ] {
            platforms.insert(
                t.into(),
                serde_json::json!({ "signature": SIG.trim(), "url": "https://github.com/ESeungJun/calcifer/releases/download/v99.0.0/x" }),
            );
        }
        up.restore_update(serde_json::json!({ "version": version, "platforms": platforms }))
            .unwrap()
            .expect("시험 버전이 지금 버전보다 새것이어야 해요")
    }

    #[test]
    fn signed_file_passes() {
        update("99.0.0").verify(FIXTURE).unwrap();
    }

    /// 서명이 틀린 파일은 설치하지 않는다(완료 기준 "서명 틀림")
    #[test]
    fn wrong_signature_is_refused() {
        let mut other = FIXTURE.to_vec();
        other.push(b'!');
        let e = update("99.0.0").verify(&other).unwrap_err();
        assert!(plain(&e).contains("서명이 맞지 않아"), "{e}");
    }

    #[test]
    fn progress_steps_only_when_percent_changes() {
        assert_eq!(step(0, Some(1000)), 0);
        assert_eq!(step(9, Some(1000)), 0);
        assert_eq!(step(10, Some(1000)), 1);
        assert_eq!(step(1000, Some(1000)), 100);
        // 크기를 모르면 1MB 단위
        assert_eq!(step(1024 * 1024 - 1, None), 0);
        assert_eq!(step(3 * 1024 * 1024, Some(0)), 3);
    }

    /// 옛 버전 파일에 새 버전 번호를 붙여도 설치하지 않는다.
    /// restore_update 는 설정과 상관없이 버전 묶기를 켠다. 실제 경로(check)가 켜는지는 위 설정 단언
    /// (`requireSignedVersion == true`)이 지킨다(코드 리뷰)
    #[test]
    fn version_must_match_the_signature() {
        let e = update("99.0.1").verify(FIXTURE).unwrap_err();
        assert!(plain(&e).contains("버전과 달라"), "{e}");
    }

    #[test]
    fn off_without_a_public_key() {
        // 저장소의 updater.pub 가 비어 있으면 꺼져 있다(키는 저장소 주인이 넣는다)
        assert_eq!(update_can_install(), pubkey().is_some());
        // 한 번 실패하면 이번 실행 동안은 꺼진다
        let _ = failed(Error::ReleaseNotFound);
        assert!(!update_can_install());
    }
}
