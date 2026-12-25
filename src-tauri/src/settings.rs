//! 설정 페이지가 부르는 명령: 기억·사용량·도구 연결·스킬과 에이전트·결과 공유·새 버전.
//! 엔진(calcifer-core)을 부르기만 한다(설계서 S1). 열쇠 값은 화면으로 보내지 않는다(LinkView 만).

use crate::commands::Core;
use crate::extras::Memory;
use calcifer_core::connections::{self, Book as Links, LinkView};
use calcifer_core::extensions::{self, Item};
use calcifer_core::folders::{self, FolderGuide, Guides};
use calcifer_core::memory::{By, Item as Note, Why};
use calcifer_core::{mcpprobe, share, update, usage};
use serde::Serialize;
use std::path::Path;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

/// 관리자 정책이 도구 연결을 막았으면 더하지 않는다(이슈 232)
fn policy_links() -> Result<(), String> {
    if calcifer_core::policy::current().links_ok() {
        Ok(())
    } else {
        Err(calcifer_core::tr!("관리자 정책으로 도구 연결을 쓸 수 없어요.").into())
    }
}

pub(crate) fn links_book(core: &Core) -> Links {
    Links::open(core.base.join("connections.json"))
}

// ── 이 폴더 지침(이슈 137) ─────────────────────────────────

#[derive(Serialize)]
pub struct FolderView {
    folder: String,
    folder_name: String,
    guide: FolderGuide,
    /// AI 에게 실제로 붙는 글(미리 보기). 비었으면 아무것도 붙지 않는다
    preview: String,
    /// 지금 폴더에 없는 참고 파일(저장하면 빠진다)
    missing: Vec<String>,
}

fn folder_view(folder: &str, guide: FolderGuide) -> FolderView {
    FolderView {
        folder: folder.to_string(),
        folder_name: Path::new(folder)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| folder.to_string()),
        preview: folders::prompt(Path::new(folder), &guide),
        missing: folders::missing(Path::new(folder), &guide),
        guide,
    }
}

fn conv_folder(core: &Core, id: &str) -> Result<String, String> {
    core.store
        .lock()
        .unwrap()
        .get(id)
        .map(|s| s.folder.clone())
        .ok_or_else(|| calcifer_core::tr!("대화를 찾지 못했어요.").into())
}

/// 그 대화 폴더의 설정. 새 요청부터 쓴다.
#[tauri::command]
pub fn folder_guide_get(core: State<Core>, id: String) -> Result<FolderView, String> {
    let folder = conv_folder(&core, &id)?;
    let g = Guides::open(core.base.join(folders::FILE)).get(&folder);
    Ok(folder_view(&folder, g))
}

/// 저장하고 다듬은 값을 돌려준다. 모두 비우면 지운다.
#[tauri::command]
pub fn folder_guide_set(
    core: State<Core>,
    id: String,
    guide: FolderGuide,
) -> Result<FolderView, String> {
    let folder = conv_folder(&core, &id)?;
    let saved = Guides::open(core.base.join(folders::FILE)).set(&folder, guide)?;
    Ok(folder_view(&folder, saved))
}

/// 저장하지 않고 실제로 붙을 글만 만든다(창의 미리 보기). 저장 때와 같은 오류를 돌려준다.
#[tauri::command]
pub fn folder_guide_preview(
    core: State<Core>,
    id: String,
    guide: FolderGuide,
) -> Result<String, String> {
    let folder = conv_folder(&core, &id)?;
    folders::preview(Path::new(&folder), guide)
}

// ── 기억 ──────────────────────────────────────────────

#[derive(Serialize)]
pub struct MemoryView {
    on: bool,
    items: Vec<Note>,
    notice: String,
}

#[tauri::command]
pub fn memory_get(memory: State<Memory>) -> MemoryView {
    let b = memory.lock().unwrap();
    MemoryView {
        on: b.on,
        items: b.items.clone(),
        notice: b.notice.clone(),
    }
}

fn why_text(why: Option<&Why>) -> String {
    match why {
        Some(Why::Empty) => calcifer_core::tr!("기억할 글을 적어 주세요.").into(),
        Some(Why::Risky) => {
            calcifer_core::tr!("개인정보나 비밀값처럼 보여서 기억하지 않았어요.").into()
        }
        Some(Why::Exists) => calcifer_core::tr!("이미 기억하고 있어요.").into(),
        Some(Why::Full) => calcifer_core::tr!(
            "더 기억할 자리가 없어요. 쓰지 않는 기억을 지운 뒤 다시 추가해 주세요."
        )
        .into(),
        _ => calcifer_core::tr!("기억을 저장하지 못했어요. 잠시 뒤 다시 해 주세요.").into(),
    }
}

#[tauri::command]
pub fn memory_add(memory: State<Memory>, text: String) -> Result<(), String> {
    let mut b = memory.lock().unwrap();
    b.add(&text, By::Me, None)
        .map(|_| ())
        .ok_or_else(|| why_text(b.why.as_ref()))
}

#[tauri::command]
pub fn memory_edit(memory: State<Memory>, index: usize, text: String) -> Result<(), String> {
    let mut b = memory.lock().unwrap();
    if b.edit(index, &text) {
        Ok(())
    } else {
        Err(why_text(b.why.as_ref()))
    }
}

#[tauri::command]
pub fn memory_remove(memory: State<Memory>, index: usize) {
    memory.lock().unwrap().remove(index);
}

#[tauri::command]
pub fn memory_clear(memory: State<Memory>) {
    memory.lock().unwrap().clear();
}

#[tauri::command]
pub fn memory_turn(memory: State<Memory>, on: bool) {
    memory.lock().unwrap().turn(on);
}

// ── 사용량 ────────────────────────────────────────────

#[derive(Serialize)]
pub struct UsageView {
    today: u64,
    week: u64,
    week_cost: f64,
    limits: Vec<usage::Limits>,
}

#[tauri::command]
pub fn usage_get(core: State<Core>) -> UsageView {
    let s = usage::summary(&core.base);
    UsageView {
        today: s.today,
        week: s.week,
        week_cost: s.week_cost,
        limits: usage::limits(&core.base),
    }
}

/// 한 서비스(더한 계정이면 그 계정, #252)의 요금제 한도를 지금 새로 받는다(짧은 요청 한 번).
#[tauri::command]
pub async fn usage_refresh(
    core: State<'_, Core>,
    service: calcifer_core::engine::ServiceId,
    account: Option<String>,
) -> Result<Vec<usage::Limits>, String> {
    let account = account.filter(|a| !a.is_empty());
    let dir = calcifer_core::accounts::resolve(&core.base, service, account.as_deref())?;
    // 열쇠 파일(connections.json)이 있는 기록 폴더 말고 빈 폴더에서 띄운다(보안 리뷰)
    let place = core.base.join("probe");
    std::fs::create_dir_all(&place)
        .map_err(|e| calcifer_core::tr!("폴더를 만들지 못했어요: {e}", e = e))?;
    let windows = calcifer_core::engine::probe_limits(service, &place, dir).await?;
    usage::save_limits(&core.base, service, account.as_deref(), &windows);
    Ok(usage::limits(&core.base))
}

// ── 계정 여러 개(#252) ─────────────────────────────────────

#[tauri::command]
pub fn accounts_get(core: State<Core>) -> Vec<calcifer_core::accounts::Account> {
    calcifer_core::accounts::Accounts::open(&core.base)
        .list()
        .to_vec()
}

#[tauri::command]
pub fn account_add(
    core: State<Core>,
    service: calcifer_core::engine::ServiceId,
    name: String,
) -> Result<calcifer_core::accounts::Account, String> {
    let _g = calcifer_core::accounts::lock();
    calcifer_core::accounts::Accounts::open(&core.base).add(service, &name)
}

#[tauri::command]
pub fn account_rename(core: State<Core>, id: String, name: String) -> Result<(), String> {
    let _g = calcifer_core::accounts::lock();
    calcifer_core::accounts::Accounts::open(&core.base).rename(&id, &name)
}

/// 그 계정 폴더로 로그아웃한 뒤(맥 키체인 항목까지) 목록·폴더·남긴 한도·고른 설정을 함께 지운다.
/// 그 계정으로 로그인하는 중이거나 일하는 대화가 있으면 지우지 않는다(지운 폴더로 로그인 정보가 다시 생기지 않게).
/// 로그아웃을 끝내지 못했으면 false(지우기는 그대로 하고 화면이 알린다)
#[tauri::command]
pub async fn account_remove(
    core: State<'_, Core>,
    setups: State<'_, crate::setup::Setups>,
    id: String,
) -> Result<bool, String> {
    use calcifer_core::accounts::Accounts;
    let acc = Accounts::open(&core.base);
    let a = acc
        .get(&id)
        .cloned()
        .ok_or(calcifer_core::tr!("그 계정을 찾지 못했어요."))?;
    if crate::setup::busy(&setups, a.service, &a.id) {
        return Err(calcifer_core::tr!(
            "이 계정으로 로그인 중이에요. 로그인을 끝내거나 취소한 뒤 지워 주세요."
        )
        .into());
    }
    if core.running() > 0 {
        return Err(calcifer_core::tr!("일하는 대화가 끝난 뒤 지워 주세요.").into());
    }
    let logged_out = match acc.dir(&id) {
        Some(dir) => calcifer_core::install::logout(a.service, &dir).await,
        None => true,
    };
    {
        let _g = calcifer_core::accounts::lock();
        Accounts::open(&core.base).remove(&id)?;
    }
    calcifer_core::usage::forget_limits(&core.base, a.service, &a.id);
    let mut p = core.prefs.lock().unwrap();
    let before = p.data.get("accounts").cloned();
    if let Some(m) = p.data.get_mut("accounts").and_then(|v| v.as_object_mut()) {
        m.retain(|_, v| v.as_str() != Some(id.as_str()));
    }
    if p.data.get("accounts") != before.as_ref() {
        p.save();
    }
    Ok(logged_out)
}

// ── 치운 키 넣기(이슈 324) ─────────────────────────────────

/// 켤 때 예전 키 파일을 지웠는지. 화면이 한 번 알리고 나면 false 가 된다.
#[derive(Default)]
pub struct KeysRetired(pub std::sync::atomic::AtomicBool);

#[tauri::command]
pub fn keys_retired(flag: State<KeysRetired>) -> bool {
    flag.0.swap(false, std::sync::atomic::Ordering::SeqCst)
}

// ── 도구 연결 ─────────────────────────────────────────

#[tauri::command]
pub fn links_get(core: State<Core>) -> Vec<LinkView> {
    links_book(&core).views()
}

/// 붙여 넣은 설정(JSON·명령 줄)에서 연결을 더한다. 더한 이름들.
#[tauri::command]
pub fn link_add(core: State<Core>, text: String) -> Result<Vec<String>, String> {
    policy_links()?;
    let mut book = links_book(&core);
    let found = connections::parse(&text, &book.names())?;
    if found.is_empty() {
        return Err(calcifer_core::tr!("연결 설정을 찾지 못했어요. 서비스 안내의 설정 JSON 이나 명령 줄을 그대로 붙여 넣어 주세요.").into());
    }
    let names: Vec<String> = found.iter().map(|c| c.name.clone()).collect();
    for c in found {
        book.put(c);
    }
    if !book.save() {
        return Err(calcifer_core::tr!("연결을 저장하지 못했어요.").into());
    }
    Ok(names)
}

/// Claude Code 에 이미 있는 연결 중 아직 없는 것을 가져온다.
#[tauri::command]
pub fn link_import(core: State<Core>) -> Result<Vec<String>, String> {
    policy_links()?;
    let mut book = links_book(&core);
    let found = book.not_yet(connections::from_claude(None, None));
    let names: Vec<String> = found.iter().map(|c| c.name.clone()).collect();
    for mut c in found {
        // 사용자가 Claude Code 에 직접 넣어 둔 연결이라 이미 믿은 것으로 본다
        c.approved = true;
        book.put(c);
    }
    if !names.is_empty() && !book.save() {
        return Err(calcifer_core::tr!("연결을 저장하지 못했어요.").into());
    }
    Ok(names)
}

#[tauri::command]
pub fn link_remove(core: State<Core>, name: String) -> Result<(), String> {
    let mut book = links_book(&core);
    book.remove(&name);
    if book.save() {
        Ok(())
    } else {
        Err(calcifer_core::tr!("연결을 저장하지 못했어요.").into())
    }
}

/// 도구 하나의 쓰는 방식을 정한다(이슈 146): auto 그냥 쓰기 · ask 확인한 뒤에만 · block 막기.
#[tauri::command]
pub fn link_mode(
    core: State<Core>,
    name: String,
    tool: String,
    mode: String,
) -> Result<(), String> {
    if links_book(&core).set_mode(&name, &tool, &mode) {
        Ok(())
    } else {
        Err(calcifer_core::tr!("도구 쓰는 방식을 저장하지 못했어요.").into())
    }
}

#[tauri::command]
pub fn link_enable(core: State<Core>, name: String, on: bool) -> Result<(), String> {
    let mut book = links_book(&core);
    if !book.set_enabled(&name, on) {
        return Err(calcifer_core::tr!("연결을 찾지 못했어요.").into());
    }
    if book.save() {
        Ok(())
    } else {
        Err(calcifer_core::tr!("연결을 저장하지 못했어요.").into())
    }
}

/// 비어 있는 칸(열쇠·폴더)을 채운다. 값은 파일(600)에만 남고 화면으로 돌아가지 않는다.
#[tauri::command]
pub fn link_fill(
    core: State<Core>,
    name: String,
    place: String,
    key: String,
    value: String,
) -> Result<(), String> {
    let mut book = links_book(&core);
    let Some(mut conn) = book.get(&name).cloned() else {
        return Err(calcifer_core::tr!("연결을 찾지 못했어요.").into());
    };
    if !conn.fill(&place, &key, value.trim()) {
        return Err(calcifer_core::tr!("채울 칸을 찾지 못했어요.").into());
    }
    book.put(conn);
    if book.save() {
        Ok(())
    } else {
        Err(calcifer_core::tr!("연결을 저장하지 못했어요.").into())
    }
}

/// 연결 칸(이슈 348)이 넣은 값으로 먼저 연결을 확인하고, 통과했을 때만 저장한다.
/// 틀린 토큰이 저장돼 칸이 사라지면 다시 넣을 길이 없기 때문이다. `address` 는 화면이 본 연결 주소:
/// 그 사이 이름이 같은 다른 주소 연결로 바뀌었으면 값을 넣지 않는다(공식 토큰이 다른 서버로 가지 않게).
#[tauri::command]
pub async fn link_fill_check(
    core: State<'_, Core>,
    name: String,
    address: String,
    fills: Vec<(String, String, String)>,
) -> Result<mcpprobe::Outcome, String> {
    policy_links()?;
    // 넣을 값을 채운 사본을 만든다. 빈 칸이 아닌 자리(주소 등)는 받지 않고, 주소가 화면이 본 것과 같아야 한다
    let filled = |core: &Core| -> Result<calcifer_core::connections::Connection, String> {
        let mut conn = links_book(core)
            .get(&name)
            .cloned()
            .ok_or(calcifer_core::tr!("연결을 찾지 못했어요."))?;
        let same = |url: &str| {
            !url.is_empty() && url.trim_end_matches('/') == address.trim_end_matches('/')
        };
        if !same(&conn.url) {
            return Err(calcifer_core::tr!(
                "연결 주소가 바뀌었어요. 설정 › 도구 연결에서 확인해 주세요."
            )
            .into());
        }
        let open = conn.missing();
        for (place, key, value) in &fills {
            if !open.contains(&(place.clone(), key.clone())) || !conn.fill(place, key, value.trim())
            {
                return Err(calcifer_core::tr!("채울 칸을 찾지 못했어요.").into());
            }
        }
        if !same(&conn.url) {
            return Err(calcifer_core::tr!("채울 칸을 찾지 못했어요.").into());
        }
        Ok(conn)
    };
    let trial = filled(&core)?;
    let out =
        tauri::async_runtime::spawn_blocking(move || mcpprobe::probe(&trial, mcpprobe::TIMEOUT))
            .await
            .map_err(|e| e.to_string())?;
    if out.ok {
        // 확인하는 동안(최대 90초) 설정에서 그 연결을 지우거나 껐을 수 있다: 지금 연결을 다시 읽어 그 위에 채운다
        let mut conn = filled(&core)?;
        conn.tools = out.tools.clone();
        let mut book = links_book(&core);
        book.put(conn);
        if !book.save() {
            return Err(calcifer_core::tr!("연결을 저장하지 못했어요.").into());
        }
    }
    Ok(out)
}

/// 도구 연결 도우미 대화를 만든다(이슈 348). 더해 둔 연결만 돕는다. `facts` 는 화면이 카드에서 정리한 사실(이름·주소·순서).
/// 돌려주는 값은 (대화 id, 새로 만들었는지). 이미 있으면 그 대화를 돌려준다.
#[tauri::command]
pub fn link_helper_start(
    core: State<Core>,
    name: String,
    title: String,
    facts: String,
) -> Result<(String, bool), String> {
    policy_links()?;
    if links_book(&core).get(&name).is_none() {
        return Err(calcifer_core::tr!("연결을 찾지 못했어요.").into());
    }
    core.create_link_helper(&name, &title, &facts)
}

/// 도우미 대화의 요청마다 붙는 안내: 규칙 + 그 연결의 사실 + 지금 상태. 열쇠 값은 들어가지 않는다(칸 이름만).
pub(crate) fn link_helper_guide(core: &Core, name: &str, facts: &str) -> String {
    let state = match links_book(core)
        .views()
        .into_iter()
        .find(|l| l.name == name)
    {
        None => calcifer_core::tr!(
            "지금 상태: 이 연결은 지워졌어요. 설정 › 도구 연결에서 다시 추가해야 해요."
        )
        .to_string(),
        Some(l) if !l.missing.is_empty() => {
            let labels: Vec<String> = l.missing.iter().map(|m| m.label.clone()).collect();
            calcifer_core::tr!(
                "지금 상태: 아직 채우지 않은 칸이 있어요({labels}).",
                labels = labels.join(", ")
            )
            .to_string()
        }
        Some(l) if l.logged => calcifer_core::tr!(
            "지금 상태: 브라우저 로그인으로 연결됐어요. 로그인한 AI 도구의 대화에서 쓸 수 있어요."
        )
        .to_string(),
        Some(l) if l.tools.is_empty() && l.login => calcifer_core::tr!(
            "지금 상태: 아직 브라우저 로그인을 하지 않았어요. 연결 칸의 '브라우저로 로그인'을 눌러야 해요."
        )
        .to_string(),
        Some(l) if l.tools.is_empty() => {
            calcifer_core::tr!("지금 상태: 칸은 다 채웠고 연결 확인은 아직 통과하지 못했어요.")
                .to_string()
        }
        Some(l) => calcifer_core::tr!(
            "지금 상태: 연결됐어요. 도구 {n}개를 쓸 수 있어요.",
            n = l.tools.len()
        )
        .to_string(),
    };
    format!("{}\n\n{facts}\n{state}", calcifer_core::engine::LINK_HELPER)
}

/// 브라우저 로그인을 기다리는 중인 것을 멈추는 신호(이슈 234). 한 번에 하나만 기다린다
#[derive(Default)]
pub struct LoginStop(pub std::sync::Arc<tokio::sync::Notify>);

/// 열쇠 없이 브라우저 로그인으로 쓰는 연결에 로그인한다(이슈 234). 로그인 창은 AI 도구가 직접 연다
#[tauri::command]
pub async fn link_login(
    core: State<'_, Core>,
    stop: State<'_, LoginStop>,
    name: String,
    service: calcifer_core::engine::ServiceId,
) -> Result<(), String> {
    // 관리자 정책(이슈 232): 연결을 막았거나 쓰지 못하게 한 AI 도구면 로그인도 하지 않는다
    policy_links()?;
    if !calcifer_core::policy::current().allows(service) {
        return Err(calcifer_core::tr!("관리자 정책으로 쓸 수 없는 AI 도구예요.").into());
    }
    let conn = links_book(&core)
        .get(&name)
        .cloned()
        .ok_or(calcifer_core::tr!("연결을 찾지 못했어요."))?;
    let cwd = core.base.join("mcp-login");
    let stop = stop.0.clone();
    calcifer_core::mcplogin::login(service, &conn, &cwd, &stop).await?;
    // 로그인을 마친 것을 남긴다(이슈 348): 화면 알약과 도우미 안내의 '지금 상태'가 같은 값을 읽는다
    let mut book = links_book(&core);
    if let Some(mut c) = book.get(&name).cloned() {
        c.logged = true;
        book.put(c);
        book.save();
    }
    Ok(())
}

/// 기다리는 로그인을 그만둔다
#[tauri::command]
pub fn link_login_cancel(stop: State<LoginStop>) {
    stop.0.notify_waiters();
}

/// 연결을 실제로 켜 보고 도구 목록을 받는다. 받은 도구는 저장해 읽기·쓰기 단계를 나누는 데 쓴다.
/// 흔한 실행기가 아닌 프로그램은 사용자가 확인(`sure`)해야 켜고, 그때 승인을 남긴다(보안 리뷰: 확인은 엔진이 지킨다).
#[tauri::command]
pub async fn link_probe(
    core: State<'_, Core>,
    name: String,
    sure: Option<bool>,
) -> Result<mcpprobe::Outcome, String> {
    let mut conn = links_book(&core)
        .get(&name)
        .cloned()
        .ok_or(calcifer_core::tr!("연결을 찾지 못했어요."))?;
    if conn.unusual() && !conn.approved {
        if sure != Some(true) {
            return Err("unusual".into());
        }
        conn.approved = true;
        let mut book = links_book(&core);
        book.put(conn.clone());
        if !book.save() {
            return Err(calcifer_core::tr!("연결을 저장하지 못했어요.").into());
        }
    }
    let out =
        tauri::async_runtime::spawn_blocking(move || mcpprobe::probe(&conn, mcpprobe::TIMEOUT))
            .await
            .map_err(|e| e.to_string())?;
    if out.ok {
        let mut book = links_book(&core);
        if let Some(mut c) = book.get(&name).cloned() {
            c.tools = out.tools.clone();
            book.put(c);
            book.save();
        }
    }
    Ok(out)
}

// ── 스킬·에이전트 ─────────────────────────────────────

#[derive(Serialize)]
pub struct ExtView {
    items: Vec<Item>,
    unread: Vec<String>,
}

pub(crate) fn ext_items(folder: Option<&Path>) -> (Vec<Item>, Vec<String>) {
    let Some(home) = std::env::home_dir() else {
        return (vec![], vec![]);
    };
    let mut unread = vec![];
    let items = extensions::find(&home, folder, &mut unread);
    (items, unread)
}

#[tauri::command]
pub fn ext_list(folder: Option<String>) -> ExtView {
    let (items, unread) = ext_items(folder.as_deref().map(Path::new));
    ExtView { items, unread }
}

/// 찾은 목록 안의 것만 바꾼다(화면이 보낸 경로를 그대로 믿지 않는다).
fn ext_pick(folder: Option<&str>, path: &str) -> Result<Item, String> {
    let (items, _) = ext_items(folder.map(Path::new));
    items
        .into_iter()
        .find(|i| i.path == Path::new(path))
        .ok_or_else(|| calcifer_core::tr!("목록에 없는 항목이에요.").into())
}

#[tauri::command]
pub fn ext_toggle(core: State<Core>, folder: Option<String>, path: String) -> Result<(), String> {
    let it = ext_pick(folder.as_deref(), &path)?;
    // '모든 폴더' 것은 지금 폴더와 상관없다
    if let Some(f) = &it.guard {
        core.check_folder(f)?;
    }
    extensions::toggle(&it)
        .map(|_| ())
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::AlreadyExists => {
                calcifer_core::tr!("같은 이름이 이미 켜져 있어요. 하나를 지운 뒤 다시 해 주세요.")
                    .into()
            }
            std::io::ErrorKind::PermissionDenied => {
                calcifer_core::tr!("다른 곳을 가리키는 링크라 바꾸지 않았어요.").into()
            }
            _ => calcifer_core::tr!("바꾸지 못했어요: {reason}", reason = extensions::reason(&e)),
        })
}

#[tauri::command]
pub fn ext_trash(core: State<Core>, folder: Option<String>, path: String) -> Result<(), String> {
    let it = ext_pick(folder.as_deref(), &path)?;
    // '모든 폴더' 것은 지금 폴더와 상관없다
    if let Some(f) = &it.guard {
        core.check_folder(f)?;
    }
    extensions::trash(&it).map_err(|e| {
        calcifer_core::tr!(
            "휴지통으로 옮기지 못했어요: {reason}",
            reason = extensions::reason(&e)
        )
    })
}

/// '새로 만들기' 요청에 붙일 안내. 이 안내가 붙은 요청만 calcifer-new 의 결과를 .claude/ 로 설치한다.
/// 스킬 모음(이슈 147): 앱에 넣어 둔 스킬과 이미 깔렸는지
#[tauri::command]
pub fn shop_list() -> Vec<calcifer_core::skillshop::Shelf> {
    std::env::home_dir()
        .map(|h| calcifer_core::skillshop::list(&h))
        .unwrap_or_default()
}

/// 고른 스킬을 '모든 폴더'에 더한다. (더한 것, 이미 있어 건너뛴 것)
#[tauri::command]
pub fn shop_install(names: Vec<String>) -> Result<(Vec<String>, Vec<String>), String> {
    let home = std::env::home_dir().ok_or(calcifer_core::tr!("홈 폴더를 찾지 못했어요."))?;
    calcifer_core::skillshop::install(&home, &names)
}

#[tauri::command]
pub fn ext_advise() -> String {
    calcifer_core::engine::ADVISE.to_string()
}

/// 점검 요청에 붙일 정의 묶음(읽기 전용 답변으로 보낸다).
#[tauri::command]
pub fn ext_checkup(folder: Option<String>) -> String {
    let (items, _) = ext_items(folder.as_deref().map(Path::new));
    format!(
        "{}\n\n{}",
        calcifer_core::engine::CHECKUP,
        extensions::bundle(&items)
    )
}

// ── 결과 공유 ─────────────────────────────────────────

#[tauri::command]
pub async fn share_list(core: State<'_, Core>, id: String) -> Result<share::Candidates, String> {
    let folder = crate::commands::work_folder(&core, &id)?;
    tauri::async_runtime::spawn_blocking(move || share::candidates(&folder))
        .await
        .map_err(|e| e.to_string())
}

/// 고른 파일을 zip 으로 묶어 저장한다. 저장한 경로(취소하면 None).
#[tauri::command]
pub async fn share_zip(
    app: AppHandle,
    core: State<'_, Core>,
    id: String,
    rels: Vec<String>,
) -> Result<Option<String>, String> {
    let folder = crate::commands::folder_of(&core, &id)?;
    let name = format!(
        "{}.zip",
        folder
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or(calcifer_core::tr!("결과").into())
    );
    let target = tauri::async_runtime::spawn_blocking(move || {
        app.dialog()
            .file()
            .set_title(calcifer_core::tr!("결과 공유 파일 저장"))
            .set_file_name(name)
            .add_filter("zip", &["zip"])
            .blocking_save_file()
    })
    .await
    .ok()
    .flatten()
    .and_then(|p| p.into_path().ok());
    let Some(t) = target else { return Ok(None) };
    let out = t.clone();
    // 저장할 곳을 고르는 동안 바뀌었을 수 있어 고른 뒤에 본다
    let folder = crate::commands::work_folder(&core, &id)?;
    tauri::async_runtime::spawn_blocking(move || share::make_zip(&folder, &rels, &t))
        .await
        .map_err(|e| e.to_string())??;
    Ok(Some(out.display().to_string()))
}

// ── 새 버전 ───────────────────────────────────────────

/// 하루에 한 번만 확인한다. 찾아 둔 것이 있으면 그것을 돌려준다.
#[tauri::command]
pub async fn update_check(
    app: AppHandle,
    core: State<'_, Core>,
    force: Option<bool>,
) -> Result<Option<update::Update>, String> {
    let current = app.package_info().version.to_string();
    let now = chrono_now();
    let force = force == Some(true);
    let saved = update::saved(core.prefs.lock().unwrap().data.get("update"), &current);
    // '지금 확인' 단추(force)는 하루 한 번 기다리지 않고 바로 읽는다(이슈 418: 저장된 결과로 '가장 새 버전'이라 했다)
    if !force && !update::due(saved.checked, now) {
        return Ok(saved.found);
    }
    let cur = current.clone();
    let checked = tauri::async_runtime::spawn_blocking(move || update::check(&cur))
        .await
        .map_err(|e| e.to_string())?;
    let found = match checked {
        update::Checked::Unreached if force => {
            return Err(calcifer_core::tr!(
                "새 버전을 확인하지 못했어요. 인터넷 연결을 확인해 주세요."
            )
            .into());
        }
        update::Checked::Unreached => return Ok(saved.found),
        update::Checked::UpToDate => None,
        update::Checked::Found(u) => Some(u),
    };
    let mut prefs = core.prefs.lock().unwrap();
    prefs
        .data
        .insert("update".into(), update::record(now, found.as_ref()));
    let _ = prefs.save();
    Ok(found)
}

fn chrono_now() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}
