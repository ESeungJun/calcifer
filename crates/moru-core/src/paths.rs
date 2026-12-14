//! 앱 데이터 폴더. 1.x 와 같은 곳을 써서 기록을 그대로 읽는다(설계서 「기록 호환」).
//! Tauri 의 기본 경로(번들 식별자 기준)는 쓰지 않는다.

use std::path::{Path, PathBuf};

/// 기록 폴더 이름. 예전 이름(`MoruStudio`)은 첫 실행 때 옮긴다.
const NAME: &str = "Moru";
const OLD_NAME: &str = "MoruStudio";

/// 이 컴퓨터의 기본 바탕 폴더: macOS 는 `~/Library/Application Support`,
/// 그 밖은 `%LOCALAPPDATA%`(없으면 홈). 홈은 1.x `Path.home()` 처럼 OS 규칙으로 찾는다.
pub fn default_base() -> Option<PathBuf> {
    let home = std::env::home_dir();
    if cfg!(target_os = "macos") {
        return home.map(|h| h.join("Library/Application Support"));
    }
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).or(home)
}

/// 예전 폴더(`MoruStudio`)만 있으면 새 이름으로 옮긴다. 앱을 켤 때 한 번만 부른다.
/// 예전 폴더가 링크면 옮기지 않는다(링크를 따라가 엉뚱한 곳을 옮기지 않게).
pub fn migrate(base: &Path) {
    let new = base.join(NAME);
    let old = base.join(OLD_NAME);
    let real_dir = std::fs::symlink_metadata(&old).is_ok_and(|m| m.is_dir());
    if real_dir && !new.exists() {
        let _ = std::fs::rename(&old, &new);
    }
}

/// 지금 쓰는 기록 폴더. 파일을 바꾸지 않는다. 옮기지 못해 예전 폴더만 남았으면 예전 폴더를 쓴다(1.x 와 같음).
pub fn current(base: &Path) -> PathBuf {
    let new = base.join(NAME);
    let old = base.join(OLD_NAME);
    if !new.exists() && old.is_dir() {
        old
    } else {
        new
    }
}

/// 대화 기록 파일(`sessions.json`) 경로.
pub fn sessions(base: &Path) -> PathBuf {
    current(base).join("sessions.json")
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
        migrate(&base);
        assert_eq!(sessions(&base), base.join("Moru/sessions.json"));
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn moves_old_folder_like_1x() {
        let base = temp("old");
        std::fs::create_dir_all(base.join("MoruStudio")).unwrap();
        std::fs::write(base.join("MoruStudio/sessions.json"), "[]").unwrap();
        migrate(&base);
        assert_eq!(sessions(&base), base.join("Moru/sessions.json"));
        assert!(base.join("Moru/sessions.json").exists());
        assert!(!base.join("MoruStudio").exists());
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn current_does_not_move() {
        let base = temp("readonly");
        std::fs::create_dir_all(base.join("MoruStudio")).unwrap();
        assert_eq!(current(&base), base.join("MoruStudio"));
        assert!(base.join("MoruStudio").exists());
        assert!(!base.join("Moru").exists());
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn keeps_new_folder_when_both_exist() {
        let base = temp("both");
        std::fs::create_dir_all(base.join("Moru")).unwrap();
        std::fs::create_dir_all(base.join("MoruStudio")).unwrap();
        migrate(&base);
        assert_eq!(current(&base), base.join("Moru"));
        assert!(base.join("MoruStudio").exists());
        std::fs::remove_dir_all(base).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn does_not_move_linked_old_folder() {
        let base = temp("link");
        std::fs::create_dir_all(base.join("elsewhere")).unwrap();
        std::os::unix::fs::symlink(base.join("elsewhere"), base.join("MoruStudio")).unwrap();
        migrate(&base);
        assert!(!base.join("Moru").exists());
        assert!(base.join("elsewhere").exists());
        std::fs::remove_dir_all(base).unwrap();
    }
}
