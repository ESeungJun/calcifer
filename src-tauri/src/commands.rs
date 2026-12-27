//! 화면이 부르는 명령. 엔진(calcifer-core)을 부르기만 한다(설계서 S1).
//! 경로를 받는 명령은 그 대화 폴더·첨부 보관 폴더 안인지 엔진 함수로 확인한다(신뢰 경계).

use calcifer_core::engine::{self, Readiness, ServiceId};
use calcifer_core::run::handoff::{Handoff, Prepared, Source};
use calcifer_core::run::{Ask, Calcifer, Event, Live, MINE, Sink, Status};
use calcifer_core::{files, gitview, view};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

pub type Core = Arc<Calcifer>;

/// 엔진 알림을 화면 이벤트("run")로.
pub struct AppSink(pub AppHandle);

impl Sink for AppSink {
    fn send(&self, event: Event) {
        // 알림·Dock 숫자는 대화 기록 잠금을 다시 잡으므로, 엔진이 잠금을 쥔 채 알려도 막히지 않게
        // 따로 돌린다(#122)
        match event.kind {
            // 컴퓨터 알림으로만 쓰고 화면에는 보내지 않는다
            // 엔진이 자동으로 넘길 자리를 잡았다: 고른 AI 를 쓸 수 있는지 보고 답한다(이슈 481)
            "handoff" => crate::handoff::on_handing(&self.0, &event.id),
            "done" | "ask" | "handed" => {
                let app = self.0.clone();
                tauri::async_runtime::spawn(async move {
                    let mut replied = false;
                    if event.kind == "done" {
                        replied = crate::messenger::on_done(&app, &event.id);
                        crate::team::on_done(&app, &event.id);
                    }
                    crate::notify::on_event(&app, &event.id, event.kind, replied)
                });
            }
            kind => {
                // 목록이 바뀔 때 일하는 대화 수도 바뀐다(시작·끝): 메뉴 막대·잠자기 맞추기(#155)
                if kind == "list" {
                    crate::keep::refresh(&self.0);
                    let app = self.0.clone();
                    tauri::async_runtime::spawn(async move { crate::notify::refresh_badge(&app) });
                }
                // AI 가 파일을 바꾸면 열린 미리보기 창을 다시 읽는다(#141)
                if kind == "changed" {
                    crate::preview::refresh(&self.0, &event.id);
                }
                let _ = self.0.emit("run", event);
            }
        }
    }
}

#[derive(Serialize)]
pub struct Row {
    id: String,
    folder: String,
    folder_name: String,
    title: String,
    status: Status,
    /// 마지막 답이 보기를 내고 고르기를 기다린다(일하는 중이 아닐 때만, 이슈 303)
    pick: bool,
    /// 마지막 내 요청의 서비스·모델·수준("Claude Code, 기본 모델, 자동"). 요청이 없으면 빈 글자
    meta: String,
    /// 마지막으로 요청을 보내거나 답이 끝난 시각(유닉스 초, 모르면 0)
    updated: u64,
    /// 도는 중이면 지금 단계(#118 목록 줄 둘째 줄)
    live: Option<RowLive>,
    /// 기록을 남기지 않는 대화(이슈 136)
    secret: bool,
    /// 딸린 대화(여러 안 받기·나눠 맡기기, 이슈 327): 갈라져 나온 대화 id. 그 대화가 지워졌으면 없다
    parent: Option<String>,
    /// 딸린 대화가 속한 원래 폴더와 그 이름, 붙인 이름("안 1"). 목록은 이 폴더 아래에 보인다
    origin: Option<String>,
    origin_name: Option<String>,
    label: Option<String>,
    /// 저장 기록(.git)이 있는 폴더인지(폴더 머리줄 아이콘)
    repo: bool,
    /// Claude 데스크톱 앱 세션의 복사본(이슈 407). 줄에 '데스크톱 앱' 표시
    desktop: bool,
}

#[derive(Serialize)]
pub struct RowLive {
    stage: String,
    step: usize,
    steps: usize,
    started: u64,
}

/// 마지막 내 말풍선의 서비스·모델·수준. 목록은 진행 알림마다 다시 읽으므로
/// 답을 그리지(view::view) 않고 말풍선 제목만 본다.
fn last_meta(s: &calcifer_core::store::Session) -> String {
    s.messages
        .iter()
        .rev()
        .find(|m| m.title.starts_with(MINE) && m.title.contains('·'))
        .map(|m| view::mine_meta(&m.title))
        .unwrap_or_default()
}

fn folder_name(f: &str) -> String {
    Path::new(f)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| f.to_string())
}

/// 기록 잠금·디스크를 기다리는 일을 화면 스레드 밖에서 한다(이슈 421). 동기 명령은 화면 스레드에서 돌아
/// 그동안 스크롤·입력이 멈춘다.
async fn off_main<T: Send + 'static>(
    core: &State<'_, Core>,
    f: impl FnOnce(Core) -> T + Send + 'static,
) -> Result<T, String> {
    let c = core.inner().clone();
    tauri::async_runtime::spawn_blocking(move || f(c))
        .await
        .map_err(|e| e.to_string())
}

/// 왼쪽 목록(최근 대화가 앞).
#[tauri::command]
pub async fn list(core: State<'_, Core>) -> Result<Vec<Row>, String> {
    off_main(&core, |c| rows(&c)).await
}

/// 진행 알림마다 읽는 가벼운 값(이슈 421): 그 대화의 목록 줄과 진행 상태. 지운 대화면 줄이 없다
#[derive(Serialize)]
pub struct LiveNow {
    row: Option<Row>,
    live: Option<Live>,
}

#[tauri::command]
pub async fn live_now(core: State<'_, Core>, id: String) -> Result<LiveNow, String> {
    off_main(&core, move |c| LiveNow {
        row: rows_of(&c, Some(&id)).pop(),
        live: c.live(&id),
    })
    .await
}

/// 폴더에 저장 기록(.git)이 있는지. 목록은 진행 알림마다 다시 읽으므로 30초 동안 기억해 두고,
/// 대화 기록 잠금 밖에서 본다(끊긴 네트워크 폴더가 있어도 보내기·저장이 같이 멈추지 않게, 이슈 327 리뷰)
fn is_repo(folder: &str) -> bool {
    use std::sync::{Mutex, OnceLock};
    use std::time::{Duration, Instant};
    static SEEN: OnceLock<Mutex<std::collections::HashMap<String, (bool, Instant)>>> =
        OnceLock::new();
    let seen = SEEN.get_or_init(Default::default);
    let fresh = seen
        .lock()
        .unwrap()
        .get(folder)
        .filter(|(_, at)| at.elapsed() < Duration::from_secs(30))
        .map(|(repo, _)| *repo);
    if let Some(repo) = fresh {
        return repo;
    }
    let repo = Path::new(folder).join(".git").exists();
    seen.lock()
        .unwrap()
        .insert(folder.to_string(), (repo, Instant::now()));
    repo
}

/// list 명령 본문. 화면 밖 캡처용 장면 만들기(scene.rs)도 같은 함수를 쓴다.
pub(crate) fn rows(core: &Calcifer) -> Vec<Row> {
    rows_of(core, None)
}

/// 목록 줄. `only` 를 주면 그 대화 하나만
fn rows_of(core: &Calcifer, only: Option<&str>) -> Vec<Row> {
    let mut rows = rows_locked(core, only);
    for r in &mut rows {
        r.repo = is_repo(r.origin.as_deref().unwrap_or(&r.folder));
    }
    rows
}

fn desktop_mark(
    s: &calcifer_core::store::Session,
) -> Option<calcifer_core::desktop_sessions::Mark> {
    calcifer_core::desktop_sessions::Mark::from_value(
        s.extra.get(calcifer_core::desktop_sessions::MARK)?,
    )
}

fn rows_locked(core: &Calcifer, only: Option<&str>) -> Vec<Row> {
    let st = core.store.lock().unwrap();
    let ids: std::collections::HashSet<&str> = st.sessions.iter().map(|s| s.id.as_str()).collect();
    st.sessions
        .iter()
        .filter(|s| only.is_none_or(|id| s.id == id))
        .map(|s| (s, s.workspace()))
        .map(|(s, space)| Row {
            parent: s
                .workspace_parent()
                .filter(|p| p != &s.id && ids.contains(p.as_str())),
            origin_name: space.as_ref().map(|(_, origin, _)| folder_name(origin)),
            label: space.as_ref().map(|(_, _, label)| label.clone()),
            origin: space.map(|(_, origin, _)| origin),
            repo: false,
            id: s.id.clone(),
            folder: s.folder.clone(),
            folder_name: folder_name(&s.folder),
            title: s.title.clone(),
            status: core.status_of(s),
            pick: core.live(&s.id).is_none() && view::asks(&s.messages),
            meta: last_meta(s),
            // 데스크톱 앱 복사본은 그 앱의 마지막 활동 때(밀리초)를 함께 본다
            updated: s
                .updated()
                .max(desktop_mark(s).map(|m| m.at / 1000).unwrap_or(0)),
            desktop: desktop_mark(s).is_some(),
            live: core.live(&s.id).map(|l| RowLive {
                stage: l.stage,
                step: l.step,
                steps: l.steps,
                started: l.started,
            }),
            secret: s.secret(),
        })
        .collect()
}

#[derive(Serialize)]
pub struct Conversation {
    id: String,
    folder: String,
    folder_name: String,
    folder_ok: bool,
    title: String,
    draft: String,
    attaching: Vec<String>,
    messages: Vec<view::View>,
    live: Option<Live>,
    can_revert: bool,
    /// '변경 되돌리기'·'바뀐 내용 보기'를 붙일 요약 메시지 자리(#211 리뷰)
    last_card: Option<usize>,
    /// 앞선 변경 시점으로 되돌릴 수 있는 변경 요약 메시지 자리(이슈 210)
    earlier: Vec<usize>,
    marks: (Vec<String>, Vec<String>),
    /// 일하는 중에 맡겨 둔 다음 요청(이슈 208)
    queued: calcifer_core::run::QueueView,
    /// 이어받을 수 있는 한도 카드(이슈 481)
    resume: Option<calcifer_core::run::handoff::Resume>,
    /// 이 대화에서만 쓰는 AI(이슈 481)
    ai: Option<calcifer_core::run::handoff::ChatAi>,
    /// 도구 연결 도우미 대화면 그 연결 이름(이슈 348). 화면이 입력창 위에 연결 칸을 보인다
    helper: Option<String>,
    /// 기록을 남기지 않는 대화(이슈 136)
    secret: bool,
    /// 대화 길이 단계 0·1·2(이슈 131, `run::context_level`)
    length: u8,
    /// 맥락으로 넘길 지난 기록 글자 수와 한도(대화 상태 칸, 이슈 300)
    context: (usize, usize),
    /// 따로 된 작업 공간의 대화면 그 이름과 원래 폴더(이슈 144)
    workspace: Option<SpaceView>,
}

#[derive(Serialize)]
pub struct SpaceView {
    label: String,
    origin: String,
    origin_name: String,
}

#[tauri::command]
pub async fn conversation(core: State<'_, Core>, id: String) -> Result<Conversation, String> {
    off_main(&core, move |c| chat(&c, &id)).await?
}

/// conversation 명령 본문(scene.rs 도 씀).
pub(crate) fn chat(core: &Calcifer, id: &str) -> Result<Conversation, String> {
    let (s, live) = {
        let st = core.store.lock().unwrap();
        let s = st
            .get(id)
            .cloned()
            .ok_or(calcifer_core::tr!("대화를 찾지 못했어요."))?;
        (s, core.live(id))
    };
    let mut messages: Vec<view::View> = s
        .messages
        .iter()
        .enumerate()
        .map(|(i, m)| {
            let mut v = view::view(m);
            v.index = i;
            v
        })
        .collect();
    view::mark_reads(&mut messages, live.is_some());
    view::drop_missing(&mut messages, Path::new(&s.folder));
    Ok(Conversation {
        id: s.id.clone(),
        folder_ok: Path::new(&s.folder).is_dir(),
        folder_name: folder_name(&s.folder),
        folder: s.folder.clone(),
        title: s.title.clone(),
        draft: s.draft.clone(),
        attaching: s.attaching(),
        messages,
        live,
        can_revert: core.last_change(id).is_some(),
        last_card: core.last_card(id),
        earlier: core.earlier_points(id),
        marks: s.marks(),
        queued: core.queued(id),
        resume: core.resume(id),
        ai: core.chat_ai(id),
        secret: s.secret(),
        helper: s.link_helper().map(|(name, _)| name),
        workspace: s.workspace().map(|(_, origin, label)| SpaceView {
            label,
            origin_name: folder_name(&origin),
            origin,
        }),
        length: calcifer_core::run::context_level(&s.messages),
        context: (
            calcifer_core::run::context_used(&s.messages),
            calcifer_core::run::CONTEXT_CHARS,
        ),
    })
}

#[tauri::command]
pub async fn set_open(core: State<'_, Core>, id: Option<String>) -> Result<(), String> {
    // 누를 수 있었다면 창이 앞에 있다(창 이벤트를 놓쳤어도 여기서 맞춘다)
    core.set_watching(true);
    off_main(&core, move |c| c.set_open(id)).await
}

#[tauri::command]
pub async fn pick_folder(app: AppHandle, core: State<'_, Core>) -> Result<Option<String>, ()> {
    let picked = tauri::async_runtime::spawn_blocking(move || {
        app.dialog()
            .file()
            .set_title(calcifer_core::tr!("작업할 폴더 고르기"))
            .blocking_pick_folder()
    })
    .await
    .ok()
    .flatten();
    let picked = picked.and_then(|p| p.into_path().ok());
    Ok(picked.map(|p| core.picked(p).display().to_string()))
}

/// 고른 폴더를 대화 폴더로 쓸 수 있는지 미리 본다(이슈 483): 보낸 뒤가 아니라 고른 자리에서 알리려고.
/// 막는 일은 대화를 만들 때(`create_with`)와 보낼 때 다시 한다
#[tauri::command]
pub async fn check_folder(path: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        calcifer_core::scope::check_new(std::path::Path::new(&path))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// 문서/Calcifer/<이름> 에 새 폴더를 만든다. 같은 이름이 있으면 뒤에 번호.
#[tauri::command]
pub fn make_folder(name: String) -> Result<String, String> {
    let home = std::env::home_dir().ok_or(calcifer_core::tr!("홈 폴더를 찾지 못했어요."))?;
    let clean: String = name
        .chars()
        .filter(|c| {
            !matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') && !c.is_control()
        })
        .take(24)
        .collect::<String>()
        .trim()
        .trim_matches('.')
        .to_string();
    let clean = if clean.is_empty() {
        "새 작업".to_string() // i18n-ok: 폴더 이름
    } else {
        clean
    };
    let root = home.join("Documents").join("Calcifer");
    let mut target = root.join(&clean);
    let mut n = 2;
    while target.exists() {
        target = root.join(format!("{clean} {n}"));
        n += 1;
    }
    std::fs::create_dir_all(&target)
        .map_err(|e| calcifer_core::tr!("폴더를 만들지 못했어요: {e}", e = e))?;
    Ok(target.display().to_string())
}

#[tauri::command]
pub async fn create(
    core: State<'_, Core>,
    folder: String,
    secret: Option<bool>,
) -> Result<String, String> {
    off_main(&core, move |c| {
        c.create_with(Path::new(&folder), secret.unwrap_or(false))
    })
    .await?
}

/// 말로 입력하기(이슈 134): 맥의 받아쓰기(편집 메뉴 '받아쓰기 시작')를 켠다. 글은 OS 가 지금 입력창에 바로 넣는다.
/// 받아쓰기를 꺼 두었으면 켜는 곳을 알려 준다
#[tauri::command]
pub async fn dictate(app: AppHandle) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        let (tx, rx) = std::sync::mpsc::channel();
        app.run_on_main_thread(move || {
            use objc2::MainThreadMarker;
            use objc2::sel;
            use objc2_app_kit::NSApplication;
            let handled = MainThreadMarker::new().is_some_and(|mtm| {
                // 안전: 메인 스레드에서, 대상 없이(지금 입력 중인 곳으로) 표준 동작 이름을 보낸다
                unsafe {
                    NSApplication::sharedApplication(mtm).sendAction_to_from(
                        sel!(startDictation:),
                        None,
                        None,
                    )
                }
            });
            let _ = tx.send(handled);
        })
        .map_err(|e| e.to_string())?;
        match rx.recv_timeout(std::time::Duration::from_secs(3)) {
            Ok(true) => Ok(()),
            _ => Err(dictation_off().into()),
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = app;
        Err(calcifer_core::tr!(
            "Windows 에서는 입력창을 누르고 Windows 키 + H 를 누르면 말로 입력할 수 있어요."
        )
        .into())
    }
}

#[cfg(target_os = "macos")]
fn dictation_off() -> &'static str {
    calcifer_core::tr!(
        "받아쓰기를 켜지 못했어요. 시스템 설정 → 키보드 → 받아쓰기를 켠 뒤 다시 눌러 주세요."
    )
}

#[tauri::command]
pub async fn rename(core: State<'_, Core>, id: String, title: String) -> Result<(), String> {
    off_main(&core, move |c| c.rename(&id, &title)).await?
}

#[tauri::command]
pub async fn remove(app: AppHandle, core: State<'_, Core>, id: String) -> Result<(), String> {
    off_main(&core, move |c| remove_chat(&app, &c, &id)).await?
}

fn remove_chat(app: &AppHandle, core: &Core, id: &str) -> Result<(), String> {
    // 작업 공간 대화면 대화를 지운 뒤(지우기가 거절되면 그대로 두고) 사본도 지운다(이슈 144)
    let space = crate::workspaces::lookup(core, id);
    // 함께 쓰는 폴더면 지운 대화가 다른 사람에게 남지 않게 목록을 다시 쓴다(이슈 248)
    let site = core.store.lock().unwrap().get(id).map(|s| s.site());
    let folder = site.map(|s| s.known_place());
    core.remove(id)?;
    if let Some(f) = folder {
        crate::team::republish(core, f);
    }
    if let Some(w) = space {
        let _ = w.discard();
    }
    crate::preview::forget(app, id);
    crate::schedules::forget(&core.base, id);
    Ok(())
}

/// `set_open`·`save_draft`·`set_attaching` 의 순서는 화면이 지킨다(앞 것이 끝난 뒤 다음을 부른다, app.ts `inOrder`)
#[tauri::command]
pub async fn save_draft(core: State<'_, Core>, id: String, draft: String) -> Result<(), String> {
    off_main(&core, move |c| c.save_draft(&id, &draft)).await
}

#[derive(Deserialize)]
pub struct SendInput {
    id: String,
    text: String,
    service: ServiceId,
    model: Option<String>,
    model_label: String,
    effort: String,
    #[serde(default)]
    files: Vec<String>,
    #[serde(default)]
    guide: String,
    #[serde(default)]
    readonly: bool,
    /// 이 자리의 내 요청부터 새 판으로 다시 보낸다(다시 보내기·고쳐 보내기, #129)
    #[serde(default)]
    rewind: Option<usize>,
    /// 다시 보낼 자리에 있어야 할 요청 글(다르면 엔진이 거절)
    #[serde(default)]
    rewind_body: Option<String>,
    /// 자세히 조사하기(이슈 128): 읽기만·웹 검색·깊게로 보내고 보고서 꼴로 받는다
    #[serde(default)]
    research: bool,
    /// 글이 조사 머리말로 시작해도 조사로 보지 않는다(할 일 '시작', 이슈 338): 사용자가 입력창에서 고르지 않은 웹 검색을 켜지 않으려고
    #[serde(default)]
    plain: bool,
    /// '요약하고 이어가기'(이슈 131): 글은 엔진의 요약 요청으로 바꾸고 읽기만 한다
    #[serde(default)]
    summary: bool,
    /// 변경 확인을 기다리는 중에 적은 글(이슈 483): 지금 계획을 접고 이 글대로 계획을 다시 받는다
    #[serde(default)]
    revise: bool,
    /// 고른 계정 id(#252). 비어 있으면 기본 계정
    #[serde(default)]
    account: Option<String>,
    /// 메신저처럼 밖에서 온 요청(#247): 읽기만에 더해 연결 도구·웹 검색·스킬·기억(읽기·쓰기)·지난 대화를 빼고
    /// 그 폴더만 보고 답한다. 화면에서는 켤 수 없다
    #[serde(skip)]
    remote: bool,
    /// 한도로 멈춘 일을 이어받는 요청(이슈 481). `handoff` 명령과 자동으로 넘기기만 채운다
    #[serde(skip)]
    handoff: Option<Handoff>,
    /// 어디서 온 요청인지(이슈 481)
    #[serde(skip)]
    source: Source,
}

impl SendInput {
    /// 예약 요청(이슈 159): 늘 읽기만, 첨부 없이
    pub(crate) fn scheduled(
        id: String,
        text: String,
        service: ServiceId,
        model: Option<String>,
        model_label: String,
        effort: String,
        account: Option<String>,
    ) -> SendInput {
        SendInput {
            account,
            source: Source::Schedule,
            ..SendInput::plain(id, text, service, model, model_label, effort, true)
        }
    }

    /// 한도로 멈춘 일을 이어받는 요청(이슈 481). 글과 첨부는 엔진이 기록에서 채운다
    pub(crate) fn handing(
        id: String,
        service: ServiceId,
        model: Option<String>,
        model_label: String,
        effort: String,
        account: Option<String>,
        handoff: Handoff,
    ) -> SendInput {
        SendInput {
            account,
            handoff: Some(handoff),
            source: Source::Direct,
            ..SendInput::plain(
                id,
                String::new(),
                service,
                model,
                model_label,
                effort,
                false,
            )
        }
    }

    /// 화면 밖에서 보내는 요청(나눠 맡긴 일·작업 공간 여러 안): 첨부·조사·되돌려 보내기 없이
    pub(crate) fn plain(
        id: String,
        text: String,
        service: ServiceId,
        model: Option<String>,
        model_label: String,
        effort: String,
        readonly: bool,
    ) -> SendInput {
        SendInput {
            id,
            text,
            service,
            model,
            model_label,
            effort,
            files: vec![],
            guide: String::new(),
            readonly,
            rewind: None,
            rewind_body: None,
            research: false,
            plain: false,
            summary: false,
            revise: false,
            account: None,
            remote: false,
            handoff: None,
            source: Source::Kid,
        }
    }

    /// 메신저로 맡긴 일(#247): 읽기만, 연결·웹·스킬·기억 없이
    pub(crate) fn remote(
        id: String,
        text: String,
        service: ServiceId,
        model: Option<String>,
        model_label: String,
        effort: String,
    ) -> SendInput {
        SendInput {
            remote: true,
            source: Source::Messenger,
            ..SendInput::plain(id, text, service, model, model_label, effort, true)
        }
    }
}

/// 첨부 보관(오피스 파일의 글 사본 만들기 포함)이 시간이 걸릴 수 있어 화면 스레드 밖에서 돈다(async, 이슈 139)
#[tauri::command]
pub async fn send(
    core: State<'_, Core>,
    memory: State<'_, crate::extras::Memory>,
    input: SendInput,
) -> Result<calcifer_core::run::Sent, String> {
    send_with(&core, &memory, input).await
}

/// 화면의 보내기와 예약 요청(이슈 159)이 함께 쓴다
pub(crate) async fn send_with(
    core: &Core,
    memory: &crate::extras::Memory,
    input: SendInput,
) -> Result<calcifer_core::run::Sent, String> {
    let (revise, handing) = (input.revise, input.handoff.is_some());
    let (ask, remember, after) = prepare_send(core, memory, input).await?;
    if handing {
        core.submit(ask, remember, after)
            .map(|()| calcifer_core::run::Sent::Now)
    } else if revise {
        core.revise(ask, remember, after)
    } else {
        core.send_or_queue(ask, remember, after)
    }
}

/// 보낼 요청에 설정·정책·계정·폴더 지침을 붙인다. 기록은 아직 바꾸지 않는다
pub(crate) async fn prepare_send(
    core: &Core,
    memory: &crate::extras::Memory,
    input: SendInput,
) -> Result<Prepared, String> {
    let handing = input.handoff.is_some();
    let text = if input.summary {
        calcifer_core::run::SUMMARY_ASK.to_string()
    } else if handing {
        core.handoff_text(&input.id) // 조사 요청이면 웹 검색을 켜려고 본다. 실제로 보낼 글은 엔진이 채운다
    } else {
        input.text.trim().to_string()
    };
    if text.is_empty() && !handing {
        return Err(calcifer_core::tr!("보낼 글을 적어 주세요.").into());
    }
    // 도구 연결 도우미 대화(이슈 348): 어느 길로 보내든(입력창·보기 단추·다시 보내기) 도우미 안내와 그 연결의 사실을 붙인다
    // 대화 저장소 잠금은 값만 꺼내고 바로 놓는다(안내를 만들며 연결 파일을 읽는다)
    let helper_of = core
        .store
        .lock()
        .unwrap()
        .get(&input.id)
        .and_then(|s| s.link_helper());
    // 도우미 대화에 토큰을 적어 보내면 AI 서비스로 가고 기록에도 남는다. 화면 검사와 별개로 여기서도 막는다:
    // 다시 보내기·맡겨 둔 요청·예약처럼 화면 입력창을 거치지 않는 길이 있다
    if let Some((name, _)) = &helper_of {
        let saved = crate::settings::links_book(core)
            .get(name)
            .is_some_and(|c| c.holds_secret(&text));
        if saved || calcifer_core::connections::token_like(&text) {
            return Err(calcifer_core::tr!(
                "토큰은 대화에 적지 말고 입력창 위 연결 칸에 넣어 주세요. 대화에 적으면 AI 서비스로 전송돼요."
            )
            .into());
        }
    }
    let helping = helper_of.is_some();
    // 요약 요청에는 도우미 규칙을 붙이지 않는다(요약 지시와 섞인다). 읽기만은 그대로다
    let helper = helper_of
        .filter(|_| !input.summary)
        .map(|(name, facts)| crate::settings::link_helper_guide(core, &name, &facts));
    let policy = calcifer_core::policy::current();
    if !policy.allows(input.service) {
        return Err(calcifer_core::tr!(
            "관리자 정책으로 이 AI 는 쓸 수 없어요. 다른 AI 를 골라 주세요."
        )
        .into());
    }
    // plain 요청(할 일 '시작')은 글 앞의 조사 표시를 떼고 보낸다. 표시가 남으면 실패·한도 뒤
    // '다시 보내기'가 그 글을 다시 읽어 조사 모드(웹 검색)를 켠다(이슈 338 2회차 리뷰)
    let text = if input.plain && !input.research {
        strip_research(&text)
    } else {
        text
    };
    // 조사는 요청 글 앞에 표시를 붙여 말풍선과 다시 보내기에도 남게 한다(이슈 128)
    let text = if input.research && !text.starts_with(engine::RESEARCH_PREFIX) {
        format!("{}{text}", engine::RESEARCH_PREFIX)
    } else {
        text
    };
    // 도우미 대화(이슈 348)는 웹 검색을 주지 않으니 조사 안내도 붙이지 않는다
    let research =
        !helping && (input.research || (!input.plain && text.starts_with(engine::RESEARCH_PREFIX)));
    // i18n-ok-begin: 생각할 시간 값은 화면과 주고받는 저장 값
    let effort = if research && input.effort == "자동" {
        "깊게".to_string()
    } else {
        input.effort
    };
    // i18n-ok-end
    // 켜고 끄는 설정(기본 켬): 스킬·에이전트, 질문 단계 웹 검색(#127)
    // 확인 방식(이슈 149): 기본은 꼼꼼히(계획을 확인받음)
    // 답 말투(이슈 133): 기본 '보통'
    // 고른 계정(#252): 요청에 없으면 화면 설정의 서비스별 고른 계정. 나눠 맡기기·예약도 같은 계정으로 간다
    let (mut extensions, mut web, trust, tone, account) = {
        let p = core.prefs.lock().unwrap();
        let service_name = serde_json::to_value(input.service).unwrap_or_default();
        let picked = service_name.as_str().and_then(|n| {
            p.data
                .get("accounts")
                .and_then(|a| a.get(n))
                .and_then(Value::as_str)
                .map(str::to_owned)
        });
        let account = input.account.clone().or(picked).filter(|a| !a.is_empty());
        let on = |k: &str| p.data.get(k).and_then(Value::as_bool).unwrap_or(true);
        let trust = p.data.get("confirm").and_then(Value::as_str) == Some("trust");
        let tone = engine::tone_guide(p.data.get("tone").and_then(Value::as_str).unwrap_or(""));
        // 관리자 정책이 잠근 칸은 그 값으로(이슈 232). 웹을 잠그면 조사도 웹을 쓰지 않는다
        (
            policy.locked("extensions").unwrap_or(on("extensions")),
            policy.locked("web").unwrap_or(on("web") || research),
            trust,
            tone,
            account,
        )
    };
    let remote = input.remote;
    // 도우미 대화는 안내만 한다: 웹 검색·스킬·다른 연결 도구를 주지 않는다(연결 실패 글처럼 밖에서 온 글이 섞여도 할 수 있는 일이 없게)
    if remote || helping {
        extensions = false;
        web = false;
    }
    let kept = crate::extras::keep_files(core, &input.id, &input.files)?;
    let ask = Ask {
        id: input.id,
        text,
        service: input.service,
        model: input.model.filter(|m| !m.is_empty()),
        model_label: input.model_label,
        effort,
        files: kept.files,
        dirs: kept.dirs,
        files_note: kept.note,
        guide: helper.clone().unwrap_or(input.guide),
        // 도우미 대화는 안내만 한다: 파일을 바꾸지 않는다
        readonly: input.readonly || research || input.summary || helping,
        taste: String::new(),
        tone: String::new(),
        folder_note: String::new(),
        locked: false,
        trust,
        remember: false,
        recall: false,
        grants: Default::default(),
        read_links: Default::default(),
        write_links: Default::default(),
        extensions,
        web,
        commands: vec![],
        account,
        rewind: input.rewind.map(|index| calcifer_core::run::Rewind {
            index,
            body: input.rewind_body.clone(),
        }),
        handoff: input.handoff,
        revise: input.revise,
        source: input.source,
    };
    let (mut ask, mut remember, after) = crate::extras::prepare(core, memory, ask);
    if remote || helping {
        // 밖에서 온 글이 기억을 남겨 이 컴퓨터의 다른 요청에 섞이거나, 연결 도구·지난 대화·기억으로
        // 폴더 밖 내용을 답에 실어 내보내지 않게 한다
        ask.grants = Default::default();
        ask.read_links = Default::default();
        ask.write_links = Default::default();
        ask.remember = false;
        ask.recall = false;
        ask.taste = String::new();
        remember = None;
    }
    if !tone.is_empty() {
        ask.tone = format!("\n{tone}");
    }
    if research {
        ask.tone = format!("{}\n{}", ask.tone, engine::RESEARCH_GUIDE);
    }
    Ok((ask, remember, after))
}

/// 맡겨 둔 요청 하나 빼기(이슈 208).
#[tauri::command]
pub fn queue_remove(core: State<Core>, id: String, index: usize) -> Result<(), String> {
    core.queue_remove(&id, index)
}

/// 맡겨 둔 요청을 꺼내 입력창에서 고치기(이슈 259). index 가 없으면 마지막 것
#[tauri::command]
pub fn queue_take(
    core: State<Core>,
    id: String,
    index: Option<usize>,
) -> Result<calcifer_core::run::Taken, String> {
    core.queue_take(&id, index)
}

/// 맡겨 둔 요청을 바로 보내기: 지금 일을 멈추고 그 요청부터(이슈 259)
#[tauri::command]
pub async fn queue_now(core: State<'_, Core>, id: String, index: usize) -> Result<(), String> {
    off_main(&core, move |c| c.queue_now(&id, index)).await?
}

/// 멈춘 대기열의 맨 앞을 지금 보내기(이슈 208).
#[tauri::command]
pub async fn queue_resume(core: State<'_, Core>, id: String) -> Result<(), String> {
    off_main(&core, move |c| c.queue_resume(&id)).await?
}

#[tauri::command]
pub async fn switch_version(
    core: State<'_, Core>,
    id: String,
    index: usize,
    k: usize,
) -> Result<(), String> {
    off_main(&core, move |c| c.switch_version(&id, index, k)).await?
}

/// 대화 내용 검색(#120 P1-7). 대화마다 처음 맞은 자리와 미리보기.
#[tauri::command]
pub async fn search(
    core: State<'_, Core>,
    query: String,
) -> Result<Vec<calcifer_core::search::Hit>, String> {
    off_main(&core, move |c| {
        let st = c.store.lock().unwrap();
        calcifer_core::search::search(&st.sessions, &query)
    })
    .await
}

#[tauri::command]
pub fn stop(core: State<Core>, id: String) {
    core.stop(&id);
}

#[tauri::command]
pub fn confirm(
    core: State<Core>,
    id: String,
    yes: bool,
    delete: Option<bool>,
    run: Option<bool>,
    tools: Option<bool>,
) -> bool {
    let on = |v: Option<bool>| v.unwrap_or(false);
    core.confirm(&id, yes, on(delete), on(run), on(tools))
}

#[tauri::command]
pub async fn revert_preview(
    core: State<'_, Core>,
    id: String,
) -> Result<calcifer_core::snapshot::Changes, String> {
    off_main(&core, move |c| c.revert_preview(&id)).await?
}

/// 마지막 변경에서 파일 하나의 전후 비교(이슈 206). 큰 파일 비교가 창을 멈추지 않게 따로 돈다.
#[tauri::command]
pub async fn change_diff(
    core: State<'_, Core>,
    id: String,
    path: String,
) -> Result<calcifer_core::snapshot::FileDiff, String> {
    let c = core.inner().clone();
    tauri::async_runtime::spawn_blocking(move || c.change_diff(&id, &path))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn revert(
    core: State<'_, Core>,
    id: String,
    only: Option<Vec<String>>,
) -> Result<String, String> {
    let c = core.inner().clone();
    c.revert(&id, only).await
}

/// 앞선 변경 시점으로 되돌리기 전 확인(이슈 210): 바뀔 파일과 함께 되돌릴 변경 수. 폴더 비교라 따로 돈다.
#[tauri::command]
pub async fn revert_to_preview(
    core: State<'_, Core>,
    id: String,
    msg: usize,
) -> Result<RevertTo, String> {
    let c = core.inner().clone();
    let (changes, undo) =
        tauri::async_runtime::spawn_blocking(move || c.revert_to_preview(&id, msg))
            .await
            .map_err(|e| e.to_string())??;
    Ok(RevertTo { changes, undo })
}

#[derive(Serialize)]
pub struct RevertTo {
    changes: calcifer_core::snapshot::Changes,
    undo: usize,
}

/// 앞선 변경 시점으로 되돌리기(이슈 210).
#[tauri::command]
pub async fn revert_to(core: State<'_, Core>, id: String, msg: usize) -> Result<String, String> {
    let c = core.inner().clone();
    c.revert_to(&id, msg).await
}

/// `account` 는 더한 계정 id(#252). 없거나 지운 계정이면 기본 계정을 본다
#[tauri::command]
pub async fn readiness(
    app: tauri::AppHandle,
    service: ServiceId,
    account: Option<String>,
) -> Readiness {
    use tauri::Manager;
    let base = app.state::<Core>().base.clone();
    let dir = calcifer_core::accounts::resolve(&base, service, account.as_deref())
        .ok()
        .flatten();
    engine::readiness(service, dir.as_deref()).await
}

/// 그 계정에 로그인한 사람(메일·요금제). 설정의 계정 목록만 쓴다(이슈 324). 읽지 못하면 None.
#[tauri::command]
pub async fn whoami(
    app: tauri::AppHandle,
    service: ServiceId,
    account: Option<String>,
) -> Option<engine::Who> {
    use tauri::Manager;
    let base = app.state::<Core>().base.clone();
    let dir = calcifer_core::accounts::resolve(&base, service, account.as_deref()).ok()?;
    engine::whoami(service, dir.as_deref()).await
}

#[derive(Serialize)]
pub struct Choice {
    label: String,
    value: Option<String>,
    /// 고르기 전에 보여 주는 쉬운 설명(이슈 133)
    hint: Option<&'static str>,
}

/// Codex 는 고른 계정 폴더의 모델 목록을 본다(#252)
#[tauri::command]
pub fn models(core: State<Core>, service: ServiceId, account: Option<String>) -> Vec<Choice> {
    let mut out = vec![Choice {
        label: "기본 모델".into(), // i18n-ok: 화면이 비교하는 모델 이름
        value: None,
        hint: Some(calcifer_core::tr!(
            "서비스가 정한 모델을 써요. 잘 모르겠으면 이대로 두세요."
        )),
    }];
    match service {
        ServiceId::Claude => out.extend(engine::CLAUDE_MODELS.iter().map(|(l, v)| Choice {
            label: (*l).into(),
            value: Some((*v).into()),
            hint: engine::model_hint(v),
        })),
        ServiceId::Codex => {
            if let Some(home) = std::env::home_dir() {
                let dir = calcifer_core::accounts::resolve(&core.base, service, account.as_deref())
                    .ok()
                    .flatten();
                out.extend(
                    engine::codex_models(&home, dir.as_deref())
                        .into_iter()
                        .map(|m| Choice {
                            label: m.clone(),
                            value: Some(m),
                            hint: None,
                        }),
                );
            }
        }
        // 모델 이름이 자주 바뀌어 고정 목록을 두지 않는다(#253). 기본 모델은 Gemini CLI 가 고른다
        ServiceId::Gemini => {}
    }
    out
}

#[derive(Serialize)]
pub struct ServiceInfo {
    id: ServiceId,
    name: &'static str,
    login: &'static str,
    guide: &'static str,
    /// 대화와 파일을 받는 회사(이슈 481)
    company: &'static str,
    /// 묻지 않고 보내도 되는지. 정책 파일을 읽지 못하면 거짓(이슈 482)
    unasked: bool,
    /// 안전 점검에 부를 수 있는지. 주소를 따로 정해 쓰면 거짓(이슈 482)
    direct: bool,
}

#[tauri::command]
pub fn services(core: State<'_, Core>) -> Vec<ServiceInfo> {
    let policy = calcifer_core::policy::current();
    engine::SERVICES
        .iter()
        .filter(|s| policy.allows(s.id))
        .map(|s| ServiceInfo {
            id: s.id,
            name: s.name,
            login: s.login,
            guide: s.guide,
            company: s.company,
            unasked: policy.allows_unasked(s.id),
            direct: core.checks_directly(s.id),
        })
        .collect()
}

#[tauri::command]
pub fn efforts() -> Vec<&'static str> {
    engine::EFFORTS.iter().map(|(n, _)| *n).collect()
}

/// 화면이 읽고 쓰는 설정 칸. 쓰기는 이 목록에 있는 칸만 받아서, 저장한 칸은 늘 다시 읽힌다(코드 리뷰: 읽기 목록 빠짐)
const PREF_KEYS: &[&str] = &[
    "theme",
    "lang",
    "service",
    "model",
    "effort",
    "tabs",
    "extensions",
    "files_open",
    // 왼쪽 목록 폭(이슈 372)
    "sidebar_width",
    // 접어 둔 묶음·하위 폴더(이슈 383)
    "folded",
    "usage_auto",
    "web",
    "confirm",
    "close_mode",
    "keep_awake",
    "notify_done",
    // 새 버전 미리 받아 두기(이슈 390)
    "auto_update",
    "desktop_sessions",
    "notify_ask",
    "notify_name",
    "tone",
    "buddy",
    "quick_key",
    "browse_sites",
    // 허락한 앱(#256)
    "desktop_apps",
    // 서비스마다 고른 계정(#252)
    "accounts",
    // 사용량을 다 쓰면 넘길 AI(이슈 481)
    "auto_handoff",
    // 안전 점검을 맡길 AI(이슈 482)
    "check_ai",
];

/// 설정 한 칸의 값이 맞는 꼴인지
fn pref_ok(key: &str, value: &Value) -> bool {
    match key {
        "theme" => value
            .as_str()
            .is_some_and(|v| matches!(v, "system" | "light" | "dark")),
        // 화면 언어(이슈 246)
        "lang" => value.as_str().is_some_and(|v| matches!(v, "ko" | "en")),
        "service" | "model" | "effort" => value.is_string() || value.is_null(),
        // 넘길 AI(이슈 481)·점검할 AI(이슈 482): 고르지 않음(null)이거나 아는 서비스 이름만
        "auto_handoff" | "check_ai" => {
            value.is_null() || value.as_str().is_some_and(|v| engine::named(v).is_some())
        }
        "tabs" => value
            .as_array()
            .is_some_and(|a| a.len() <= 50 && a.iter().all(Value::is_string)),
        "extensions" | "files_open" | "usage_auto" | "web" | "keep_awake" | "notify_done"
        | "auto_update" | "notify_ask" | "notify_name" | "buddy" | "quick_key"
        | "desktop_sessions" => value.is_boolean(),
        // 허락한 사이트(이슈 148): 사이트 주소로 읽히는 것만
        "browse_sites" => value.as_array().is_some_and(|a| {
            a.len() <= calcifer_core::browse::MAX_SITES
                && a.iter().all(|v| {
                    v.as_str()
                        .is_some_and(|s| calcifer_core::browse::origin(s).as_deref() == Ok(s))
                })
        }),
        // 허락한 앱(#256·#296): {name, bundle} 항목만, 다듬은 꼴 그대로이고 막는 앱·중복이 없을 때만
        "desktop_apps" => {
            value.is_array() && json!(calcifer_core::desktop::saved(Some(value))) == *value
        }
        // 고른 계정(#252): {서비스 이름: 계정 id}. 서비스 이름은 아는 것만, id 는 Calcifer 가 만든 꼴만
        "accounts" => value.as_object().is_some_and(|m| {
            m.len() <= engine::SERVICES.len()
                && m.iter().all(|(k, v)| {
                    engine::SERVICES
                        .iter()
                        .any(|s| s.name == k && calcifer_core::accounts::env_name(s.id).is_some())
                        && v.as_str().is_some_and(calcifer_core::accounts::valid_id)
                })
        }),
        // 왼쪽 목록 폭(이슈 372): 화면이 쓰는 범위(220~420px) 안의 정수만
        "sidebar_width" => value.as_u64().is_some_and(|w| (220..=420).contains(&w)),
        // 접어 둔 묶음·하위 폴더 키(이슈 383): 화면이 300개까지 보내고, 키는 폴더 경로라 길이(바이트)를 막는다
        "folded" => value.as_array().is_some_and(|a| {
            a.len() <= 300
                && a.iter()
                    .all(|v| v.as_str().is_some_and(|k| !k.is_empty() && k.len() <= 4096))
        }),
        "close_mode" => value
            .as_str()
            .is_some_and(|v| matches!(v, "auto" | "tray" | "quit")),
        "confirm" => value
            .as_str()
            .is_some_and(|v| matches!(v, "careful" | "trust")),
        "tone" => value
            .as_str()
            .is_some_and(|v| engine::TONES.iter().any(|(n, _)| *n == v)),
        _ => false,
    }
}

/// 화면 설정 읽기(테마·고른 서비스·열린 탭 등 작은 값).
#[tauri::command]
pub fn prefs(core: State<Core>) -> Value {
    let p = core.prefs.lock().unwrap();
    let mut out = json!({});
    for k in PREF_KEYS {
        if let Some(v) = p.data.get(*k) {
            out[k] = v.clone();
        }
    }
    let policy = calcifer_core::policy::current();
    for k in PREF_KEYS {
        if let Some(v) = policy.locked(k) {
            out[k] = json!(v);
        }
    }
    out
}

/// 관리자 정책(이슈 232): 화면이 잠긴 칸과 안내를 보여 준다
#[tauri::command]
pub fn policy_get() -> &'static calcifer_core::policy::Policy {
    calcifer_core::policy::current()
}

/// 화면 설정 한 칸 쓰기. 정해진 칸만 받는다.
#[tauri::command]
pub fn set_pref(
    app: tauri::AppHandle,
    core: State<Core>,
    key: String,
    value: Value,
) -> Result<(), String> {
    let ok = PREF_KEYS.contains(&key.as_str()) && pref_ok(&key, &value);
    if !ok {
        return Err(calcifer_core::tr!("저장할 수 없는 설정이에요.").into());
    }
    if calcifer_core::policy::current().locked(&key).is_some() {
        return Err(calcifer_core::tr!("관리자 정책으로 잠긴 설정이에요.").into());
    }
    // 단축키는 먼저 걸어 보고, 못 걸면 켬으로 저장하지 않는다(이슈 160)
    if key == "quick_key" {
        crate::hotkey::apply(&app, value.as_bool() == Some(true))?;
    }
    // 엔진 언어는 저장에 성공한 뒤에 바꾼다. 실패하면 화면이 이전 언어로 돌아가므로 엔진도 그대로 둔다
    let lang = (key == "lang").then(|| value.as_str().unwrap_or("ko").to_string());
    let mut p = core.prefs.lock().unwrap();
    let awake = key == "keep_awake";
    let quick = key == "quick_key";
    let before = p.data.insert(key.clone(), value);
    let saved = p.save();
    if !saved {
        // 저장에 실패하면 엔진 메모리도 이전 값으로 돌린다(이슈 418). 화면은 이전 값을 보이는데
        // 엔진만 새 값(예: 확인 방식 '믿고 맡기기')으로 움직이지 않게
        match before {
            Some(v) => p.data.insert(key, v),
            None => p.data.remove(&key),
        };
    }
    let was_quick = p.data.get("quick_key").and_then(|v| v.as_bool()) == Some(true);
    drop(p);
    if quick && !saved {
        let _ = crate::hotkey::apply(&app, was_quick);
    }
    if awake {
        crate::keep::refresh(&app);
    }
    if saved {
        if let Some(l) = lang {
            calcifer_core::i18n::set(&l);
            crate::keep::relabel(&app);
        }
        Ok(())
    } else {
        Err(calcifer_core::tr!("설정을 저장하지 못했어요.").into())
    }
}

pub(crate) fn folder_of(core: &Core, id: &str) -> Result<PathBuf, String> {
    let st = core.store.lock().unwrap();
    st.get(id)
        .map(|s| PathBuf::from(&s.folder))
        .ok_or_else(|| calcifer_core::tr!("대화를 찾지 못했어요.").into())
}

/// 폴더의 파일을 바꾸거나, 거기서 명령을 돌리거나, 밖에 내보낼 때 쓸 실제 경로. 처음 정한 곳이 아니면 까닭을 돌려준다(이슈 502)
pub(crate) fn work_folder(core: &Core, id: &str) -> Result<PathBuf, String> {
    let site = core.store.lock().unwrap().get(id).map(|s| s.site());
    site.ok_or(calcifer_core::tr!("대화를 찾지 못했어요."))?
        .place()
}

fn roots(core: &Core, id: &str) -> Vec<PathBuf> {
    let mut r = vec![core.base.join("attachments")];
    let site = core.store.lock().unwrap().get(id).map(|s| s.site());
    if let Some(s) = site {
        // 답에 적힌 경로는 실제 경로일 수 있다
        r.extend([PathBuf::from(&s.folder), s.known_place()]);
    }
    r
}

/// 파일 칸 목록. 큰 폴더(최대 2000개)를 훑으니 화면 스레드 밖에서 돈다(이슈 418)
#[tauri::command]
pub async fn tree(core: State<'_, Core>, id: String) -> Result<Vec<files::Node>, String> {
    let f = folder_of(&core, &id)?;
    tauri::async_runtime::spawn_blocking(move || files::tree(&f))
        .await
        .map_err(|e| e.to_string())
}

/// 저장 기록(git) 요약: 갈래·올림 상태·저장 안 한 변경·최근 기록(이슈 111). 읽기만 한다.
#[tauri::command]
pub async fn git_summary(core: State<'_, Core>, id: String) -> Result<gitview::Summary, String> {
    let f = folder_of(&core, &id)?;
    tauri::async_runtime::spawn_blocking(move || gitview::summary(&f))
        .await
        .map_err(|e| e.to_string())
}

/// 저장 기록 하나에서 바뀐 파일. hash 는 엔진이 16진수인지 검사한다.
#[tauri::command]
pub async fn git_commit_files(
    core: State<'_, Core>,
    id: String,
    hash: String,
) -> Result<Vec<gitview::Change>, String> {
    let f = folder_of(&core, &id)?;
    tauri::async_runtime::spawn_blocking(move || gitview::commit_files(&f, &hash))
        .await
        .map_err(|e| e.to_string())?
}

/// 저장 기록 쓰기(이슈 153). 엔진이 그 폴더에서 AI 가 일하는 중인지 보고 폴더 잠금을 쥔 채 돈다.
/// moves: 폴더 파일을 바꾸는 일이면 같은 폴더 대화의 예전 되돌리기를 막는다.
async fn git_job(
    core: &Core,
    id: &str,
    moves: bool,
    job: impl FnOnce(&Path) -> Result<String, String> + Send + 'static,
) -> Result<String, String> {
    let f = work_folder(core, id)?;
    let g = f.clone();
    core.folder_job(&f, moves, move || job(&g)).await
}

/// 기록 시작: 이 폴더의 지금 파일을 첫 기록으로 남긴다.
#[tauri::command]
pub async fn git_start(core: State<'_, Core>, id: String) -> Result<String, String> {
    git_job(&core, &id, false, gitview::save::start).await
}

/// 지금 상태를 기록으로 남긴다. message 가 비면 바뀐 파일 수로 설명한다.
#[tauri::command]
pub async fn git_record(
    core: State<'_, Core>,
    id: String,
    message: String,
) -> Result<String, String> {
    git_job(&core, &id, false, move |f| {
        gitview::save::record(f, &message)
    })
    .await
}

/// 그 기록 상태로 돌아가면 바뀌는 파일(읽기만).
#[tauri::command]
pub async fn git_restore_preview(
    core: State<'_, Core>,
    id: String,
    hash: String,
) -> Result<Vec<gitview::Change>, String> {
    let f = folder_of(&core, &id)?;
    tauri::async_runtime::spawn_blocking(move || gitview::save::restore_preview(&f, &hash))
        .await
        .map_err(|e| e.to_string())?
}

/// 그 기록 상태로 돌아간다(새 기록으로 남김).
#[tauri::command]
pub async fn git_restore(
    core: State<'_, Core>,
    id: String,
    hash: String,
) -> Result<String, String> {
    git_job(&core, &id, true, move |f| gitview::save::restore(f, &hash)).await
}

/// 받기·합치기 실패. 엔진이 AI 에게 넘길 실패로 표시했으면(gitview::HANDOFF) handoff 가 참이다.
/// 화면은 오류 글을 글자로 비교하지 않고 이 값을 본다(이슈 246: 엔진 글은 고른 언어로 바뀜)
#[derive(Debug, serde::Serialize)]
pub struct GitErr {
    pub message: String,
    pub handoff: bool,
}

impl From<String> for GitErr {
    fn from(e: String) -> Self {
        match e.strip_prefix(gitview::HANDOFF) {
            Some(m) => GitErr {
                message: m.to_string(),
                handoff: true,
            },
            None => GitErr {
                message: e,
                handoff: false,
            },
        }
    }
}

/// 시도 갈래: kind 는 new(새 시도)·switch(옮기기)·merge(지금 갈래에 합치기)·drop(지우기).
#[tauri::command]
pub async fn git_branch(
    core: State<'_, Core>,
    id: String,
    kind: String,
    name: String,
) -> Result<String, GitErr> {
    use gitview::save;
    let job: fn(&Path, &str) -> Result<String, String> = match kind.as_str() {
        "new" => save::new_try,
        "switch" => save::switch,
        "merge" => save::merge,
        "drop" => save::drop,
        _ => {
            return Err(GitErr::from(
                calcifer_core::tr!("알 수 없는 브랜치 일이에요.").to_string(),
            ));
        }
    };
    let moves = matches!(kind.as_str(), "switch" | "merge");
    Ok(git_job(&core, &id, moves, move |f| job(f, &name)).await?)
}

/// 올리기·받기(이슈 154): kind 는 fetch(새 기록 확인)·push(올리기)·pull(받기). 같은 폴더 AI 와 겹치지 않게 돈다.
#[tauri::command]
pub async fn git_sync(core: State<'_, Core>, id: String, kind: String) -> Result<String, GitErr> {
    use gitview::sync;
    let job: fn(&Path) -> Result<String, String> = match kind.as_str() {
        "fetch" => sync::fetch,
        "push" => sync::push,
        "pull" => sync::pull,
        _ => {
            return Err(GitErr::from(
                calcifer_core::tr!("알 수 없는 일이에요.").to_string(),
            ));
        }
    };
    Ok(git_job(&core, &id, kind == "pull", job).await?)
}

/// 지금 갈래로 검토 요청 만들기. 만든 요청 주소를 돌려준다.
#[tauri::command]
pub async fn git_pr_create(
    core: State<'_, Core>,
    id: String,
    title: String,
    body: String,
) -> Result<String, String> {
    let f = work_folder(&core, &id)?;
    gitview::sync::pr_create(&f, &title, &body).await
}

/// 검토 요청의 검사 신호등.
#[tauri::command]
pub async fn git_pr_checks(
    core: State<'_, Core>,
    id: String,
    number: u32,
) -> Result<gitview::sync::Checks, String> {
    let f = work_folder(&core, &id)?;
    gitview::sync::pr_checks(&f, number).await
}

/// 검토 요청을 GitHub 에서 합치기(이 컴퓨터 폴더는 바꾸지 않음).
#[tauri::command]
pub async fn git_pr_merge(
    core: State<'_, Core>,
    id: String,
    number: u32,
    head: String,
) -> Result<String, String> {
    let f = work_folder(&core, &id)?;
    gitview::sync::pr_merge(&f, number, &head).await
}

/// 검토 요청(PR) 목록. gh 가 없거나 로그인 전이면 그 상태를 돌려준다.
#[tauri::command]
pub async fn git_prs(core: State<'_, Core>, id: String) -> Result<gitview::Prs, String> {
    let f = work_folder(&core, &id)?;
    Ok(gitview::prs(&f).await)
}

/// 사진 미리보기(data: 주소).
#[tauri::command]
pub fn image(core: State<Core>, id: String, path: String) -> Option<String> {
    files::data_url(Path::new(&path), &roots(&core, &id))
}

/// 파일을 기본 앱으로 연다. 실행되는 파일은 화면이 먼저 묻고 `sure` 를 보낸다.
#[tauri::command]
pub fn open_file(
    app: AppHandle,
    core: State<Core>,
    id: String,
    path: String,
    sure: bool,
) -> Result<(), String> {
    let p = resolve(&core, &id, &path)?;
    if files::runnable(&p) && !sure {
        return Err("runnable".into());
    }
    app.opener()
        .open_path(p.display().to_string(), None::<&str>)
        .map_err(|e| calcifer_core::tr!("열지 못했어요: {e}", e = e))
}

/// 오른쪽 패널 안 보기(#204). path 는 대화 폴더 기준 상대 경로. 폴더 밖이면 오류.
/// 오피스 글 뽑기·사진 읽기가 창을 멈추지 않게 따로 돈다.
#[tauri::command]
pub async fn file_peek(
    core: State<'_, Core>,
    id: String,
    path: String,
) -> Result<files::Peek, String> {
    let folder = folder_of(&core, &id)?;
    if Path::new(&path).is_absolute() {
        return Err(calcifer_core::tr!("이 대화 폴더 밖의 파일은 열 수 없어요.").into());
    }
    tauri::async_runtime::spawn_blocking(move || files::peek(&folder.join(&path), &folder))
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| calcifer_core::tr!("이 대화 폴더 밖의 파일은 열 수 없어요.").into())
}

/// Finder(탐색기)에서 보기. path 가 없으면 대화 폴더.
#[tauri::command]
pub fn reveal(
    app: AppHandle,
    core: State<Core>,
    id: String,
    path: Option<String>,
) -> Result<(), String> {
    let p = match path {
        Some(p) => resolve(&core, &id, &p)?,
        None => folder_of(&core, &id)?,
    };
    app.opener()
        .reveal_item_in_dir(&p)
        .map_err(|e| calcifer_core::tr!("열지 못했어요: {e}", e = e))
}

/// 대화 폴더 기준 상대 경로나 절대 경로를 허용된 폴더 안의 실제 경로로.
pub(crate) fn resolve(core: &Core, id: &str, path: &str) -> Result<PathBuf, String> {
    let folder = folder_of(core, id)?;
    let p = if Path::new(path).is_absolute() {
        PathBuf::from(path)
    } else {
        folder.join(path)
    };
    let roots = roots(core, id);
    if !files::inside(&p, &roots) {
        return Err(files::refused(&p, &roots).into());
    }
    Ok(p)
}

/// 바깥 주소 열기(https·http 만).
#[tauri::command]
pub fn open_url(app: AppHandle, url: String) -> Result<(), String> {
    let low = url.to_lowercase();
    if !(low.starts_with("https://") || low.starts_with("http://")) {
        return Err(calcifer_core::tr!("열 수 없는 주소예요.").into());
    }
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| e.to_string())
}

/// 대화 내보내기(마크다운 파일).
/// 대화 내보내기(이슈 143): md(마크다운)·html(웹페이지)·pdf. 저장할 곳은 사용자가 고른다.
#[tauri::command]
pub async fn export(
    app: AppHandle,
    core: State<'_, Core>,
    id: String,
    format: Option<String>,
) -> Result<Option<String>, String> {
    let format = format.unwrap_or_else(|| "md".into());
    let (stem, md, html) = {
        let st = core.store.lock().unwrap();
        let s = st
            .get(&id)
            .ok_or(calcifer_core::tr!("대화를 찾지 못했어요."))?;
        (
            calcifer_core::exportdoc::file_stem(&s.title),
            calcifer_core::exportdoc::markdown(s),
            calcifer_core::exportdoc::html(s),
        )
    };
    let (ext, filter) = match format.as_str() {
        "md" => ("md", calcifer_core::tr!("마크다운")),
        "html" => ("html", calcifer_core::tr!("웹페이지")),
        "pdf" => ("pdf", "PDF"),
        _ => return Err(calcifer_core::tr!("모르는 내보내기 형식이에요.").into()),
    };
    // PDF 는 먼저 만들어 본다(못 만들면 저장 창을 띄우지 않는다)
    let bytes = if ext == "pdf" {
        crate::pdf::make(&app, &html).await?
    } else if ext == "html" {
        html.into_bytes()
    } else {
        md.into_bytes()
    };
    let name = format!("{stem}.{ext}");
    let dialog = app.clone();
    let target = tauri::async_runtime::spawn_blocking(move || {
        dialog
            .dialog()
            .file()
            .set_title(calcifer_core::tr!("대화 내보내기"))
            .set_file_name(name)
            .add_filter(filter, &[ext])
            .blocking_save_file()
    })
    .await
    .ok()
    .flatten()
    .and_then(|p| p.into_path().ok());
    let Some(t) = target else { return Ok(None) };
    // 느린 디스크(USB·네트워크)에 저장해도 다른 요청이 멈추지 않게(이슈 303)
    tauri::async_runtime::spawn_blocking(move || {
        std::fs::write(&t, bytes)
            .map(|()| Some(t.display().to_string()))
            .map_err(|e| calcifer_core::tr!("저장하지 못했어요: {e}", e = e))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// 첨부 고르기(파일 선택 창).
#[tauri::command]
pub async fn pick_files(app: AppHandle) -> Vec<String> {
    tauri::async_runtime::spawn_blocking(move || {
        app.dialog()
            .file()
            .set_title(calcifer_core::tr!("첨부할 파일 고르기"))
            .blocking_pick_files()
    })
    .await
    .ok()
    .flatten()
    .unwrap_or_default()
    .into_iter()
    .filter_map(|p| p.into_path().ok())
    .map(|p| p.display().to_string())
    .collect()
}

#[tauri::command]
pub async fn set_attaching(
    core: State<'_, Core>,
    id: String,
    files: Vec<String>,
) -> Result<(), String> {
    off_main(&core, move |c| {
        let mut st = c.store.lock().unwrap();
        if let Some(s) = st.get_mut(&id) {
            s.set_attaching(&files);
        }
        c.save_soon(&st);
    })
    .await
}

/// 고를 수 있는 앱: 설치된 앱 중 허락할 수 있는 것(이슈 296). 앱 폴더를 읽어 시간이 걸릴 수 있어 따로 돈다
#[tauri::command]
pub async fn desktop_installed() -> Vec<calcifer_core::desktop::App> {
    tauri::async_runtime::spawn_blocking(|| {
        calcifer_core::desktop::pickable(&calcifer_core::desktop::installed())
    })
    .await
    .unwrap_or_default()
}

/// 예전 이름 목록 설정(#256)을 번들 ID 로 옮긴다(이슈 296). (옮긴 뒤 허락 목록, 못 옮긴 이름)을 돌려준다.
/// 옮길 것이 없거나 관리자 정책으로 잠긴 설정이면 아무것도 쓰지 않는다
#[tauri::command]
pub async fn desktop_migrate(
    core: State<'_, Core>,
) -> Result<(Vec<calcifer_core::desktop::App>, Vec<String>), String> {
    let old = core.prefs.lock().unwrap().data.get("desktop_apps").cloned();
    let legacy = old
        .as_ref()
        .and_then(Value::as_array)
        .is_some_and(|a| a.iter().any(Value::is_string));
    if !legacy
        || calcifer_core::policy::current()
            .locked("desktop_apps")
            .is_some()
    {
        return Ok((calcifer_core::desktop::saved(old.as_ref()), vec![]));
    }
    let installed = tauri::async_runtime::spawn_blocking(calcifer_core::desktop::installed)
        .await
        .unwrap_or_default();
    let (list, lost) = calcifer_core::desktop::migrate(old.as_ref(), &installed);
    let mut p = core.prefs.lock().unwrap();
    p.data.insert("desktop_apps".into(), json!(list));
    if !p.save() {
        return Err(calcifer_core::tr!("설정을 저장하지 못했어요.").into());
    }
    Ok((list, lost))
}

/// 이 컴퓨터에서 앱 조작을 쓸 수 있나(지금은 맥만)
#[tauri::command]
pub fn desktop_supported() -> bool {
    calcifer_core::desktop::supported()
}

/// 글 앞의 조사 표시를 뗀다(여러 번 붙어 있어도 전부)
fn strip_research(text: &str) -> String {
    let mark = engine::RESEARCH_PREFIX.trim_end();
    let mut rest = text.trim_start();
    while let Some(r) = rest.strip_prefix(mark) {
        rest = r.trim_start();
    }
    rest.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_request_drops_research_mark() {
        let p = engine::RESEARCH_PREFIX;
        assert_eq!(
            strip_research(&format!("{p}경쟁 가게 가격")),
            "경쟁 가게 가격"
        );
        assert_eq!(
            strip_research(&format!("  {p}{p}경쟁 가게 가격")),
            "경쟁 가게 가격"
        );
        assert_eq!(strip_research("사진 찍기"), "사진 찍기");
        assert!(!strip_research(&format!("{p}{}", p.trim_end())).starts_with(p));
    }

    #[test]
    fn messenger_requests_are_readonly() {
        // 메신저 대화는 readonly: 밖에서 맡긴 일은 늘 읽기만이고 원격 표시가 붙는다(이슈 247)
        let r = SendInput::remote(
            "a".into(),
            "메뉴 요약".into(),
            ServiceId::Claude,
            None,
            "기본 모델".into(),
            "자동".into(),
        );
        assert!(r.readonly && r.remote);
        assert!(
            !r.research
                && !r.summary
                && r.files.is_empty()
                && r.guide.is_empty()
                && r.rewind.is_none()
        );
        // 화면에서 보낸 JSON 으로는 원격 표시를 켤 수 없다(좁히는 표시라 해도 화면이 정하지 않게)
        let ui: SendInput = serde_json::from_value(serde_json::json!({
            "id": "a", "text": "x", "service": "Claude Code", "model": null, "model_label": "m", "effort": "자동", "remote": true
        }))
        .unwrap();
        assert!(!ui.remote);
    }

    #[test]
    fn git_error_handoff_mark_becomes_flag() {
        // 엔진이 AI 에게 넘길 실패로 표시한 오류는 표시를 떼고 handoff 로 보낸다(이슈 246)
        let e = GitErr::from(calcifer_core::gitview::handoff("합치지 못했어요".into()));
        assert!(e.handoff);
        assert_eq!(e.message, "합치지 못했어요");
        let e = GitErr::from("다른 오류".to_string());
        assert!(!e.handoff);
        assert_eq!(e.message, "다른 오류");
    }

    #[test]
    fn every_saved_pref_is_read_back() {
        // 쓰기가 받는 칸은 모두 읽기 목록에 있어야 다시 켜도 화면과 실제가 같다
        let samples = [
            json!("dark"),
            json!(true),
            json!("trust"),
            json!("auto"),
            json!(["a"]),
            json!(null),
            json!("짧게"),
            json!(["https://a.example.com"]),
            json!("en"),
            json!({}),
            json!([{"name": "메모", "bundle": "com.apple.Notes"}]),
            json!(300),
        ];
        for k in PREF_KEYS {
            assert!(
                samples.iter().any(|v| pref_ok(k, v)),
                "{k} 에 맞는 값이 없어요"
            );
        }
        assert!(PREF_KEYS.contains(&"confirm") && PREF_KEYS.contains(&"usage_auto"));
        assert!(!pref_ok("confirm", &json!("yolo")));
        assert!(PREF_KEYS.contains(&"auto_handoff"));
        assert!(pref_ok("auto_handoff", &json!(null)) && pref_ok("auto_handoff", &json!("Codex")));
        assert!(
            !pref_ok("auto_handoff", &json!("codex")) && !pref_ok("auto_handoff", &json!(true))
        );
        // 안전 점검을 맡길 AI(이슈 482)
        assert!(PREF_KEYS.contains(&"check_ai"));
        assert!(pref_ok("check_ai", &json!(null)) && pref_ok("check_ai", &json!("Codex")));
        assert!(!pref_ok("check_ai", &json!("codex")) && !pref_ok("check_ai", &json!(true)));
        // 목록 폭(이슈 372): 범위 밖·정수 아닌 값은 받지 않는다
        assert!(pref_ok("sidebar_width", &json!(220)) && pref_ok("sidebar_width", &json!(420)));
        assert!(!pref_ok("sidebar_width", &json!(219)) && !pref_ok("sidebar_width", &json!(9999)));
        assert!(
            !pref_ok("sidebar_width", &json!(300.5)) && !pref_ok("sidebar_width", &json!("300"))
        );
        // 접힌 묶음(이슈 383): 글자 키 300개까지, 빈 키·긴 키·글자 아닌 값은 받지 않는다
        assert!(pref_ok(
            "folded",
            &json!(["/Users/me/웹", "sub#/Users/me/웹/블로그"])
        ));
        assert!(!pref_ok("folded", &json!(vec!["a"; 301])));
        assert!(!pref_ok("folded", &json!(["x".repeat(4097)])));
        assert!(!pref_ok("folded", &json!([""])) && !pref_ok("folded", &json!([1])));
        // 허락한 사이트(이슈 148): 맞춘 꼴만, 파일 주소·맞추지 않은 꼴은 받지 않는다
        assert!(pref_ok("browse_sites", &json!([])));
        assert!(!pref_ok("browse_sites", &json!(["file:///etc"])));
        assert!(!pref_ok("browse_sites", &json!(["naver.com"])));
        // 허락한 앱(이슈 296): 번들 ID 항목만, 막는 앱·예전 이름 글자·덧붙인 칸·중복은 받지 않는다
        let memo = json!({"name": "메모", "bundle": "com.apple.Notes"});
        assert!(pref_ok("desktop_apps", &json!([memo])));
        assert!(pref_ok("desktop_apps", &json!([])));
        assert!(!pref_ok("desktop_apps", &json!(["메모"])));
        assert!(!pref_ok(
            "desktop_apps",
            &json!([{"name": "터미널", "bundle": "com.apple.Terminal"}])
        ));
        assert!(!pref_ok(
            "desktop_apps",
            &json!([{"name": " 메모", "bundle": "com.apple.Notes"}])
        ));
        assert!(!pref_ok(
            "desktop_apps",
            &json!([{"name": "메모", "bundle": "com.apple.Notes", "x": 1}])
        ));
        assert!(!pref_ok(
            "desktop_apps",
            &json!([memo, {"name": "메모2", "bundle": "com.apple.Notes"}])
        ));
        assert!(pref_ok("tone", &json!("쉽게")) && !pref_ok("tone", &json!("반말")));
        // 화면 언어(이슈 246): 고를 수 있는 것만
        assert!(pref_ok("lang", &json!("ko")) && !pref_ok("lang", &json!("fr")));
        // 고른 계정(#252): 아는 서비스 이름과 Calcifer 가 만든 id 꼴만
        assert!(pref_ok("accounts", &json!({"Claude Code": "0123456789ab"})));
        assert!(!pref_ok("accounts", &json!({"Claude Code": "../x"})));
        assert!(!pref_ok(
            "accounts",
            &json!({"없는 서비스": "0123456789ab"})
        ));
        assert!(!pref_ok("accounts", &json!({"Codex": 1})));
        assert!(
            !pref_ok("accounts", &json!({"Gemini CLI": "0123456789ab"})),
            "계정을 받지 않는 서비스"
        );
        assert!(!pref_ok("accounts", &json!(["0123456789ab"])));
    }
}
