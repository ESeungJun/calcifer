//! 예전의 키 넣기(이슈 158·253)를 치운다(이슈 324).
//!
//! 키를 넣으면 로그인한 요금제 대신 그 키의 주인에게 요금이 나가서 기능을 없앴다(2026-12-17 사용자 결정).
//! 회사 계정은 설정 › 일반 › 계정에서 더해 로그인한다. 넣어 둔 키는 쓰지 않고 저장 파일도 지운다.

use std::path::Path;

pub const FILE: &str = "keys.json";

/// 저장된 키 파일을 지운다. 키가 들어 있던 파일을 실제로 지웠으면 true(화면이 한 번 알린다).
/// 읽지 못한 파일도 지우고(키가 있었다고 본다), 못 지웠으면 알리지 않고 다음에 켤 때 다시 해 본다.
/// 어느 쪽이든 이 파일은 더 읽지 않는다.
pub fn retire(base: &Path) -> bool {
    // 예전 저장이 중간에 끊겨 남았을 수 있는 임시 파일도 같이 치운다
    let _ = std::fs::remove_file(base.join("keys.tmp"));
    let path = base.join(FILE);
    if !path.exists() {
        return false;
    }
    let had = match std::fs::read_to_string(&path) {
        Ok(text) => serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(&text)
            .map(|m| {
                m.values()
                    .any(|v| v.as_str().is_some_and(|k| !k.is_empty()))
            })
            .unwrap_or(true),
        Err(_) => true,
    };
    std::fs::remove_file(&path).is_ok() && had
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retire_removes_saved_keys_once() {
        let dir = std::env::temp_dir().join(format!("calcifer-keys-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert!(!retire(&dir), "파일이 없으면 알릴 것도 없음");
        std::fs::write(dir.join(FILE), r#"{"claude":"sk-ant-x"}"#).unwrap();
        assert!(retire(&dir));
        assert!(!dir.join(FILE).exists());
        assert!(!retire(&dir), "두 번째에는 조용함");
        std::fs::write(dir.join(FILE), "{}").unwrap();
        assert!(!retire(&dir), "빈 파일은 지우기만 함");
        assert!(!dir.join(FILE).exists());
        // 깨진 파일·글자로 읽을 수 없는 파일도 지우고 알린다. 남은 임시 파일도 치운다
        std::fs::write(dir.join(FILE), "{깨짐").unwrap();
        std::fs::write(dir.join("keys.tmp"), "sk-ant-x").unwrap();
        assert!(retire(&dir));
        assert!(!dir.join("keys.tmp").exists());
        std::fs::write(dir.join(FILE), [0xff, 0xfe]).unwrap();
        assert!(retire(&dir));
        assert!(!dir.join(FILE).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
