//! 묶은 휴대폰(이슈 399). 한 번 쓰는 코드로 묶고, 휴대폰마다 다른 열쇠를 준다.
//!
//! - 컴퓨터에는 열쇠의 해시만 둔다(`phones.json`, 권한 600). 파일이 새도 그 값으로는 들어오지 못한다.
//! - 코드는 파일에 쓰지 않고 앱이 켜져 있는 동안만, 10분, 한 번만 쓴다.

use serde::{Deserialize, Serialize};
use std::path::Path;

const FILE: &str = "phones.json";
/// 묶기 코드가 살아 있는 시간(초)
pub const CODE_TTL: i64 = 600;
/// 묶을 수 있는 휴대폰 수
const MAX: usize = 10;
/// 마지막으로 본 때를 파일에 다시 적는 간격(초). 휴대폰은 몇 초마다 물어보므로 매번 쓰지 않는다
const SEEN_EVERY: i64 = 600;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Device {
    pub id: String,
    pub name: String,
    /// 열쇠의 SHA-256
    hash: String,
    /// 묶을 때의 주소(`IP:포트`). 휴대폰은 열쇠를 이 주소에만 저장하므로 주소가 바뀌면 다시 묶어야 한다
    host: String,
    pub added: i64,
    pub seen: i64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Book {
    /// 지난번에 쓴 포트. 다음에 켤 때도 같은 주소가 되게 먼저 이 포트를 잡는다
    #[serde(default)]
    pub port: Option<u16>,
    #[serde(default)]
    pub devices: Vec<Device>,
}

/// 화면에 보일 휴대폰 한 대(해시는 보내지 않는다)
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Shown {
    pub id: String,
    pub name: String,
    pub added: i64,
    pub seen: i64,
    /// 컴퓨터 주소가 바뀌어 다시 묶어야 하는지
    pub moved: bool,
}

#[derive(Debug, PartialEq)]
pub enum PairError {
    /// 없거나, 지났거나, 이미 쓴 코드
    Code,
    Full,
    Save(String),
}

/// 한 번 쓰는 코드와 끝나는 때
#[derive(Clone, Debug)]
pub struct Code {
    pub text: String,
    pub until: i64,
}

impl Code {
    pub fn new(now: i64) -> Code {
        Code {
            text: uuid::Uuid::new_v4().simple().to_string(),
            until: now + CODE_TTL,
        }
    }
}

fn hash(key: &str) -> String {
    crate::install::sha256(key.as_bytes())
}

impl Book {
    pub fn open(base: &Path) -> Book {
        crate::store::read_json_or_keep(&base.join(FILE)).unwrap_or_default()
    }

    pub fn save(&self, base: &Path) -> Result<(), String> {
        let text = serde_json::to_string_pretty(self).unwrap_or_default();
        crate::store::write_atomic(&base.join(FILE), &text, true)
            .map_err(|e| crate::tr!("묶은 휴대폰을 저장하지 못했어요: {e}", e = e))
    }

    pub fn shown(&self, host: &str) -> Vec<Shown> {
        self.devices
            .iter()
            .map(|d| Shown {
                id: d.id.clone(),
                name: d.name.clone(),
                added: d.added,
                seen: d.seen,
                moved: d.host != host,
            })
            .collect()
    }

    /// 코드가 맞으면 휴대폰을 더하고 그 휴대폰의 열쇠를 돌려준다. 맞은 코드는 그 자리에서 버린다
    pub fn pair(
        &mut self,
        base: &Path,
        code: &mut Option<Code>,
        given: &str,
        agent: &str,
        host: &str,
        now: i64,
    ) -> Result<String, PairError> {
        if !code
            .as_ref()
            .is_some_and(|c| now <= c.until && hash(&c.text) == hash(given))
        {
            return Err(PairError::Code);
        }
        if self.devices.len() >= MAX {
            return Err(PairError::Full);
        }
        let key = format!(
            "{}{}",
            uuid::Uuid::new_v4().simple(),
            uuid::Uuid::new_v4().simple()
        );
        let mut next = self.clone();
        next.devices.push(Device {
            id: uuid::Uuid::new_v4().simple().to_string(),
            name: device_name(agent).to_string(),
            hash: hash(&key),
            host: host.to_string(),
            added: now,
            seen: now,
        });
        next.save(base).map_err(PairError::Save)?;
        *self = next;
        *code = None;
        Ok(key)
    }

    /// 이 열쇠로 묶은 휴대폰이 있는지. 있으면 마지막으로 본 때를 적는다
    pub fn admit(&mut self, base: &Path, key: &str, now: i64) -> bool {
        let given = hash(key);
        let Some(d) = self.devices.iter_mut().find(|d| d.hash == given) else {
            return false;
        };
        if now - d.seen >= SEEN_EVERY {
            d.seen = now;
            // 못 적어도 보여 주는 데는 문제가 없다
            let _ = self.save(base);
        }
        true
    }

    /// 휴대폰 끊기. 파일에 적지 못하면 다시 켤 때 되살아나므로 오류로 알리되, 지금부터는 받지 않는다
    pub fn forget(&mut self, base: &Path, id: &str) -> Result<(), String> {
        self.devices.retain(|d| d.id != id);
        self.save(base)
    }
}

/// 브라우저가 알려 준 이름에서 기기 종류만. 목록에서 알아보는 데만 쓴다(믿고 허락하는 데 쓰지 않음)
fn device_name(agent: &str) -> &'static str {
    use crate::tr;
    if agent.contains("iPhone") {
        "iPhone"
    } else if agent.contains("iPad") {
        "iPad"
    } else if agent.contains("Android") {
        tr!("안드로이드 휴대폰")
    } else {
        tr!("다른 기기")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base(name: &str) -> std::path::PathBuf {
        let dir =
            std::env::temp_dir().join(format!("calcifer-phones-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_code_pairs_one_phone_once() {
        let dir = base("once");
        let mut book = Book::default();
        let mut code = Some(Code::new(100));
        let text = code.as_ref().unwrap().text.clone();
        let mut pair = |code: &mut Option<Code>, given: &str, now| {
            book.pair(&dir, code, given, "Mozilla (iPhone; …)", "1.2.3.4:5", now)
        };
        assert_eq!(pair(&mut code, "틀린 코드", 101), Err(PairError::Code));
        assert_eq!(pair(&mut code, "", 101), Err(PairError::Code));
        assert_eq!(
            pair(&mut code, &text, 100 + CODE_TTL + 1),
            Err(PairError::Code),
            "지난 코드"
        );
        let key = pair(&mut code, &text, 101).unwrap();
        assert_eq!(
            pair(&mut code, &text, 102),
            Err(PairError::Code),
            "이미 쓴 코드"
        );
        assert!(book.admit(&dir, &key, 103));
        assert!(!book.admit(&dir, "", 103));
        assert!(
            !book.admit(&dir, &book.devices[0].hash.clone(), 103),
            "저장된 해시로는 못 들어옴"
        );
        assert_eq!(book.shown("1.2.3.4:5")[0].name, "iPhone");
        assert!(!book.shown("1.2.3.4:5")[0].moved);
        assert!(
            book.shown("1.2.3.9:5")[0].moved,
            "주소가 바뀌면 다시 묶어야 함"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn saved_without_the_key_and_forgotten_for_good() {
        let dir = base("saved");
        let mut book = Book::default();
        let mut code = Some(Code::new(0));
        let text = code.as_ref().unwrap().text.clone();
        let key = book.pair(&dir, &mut code, &text, "", "h", 1).unwrap();
        let file = std::fs::read_to_string(dir.join(FILE)).unwrap();
        assert!(!file.contains(&key) && !file.contains(&text));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(dir.join(FILE))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        let mut again = Book::open(&dir);
        assert!(again.admit(&dir, &key, 2), "앱을 다시 켜도 묶여 있음");
        let id = again.devices[0].id.clone();
        again.forget(&dir, &id).unwrap();
        assert!(!again.admit(&dir, &key, 3));
        assert!(!Book::open(&dir).admit(&dir, &key, 3));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn no_more_than_ten_phones() {
        let dir = base("full");
        let mut book = Book::default();
        for i in 0..=MAX {
            let mut code = Some(Code::new(0));
            let text = code.as_ref().unwrap().text.clone();
            let got = book.pair(&dir, &mut code, &text, "", "h", 1);
            assert_eq!(got.is_ok(), i < MAX, "{i}");
        }
        std::fs::remove_dir_all(&dir).ok();
    }
}
