//! 앱 데이터 폴더. 1.x 와 같은 곳을 써서 기록을 그대로 읽는다(설계서 「기록 호환」).
//! Tauri 의 기본 경로(번들 식별자 기준)는 쓰지 않는다.

use std::path::{Path, PathBuf};

/// 기록 폴더 이름. 예전 이름(`MoruStudio`)은 첫 실행 때 옮긴다.
const NAME: &str = "Moru";
const OLD_NAME: &str = "MoruStudio";

/// 이 컴퓨터의 기본 바탕 폴더: macOS 는 `~/Library/Application Support`,
/// 그 밖은 `%LOCALAPPDATA%`(없으면 홈).
pub fn default_base() -> Option<PathBuf> {
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from);
    if cfg!(target_os = "macos") {
        return home.map(|h| h.join("Library/Application Support"));
    }
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).or(home)
}

/// 기록 폴더. 예전 폴더만 있으면 새 이름으로 옮기고, 옮기지 못하면 예전 폴더를 그대로 쓴다.
pub fn data_dir(base: &Path) -> PathBuf {
    let new = base.join(NAME);
    let old = base.join(OLD_NAME);
    if old.is_dir() && !new.exists() && std::fs::rename(&old, &new).is_err() {
        return old;
    }
    new
}

/// 대화 기록 파일(`sessions.json`) 경로.
pub fn sessions(base: &Path) -> PathBuf {
    data_dir(base).join("sessions.json")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("moru-paths-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn new_folder_when_nothing_exists() {
        let base = temp("none");
        assert_eq!(sessions(&base), base.join("Moru/sessions.json"));
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn moves_old_folder_like_1x() {
        let base = temp("old");
        std::fs::create_dir_all(base.join("MoruStudio")).unwrap();
        std::fs::write(base.join("MoruStudio/sessions.json"), "[]").unwrap();
        assert_eq!(sessions(&base), base.join("Moru/sessions.json"));
        assert!(base.join("Moru/sessions.json").exists());
        assert!(!base.join("MoruStudio").exists());
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn keeps_new_folder_when_both_exist() {
        let base = temp("both");
        std::fs::create_dir_all(base.join("Moru")).unwrap();
        std::fs::create_dir_all(base.join("MoruStudio")).unwrap();
        assert_eq!(data_dir(&base), base.join("Moru"));
        assert!(base.join("MoruStudio").exists());
        std::fs::remove_dir_all(base).unwrap();
    }
}
