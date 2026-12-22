//! 폴더 범위(이슈 418·423): 대화 폴더·같은 와이파이 공유로 쓸 수 있는 폴더와, AI 읽기 도구가 못 읽게 막을 곳.
//!
//! - 넓은 폴더(디스크 맨 위·홈·홈의 상위 폴더·비밀 폴더를 품은 `~/Library`·윈도 `AppData`)는 대화 폴더로 쓰지 않는다.
//!   그 안에는 목록에 없는 다른 앱 설정·쿠키·Calcifer 앱 데이터(연결 열쇠)가 함께 있어서, 읽기만 해도 밖으로 샌다.
//! - 비밀 폴더(`engine::secret_paths`, 앱 데이터 포함) 안은 사용자가 새로 고르는 대화 폴더로 쓰지 않는다.
//!   앱이 스스로 만드는 폴더(따로 된 작업 공간·도구 연결 도우미)는 앱 데이터 안이라 보내기 검사는 넓은 폴더만 본다.
//! - Claude 읽기 도구(Read·Grep·Glob)에는 비밀 폴더 거부 규칙을 넘긴다. 이 대화가 읽어야 하는 곳으로 가는 길만 남긴다.
use std::path::{Path, PathBuf};

use crate::tr;

/// 정규화한 홈. 윈도는 정규화하면 `\\?\C:\…` 꼴이라 그대로 비교하면 맞지 않는다
pub fn home() -> Option<PathBuf> {
    std::env::home_dir().map(|h| h.canonicalize().unwrap_or(h))
}

/// 넓은 폴더: 맨 위·홈·홈의 상위 폴더, 비밀 폴더를 안에 품은 폴더. 경로는 정규화한 값으로 준다
pub fn too_wide(root: &Path, home: Option<&Path>, secrets: &[PathBuf]) -> bool {
    let root = unaliased(root);
    root.parent().is_none()
        || home.is_some_and(|h| h.starts_with(&root))
        || secrets.iter().any(|s| s.starts_with(&root))
}

/// 비밀 폴더(앱 데이터 포함) 안인지
pub fn inside_secret(p: &Path, secrets: &[PathBuf]) -> bool {
    let p = unaliased(p);
    secrets.iter().any(|s| p.starts_with(s))
}

/// 맥의 데이터 볼륨 별칭(`/System/Volumes/Data/Users/…`)은 정규화해도 `/Users/…` 로 바뀌지 않는다.
/// 별칭으로 연 폴더가 홈·비밀 폴더 검사를 비켜 가지 않게 떼어 내고 비교한다(이슈 418 보안 2회차)
pub fn unaliased(p: &Path) -> PathBuf {
    if cfg!(target_os = "macos")
        && let Ok(rest) = p.strip_prefix("/System/Volumes/Data")
    {
        return Path::new("/").join(rest);
    }
    p.to_path_buf()
}

fn real(p: &Path) -> PathBuf {
    p.canonicalize().unwrap_or_else(|_| p.to_path_buf())
}

fn wide_message() -> String {
    tr!("홈 폴더나 디스크 맨 위처럼 넓은 폴더에서는 일할 수 없어요. 일할 파일을 폴더 하나에 넣어 그 폴더를 골라 주세요.")
        .into()
}

/// 사용자가 고른 폴더로 새 대화를 만들어도 되는지(넓은 폴더·비밀 폴더 안은 안 됨)
pub fn check_new(folder: &Path) -> Result<(), String> {
    let folder = real(folder);
    let secrets = crate::engine::secret_paths();
    if too_wide(&folder, home().as_deref(), &secrets) {
        return Err(wide_message());
    }
    if inside_secret(&folder, &secrets) {
        return Err(tr!(
            "비밀값이 들어 있을 수 있는 폴더라 대화 폴더로 쓸 수 없어요. 다른 폴더를 골라 주세요."
        )
        .into());
    }
    Ok(())
}

/// 보내기 직전 검사: 넓은 폴더면 보내지 않는다(예전에 홈 폴더로 만든 대화도 여기서 막힌다).
/// 앱이 만든 작업 공간·도우미 폴더는 앱 데이터 안이라 비밀 폴더 안 검사는 하지 않는다
pub fn check_send(folder: &Path) -> Result<(), String> {
    if too_wide(
        &real(folder),
        home().as_deref(),
        &crate::engine::secret_paths(),
    ) {
        return Err(wide_message());
    }
    Ok(())
}

/// 읽기 도구가 못 읽게 막을 경로. 비밀 폴더마다, 지킬 곳(`keep`: 대화 폴더·첨부 사본 등)이 안에 있으면
/// 그곳으로 가는 길만 남기고 나머지 하위 항목을 막는다. 경로는 정규화한 값으로 준다
pub fn read_denials(secrets: &[PathBuf], keep: &[PathBuf]) -> Vec<PathBuf> {
    // 링크로 이어 둔 곳(계정 폴더의 skills 등)은 링크 자체와 가리키는 곳을 둘 다 남긴다(#433)
    let keep: Vec<PathBuf> = keep.iter().flat_map(|k| [k.clone(), real(k)]).collect();
    let mut out = Vec::new();
    for s in secrets {
        deny_except(s, &keep, &mut out, 0);
    }
    out.sort();
    out.dedup();
    out
}

fn deny_except(p: &Path, keep: &[PathBuf], out: &mut Vec<PathBuf>, depth: usize) {
    // 지킬 곳 안이면 막지 않는다
    if keep.iter().any(|k| p.starts_with(k)) {
        return;
    }
    // 지킬 곳을 품지 않으면 통째로 막는다
    if !keep.iter().any(|k| k.starts_with(p)) {
        out.push(p.to_path_buf());
        return;
    }
    // 품었으면 한 단계 내려가 형제만 막는다. 링크는 따라가지 않는다
    if depth > 8 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(p) else {
        return;
    };
    for e in rd.flatten() {
        deny_except(&e.path(), keep, out, depth + 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn denials_keep_only_the_path_to_kept_folders() {
        let root =
            std::env::temp_dir().join(format!("calcifer-scope-{}", uuid::Uuid::new_v4().simple()));
        let app = root.join("앱");
        for d in [
            "attachments/a1",
            "workspaces/w1/files",
            "workspaces/w2",
            "accounts/x",
        ] {
            std::fs::create_dir_all(app.join(d)).unwrap();
        }
        std::fs::write(app.join("connections.json"), "{}").unwrap();
        std::fs::create_dir_all(root.join("ssh")).unwrap();
        let app = app.canonicalize().unwrap();
        let ssh = root.join("ssh").canonicalize().unwrap();
        let keep = [app.join("workspaces/w1/files"), app.join("attachments")];
        let got = read_denials(&[app.clone(), ssh.clone()], &keep);
        assert!(got.contains(&ssh), "지킬 곳이 없는 비밀 폴더는 통째로");
        assert!(got.contains(&app.join("connections.json")));
        assert!(got.contains(&app.join("accounts")));
        assert!(
            got.contains(&app.join("workspaces/w2")),
            "다른 작업 공간은 막아요"
        );
        assert!(!got.iter().any(|g| g.starts_with(app.join("attachments"))));
        assert!(
            !got.iter().any(|g| keep[0].starts_with(g)),
            "대화 폴더로 가는 길은 막지 않아요"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn wide_and_secret_checks() {
        assert!(check_new(Path::new("/")).is_err());
        if let Some(h) = home() {
            assert!(check_new(&h).is_err());
            assert!(check_send(&h).is_err());
        }
        let ok = std::env::temp_dir().join(format!(
            "calcifer-scope-ok-{}",
            uuid::Uuid::new_v4().simple()
        ));
        std::fs::create_dir_all(&ok).unwrap();
        assert!(check_new(&ok).is_ok());
        assert!(check_send(&ok).is_ok());
        let _ = std::fs::remove_dir_all(&ok);
    }
}
