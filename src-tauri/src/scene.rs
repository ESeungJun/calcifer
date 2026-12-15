//! 화면 밖 캡처(`pnpm shots`)에 쓸 장면 자료를 진짜 엔진으로 만든다(#125).
//! 대화 기록 폴더 하나를 읽어 화면이 받는 모양(list·conversation 명령의 답) 그대로 JSON 으로 낸다.
//! 기록 속 개인 경로는 `hide` 로 바꿔, 저장소에 커밋해도 되게 한다.
use std::path::Path;

use calcifer_core::run::{Calcifer, Event, Sink};
use serde_json::{Map, Value, json};

use crate::commands;

struct Quiet;
impl Sink for Quiet {
    fn send(&self, _: Event) {}
}

/// `data`: sessions.json·ui.json 이 든 폴더. `hide`: 지울 경로 머리와 대신 쓸 글자.
pub fn dump(data: &Path, hide: &[(String, String)]) -> Result<String, String> {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .map_err(|e| e.to_string())?;
    let core = Calcifer::new(data.to_path_buf(), Box::new(Quiet), rt.handle().clone());
    let rows = serde_json::to_value(commands::rows(&core)).map_err(|e| e.to_string())?;
    let mut chats = Map::new();
    for id in rows
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|r| r["id"].as_str())
    {
        let c = commands::chat(&core, id)?;
        chats.insert(
            id.to_string(),
            serde_json::to_value(c).map_err(|e| e.to_string())?,
        );
    }
    let out: Value = json!({ "list": rows, "conversations": chats });
    let mut text = serde_json::to_string_pretty(&out).map_err(|e| e.to_string())?;
    for (from, to) in hide {
        text = text.replace(from.as_str(), to);
    }
    Ok(text)
}
