//! 계정 여러 개(#252). 한 서비스에 로그인을 둘 이상 두고 대화마다 고른다.
//!
//! - 기본 계정은 지금처럼 환경 변수 없이 띄운다. 더한 계정만 앱 데이터 `accounts/<id>/` 를 설정 폴더로 쓴다
//!   (Claude Code `CLAUDE_CONFIG_DIR`, Codex `CODEX_HOME`). 두 도구 모두 로그인 정보를 설정 폴더별로 나눠 둔다.
//! - 앱 데이터 폴더는 Claude Code 명령 단계가 읽지 못하는 곳이라 계정 폴더의 로그인 파일도 못 읽는다(`engine::secret_dirs`).
//!   Codex 는 맥에서 권한 프로필로 비밀 폴더·앱 데이터 읽기를 막는다(#433). 다른 OS 는 기본 `~/.codex` 와 같은 수준이다(명령 단계 인터넷은 닫혀 있다).
//! - 목록은 `accounts.json` 한 곳에서만 읽고 쓴다. 읽고-고치고-쓰는 동안은 `lock()` 을 쥔다.

use crate::engine::ServiceId;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

static LOCK: Mutex<()> = Mutex::new(());

/// 목록을 읽고 고쳐 쓰는 동안 쥐는 잠금(더하기·이름 바꾸기·지우기가 서로 다른 스레드에서 돌아도 하나를 잃지 않게)
pub fn lock() -> MutexGuard<'static, ()> {
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

pub const FILE: &str = "accounts.json";
const DIR: &str = "accounts";
/// 서비스마다 더할 수 있는 계정 수(목록이 끝없이 길어지지 않게)
pub const MAX_PER_SERVICE: usize = 8;
/// 이름 최대 길이(글자)
const NAME_MAX: usize = 30;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Account {
    pub id: String,
    pub service: ServiceId,
    pub name: String,
}

/// 계정 폴더를 받는 서비스와 그 환경 변수. Gemini CLI 는 설정 폴더를 바꾸는 공식 수단이 없어 받지 않는다
pub fn env_name(s: ServiceId) -> Option<&'static str> {
    match s {
        ServiceId::Claude => Some("CLAUDE_CONFIG_DIR"),
        ServiceId::Codex => Some("CODEX_HOME"),
        ServiceId::Gemini => None,
    }
}

/// 기본 설정 폴더에서 계정 폴더로 이어 줄 것(스킬·에이전트·지침). 설정 파일은 키·훅이 계정을 바꿀 수 있어 잇지 않는다
fn shared(s: ServiceId) -> (&'static str, &'static [&'static str]) {
    match s {
        ServiceId::Claude => (".claude", &["skills", "agents", "commands", "CLAUDE.md"]),
        ServiceId::Codex => (".codex", &["skills", "prompts", "AGENTS.md"]),
        ServiceId::Gemini => ("", &[]),
    }
}

/// id 는 Calcifer 가 만든 16진수 12자만 받는다(폴더 이름으로 쓰므로 `..`·경로 문자를 막는다)
pub fn valid_id(id: &str) -> bool {
    id.len() == 12
        && id
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

fn new_id() -> String {
    use sha2::{Digest, Sha256};
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let seed = format!(
        "{nanos}-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    );
    Sha256::digest(seed.as_bytes())
        .iter()
        .take(6)
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn clean_name(name: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(crate::tr!("계정 이름을 적어 주세요.").into());
    }
    if name.chars().any(char::is_control) {
        return Err(crate::tr!("계정 이름에 줄바꿈 같은 특수 문자는 넣을 수 없어요.").into());
    }
    if name.chars().count() > NAME_MAX {
        return Err(crate::tr!(
            "계정 이름은 {n}자까지 적을 수 있어요.",
            n = NAME_MAX
        ));
    }
    Ok(name.to_string())
}

/// 사용량 한도를 남길 이름: 기본 계정은 서비스 이름 그대로, 더한 계정은 `claude@<id>`
pub fn usage_key(service_key: &str, account: Option<&str>) -> String {
    match account {
        Some(id) => format!("{service_key}@{id}"),
        None => service_key.to_string(),
    }
}

pub struct Accounts {
    base: PathBuf,
    list: Vec<Account>,
}

impl Accounts {
    pub fn open(base: &Path) -> Accounts {
        let list = std::fs::read_to_string(base.join(FILE))
            .ok()
            .and_then(|t| serde_json::from_str::<Vec<Account>>(&t).ok())
            .unwrap_or_default()
            .into_iter()
            .filter(|a| valid_id(&a.id) && env_name(a.service).is_some())
            .collect();
        Accounts {
            base: base.to_path_buf(),
            list,
        }
    }

    pub fn list(&self) -> &[Account] {
        &self.list
    }

    pub fn get(&self, id: &str) -> Option<&Account> {
        self.list.iter().find(|a| a.id == id)
    }

    /// 계정 폴더(목록에 있는 계정만)
    pub fn dir(&self, id: &str) -> Option<PathBuf> {
        self.get(id).map(|a| self.base.join(DIR).join(&a.id))
    }

    fn save(&self) -> Result<(), String> {
        let text = serde_json::to_string_pretty(&self.list).unwrap_or_else(|_| "[]".into());
        crate::store::write_atomic(&self.base.join(FILE), &text, true)
            .map_err(|e| crate::tr!("계정 목록을 저장하지 못했어요: {e}", e = e))
    }

    pub fn add(&mut self, service: ServiceId, name: &str) -> Result<Account, String> {
        if env_name(service).is_none() {
            return Err(crate::tr!("이 서비스는 아직 계정을 여러 개 두지 못해요.").into());
        }
        let name = clean_name(name)?;
        if self.list.iter().filter(|a| a.service == service).count() >= MAX_PER_SERVICE {
            return Err(crate::tr!(
                "계정은 서비스마다 {n}개까지 추가할 수 있어요.",
                n = MAX_PER_SERVICE
            ));
        }
        let mut id = new_id();
        while self.get(&id).is_some() {
            id = new_id();
        }
        let a = Account { id, service, name };
        self.list.push(a.clone());
        if let Err(e) = self.save() {
            self.list.pop();
            return Err(e);
        }
        let _ = make_dir(&self.base.join(DIR).join(&a.id));
        Ok(a)
    }

    pub fn rename(&mut self, id: &str, name: &str) -> Result<(), String> {
        let name = clean_name(name)?;
        let a = self
            .list
            .iter_mut()
            .find(|a| a.id == id)
            .ok_or(crate::tr!("그 계정을 찾지 못했어요."))?;
        a.name = name;
        self.save()
    }

    /// 목록에서 빼고 폴더를 지운다. 로그아웃(키체인 항목 지우기)은 부르는 쪽이 먼저 한다
    pub fn remove(&mut self, id: &str) -> Result<Account, String> {
        let i = self
            .list
            .iter()
            .position(|a| a.id == id)
            .ok_or(crate::tr!("그 계정을 찾지 못했어요."))?;
        let a = self.list.remove(i);
        self.save()?;
        if valid_id(&a.id) && real_dir(&self.base.join(DIR)) {
            // 마지막 요소가 링크면 remove_dir_all 은 링크만 지운다
            let _ = std::fs::remove_dir_all(self.base.join(DIR).join(&a.id));
        }
        Ok(a)
    }

    /// 요청이 고른 계정의 설정 폴더. 고르지 않았으면 None(기본 계정), 없거나 다른 서비스 계정이면 오류.
    /// 폴더를 만들고 기본 폴더의 스킬·지침을 이어 둔다
    pub fn resolve(&self, service: ServiceId, id: Option<&str>) -> Result<Option<PathBuf>, String> {
        let Some(id) = id.filter(|s| !s.is_empty()) else {
            return Ok(None);
        };
        let a = self
            .get(id)
            .filter(|a| a.service == service)
            .ok_or(crate::tr!(
                "고른 계정을 찾지 못했어요. 입력창에서 계정을 다시 골라 주세요."
            ))?;
        let dir = self.base.join(DIR).join(&a.id);
        make_dir(&dir).map_err(|e| crate::tr!("계정 폴더를 만들지 못했어요: {e}", e = e))?;
        if let Some(home) = std::env::home_dir() {
            link_shared(service, &dir, &home);
        }
        Ok(Some(dir))
    }
}

/// 앱 데이터에서 바로 고른 계정 폴더를 찾는다(요청 하나에 한 번)
pub fn resolve(
    base: &Path,
    service: ServiceId,
    id: Option<&str>,
) -> Result<Option<PathBuf>, String> {
    Accounts::open(base).resolve(service, id)
}

/// 링크가 아닌 진짜 폴더인지(앱 데이터에 심은 링크를 따라 다른 곳을 고치거나 지우지 않게)
fn real_dir(p: &Path) -> bool {
    p.symlink_metadata().is_ok_and(|m| m.is_dir())
}

fn make_dir(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let parent = dir.parent().unwrap_or(dir);
    if !real_dir(parent) || !real_dir(dir) {
        return Err(std::io::Error::other("not a real folder"));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

/// 기본 설정 폴더의 스킬·에이전트·지침을 계정 폴더에 심볼릭 링크로 잇는다. 이미 있는 것은 그대로 둔다.
/// Windows 는 링크에 관리자 권한이 필요할 수 있어 잇지 않는다
pub fn link_shared(service: ServiceId, dir: &Path, home: &Path) {
    let (root, names) = shared(service);
    if root.is_empty() {
        return;
    }
    let src_root = home.join(root);
    for name in names {
        let src = src_root.join(name);
        let dst = dir.join(name);
        if !src.exists() || dst.symlink_metadata().is_ok() {
            continue;
        }
        #[cfg(unix)]
        let _ = std::os::unix::fs::symlink(&src, &dst);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("calcifer-acc-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn add_rename_remove() {
        let base = temp("crud");
        let mut acc = Accounts::open(&base);
        let a = acc.add(ServiceId::Claude, "  회사  ").unwrap();
        assert!(valid_id(&a.id));
        assert_eq!(a.name, "회사");
        let dir = acc.dir(&a.id).unwrap();
        assert!(dir.is_dir());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777,
                0o700
            );
        }
        acc.rename(&a.id, "회사 계정").unwrap();
        let again = Accounts::open(&base);
        assert_eq!(again.get(&a.id).unwrap().name, "회사 계정");
        acc.remove(&a.id).unwrap();
        assert!(!dir.exists());
        assert!(Accounts::open(&base).list().is_empty());
    }

    #[test]
    fn refuses_bad_input() {
        let base = temp("bad");
        let mut acc = Accounts::open(&base);
        assert!(
            acc.add(ServiceId::Gemini, "x").is_err(),
            "Gemini 는 받지 않음"
        );
        assert!(acc.add(ServiceId::Claude, "   ").is_err());
        let e = acc.add(ServiceId::Claude, "a\nb").unwrap_err();
        assert!(
            e.contains("특수 문자"),
            "제어 문자는 길이 안내가 아니라 특수 문자 안내: {e}"
        );
        assert!(acc.add(ServiceId::Claude, &"가".repeat(31)).is_err());
        for i in 0..MAX_PER_SERVICE {
            acc.add(ServiceId::Codex, &format!("c{i}")).unwrap();
        }
        assert!(acc.add(ServiceId::Codex, "넘침").is_err());
        assert!(acc.add(ServiceId::Claude, "다른 서비스는 됨").is_ok());
        for bad in ["../x", "ABCDEF012345", "abc", "abcdef01234g"] {
            assert!(!valid_id(bad), "{bad}");
        }
    }

    #[test]
    fn tampered_list_is_filtered() {
        let base = temp("tamper");
        std::fs::write(
            base.join(FILE),
            r#"[{"id":"../../etc","service":"Claude Code","name":"x"},{"id":"0123456789ab","service":"Gemini CLI","name":"y"},{"id":"0123456789ab","service":"Codex","name":"z"}]"#,
        )
        .unwrap();
        let acc = Accounts::open(&base);
        assert_eq!(acc.list().len(), 1);
        assert_eq!(acc.list()[0].name, "z");
    }

    #[test]
    fn resolve_checks_service_and_links_shared() {
        let base = temp("resolve");
        let mut acc = Accounts::open(&base);
        let a = acc.add(ServiceId::Codex, "개인").unwrap();
        assert_eq!(
            acc.resolve(ServiceId::Codex, None).unwrap(),
            None,
            "고르지 않으면 기본 계정"
        );
        assert_eq!(acc.resolve(ServiceId::Codex, Some("")).unwrap(), None);
        let dir = acc.resolve(ServiceId::Codex, Some(&a.id)).unwrap().unwrap();
        assert!(dir.ends_with(&a.id));
        assert!(
            acc.resolve(ServiceId::Claude, Some(&a.id)).is_err(),
            "다른 서비스 계정"
        );
        assert!(
            acc.resolve(ServiceId::Codex, Some("0123456789ab")).is_err(),
            "없는 계정"
        );

        let home = temp("resolve-home");
        std::fs::create_dir_all(home.join(".codex/skills")).unwrap();
        std::fs::write(home.join(".codex/AGENTS.md"), "x").unwrap();
        std::fs::write(home.join(".codex/config.toml"), "x").unwrap();
        link_shared(ServiceId::Codex, &dir, &home);
        #[cfg(unix)]
        {
            assert!(
                dir.join("skills")
                    .symlink_metadata()
                    .unwrap()
                    .file_type()
                    .is_symlink()
            );
            assert!(dir.join("AGENTS.md").exists());
        }
        assert!(!dir.join("config.toml").exists(), "설정 파일은 잇지 않음");
        assert!(!dir.join("prompts").exists(), "없는 것은 잇지 않음");
        link_shared(ServiceId::Codex, &dir, &home); // 두 번 불러도 괜찮다
    }

    #[test]
    fn usage_keys() {
        assert_eq!(usage_key("claude", None), "claude");
        assert_eq!(
            usage_key("claude", Some("0123456789ab")),
            "claude@0123456789ab"
        );
    }

    #[cfg(unix)]
    #[test]
    fn linked_account_folder_is_not_followed() {
        // 앱 데이터의 계정 폴더 자리에 링크를 심어도 그 대상 권한을 바꾸거나 설정 폴더로 넘기지 않는다
        let base = temp("link");
        let outside = temp("link-outside");
        let mut acc = Accounts::open(&base);
        let a = acc.add(ServiceId::Claude, "회사").unwrap();
        let dir = base.join(DIR).join(&a.id);
        std::fs::remove_dir_all(&dir).unwrap();
        std::os::unix::fs::symlink(&outside, &dir).unwrap();
        assert!(acc.resolve(ServiceId::Claude, Some(&a.id)).is_err());
        acc.remove(&a.id).unwrap();
        assert!(outside.is_dir(), "링크 대상은 지우지 않음");
    }
}
