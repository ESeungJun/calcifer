//! 팀 꾸러미 명령(이슈 143): 만들기·열어 보기·고른 것 더하기. 일은 `calcifer_core::teampack` 이 한다.
//! - 만들 때 화면은 이름만 보낸다. 스킬 폴더·연결은 여기서 찾은 목록 안에서만 고른다.
//! - 받을 때 연 파일 경로는 이 상태에만 두고, 더하기는 그 파일을 다시 읽어 검사한 뒤 고른 것만 더한다.

use crate::commands::Core;
use calcifer_core::connections::{self, Book as Links};
use calcifer_core::extensions::Kind;
use calcifer_core::folders::{self, Guides};
use calcifer_core::teampack::{self, Pack, SharedGuide};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

#[derive(Default)]
pub struct Opened(Mutex<Option<PathBuf>>);

fn folder_of(core: &Core, id: Option<&str>) -> Option<String> {
    let id = id?;
    core.store.lock().unwrap().get(id).map(|s| s.folder.clone())
}

/// 만들기 창에 보일 것: 이 폴더 지침이 있는지, 켜 둔 스킬, 연결 이름
#[derive(Serialize)]
pub struct Choices {
    pub guide: bool,
    pub skills: Vec<SkillChoice>,
    pub links: Vec<String>,
}

#[derive(Serialize)]
pub struct SkillChoice {
    pub name: String,
    pub description: String,
}

fn skills_on(folder: Option<&str>) -> Vec<calcifer_core::extensions::Item> {
    let (items, _) = crate::settings::ext_items(folder.map(std::path::Path::new));
    items
        .into_iter()
        .filter(|i| i.kind == Kind::Skill && i.on && !i.linked)
        .collect()
}

#[tauri::command]
pub fn pack_choices(core: State<Core>, id: Option<String>) -> Choices {
    let folder = folder_of(&core, id.as_deref());
    let guide = folder
        .as_deref()
        .map(|f| SharedGuide::from_guide(&Guides::open(core.base.join(folders::FILE)).get(f)))
        .is_some_and(|g| !g.is_empty());
    Choices {
        guide,
        skills: skills_on(folder.as_deref())
            .into_iter()
            .map(|i| SkillChoice {
                name: i.name,
                description: i.description,
            })
            .collect(),
        links: Links::open(core.base.join("connections.json"))
            .views()
            .into_iter()
            .map(|l| l.name)
            .collect(),
    }
}

#[derive(Deserialize)]
pub struct MakeInput {
    pub id: Option<String>,
    #[serde(default)]
    pub guide: bool,
    #[serde(default)]
    pub skills: Vec<String>,
    #[serde(default)]
    pub links: Vec<String>,
}

/// 꾸러미 zip 을 만들어 사용자가 고른 곳에 저장한다. 저장한 경로, 그만두면 None.
#[tauri::command]
pub async fn pack_make(
    app: AppHandle,
    core: State<'_, Core>,
    input: MakeInput,
) -> Result<Option<String>, String> {
    let folder = folder_of(&core, input.id.as_deref());
    let guide = match (&folder, input.guide) {
        (Some(f), true) => Some(SharedGuide::from_guide(
            &Guides::open(core.base.join(folders::FILE)).get(f),
        )),
        _ => None,
    };
    let found = skills_on(folder.as_deref());
    let mut dirs = vec![];
    for n in &input.skills {
        let it = found
            .iter()
            .find(|i| &i.name == n)
            .ok_or_else(|| calcifer_core::tr!("'{n}' 스킬을 찾지 못했어요.", n))?;
        dirs.push(
            it.path
                .parent()
                .ok_or(calcifer_core::tr!("스킬 폴더를 찾지 못했어요."))?
                .to_path_buf(),
        );
    }
    let book = Links::open(core.base.join("connections.json"));
    let picked: Vec<&connections::Connection> = book
        .items
        .iter()
        .filter(|c| input.links.contains(&c.name))
        .collect();
    let links = (!picked.is_empty()).then(|| connections::share_config(&picked));
    if guide.as_ref().is_none_or(SharedGuide::is_empty) && dirs.is_empty() && links.is_none() {
        return Err(calcifer_core::tr!("담을 것을 하나 이상 골라 주세요.").into());
    }
    let name = match (dirs.len(), guide.is_some(), links.is_some()) {
        (1, false, false) => calcifer_core::tr!("{name} 스킬.zip", name = input.skills[0]),
        _ => calcifer_core::tr!("팀 꾸러미.zip").to_string(),
    };
    let dialog = app.clone();
    let target = tauri::async_runtime::spawn_blocking(move || {
        dialog
            .dialog()
            .file()
            .set_title(calcifer_core::tr!("꾸러미 저장"))
            .set_file_name(name)
            .add_filter("zip", &["zip"])
            .blocking_save_file()
    })
    .await
    .ok()
    .flatten()
    .and_then(|p| p.into_path().ok());
    let Some(t) = target else { return Ok(None) };
    teampack::make(&t, guide.as_ref(), &dirs, links.as_ref())?;
    Ok(Some(t.display().to_string()))
}

/// 꾸러미를 골라 열어 본다(아직 아무것도 더하지 않는다). 그만두면 None.
#[tauri::command]
pub async fn pack_open(app: AppHandle, opened: State<'_, Opened>) -> Result<Option<Pack>, String> {
    let picked = tauri::async_runtime::spawn_blocking(move || {
        app.dialog()
            .file()
            .set_title(calcifer_core::tr!("받은 꾸러미 열기"))
            .add_filter("zip", &["zip"])
            .blocking_pick_file()
    })
    .await
    .ok()
    .flatten()
    .and_then(|p| p.into_path().ok());
    let Some(path) = picked else { return Ok(None) };
    let pack = teampack::read(&path)?;
    *opened.0.lock().unwrap() = Some(path);
    Ok(Some(pack))
}

#[derive(Deserialize)]
pub struct ApplyInput {
    /// 지침을 더할 대화(그 폴더)
    pub id: Option<String>,
    #[serde(default)]
    pub guide: bool,
    #[serde(default)]
    pub skills: Vec<String>,
    #[serde(default)]
    pub links: bool,
}

#[derive(Serialize, Default)]
pub struct Applied {
    pub guide: bool,
    pub skills: Vec<String>,
    pub skipped: Vec<String>,
    pub links: Vec<String>,
}

/// 열어 본 꾸러미에서 고른 것만 더한다. 스킬은 같은 이름이 있으면 건너뛰고, 연결은 열쇠 칸이 빈 채로 더한다.
#[tauri::command]
pub fn pack_apply(
    core: State<Core>,
    opened: State<Opened>,
    input: ApplyInput,
) -> Result<Applied, String> {
    let path = opened
        .0
        .lock()
        .unwrap()
        .clone()
        .ok_or(calcifer_core::tr!("먼저 꾸러미를 열어 주세요."))?;
    let pack = teampack::read(&path)?;
    let mut out = Applied::default();
    if input.guide
        && let Some(g) = &pack.guide
    {
        let folder = folder_of(&core, input.id.as_deref())
            .ok_or(calcifer_core::tr!("지침을 추가할 대화를 찾지 못했어요."))?;
        let mut guides = Guides::open(core.base.join(folders::FILE));
        let mut now = guides.get(&folder);
        if !g.guide.trim().is_empty() && !now.guide.contains(g.guide.trim()) {
            now.guide = [now.guide.trim(), g.guide.trim()]
                .into_iter()
                .filter(|t| !t.is_empty())
                .collect::<Vec<_>>()
                .join("\n\n");
        }
        for k in &g.keep {
            if !now.keep.contains(k) {
                now.keep.push(k.clone());
            }
        }
        now.readonly |= g.readonly;
        guides.set(&folder, now)?;
        out.guide = true;
    }
    if !input.skills.is_empty() {
        let home = std::env::home_dir().ok_or(calcifer_core::tr!("홈 폴더를 찾지 못했어요."))?;
        let root = home.join(".claude").join("skills");
        for s in pack
            .skills
            .iter()
            .filter(|s| input.skills.contains(&s.name))
        {
            if teampack::add_skill(&root, s)? {
                out.skills.push(s.name.clone());
            } else {
                out.skipped.push(s.name.clone());
            }
        }
    }
    if input.links && !pack.links.is_empty() {
        let mut book = Links::open(core.base.join("connections.json"));
        let found = connections::parse(&pack.links, &book.names())?;
        for c in found {
            out.links.push(c.name.clone());
            book.put(c);
        }
        if !out.links.is_empty() && !book.save() {
            return Err(calcifer_core::tr!("연결을 저장하지 못했어요.").into());
        }
    }
    Ok(out)
}
