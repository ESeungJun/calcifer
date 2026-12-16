//! 회사 키(API 키, 이슈 158). 요금제 로그인 대신 회사·팀이 준 API 키로 AI 를 쓰게 한다.
//!
//! - Claude Code 와 Gemini CLI(#253, `GEMINI_API_KEY`)를 받는다. 실행할 때 `ANTHROPIC_API_KEY` 환경 변수로만 넘기고(대화 기록·로그에 남기지 않음),
//!   Codex 는 키 로그인 방식이 달라 받지 않는다.
//! - 저장은 연결 열쇠와 같이 앱 데이터 폴더의 `keys.json`(권한 600)에 한다. 화면에는 끝 4글자만 보인다.

use crate::engine::ServiceId;
use serde::Serialize;
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};

pub const FILE: &str = "keys.json";
const CLAUDE_ENV: &str = "ANTHROPIC_API_KEY";
const GEMINI_ENV: &str = "GEMINI_API_KEY";

fn slot(s: ServiceId) -> Option<&'static str> {
    match s {
        ServiceId::Claude => Some("claude"),
        ServiceId::Codex => None,
        ServiceId::Gemini => Some("gemini"),
    }
}

/// 화면에 보낼 것(키 값 없음)
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct KeyView {
    pub service: ServiceId,
    /// 받을 수 있는 서비스인지
    pub supported: bool,
    /// 넣어 둔 키의 끝 4글자(없으면 None)
    pub tail: Option<String>,
}

pub struct Keys {
    path: PathBuf,
    map: Map<String, Value>,
}

impl Keys {
    pub fn open(base: &Path) -> Keys {
        let path = base.join(FILE);
        let map = std::fs::read_to_string(&path)
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .and_then(|v| v.as_object().cloned())
            .unwrap_or_default();
        Keys { path, map }
    }

    pub fn get(&self, s: ServiceId) -> Option<&str> {
        self.map.get(slot(s)?)?.as_str().filter(|k| !k.is_empty())
    }

    /// 키를 넣거나(Some) 지운다(None). 모양이 이상하면 저장하지 않는다.
    pub fn set(&mut self, s: ServiceId, key: Option<&str>) -> Result<(), String> {
        let name = slot(s).ok_or(crate::tr!("이 서비스는 아직 회사 키를 받지 않아요."))?;
        match key.map(str::trim) {
            Some(k) => {
                check(s, k)?;
                self.map.insert(name.into(), Value::String(k.into()));
            }
            None => {
                self.map.remove(name);
            }
        }
        let text = serde_json::to_string_pretty(&self.map).map_err(|e| e.to_string())?;
        crate::store::write_atomic(&self.path, &text, true)
            .map_err(|_| crate::tr!("키를 저장하지 못했어요. 다시 눌러 주세요.").to_string())
    }

    pub fn views(&self) -> Vec<KeyView> {
        [ServiceId::Claude, ServiceId::Codex, ServiceId::Gemini]
            .into_iter()
            .map(|s| KeyView {
                service: s,
                supported: slot(s).is_some(),
                tail: self.get(s).map(|k| {
                    let c: Vec<char> = k.chars().collect();
                    c[c.len().saturating_sub(4)..].iter().collect()
                }),
            })
            .collect()
    }

    /// 실행할 때 붙일 환경 변수(키가 없으면 비어 있다)
    pub fn env(&self, s: ServiceId) -> Vec<(String, String)> {
        match (s, self.get(s)) {
            (ServiceId::Claude, Some(k)) => vec![(CLAUDE_ENV.into(), k.into())],
            (ServiceId::Gemini, Some(k)) => vec![(GEMINI_ENV.into(), k.into())],
            _ => vec![],
        }
    }
}

fn check(s: ServiceId, k: &str) -> Result<(), String> {
    let ok = match s {
        ServiceId::Claude => {
            k.starts_with("sk-ant-")
                && (20..=300).contains(&k.len())
                && k.chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        }
        ServiceId::Codex => false,
        // Google AI Studio 키: 'AIza' 로 시작하는 39글자
        ServiceId::Gemini => {
            k.starts_with("AIza")
                && k.len() == 39
                && k.chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        }
    };
    if ok {
        Ok(())
    } else if s == ServiceId::Gemini {
        Err(crate::tr!("키 모양이 맞지 않아요. Google AI Studio 에서 받은 'AIza' 로 시작하는 키를 그대로 붙여 넣어 주세요.").into())
    } else {
        Err(crate::tr!("키 모양이 맞지 않아요. 회사에서 받은 'sk-ant-' 로 시작하는 키를 그대로 붙여 넣어 주세요.").into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir() -> PathBuf {
        let d = std::env::temp_dir().join(format!("calcifer-keys-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn keeps_key_private_and_shows_only_tail() {
        let d = dir();
        let key = "sk-ant-api03-abcdefghijklmnopqrstuvwxyzWXYZ";
        let mut k = Keys::open(&d);
        assert!(k.env(ServiceId::Claude).is_empty());
        assert!(k.set(ServiceId::Claude, Some("hello")).is_err());
        assert!(k.set(ServiceId::Claude, Some("sk-ant-a b")).is_err());
        assert!(k.set(ServiceId::Codex, Some(key)).is_err());
        k.set(ServiceId::Claude, Some(&format!(" {key}\n")))
            .unwrap();
        let again = Keys::open(&d);
        assert_eq!(
            again.env(ServiceId::Claude),
            vec![(CLAUDE_ENV.to_string(), key.to_string())]
        );
        let v = again.views();
        assert_eq!(v[0].tail.as_deref(), Some("WXYZ"));
        assert!(!serde_json::to_string(&v).unwrap().contains("abcdef"));
        assert!(!v[1].supported && v[1].tail.is_none());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(d.join(FILE))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        let mut again = again;
        again.set(ServiceId::Claude, None).unwrap();
        assert!(Keys::open(&d).env(ServiceId::Claude).is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }
}
