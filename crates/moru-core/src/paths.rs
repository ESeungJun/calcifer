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
/// 예전 이름에 링크는 남기지 않는다. 링크를 따라가지 않는 샌드박스에서 AI 읽기 막기가 어긋날 수 있어서다
/// (자동 보안 검사, #179). 그래서 지우지 않은 예전 앱(Moru 2.0.0)은 빈 기록으로 열린다.
pub fn migrate(base: &Path) {
    let new = base.join(NAME);
    if new.exists() {
        return;
    }
    let Some(old) = OLD_NAMES.iter().map(|n| base.join(n)).find(|p| real_dir(p)) else {
        return;
    };
    let _ = std::fs::rename(&old, &new);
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

/// 지금 이름과 예전 이름의 기록 폴더 전부. 하나만 옮기므로 다른 예전 폴더(`MoruStudio` 등)가 기록을 든 채
/// 남을 수 있어서, AI 가 못 읽게 막을 곳에 모두 넣는다(`engine::secret_dirs`, 없는 경로는 막아도 해가 없다).
pub fn all(base: &Path) -> Vec<PathBuf> {
    std::iter::once(NAME)
        .chain(OLD_NAMES)
        .map(|n| base.join(n))
        .collect()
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
        assert!(!base.join("MoruStudio").exists());
        std::fs::remove_dir_all(base).unwrap();
    }

    /// 2.0.0 의 `Moru` 폴더를 먼저 옮기고 링크는 남기지 않는다(#179)
    #[test]
    fn moves_moru_folder_first_without_link() {
        let base = temp("moru");
        std::fs::create_dir_all(base.join("Moru")).unwrap();
        std::fs::write(base.join("Moru/sessions.json"), "[1]").unwrap();
        std::fs::create_dir_all(base.join("MoruStudio")).unwrap();
        migrate(&base);
        assert!(real_dir(&base.join("Calcifer")));
        assert_eq!(std::fs::read_to_string(sessions(&base)).unwrap(), "[1]");
        assert!(std::fs::symlink_metadata(base.join("Moru")).is_err());
        assert_eq!(all(&base)[1], base.join("Moru"));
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
