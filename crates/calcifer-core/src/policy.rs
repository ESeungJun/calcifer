//! 관리자 정책(이슈 232). 회사·학교 관리자가 정해 둔 파일로 Calcifer 의 몇 가지 설정을 잠근다.
//!
//! 파일은 관리자만 쓸 수 있는 자리에 둔다.
//! - macOS: `/Library/Application Support/Calcifer/policy.json`
//! - Windows: `%ProgramData%\Calcifer\policy.json`
//! - Linux: `/etc/calcifer/policy.json`
//!
//! ```json
//! { "services": ["Claude Code"], "web": false, "extensions": false, "connections": false,
//!   "message": "회사 보안 정책으로 일부 설정이 잠겨 있어요." }
//! ```
//! 적힌 칸만 잠근다. 파일이 없으면 아무것도 잠그지 않는다. 파일이 있는데 읽을 수 없으면(깨진 JSON 등)
//! 관리자가 막으려던 것을 놓치지 않게 웹 검색·스킬·도구 연결을 끈다(서비스는 그대로).

use crate::engine::ServiceId;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

const MAX_MESSAGE: usize = 300;
const MAX_FILE: u64 = 64 * 1024;

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw {
    services: Option<Vec<ServiceId>>,
    web: Option<bool>,
    extensions: Option<bool>,
    connections: Option<bool>,
    message: Option<String>,
}

/// 읽은 정책. 칸이 None 이면 잠그지 않은 것
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Policy {
    /// 쓸 수 있는 AI(비어 있으면 제한 없음)
    pub services: Vec<ServiceId>,
    pub web: Option<bool>,
    pub extensions: Option<bool>,
    /// false 면 도구 연결(MCP)을 쓰지 않는다
    pub connections: Option<bool>,
    /// 관리자 안내 한 줄
    pub message: String,
    /// 정책 파일이 있는지(화면이 안내를 띄운다)
    pub active: bool,
    /// 파일을 읽지 못해 안전한 쪽으로 잠갔는지
    pub broken: bool,
}

impl Policy {
    /// 이 자리의 파일을 읽는다
    pub fn load_from(path: &Path) -> Policy {
        // 파일이 없을 때만 정책 없음. 권한 오류처럼 있는지 모르면 읽지 못한 것으로 보고 잠근다(이슈 418: 열려 버렸다)
        let meta = match std::fs::metadata(path) {
            Ok(m) => Some(m),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Policy::default(),
            Err(_) => None,
        };
        let raw = meta
            .filter(|m| m.is_file() && m.len() <= MAX_FILE)
            .and_then(|_| std::fs::read_to_string(path).ok())
            .and_then(|t| serde_json::from_str::<Raw>(&t).ok());
        let Some(raw) = raw else {
            return Policy {
                web: Some(false),
                extensions: Some(false),
                connections: Some(false),
                message: crate::tr!(
                    "관리자 정책 파일을 읽지 못해 웹 검색·스킬·도구 연결을 잠갔어요. 관리자에게 알려 주세요."
                )
                .into(),
                active: true,
                broken: true,
                ..Policy::default()
            };
        };
        Policy {
            services: raw.services.unwrap_or_default(),
            web: raw.web,
            extensions: raw.extensions,
            connections: raw.connections,
            message: raw
                .message
                .unwrap_or_default()
                .chars()
                .filter(|c| !c.is_control())
                .take(MAX_MESSAGE)
                .collect(),
            active: true,
            broken: false,
        }
    }

    /// 이 AI 를 써도 되는지
    pub fn allows(&self, id: ServiceId) -> bool {
        self.services.is_empty() || self.services.contains(&id)
    }

    /// 묻지 않고 다른 회사로 보내는 일에 써도 되는지. 정책 파일을 읽지 못했으면 보내지 않는다
    pub fn allows_unasked(&self, id: ServiceId) -> bool {
        !self.broken && self.allows(id)
    }

    /// 설정 칸 하나를 잠근 값(잠그지 않았으면 None)
    pub fn locked(&self, key: &str) -> Option<bool> {
        match key {
            "web" => self.web,
            "extensions" => self.extensions,
            _ => None,
        }
    }

    /// 도구 연결을 써도 되는지
    pub fn links_ok(&self) -> bool {
        self.connections != Some(false)
    }
}

/// 이 OS 의 정책 파일 자리
pub fn system_path() -> Option<PathBuf> {
    if cfg!(target_os = "macos") {
        Some(PathBuf::from(
            "/Library/Application Support/Calcifer/policy.json",
        ))
    } else if cfg!(windows) {
        std::env::var_os("ProgramData")
            .map(|d| PathBuf::from(d).join("Calcifer").join("policy.json"))
    } else {
        Some(PathBuf::from("/etc/calcifer/policy.json"))
    }
}

static CURRENT: OnceLock<Policy> = OnceLock::new();

/// 켤 때 한 번 읽은 정책(바꾼 정책은 다시 켜야 적용된다)
pub fn current() -> &'static Policy {
    CURRENT.get_or_init(|| {
        system_path()
            .map(|p| Policy::load_from(&p))
            .unwrap_or_default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(name: &str, text: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("calcifer-policy-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join(name);
        std::fs::write(&p, text).unwrap();
        p
    }

    /// 있는지 확인하지 못하면(권한 오류) 정책 없음이 아니라 잠금(이슈 418)
    #[cfg(unix)]
    #[test]
    fn unreadable_policy_dir_locks_instead_of_opening() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("calcifer-policy-perm-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("policy.json"), "{}").unwrap();
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o000)).unwrap();
        let p = Policy::load_from(&dir.join("policy.json"));
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        // 권한 오류면 잠금(broken). root 로 돌면 막히지 않아 그냥 읽히지만, 어느 쪽이든 '정책 없음'은 아니다
        assert!(p.active, "권한 오류를 '정책 없음'으로 보지 않는다");
    }

    #[test]
    fn reads_only_written_fields_and_locks_safely_when_broken() {
        let none = Policy::load_from(Path::new("/없는/policy.json"));
        assert!(!none.active && none.allows(ServiceId::Codex) && none.links_ok());
        assert_eq!(none.locked("web"), None);

        let p = Policy::load_from(&write(
            "a.json",
            r#"{"services":["Claude Code"],"web":false,"message":"회사 정책\u0007이에요"}"#,
        ));
        assert!(p.active && !p.broken);
        assert!(p.allows(ServiceId::Claude) && !p.allows(ServiceId::Codex));
        assert_eq!(p.locked("web"), Some(false));
        assert_eq!(p.locked("extensions"), None);
        assert!(p.links_ok());
        assert_eq!(p.message, "회사 정책이에요");

        // 모르는 칸·깨진 JSON 은 안전한 쪽으로 잠근다
        for bad in [r#"{"webb": true}"#, "{", r#"{"services":["Gemini"]}"#] {
            let b = Policy::load_from(&write("b.json", bad));
            assert!(b.broken, "{bad}");
            assert_eq!(
                (b.locked("web"), b.locked("extensions")),
                (Some(false), Some(false))
            );
            assert!(!b.links_ok() && b.allows(ServiceId::Codex));
            assert!(!b.allows_unasked(ServiceId::Codex));
        }
    }
}
