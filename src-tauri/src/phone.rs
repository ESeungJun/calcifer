//! 폰 앱 화면 보기(이슈 152). 일은 calcifer_core::phone 이 한다.

use calcifer_core::phone::{self, Device};

/// 켜져 있는 에뮬레이터·시뮬레이터·폰
#[tauri::command]
pub async fn phone_list() -> Vec<Device> {
    phone::list().await
}

/// 고른 기기의 지금 화면(PNG data URL)
#[tauri::command]
pub async fn phone_shot(kind: String, id: String) -> Result<String, String> {
    phone::shot(&kind, &id).await
}
