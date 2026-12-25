//! 대화 하나에서 여러 폴더 다루기(이슈 178). 판단·안내 글은 `calcifer_core::routes`.

use crate::commands::{Core, SendInput};
use calcifer_core::engine::ServiceId;
use calcifer_core::routes::{self, Linked, Part};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use tauri::State;

struct Here {
    main: PathBuf,
    list: Vec<Linked>,
    title: String,
    space: bool,
    secret: bool,
}

fn here(core: &Core, id: &str) -> Result<Here, String> {
    let st = core.store.lock().unwrap();
    let s = st
        .get(id)
        .ok_or(calcifer_core::tr!("대화를 찾지 못했어요."))?;
    Ok(Here {
        main: PathBuf::from(&s.folder),
        list: routes::linked(&s.extra),
        title: s.title.clone(),
        space: s.workspace().is_some(),
        secret: s.secret(),
    })
}

/// 이 대화에 붙인 폴더
#[tauri::command]
pub fn folders_get(core: State<'_, Core>, id: String) -> Result<Vec<Linked>, String> {
    Ok(here(&core, &id)?.list)
}

fn save(core: &Core, id: &str, list: &[Linked]) {
    core.edit_extra(id, |extra| {
        extra.insert("folders".into(), serde_json::json!(list));
    });
}

/// 다른 폴더를 이 대화에 붙인다
#[tauri::command]
pub fn folders_add(core: State<'_, Core>, id: String, path: String) -> Result<Vec<Linked>, String> {
    let Here {
        main,
        mut list,
        space,
        ..
    } = here(&core, &id)?;
    if space {
        return Err(calcifer_core::tr!("따로 된 작업 공간 대화에는 폴더를 붙일 수 없어요.").into());
    }
    list.push(routes::check_add(
        &main,
        &list,
        std::path::Path::new(&path),
    )?);
    save(&core, &id, &list);
    Ok(list)
}

/// 붙인 폴더를 뗀다(폴더 안 파일은 그대로)
#[tauri::command]
pub fn folders_remove(
    core: State<'_, Core>,
    id: String,
    path: String,
) -> Result<Vec<Linked>, String> {
    let mut list = here(&core, &id)?.list;
    list.retain(|l| l.path != path);
    save(&core, &id, &list);
    Ok(list)
}

#[derive(Clone, Serialize, Deserialize)]
pub struct RouteJob {
    pub folder: String,
    pub chat: String,
}

#[derive(Deserialize)]
pub struct RouteInput {
    id: String,
    /// 계획이 나온 답 자리
    at: usize,
    parts: Vec<Part>,
    service: ServiceId,
    model: Option<String>,
    model_label: String,
    effort: String,
}

/// 폴더마다 새 대화를 만들어 맡긴다. 이 대화 폴더와 붙인 폴더로만 보낸다(화면이 준 경로는 받지 않는다)
#[tauri::command]
pub async fn route_send(
    core: State<'_, Core>,
    memory: State<'_, crate::extras::Memory>,
    input: RouteInput,
) -> Result<Vec<String>, String> {
    let Here {
        main,
        list,
        title,
        secret,
        ..
    } = here(&core, &input.id)?;
    let parts: Vec<Part> = input
        .parts
        .into_iter()
        .map(|p| Part {
            folder: p.folder.trim().chars().take(80).collect(),
            task: p.task.trim().chars().take(2000).collect(),
        })
        .filter(|p| !p.folder.is_empty() && !p.task.is_empty())
        .collect();
    if parts.is_empty() || parts.len() > routes::MAX_LINKED + 1 {
        return Err(calcifer_core::tr!("맡길 폴더를 골라 주세요.").into());
    }
    if route_list(core.clone(), input.id.clone())?.contains_key(&input.at.to_string()) {
        return Err(calcifer_core::tr!("이 계획은 이미 폴더마다 맡겼어요.").into());
    }
    let mut targets = vec![];
    for p in &parts {
        let dir = routes::resolve(&main, &list, &p.folder).ok_or(calcifer_core::tr!(
            "'{name}' 은 이 대화에 연결된 폴더가 아니에요. 먼저 폴더를 붙여 주세요.",
            name = p.folder
        ))?;
        if targets.iter().any(|(d, _): &(PathBuf, &Part)| *d == dir) {
            return Err(calcifer_core::tr!(
                "'{name}' 폴더가 두 번 나왔어요.",
                name = p.folder
            ));
        }
        // 붙인 폴더는 붙일 때 실제 경로로 적었다. 그 자리가 다른 곳을 가리키게 됐으면 맡기지 않는다(이슈 502)
        if dir != main {
            calcifer_core::store::still(&dir, &dir)?;
        }
        targets.push((dir, p));
    }
    let mut done: Vec<RouteJob> = vec![];
    for (dir, p) in targets {
        // 기록을 남기지 않는 대화에서 맡긴 일은 맡긴 대화도 기록을 남기지 않는다
        let new = core.create_with(&dir, secret)?;
        let send = SendInput::plain(
            new.clone(),
            routes::task_text(p, &parts, &title),
            input.service,
            input.model.clone(),
            input.model_label.clone(),
            input.effort.clone(),
            false,
        );
        crate::commands::send_with(&core, &memory, send).await?;
        done.push(RouteJob {
            folder: p.folder.clone(),
            chat: new,
        });
        // 하나라도 맡겼으면 바로 적어 둔다(뒤에서 실패해도 맡긴 대화를 잃지 않게)
        let at = input.at.to_string();
        let now = done.clone();
        core.edit_extra(&input.id, |extra| {
            let mut map = extra
                .get("routes")
                .and_then(|v| v.as_object().cloned())
                .unwrap_or_default();
            map.insert(at.clone(), serde_json::json!(now));
            extra.insert("routes".into(), serde_json::Value::Object(map));
        });
    }
    Ok(done.into_iter().map(|j| j.chat).collect())
}

/// 이 대화에서 폴더마다 맡긴 계획들: 답 자리 → 폴더와 그 대화
#[tauri::command]
pub fn route_list(
    core: State<'_, Core>,
    id: String,
) -> Result<BTreeMap<String, Vec<RouteJob>>, String> {
    let st = core.store.lock().unwrap();
    let s = st
        .get(&id)
        .ok_or(calcifer_core::tr!("대화를 찾지 못했어요."))?;
    Ok(s.extra
        .get("routes")
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default())
}
