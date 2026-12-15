//! 앱 데이터 폴더. 1.x 와 같은 바탕 폴더를 써서 기록을 그대로 읽는다(설계서 「기록 호환」).
//! Tauri 의 기본 경로(번들 식별자 기준)는 쓰지 않는다.

use std::path::{Path, PathBuf};

/// 기록 폴더 이름. 예전 이름은 첫 실행 때 옮긴다(앞에 있을수록 최근 이름).
const NAME: &str = "Calcifer";
/// `Moru`(2.0.0 까지, #179 에서 바꿈)·`MoruStudio`(1.x 초기)
const OLD_NAMES: [&str; 2] = ["Moru", "MoruStudio"];

/// 이 컴퓨터의 기본 바탕 폴더: macOS 는 `~/Library/Application Support`,
/// 그 밖은 `%LOCALAPPDATA%`(없으면 홈). 홈은 1.x `Path.home()` 처럼 OS 규칙으로 찾는다.
pub fn default_base() -> Option<PathBuf> {
    let home = std::env::home_dir();
    if cfg!(target_os = "macos") {
        return home.map(|h| h.join("Library/Application Support"));
    }
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).or(home)
}

/// 링크가 아닌 진짜 폴더인지(링크를 따라가 엉뚱한 곳을 옮기지 않게).
fn real_dir(p: &Path) -> bool {
    std::fs::symlink_metadata(p).is_ok_and(|m| m.is_dir())
}

/// 새 폴더가 없고 예전 폴더만 있으면 가장 최근 예전 폴더를 새 이름으로 옮긴다. 앱을 켤 때 한 번만 부른다.
/// 옮긴 뒤 유닉스에서는 예전 이름에 새 폴더를 가리키는 링크를 남긴다. 아직 지우지 않은 예전 앱(Moru 2.0.0)을
/// 열어도 같은 기록을 보게 하려는 것이다(기록 파일 잠금이 두 앱이 함께 쓰는 것을 막는다).
pub fn migrate(base: &Path) {
    let new = base.join(NAME);
    if new.exists() {
        return;
    }
    let Some(old) = OLD_NAMES.iter().map(|n| base.join(n)).find(|p| real_dir(p)) else {
        return;
    };
    if std::fs::rename(&old, &new).is_ok() {
        #[cfg(unix)]
        let _ = std::os::unix::fs::symlink(NAME, &old);
    }
}

/// 지금 쓰는 기록 폴더. 파일을 바꾸지 않는다. 옮기지 못해 예전 폴더만 남았으면 그 폴더를 쓴다(1.x 와 같음).
pub fn current(base: &Path) -> PathBuf {
    let new = base.join(NAME);
    if new.exists() {
        return new;
    }
    OLD_NAMES
        .iter()
        .map(|n| base.join(n))
        .find(|p| p.is_dir())
        .unwrap_or(new)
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
        assert_eq!(sessions(&base), base.join("Calcifer/sessions.json"));
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn moves_old_folder_like_1x() {
        let base = temp("old");
        std::fs::create_dir_all(base.join("MoruStudio")).unwrap();
        std::fs::write(base.join("MoruStudio/sessions.json"), "[]").unwrap();
        migrate(&base);
        assert_eq!(sessions(&base), base.join("Calcifer/sessions.json"));
        assert!(base.join("Calcifer/sessions.json").exists());
        assert!(!real_dir(&base.join("MoruStudio")));
        std::fs::remove_dir_all(base).unwrap();
    }

    /// 2.0.0 의 `Moru` 폴더를 옮기고, 예전 앱도 같은 기록을 보게 링크를 남긴다(#179)
    #[test]
    fn moves_moru_folder_and_leaves_link() {
        let base = temp("moru");
        std::fs::create_dir_all(base.join("Moru")).unwrap();
        std::fs::write(base.join("Moru/sessions.json"), "[1]").unwrap();
        std::fs::create_dir_all(base.join("MoruStudio")).unwrap();
        migrate(&base);
        assert!(real_dir(&base.join("Calcifer")));
        assert_eq!(std::fs::read_to_string(sessions(&base)).unwrap(), "[1]");
        #[cfg(unix)]
        assert_eq!(
            std::fs::read_to_string(base.join("Moru/sessions.json")).unwrap(),
            "[1]"
        );
        assert!(base.join("MoruStudio").is_dir());
        migrate(&base);
        assert!(real_dir(&base.join("Calcifer")));
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn current_does_not_move() {
        let base = temp("readonly");
        std::fs::create_dir_all(base.join("MoruStudio")).unwrap();
        assert_eq!(current(&base), base.join("MoruStudio"));
        assert!(base.join("MoruStudio").exists());
        assert!(!base.join("Calcifer").exists());
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn keeps_new_folder_when_both_exist() {
        let base = temp("both");
        std::fs::create_dir_all(base.join("Calcifer")).unwrap();
        std::fs::create_dir_all(base.join("Moru")).unwrap();
        migrate(&base);
        assert_eq!(current(&base), base.join("Calcifer"));
        assert!(real_dir(&base.join("Moru")));
        std::fs::remove_dir_all(base).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn does_not_move_linked_old_folder() {
        let base = temp("link");
        std::fs::create_dir_all(base.join("elsewhere")).unwrap();
        std::os::unix::fs::symlink(base.join("elsewhere"), base.join("MoruStudio")).unwrap();
        migrate(&base);
        assert!(!base.join("Calcifer").exists());
        assert!(base.join("elsewhere").exists());
        std::fs::remove_dir_all(base).unwrap();
    }
}
