//! 오른쪽 패널 '실행' 칸(이슈 151): 실행 단추·준비 단추·명령 창. 일은 calcifer-core::runbox 가 한다.
//! - 명령은 화면에서 사용자가 누르거나 적은 것만 돈다. AI 답·미리보기 창은 이 명령을 부를 수 없다
//!   (미리보기 창은 capabilities 밖, AI 는 앱 명령을 부르지 않음).
//! - 출력은 0.1초마다 모아 'run-out' 으로 보낸다(설치처럼 줄이 쏟아져도 화면이 버티게).

use crate::commands::{Core, folder_of, work_folder};
use calcifer_core::runbox::{Button, Buttons, FILE, Notify, Runner, Status, needs_prep, suggest};
use serde::Serialize;
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter, State};

pub struct Runs {
    buttons: Buttons,
    pub runner: Runner,
    pending: Arc<Mutex<HashMap<String, Vec<String>>>>,
}

impl Runs {
    pub fn open(data: &Path) -> Self {
        Runs {
            buttons: Buttons::open(data.join(FILE)),
            runner: Runner::default(),
            pending: Arc::default(),
        }
    }
}

#[derive(Serialize)]
pub struct Panel {
    /// 저장한 단추
    buttons: Vec<Button>,
    /// 폴더 파일을 보고 제안하는 단추(저장한 것과 같은 명령은 뺌)
    suggested: Vec<Button>,
    /// 준비가 필요해 보임(설치 폴더 없음)
    needs_prep: bool,
    status: Status,
}

#[derive(Clone, Serialize)]
struct Out {
    folder: String,
    lines: Vec<String>,
    done: bool,
}

#[tauri::command]
pub fn run_panel(core: State<Core>, runs: State<Runs>, id: String) -> Result<Panel, String> {
    let folder = folder_of(&core, &id)?;
    let key = folder.display().to_string();
    let buttons = runs.buttons.get(&key);
    let suggested = suggest(&folder)
        .into_iter()
        .filter(|s| !buttons.iter().any(|b| b.command == s.command))
        .collect();
    Ok(Panel {
        buttons,
        suggested,
        needs_prep: needs_prep(&folder),
        status: runs.runner.status(&key),
    })
}

#[tauri::command]
pub fn run_save(
    core: State<Core>,
    runs: State<Runs>,
    id: String,
    buttons: Vec<Button>,
) -> Result<Vec<Button>, String> {
    let folder = folder_of(&core, &id)?;
    runs.buttons.set(&folder.display().to_string(), buttons)
}

#[tauri::command]
pub fn run_start(
    app: AppHandle,
    core: State<Core>,
    runs: State<Runs>,
    id: String,
    command: String,
) -> Result<String, String> {
    let (folder, place) = (folder_of(&core, &id)?, work_folder(&core, &id)?);
    let pending = runs.pending.clone();
    let notify: Notify = Arc::new(move |folder: &str, line: Option<&str>| {
        let Some(line) = line else {
            // 끝: 남은 줄과 함께 바로 보낸다
            let lines = pending.lock().unwrap().remove(folder).unwrap_or_default();
            let _ = app.emit(
                "run-out",
                Out {
                    folder: folder.to_string(),
                    lines,
                    done: true,
                },
            );
            return;
        };
        let first = {
            let mut p = pending.lock().unwrap();
            let v = p.entry(folder.to_string()).or_default();
            v.push(line.to_string());
            v.len() == 1
        };
        if first {
            let app = app.clone();
            let pending = pending.clone();
            let folder = folder.to_string();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(100));
                let Some(lines) = pending.lock().unwrap().remove(&folder) else {
                    return;
                };
                let _ = app.emit(
                    "run-out",
                    Out {
                        folder,
                        lines,
                        done: false,
                    },
                );
            });
        }
    });
    runs.runner.start(&folder, &place, &command, notify)?;
    Ok(folder.display().to_string())
}

#[tauri::command]
pub fn run_stop(core: State<Core>, runs: State<Runs>, id: String) -> Result<(), String> {
    let folder = folder_of(&core, &id)?;
    runs.runner.stop(&folder.display().to_string());
    Ok(())
}
