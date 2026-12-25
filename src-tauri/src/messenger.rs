//! 메신저로 일 맡기기(이슈 247). 무엇을 받고 버릴지는 `calcifer_core::messenger` 가 정하고,
//! 여기서는 텔레그램에서 글을 받아(롱 폴링) 정해 둔 폴더의 새 대화에 '읽기만'으로 보내고,
//! 그 대화가 끝나면 답을 줄여 같은 채팅으로 보낸다. Calcifer 가 켜져 있을 때만 돈다.

use crate::commands::{Core, SendInput};
use calcifer_core::engine::ServiceId;
use calcifer_core::messenger::{self as m, Action, Config, View};
use calcifer_core::run::{ANSWER, FAILED};
use calcifer_core::tr;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use tauri::{AppHandle, Manager, State};

/// 한 번 기다리는 시간(초). 새 글이 오면 바로 돌아온다
const WAIT: u64 = 25;

/// 연결·끊기마다 올린다. 받는 중에 바뀌면 그때 받은 글은 버린다(끊은 뒤에 온 글이 일이 되지 않게)
static GEN: AtomicU64 = AtomicU64::new(0);

/// 메신저로 맡긴 일을 한 번에 몇 개까지 돌리나(묶인 계정을 뺏겨도 컴퓨터·사용량을 다 쓰지 않게)
const RUNNING_MAX: usize = 2;

/// 마지막으로 받지 못한 까닭(화면에 보인다). 다시 받으면 비운다
static PROBLEM: Mutex<Option<String>> = Mutex::new(None);

/// 메신저가 맡긴 대화 → (답을 보낼 채팅, 메신저가 보낸 내 요청의 자리).
/// 그 대화에서 나중에 컴퓨터로 보낸 요청의 답은 자리가 달라 보내지 않는다.
/// 자리는 보낸 뒤에 채운다(그 전에 끝나면 새 대화라 마지막 내 요청이 곧 메신저가 보낸 것)
#[derive(Default)]
pub struct Waiting(Mutex<HashMap<String, (i64, Option<usize>)>>);

pub fn start(app: AppHandle) {
    app.manage(Waiting::default());
    tauri::async_runtime::spawn(async move {
        let mut pause = 0u64;
        loop {
            if pause > 0 {
                tokio::time::sleep(Duration::from_secs(pause)).await;
            }
            pause = match tick(&app).await {
                Ok(true) => {
                    *PROBLEM.lock().unwrap() = None;
                    0
                }
                // 연결 안 됨: 화면에서 연결하면 몇 초 안에 받기 시작
                Ok(false) => 3,
                // 서버에 닿지 못함: 5초부터 1분까지 늘려 가며 다시
                Err(e) => {
                    eprintln!("메신저 받기 실패: {e}"); // i18n-ok: 로그
                    *PROBLEM.lock().unwrap() = Some(e);
                    (pause * 2).clamp(5, 60)
                }
            };
        }
    });
}

/// 예전 설정에 맡길 폴더의 실제 경로를 적는다. 앱을 켤 때 한 번(이슈 502)
pub fn pin(core: &Core) {
    let open = || Config::open(&core.base);
    let old = {
        let _held = m::lock();
        open()
    };
    // 네트워크 폴더는 오래 걸릴 수 있어 설정 잠금 밖에서 찾는다
    let (None, Some(folder)) = (&old.real, &old.folder) else {
        return;
    };
    let Ok(real) = Path::new(folder).canonicalize() else {
        return;
    };
    let _held = m::lock();
    let mut cfg = open();
    if cfg.real.is_none() && cfg.folder == old.folder {
        cfg.real = real.to_str().map(str::to_string);
        let _ = cfg.save(&core.base);
    }
}

fn base(app: &AppHandle) -> std::path::PathBuf {
    app.state::<Core>().base.clone()
}

/// 한 번 받아 처리한다. 연결 안 됐으면 Ok(false)
async fn tick(app: &AppHandle) -> Result<bool, String> {
    let dir = base(app);
    // 세대는 설정을 읽는 잠금 안에서 함께 읽는다(그 사이 다른 토큰으로 연결해도 섞이지 않게)
    let (cfg, seen) = {
        let _held = m::lock();
        (Config::open(&dir), GEN.load(Ordering::SeqCst))
    };
    if !cfg.connected() {
        return Ok(false);
    }
    let got_token = cfg.token.clone();
    let got = {
        let cfg = cfg.clone();
        tauri::async_runtime::spawn_blocking(move || m::get_updates(&cfg, WAIT))
            .await
            .map_err(|e| e.to_string())??
    };
    if got.is_empty() {
        return Ok(true);
    }
    let (cfg, todo) = {
        let _held = m::lock();
        if GEN.load(Ordering::SeqCst) != seen {
            return Ok(true);
        }
        let mut cfg = Config::open(&dir);
        if !cfg.connected() || cfg.token != got_token {
            return Ok(true);
        }
        let t = m::now();
        let todo: Vec<(i64, Action)> = got
            .iter()
            .map(|g| (g.chat, m::take(&mut cfg, g, t)))
            .collect();
        cfg.save(&dir)?;
        (cfg, todo)
    };
    for (chat, action) in todo {
        // 처리하는 동안 끊거나 다시 연결했으면 남은 일은 시작하지 않는다
        if GEN.load(Ordering::SeqCst) != seen {
            break;
        }
        act(app, &cfg, chat, action).await;
    }
    Ok(true)
}

async fn reply(cfg: &Config, chat: i64, text: String) {
    let cfg = cfg.clone();
    let sent = tauri::async_runtime::spawn_blocking(move || m::send(&cfg, chat, &text)).await;
    if let Ok(Err(e)) = sent {
        eprintln!("메신저로 보내지 못했어요: {e}"); // i18n-ok: 로그
    }
}

async fn act(app: &AppHandle, cfg: &Config, chat: i64, action: Action) {
    match action {
        Action::Pair => {
            reply(cfg, chat, tr!("Calcifer 와 연결됐어요. 맡길 일을 글로 보내 주세요. 답은 읽기만 해서 드리고, 파일은 바꾸지 않아요.").to_string()).await;
        }
        Action::Help => {
            reply(cfg, chat, tr!("맡길 일을 글로 보내 주세요. 정해 둔 폴더에서 새 대화로 시작하고, 끝나면 답을 여기로 보내 드려요. 파일을 바꾸는 일은 컴퓨터에서 이어서 해 주세요.").to_string()).await;
        }
        Action::Task(text) => {
            let msg = match begin(app, cfg, chat, text).await {
                Ok(()) => tr!("받았어요. 끝나면 답을 보내 드릴게요.").to_string(),
                Err(e) => e,
            };
            reply(cfg, chat, msg).await;
        }
        Action::Miss | Action::Ignore => {}
    }
}

/// 정해 둔 폴더에 새 대화를 만들어 밖에서 온 요청(읽기만, 연결·기억 없이)으로 보낸다
async fn begin(app: &AppHandle, cfg: &Config, chat: i64, text: String) -> Result<(), String> {
    let Some(folder) = cfg.folder.clone() else {
        return Err(
            tr!("Calcifer 설정 › 모바일 연동 › 메신저에서 일할 폴더를 먼저 골라 주세요.")
                .to_string(),
        );
    };
    // 앱을 켤 때 적지 못한 예전 설정이면(그때 폴더가 없었음) 지금 가리키는 곳을 믿지 않고 다시 고르게 한다(이슈 502)
    let real = cfg.real.as_deref().ok_or(tr!(
        "맡길 폴더를 확인하지 못했어요. Calcifer 설정 › 모바일 연동 › 메신저에서 일할 폴더를 다시 골라 주세요."
    ))?;
    let core = app.state::<Core>().inner().clone();
    let memory = app.state::<crate::extras::Memory>().inner().clone();
    let (service, model, label, effort) = crate::schedules::choice(&core);
    // Codex 는 읽기만 모드에서도 폴더 밖 파일을 읽을 수 있어, 답이 밖으로 나가는 메신저에는 쓰지 않는다
    if service == ServiceId::Codex {
        return Err(tr!("Codex 는 폴더 밖 파일도 읽을 수 있어서 메신저로 맡긴 일에는 쓰지 않아요. Calcifer 에서 AI 서비스를 Claude Code 나 Gemini CLI 로 바꿔 주세요.").to_string());
    }
    {
        let waiting = app.state::<Waiting>();
        let mut w = waiting.0.lock().unwrap();
        // 멈춰서 끝난 일은 표에서 뺀 뒤 센다
        w.retain(|id, _| core.is_running(id));
        if w.len() >= RUNNING_MAX {
            return Err(tr!(
                "앞서 맡긴 일 {n}개가 아직 진행 중이에요. 끝나면 다시 보내 주세요.",
                n = RUNNING_MAX
            ));
        }
    }
    let id = core
        .create_with(Path::new(&folder), false)
        .map_err(|e| tr!("대화를 만들지 못했어요: {e}", e = e))?;
    // 새 대화에 적힌 실제 경로가 고를 때와 다르면 맡기지 않고 빈 대화를 치운다
    let site = core.store.lock().unwrap().get(&id).map(|s| s.site());
    let place = site.map(|s| s.known_place()).unwrap_or_default();
    if let Err(e) = calcifer_core::store::still(&place, Path::new(real)) {
        let _ = core.remove(&id);
        return Err(e);
    }
    // 아주 빨리 끝나도 답을 놓치지 않게 보내기 전에 표에 넣는다
    app.state::<Waiting>()
        .0
        .lock()
        .unwrap()
        .insert(id.clone(), (chat, None));
    let input = SendInput::remote(id.clone(), text, service, model, label, effort);
    if let Err(e) = crate::commands::send_with(&core, &memory, input).await {
        app.state::<Waiting>().0.lock().unwrap().remove(&id);
        return Err(tr!("요청을 보내지 못했어요: {e}", e = e));
    }
    let at = last_mine(&core, &id);
    if let Some(slot) = app.state::<Waiting>().0.lock().unwrap().get_mut(&id) {
        slot.1 = at;
    }
    Ok(())
}

/// 그 대화의 마지막 내 요청 자리
fn last_mine(core: &Core, id: &str) -> Option<usize> {
    let st = core.store.lock().unwrap();
    st.get(id)?
        .messages
        .iter()
        .rposition(|x| calcifer_core::view::view(x).kind == "mine")
}

/// 대화 하나가 끝났을 때(엔진 "done"). 메신저가 맡긴 요청의 답이면 보내고 true(이때는 끝남 알림을 또 보내지 않는다)
pub fn on_done(app: &AppHandle, id: &str) -> bool {
    let Some(waiting) = app.try_state::<Waiting>() else {
        return false;
    };
    let Some((chat, at)) = waiting.0.lock().unwrap().remove(id) else {
        return false;
    };
    let core = app.state::<Core>().inner().clone();
    let now = last_mine(&core, id);
    // 멈춘 뒤 컴퓨터에서 같은 대화에 보낸 요청의 답은 보내지 않는다
    let Some(at) = at.or(now) else {
        return false;
    };
    if now != Some(at) {
        return false;
    }
    let text = {
        let st = core.store.lock().unwrap();
        st.get(id)
            .and_then(|s| {
                s.messages
                    .get(at..)?
                    .iter()
                    .rev()
                    .find(|x| x.title == ANSWER || x.title == FAILED)
            })
            .map(|x| {
                let body = calcifer_core::view::view(x).body;
                if x.title == FAILED {
                    tr!("일을 마치지 못했어요: {body}", body = body)
                } else {
                    body
                }
            })
            .unwrap_or_else(|| {
                tr!("작업이 끝났어요. 자세한 것은 Calcifer 에서 봐 주세요.").to_string()
            })
    };
    let dir = base(app);
    tauri::async_runtime::spawn(async move {
        let cfg = {
            let _held = m::lock();
            Config::open(&dir)
        };
        // 그 사이 끊었거나 다른 채팅으로 다시 묶었으면 보내지 않는다
        if !cfg.connected() || cfg.chat != Some(chat) {
            return;
        }
        reply(&cfg, chat, m::summary(&text)).await;
    });
    true
}

// ── 화면 명령 ─────────────────────────────────────────

#[tauri::command]
pub fn messenger_get(core: State<Core>) -> View {
    let _held = m::lock();
    let mut v = Config::open(&core.base).view(m::now());
    if v.connected {
        v.problem = PROBLEM.lock().unwrap().clone();
    }
    v
}

/// 봇 토큰으로 연결한다. 토큰이 맞으면 묶기 코드를 새로 받는다(일할 폴더는 그대로)
#[tauri::command]
pub async fn messenger_connect(core: State<'_, Core>, token: String) -> Result<View, String> {
    let token = token.trim().to_string();
    if !m::token_ok(&token) {
        return Err(tr!(
            "봇 토큰 꼴이 맞지 않아요. BotFather 가 준 '숫자:글자' 꼴 전체를 붙여 넣어 주세요."
        )
        .to_string());
    }
    let api = {
        let _held = m::lock();
        Config::open(&core.base).api().to_string()
    };
    let t2 = token.clone();
    // 봇 이름을 받고, 연결 전에 쌓여 있던 글은 건너뛴다(미리 보낸 글이 일·묶기 시도가 되지 않게)
    let (bot, offset) = tauri::async_runtime::spawn_blocking(move || {
        Ok::<_, String>((m::get_me(&api, &t2)?, m::latest_offset(&api, &t2)?))
    })
    .await
    .map_err(|e| e.to_string())??;
    let _held = m::lock();
    let old = Config::open(&core.base);
    let mut cfg = Config {
        token,
        bot,
        folder: old.folder,
        real: old.real,
        api: old.api,
        offset,
        ..Default::default()
    };
    cfg.new_code(m::now());
    cfg.save(&core.base)?;
    GEN.fetch_add(1, Ordering::SeqCst);
    *PROBLEM.lock().unwrap() = None;
    Ok(cfg.view(m::now()))
}

/// 묶기 코드를 새로 받는다(묶인 채팅은 풀린다)
#[tauri::command]
pub fn messenger_code(core: State<Core>) -> Result<View, String> {
    let _held = m::lock();
    let mut cfg = Config::open(&core.base);
    if !cfg.connected() {
        return Err(tr!("먼저 봇을 연결해 주세요.").to_string());
    }
    cfg.new_code(m::now());
    cfg.save(&core.base)?;
    GEN.fetch_add(1, Ordering::SeqCst);
    *PROBLEM.lock().unwrap() = None;
    Ok(cfg.view(m::now()))
}

/// 맡긴 일을 할 폴더
#[tauri::command]
pub fn messenger_folder(core: State<Core>, folder: String) -> Result<View, String> {
    let path = Path::new(&folder);
    if !path.is_dir() {
        return Err(tr!("폴더를 찾지 못했어요.").into());
    }
    // 홈·디스크 맨 위는 받지 않는다(밖에서 맡긴 일이 내 파일 전체를 읽게 되지 않게)
    let real = path.canonicalize().map_err(|e| e.to_string())?;
    let home =
        std::env::var_os("HOME").and_then(|h| std::path::PathBuf::from(h).canonicalize().ok());
    if real.parent().is_none() || home.as_deref() == Some(real.as_path()) {
        return Err(
            tr!("홈 폴더나 디스크 맨 위는 고를 수 없어요. 일할 폴더 하나를 골라 주세요.")
                .to_string(),
        );
    }
    let _held = m::lock();
    let mut cfg = Config::open(&core.base);
    if !cfg.connected() {
        return Err(tr!("먼저 봇을 연결해 주세요.").to_string());
    }
    cfg.folder = Some(folder);
    cfg.real = real.to_str().map(str::to_string);
    cfg.save(&core.base)?;
    Ok(cfg.view(m::now()))
}

/// 끝남·확인 필요 알림을 텔레그램으로도 보낼지(이슈 399)
#[tauri::command]
pub fn messenger_alert(core: State<Core>, on: bool) -> Result<View, String> {
    let _held = m::lock();
    let mut cfg = Config::open(&core.base);
    if !cfg.paired() {
        return Err(tr!("먼저 텔레그램을 묶어 주세요.").to_string());
    }
    cfg.alert = on;
    cfg.save(&core.base)?;
    Ok(cfg.view(m::now()))
}

/// 끝남·확인 필요를 묶인 텔레그램으로 알린다. 켜 두었을 때만
pub fn alert(app: &AppHandle, n: &calcifer_core::notice::Notice) {
    let dir = base(app);
    let text = format!("{}\n{}", n.title, n.body);
    tauri::async_runtime::spawn(async move {
        let cfg = {
            let _held = m::lock();
            Config::open(&dir)
        };
        if let Some(chat) = cfg.chat.filter(|_| cfg.alert && cfg.connected()) {
            reply(&cfg, chat, text).await;
        }
    });
}

/// 연결 끊기: 토큰·묶인 채팅을 지운다
#[tauri::command]
pub fn messenger_disconnect(core: State<Core>, waiting: State<Waiting>) {
    let _held = m::lock();
    m::forget(&core.base);
    GEN.fetch_add(1, Ordering::SeqCst);
    waiting.0.lock().unwrap().clear();
}
