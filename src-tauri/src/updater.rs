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
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Error, Update, Updater, UpdaterExt};

/// 업데이트 서명 공개 키(`pnpm tauri signer generate` 의 .pub 내용). 비었으면 앱 안 업데이트를 끈다.
const PUBKEY: &str = include_str!("../updater.pub");

/// 받는 크기 상한(이슈 396). 받을 주소를 적은 목록은 서명되지 않아, 목록이 바뀌면 끝없는 응답으로 메모리를 채울 수 있다.
/// 지금 앱 파일은 5MB 가 안 된다(2.0.0).
const MAX_BYTES: u64 = 300 * 1024 * 1024;

/// 뒤에서 받아 서명·버전까지 확인해 둔 새 버전(이슈 390). 디스크에 쓰지 않아 앱을 끄면 사라진다
/// (받아 둔 파일을 디스크에서 바꿔치기할 길을 만들지 않는다). 설치할 때 플러그인이 서명을 한 번 더 확인한다.
struct Ready {
    update: Update,
    bytes: Vec<u8>,
    /// 이 `Update` 를 만든 updater 의 끝날 때 정리가 돌았는지(Windows 설치본 실행 실패 처리)
    cleaned: Arc<AtomicBool>,
}

trait Versioned {
    fn version(&self) -> &str;
}
impl Versioned for Ready {
    fn version(&self) -> &str {
        &self.update.version
    }
}

/// 이번 실행의 업데이트 상태(이슈 398). 받는 중·설치 중은 `Slot::gate` 를 쥔 것으로 나타낸다:
/// 받는 동안에도 먼저 받아 둔 것은 그대로 쓸 수 있어 상태 값으로 덮지 않는다.
enum State<T> {
    Idle,
    /// 받아서 확인까지 마친 새 버전
    Ready(T),
    /// 받기·확인·설치에 한 번 실패함. 이번 실행 동안은 더 받지 않고 릴리스 페이지로 안내한다(같은 실패를
    /// 되풀이하지 않게). 먼저 받아 확인해 둔 것이 있으면 그것은 여전히 설치할 수 있다(코드 리뷰)
    Failed(Option<T>),
}

/// 설치할 차례에 할 일
#[derive(Debug, PartialEq)]
enum Turn<T> {
    /// 받아 둔 것을 설치한다
    Kept(T),
    /// 새로 받는다
    Fetch,
    /// 이번 실행에서 이미 실패했다: 받지 않고 릴리스 페이지로 안내한다
    Stop,
}

/// 미리 받기에서 나온 것
enum Got<T> {
    /// 새 버전이 없다
    Nothing,
    /// 이미 받아 둔 버전이 가장 새것이다
    Kept,
    New(T),
}

struct Slot<T> {
    state: Mutex<State<T>>,
    /// 받기·설치는 한 번에 하나. 설치는 도는 받기가 끝나기를 여기서 기다려 이어서 쓴다
    gate: tokio::sync::Mutex<()>,
}

static SLOT: Slot<Ready> = Slot::new();

impl<T> Slot<T> {
    const fn new() -> Self {
        Slot {
            state: Mutex::new(State::Idle),
            gate: tokio::sync::Mutex::const_new(()),
        }
    }

    fn state(&self) -> MutexGuard<'_, State<T>> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn set(&self, next: State<T>) {
        *self.state() = next;
    }

    fn is_failed(&self) -> bool {
        matches!(*self.state(), State::Failed(_))
    }

    /// 받아 둔 것을 꺼낸다. 실패 표시는 남는다
    fn take(&self) -> Option<T> {
        let mut st = self.state();
        match std::mem::replace(&mut *st, State::Idle) {
            State::Ready(t) => Some(t),
            State::Failed(t) => {
                *st = State::Failed(None);
                t
            }
            State::Idle => None,
        }
    }

    /// 받아 둔 것만 버린다. 실패 표시는 남긴다
    fn discard(&self) {
        self.take();
    }

    /// 꺼낸 것을 다시 둔다. 실패 표시는 남긴다
    fn put_back(&self, t: T) {
        let mut st = self.state();
        *st = match *st {
            State::Failed(_) => State::Failed(Some(t)),
            _ => State::Ready(t),
        };
    }

    /// 실패를 표시한다. 받아 둔 것은 남긴다
    fn fail(&self) {
        let kept = self.take();
        self.set(State::Failed(kept));
    }
}

impl<T: Versioned> Slot<T> {
    fn version(&self) -> Option<String> {
        match &*self.state() {
            State::Ready(t) | State::Failed(Some(t)) => Some(t.version().to_string()),
            _ => None,
        }
    }

    /// 뒤에서 미리 받는다. 이미 받거나 설치하는 중이거나 이번 실행에서 실패했으면 하지 않는다.
    /// `fetch` 는 받아 둔 것(`version`)보다 새것이 있을 때만 받는다. 비교는 목록을 확인한 뒤에 한다:
    /// 확인하는 사이 받아 둔 것이 버려질 수 있다(코드 리뷰)
    async fn prepare<E, F: Future<Output = Result<Got<T>, E>>>(
        &self,
        bad: impl Fn(&E) -> bool,
        fetch: impl FnOnce() -> F,
    ) -> Result<Option<String>, E> {
        let Ok(_gate) = self.gate.try_lock() else {
            return Ok(None);
        };
        if self.is_failed() {
            return Ok(None);
        }
        match fetch().await {
            Ok(Got::Nothing) => Ok(None),
            Ok(Got::Kept) => Ok(self.version()),
            Ok(Got::New(t)) => {
                let v = t.version().to_string();
                self.set(State::Ready(t));
                Ok(Some(v))
            }
            Err(e) => {
                // 네트워크 오류는 조용히 넘기고, 잘못된 파일이면 이번 실행 동안 다시 받지 않는다(보안 리뷰)
                if bad(&e) {
                    self.fail();
                }
                Err(e)
            }
        }
    }

    /// 설치할 차례를 잡는다. 도는 받기가 있으면 끝나기를 기다리고, 받아 둔 것이 화면의 버전과 같으면 함께 준다.
    /// 다르면 옛 버전이니 버린다. 돌려준 열쇠를 쥔 동안 다른 받기·설치는 시작하지 않는다
    async fn begin(&self, expected: Option<&str>) -> (tokio::sync::MutexGuard<'_, ()>, Turn<T>) {
        let gate = self.gate.lock().await;
        let turn = match self.take().filter(|t| fits(t.version(), expected)) {
            Some(t) => Turn::Kept(t),
            None if self.is_failed() => Turn::Stop,
            None => Turn::Fetch,
        };
        (gate, turn)
    }
}

/// 업데이트가 안 된 까닭
#[derive(Debug)]
enum Fail {
    Up(Error),
    /// 받는 크기가 상한을 넘었다
    TooBig,
    /// 시간 한도 안에 다 받지 못했다
    Slow,
}
impl From<Error> for Fail {
    fn from(e: Error) -> Self {
        Fail::Up(e)
    }
}

/// 받아 둔 버전을 화면이 본 버전에 써도 되는지. 화면이 버전을 모르면(옛 화면) 그대로 쓴다.
/// 다르면 받아 둔 것은 옛 버전이다: 버리고 새로 받는다(코드 리뷰: 1.3.0 단추로 1.2.0 이 깔림)
fn fits(ready: &str, expected: Option<&str>) -> bool {
    expected.is_none_or(|e| e == ready)
}

/// 받은 파일 자체가 잘못된 오류인지(서명·서명에 적힌 버전·크기). 다시 받아도 같으므로 이번 실행에서는 멈춘다(보안 리뷰)
fn bad_file(e: &Fail) -> bool {
    matches!(
        e,
        Fail::TooBig
            | Fail::Up(
                Error::Minisign(_)
                    | Error::Base64(_)
                    | Error::SignatureUtf8(_)
                    | Error::SignedVersionMismatch { .. }
                    | Error::MissingSignedVersion
            )
    )
}

/// 새 버전 파일을 받아 서명·버전을 확인한다. `max` 를 넘으면 받기를 그 자리에서 버린다(이슈 396).
/// `within` 안에 끝나지 않아도 버린다: 플러그인은 `check` 가 돌려준 `Update` 에 시간 한도를 넘기지 않아(2.14.1),
/// 답을 멈춘 서버가 있으면 `gate` 를 쥔 채 영영 기다렸다(보안 점검).
/// 플러그인의 받기는 조각 알림에서 멈출 수 없어, 넘은 것을 알려 받는 일(future)을 통째로 놓는다. 더 오는 것이 있으면 연결이
/// 닫힌다(아무것도 안 오는 연결은 상대가 끊을 때까지 남지만 메모리를 쓰지 않는다).
/// 놓는 때는 다음 조각을 기다리는 틈이다. 연결이 다른 스레드에서 돌면 조각이 늘 준비돼 있어 그 틈이 없었다(상한의 백 배
/// 넘게 받기도 함). 그래서 받는 일과 연결을 한 스레드에서 번갈아 돌린다: 조각마다 틈이 난다.
async fn fetch(
    u: &Update,
    max: u64,
    within: Duration,
    on: impl FnMut(u64, Option<u64>),
) -> Result<Vec<u8>, Fail> {
    tokio::task::block_in_place(|| {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(Error::from)?
            .block_on(fetch_here(u, max, within, on))
    })
}

async fn fetch_here(
    u: &Update,
    max: u64,
    within: Duration,
    mut on: impl FnMut(u64, Option<u64>),
) -> Result<Vec<u8>, Fail> {
    let over = tokio::sync::Notify::new();
    let big = AtomicBool::new(false);
    let mut got = 0u64;
    let down = u.download(
        |n, total| {
            got += n as u64;
            if got > max || total.is_some_and(|t| t > max) {
                big.store(true, Ordering::Relaxed);
                over.notify_one();
            } else {
                on(got, total);
            }
        },
        || {},
    );
    tokio::select! {
        biased;
        () = over.notified() => Err(Fail::TooBig),
        () = tokio::time::sleep(within) => Err(Fail::Slow),
        // 넘은 바로 그때 받기가 끝나거나 끊기면 이쪽이 먼저 온다
        r = down => if big.load(Ordering::Relaxed) { Err(Fail::TooBig) } else { Ok(r?) },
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
fn plain(e: &Fail) -> String {
    let e = match e {
        Fail::Up(e) => e,
        Fail::Slow => {
            return calcifer_core::tr!(
                "새 버전을 받지 못했어요. 인터넷 연결을 확인하고 다시 해 주세요."
            )
            .into();
        }
        Fail::TooBig => {
            return calcifer_core::tr!(
                "받는 파일이 너무 커서 그만뒀어요. 릴리스 페이지에서 직접 받아 주세요."
            )
            .into();
        }
    };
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
    pubkey().is_some() && !SLOT.is_failed()
}

/// 받기·확인·설치 실패: 쉬운 말로 바꾸고, 화면이 다시 물으면 릴리스 페이지로 안내하게 한다
fn failed(e: impl Into<Fail>) -> String {
    SLOT.fail();
    plain(&e.into())
}

/// 받기 한 번에 쓰는 시간 한도. 느린 연결에서도 앱 파일(수 MB)을 받을 만큼 넉넉히 두되, 연결이 멈추면
/// 화면이 '받는 중'에 영영 머물지 않게 한다(코드 리뷰).
const LIMIT: Duration = Duration::from_secs(15 * 60);

fn not_here() -> String {
    calcifer_core::tr!("앱 안에서 받을 새 버전을 찾지 못했어요. 릴리스 페이지에서 받아 주세요.")
        .into()
}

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
/// 앱 안 설치를 못 쓰면 None. 실패는 화면이 조용히 넘기고 상태를 Failed 로 두지 않는다(잠깐 끊긴 인터넷으로
/// 단추가 릴리스 페이지 안내로 바뀌지 않게). 진행 알림은 보내지 않는다(받는 중 단추를 막지 않게).
#[tauri::command]
pub async fn update_prepare(app: AppHandle) -> Result<Option<String>, String> {
    if pubkey().is_none() {
        return Ok(None);
    }
    SLOT.prepare(bad_file, || prepare(&app))
        .await
        .map_err(|e| plain(&e))
}

/// 받아 둔 버전(받지 않음). 설치를 거절당한 뒤 화면이 단추 글을 맞출 때 쓴다(코드 리뷰)
#[tauri::command]
pub fn update_ready_version() -> Option<String> {
    SLOT.version()
}

/// 받아 둔 새 버전을 버린다('새 버전 미리 받아 두기'를 끌 때, 코드 리뷰)
#[tauri::command]
pub fn update_discard() {
    SLOT.discard();
}

async fn prepare(app: &AppHandle) -> Result<Got<Ready>, Fail> {
    let (up, cleaned) = updater(app)?;
    let Some(u) = up.check().await? else {
        return Ok(Got::Nothing);
    };
    if SLOT.version().as_deref() == Some(u.version.as_str()) {
        return Ok(Got::Kept);
    }
    let bytes = fetch(&u, MAX_BYTES, LIMIT, |_, _| {}).await?;
    Ok(Got::New(Ready {
        update: u,
        bytes,
        cleaned,
    }))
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
    // 뒤에서 받는 중이면 끝나기를 기다려 이어서 쓴다: 같은 파일을 두 번 받지 않게(코드 리뷰).
    // 미리 받아 둔 것이 화면의 버전과 같으면 받기를 건너뛴다(이슈 390)
    let (_gate, turn) = SLOT.begin(expected.as_deref()).await;
    match turn {
        Turn::Kept(r) => return finish(&app, r),
        Turn::Stop => return Err(not_here()),
        Turn::Fetch => {}
    }
    let (up, cleaned) = updater(&app).map_err(failed)?;
    let Some(u) = up.check().await.map_err(failed)? else {
        // 새 버전이 있다고 알렸는데 목록이 아니라고 하면 이번 실행에서는 릴리스 페이지로 넘긴다
        SLOT.fail();
        return Err(not_here());
    };
    let mut last = u64::MAX;
    let bytes = fetch(&u, MAX_BYTES, LIMIT, |got, total| {
        let now = step(got, total);
        if now != last {
            last = now;
            let _ = app.emit("update-progress", Progress { got, total });
        }
    })
    .await
    .map_err(failed)?;
    finish(
        &app,
        Ready {
            update: u,
            bytes,
            cleaned,
        },
    )
}

/// 일하는 대화를 한 번 더 확인하고(받는 동안 예약·보내기로 시작됐을 수 있다, 코드 리뷰) 설치한 뒤 다시 켠다
fn finish(app: &AppHandle, r: Ready) -> Result<(), String> {
    let busy = app.state::<Core>().running();
    if busy > 0 {
        // 받은 파일은 버리지 않고 다시 둔다: 일이 끝나면 받지 않고 바로 설치한다
        SLOT.put_back(r);
        return Err(busy_note(busy));
    }
    if let Err(e) = r.update.install(&r.bytes) {
        // Windows: 정리(잠금 놓기·대화 멈춤)를 마친 뒤 설치본 실행이 실패했다. 이대로 쓰면 잠금 없이 기록을
        // 쓰게 되므로 알리고 끝낸다(2회차 리뷰). 다시 켜면 잠금을 새로 잡는다
        let e = Fail::from(e);
        if r.cleaned.load(Ordering::SeqCst) {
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
        assert!(bad_file(&Error::MissingSignedVersion.into()));
        assert!(bad_file(&Fail::TooBig));
        assert!(!bad_file(&Error::ReleaseNotFound.into()));
    }

    const TEST_PUB: &str = include_str!("../tests-data/updater/test.pub");
    const FIXTURE: &[u8] = include_bytes!("../tests-data/updater/fixture.bin");
    /// 시험용 일회 키로 fixture.bin 을 `--app-version 99.0.0` 으로 서명한 것(개인 키는 버렸다)
    const SIG: &str = include_str!("../tests-data/updater/fixture.bin.sig");

    fn update(version: &str) -> tauri_plugin_updater::Update {
        update_from(
            version,
            "https://github.com/ESeungJun/calcifer/releases/download/v99.0.0/x",
        )
    }

    fn update_from(version: &str, url: &str) -> tauri_plugin_updater::Update {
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
                serde_json::json!({ "signature": SIG.trim(), "url": url }),
            );
        }
        up.restore_update(serde_json::json!({ "version": version, "platforms": platforms }))
            .unwrap()
            .expect("시험 버전이 지금 버전보다 새것이어야 해요")
    }

    /// 플러그인(2.14.1)이 쓰는 제공자와 같게 둔다. 시험은 http 라 실제 암호화는 하지 않는다
    #[allow(deprecated)]
    fn rustls_provider() {
        let _ = rustls::crypto::ring::default_provider().install_default();
    }

    /// 한 번만 답하는 가짜 배포처. `len` 이 있으면 Content-Length 로 알리고, `endless` 면 끊길 때까지 계속 보낸다.
    /// 보낸 바이트 수를 돌려준다
    fn serve(
        len: Option<u64>,
        body: &'static [u8],
        endless: bool,
    ) -> (String, std::thread::JoinHandle<u64>) {
        use std::io::{Read, Write};
        rustls_provider();
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/x", l.local_addr().unwrap());
        let t = std::thread::spawn(move || {
            let (mut c, _) = l.accept().unwrap();
            let _ = c.read(&mut [0; 4096]);
            let len = len.map_or(String::new(), |n| format!("Content-Length: {n}\r\n"));
            let _ = write!(c, "HTTP/1.1 200 OK\r\n{len}Connection: close\r\n\r\n");
            let mut sent = 0;
            loop {
                if c.write_all(body).is_err() {
                    return sent;
                }
                sent += body.len() as u64;
                if !endless {
                    return sent;
                }
            }
        });
        (url, t)
    }

    /// 상한 넘으면 멈춤(이슈 396): 크기를 알리지 않고 끝없이 보내도, 크다고 알리기만 해도 받지 않는다
    #[test]
    fn too_big_download_is_stopped() {
        static CHUNK: [u8; 64 * 1024] = [7; 64 * 1024];
        const MAX: u64 = 1024 * 1024;
        // 상한이 깨지면 끝없이 받지 않고 여기서 실패로 끝난다
        const SOON: Duration = Duration::from_secs(20);
        let (url, sent) = serve(None, &CHUNK, true);
        let u = update_from("99.0.0", &url);
        let mut seen = 0;
        let r = tauri::async_runtime::block_on(fetch(&u, MAX, SOON, |got, _| seen = got));
        assert!(matches!(r, Err(Fail::TooBig)), "{r:?}");
        assert!(seen <= MAX);
        // 연결이 닫혀 보내는 쪽도 멈춘다(소켓 완충만큼은 더 나갈 수 있다)
        assert!(sent.join().unwrap() < 32 * MAX);

        let (url, sent) = serve(Some(MAX * 10), &CHUNK, false);
        let mut told = false;
        let r = tauri::async_runtime::block_on(fetch(
            &update_from("99.0.0", &url),
            MAX,
            SOON,
            |_, _| told = true,
        ));
        assert!(matches!(r, Err(Fail::TooBig)), "{r:?}");
        assert!(!told, "크다고 알린 파일은 첫 조각에서 그만둬요");
        sent.join().unwrap();
        assert!(plain(&Fail::TooBig).contains("너무 커서"));
    }

    /// 머리만 보내고 멈춘 서버는 시간 한도에서 버린다(보안 점검). 네트워크 문제라 이번 실행을 멈추지는 않는다
    #[test]
    fn stalled_download_is_dropped() {
        rustls_provider();
        // 컴퓨터가 바쁘면 첫 조각을 받기 전에 한도가 지나기도 한다. 그때는 한도를 늘려 다시 본다
        let seen = [3, 10, 30].into_iter().find_map(|secs| {
            let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let u = update_from("99.0.0", &format!("http://{}/x", l.local_addr().unwrap()));
            let (done, hold) = std::sync::mpsc::channel::<()>();
            std::thread::spawn(move || {
                use std::io::{Read, Write};
                let (mut c, _) = l.accept().unwrap();
                let _ = c.read(&mut [0; 4096]);
                let _ = c.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\nabc");
                // 받기가 끝날 때까지 아무것도 보내지 않고 연결을 쥐고 있는다
                let _ = hold.recv_timeout(Duration::from_secs(60));
            });
            let mut seen = 0;
            let wait = Duration::from_secs(secs);
            let r = tauri::async_runtime::block_on(fetch(&u, MAX_BYTES, wait, |got, _| seen = got));
            assert!(matches!(r, Err(Fail::Slow)), "{r:?}");
            drop(done);
            (seen > 0).then_some(seen)
        });
        assert_eq!(seen, Some(3), "받다가 멈춘 것이어야 해요");
        assert!(!bad_file(&Fail::Slow));
    }

    /// 정상 파일 받기(이슈 396): 상한 안이면 진행을 알리고 서명까지 확인해 돌려준다. 바뀐 파일은 거절한다
    #[test]
    fn normal_download_passes_and_is_verified() {
        let n = FIXTURE.len() as u64;
        let (url, sent) = serve(Some(n), FIXTURE, false);
        let mut last = (0, None);
        let r = tauri::async_runtime::block_on(fetch(
            &update_from("99.0.0", &url),
            n,
            LIMIT,
            |got, total| last = (got, total),
        ));
        assert_eq!(r.unwrap(), FIXTURE);
        assert_eq!(last, (n, Some(n)));
        sent.join().unwrap();

        let (url, sent) = serve(None, b"not the app", false);
        let r = tauri::async_runtime::block_on(fetch(
            &update_from("99.0.0", &url),
            MAX_BYTES,
            LIMIT,
            |_, _| {},
        ));
        assert!(matches!(r, Err(Fail::Up(Error::Minisign(_)))), "{r:?}");
        sent.join().unwrap();
    }

    impl Versioned for &'static str {
        fn version(&self) -> &str {
            self
        }
    }
    fn never(_: &()) -> bool {
        false
    }

    /// 받는 중 설치는 이어받음(이슈 398): 도는 받기가 끝나기를 기다려 그 파일을 쓰고, 설치하는 동안 새로 받지 않는다
    #[test]
    fn install_waits_for_the_running_download() {
        tauri::async_runtime::block_on(async {
            let slot: Slot<&'static str> = Slot::new();
            let (go, wait) = tokio::sync::oneshot::channel::<()>();
            let download = slot.prepare(never, || async move {
                wait.await.unwrap();
                Ok(Got::New("1.3.0"))
            });
            let install = async {
                tokio::task::yield_now().await;
                assert_eq!(
                    slot.prepare(never, || async { panic!("겹쳐 받아요") })
                        .await,
                    Ok(None)
                );
                let begin = slot.begin(Some("1.3.0"));
                tokio::pin!(begin);
                // 받는 중에는 기다린다
                tokio::select! {
                    biased;
                    _ = &mut begin => panic!("받기가 끝나기 전에 시작했어요"),
                    () = tokio::task::yield_now() => {}
                }
                go.send(()).unwrap();
                let (_gate, turn) = begin.await;
                assert_eq!(turn, Turn::Kept("1.3.0"));
                assert_eq!(slot.version(), None, "꺼내 갔으면 남지 않아요");
                assert_eq!(
                    slot.prepare(never, || async { panic!("설치 중에 받아요") })
                        .await,
                    Ok(None)
                );
            };
            let (got, ()) = tokio::join!(download, install);
            assert_eq!(got, Ok(Some("1.3.0".into())));
        });
    }

    /// 버전이 다르면 새로 받음(이슈 398). 받아 둔 것이 새것이면 다시 받지 않고, 실패하면 이번 실행 동안 멈춘다
    #[test]
    fn slot_keeps_replaces_and_stops() {
        tauri::async_runtime::block_on(async {
            let slot: Slot<&'static str> = Slot::new();
            slot.set(State::Ready("1.2.0"));
            // 네트워크 오류여도 받아 둔 것은 그대로다
            assert_eq!(slot.prepare(never, || async { Err(()) }).await, Err(()));
            assert_eq!(slot.version().as_deref(), Some("1.2.0"));
            let same = slot.prepare(never, || async { Ok(Got::Kept) });
            assert_eq!(same.await, Ok(Some("1.2.0".into())));
            // 화면이 1.3.0 을 보여 줬으면 1.2.0 은 버린다
            let (gate, turn) = slot.begin(Some("1.3.0")).await;
            assert_eq!(turn, Turn::Fetch);
            assert_eq!(slot.version(), None);
            drop(gate);
            slot.set(State::Ready("1.3.0"));
            slot.discard();
            assert_eq!(slot.version(), None);
            // 잘못된 파일이면 다시 받지 않는다. 버리기는 실패 표시를 지우지 않는다
            assert_eq!(slot.prepare(|()| true, || async { Err(()) }).await, Err(()));
            slot.discard();
            assert!(slot.is_failed());
            assert_eq!(
                slot.prepare(never, || async { panic!("다시 받아요") })
                    .await,
                Ok(None)
            );
        });
    }

    /// 받기가 잘못된 파일로 끝나면 기다리던 설치도 다시 받지 않는다(코드 리뷰)
    #[test]
    fn install_does_not_refetch_a_bad_file() {
        tauri::async_runtime::block_on(async {
            let slot: Slot<&'static str> = Slot::new();
            let (go, wait) = tokio::sync::oneshot::channel::<()>();
            let download = slot.prepare(
                |()| true,
                || async move {
                    wait.await.unwrap();
                    Err(())
                },
            );
            let install = async {
                let mut begin = std::pin::pin!(slot.begin(Some("1.3.0")));
                tokio::select! {
                    biased;
                    _ = &mut begin => panic!("받기가 끝나기 전에 시작했어요"),
                    () = tokio::task::yield_now() => {}
                }
                go.send(()).unwrap();
                assert_eq!(begin.await.1, Turn::Stop);
            };
            let (got, ()) = tokio::join!(download, install);
            assert_eq!(got, Err(()));
        });
    }

    /// 새 버전 파일이 잘못됐어도 먼저 확인해 둔 버전은 설치할 수 있다. 일하는 중이라 물러나도 실패 표시는 남는다
    #[test]
    fn a_bad_newer_file_keeps_the_verified_one() {
        tauri::async_runtime::block_on(async {
            let slot: Slot<&'static str> = Slot::new();
            slot.set(State::Ready("1.2.0"));
            let bad = slot.prepare(|()| true, || async { Err(()) }).await;
            assert_eq!(bad, Err(()));
            assert!(slot.is_failed());
            assert_eq!(slot.version().as_deref(), Some("1.2.0"));
            let (gate, turn) = slot.begin(Some("1.2.0")).await;
            assert_eq!(turn, Turn::Kept("1.2.0"));
            slot.put_back("1.2.0");
            drop(gate);
            assert!(slot.is_failed());
            assert_eq!(slot.begin(Some("1.3.0")).await.1, Turn::Stop);
            assert_eq!(slot.version(), None);
        });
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
        let said = plain(&e.into());
        assert!(said.contains("서명이 맞지 않아"), "{said}");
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
        let said = plain(&e.into());
        assert!(said.contains("버전과 달라"), "{said}");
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
