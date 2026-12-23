//! 묶은 휴대폰(이슈 399)과 그 요청이 진짜인지 확인하기.
//!
//! - 비밀값은 QR(주소의 `#` 뒤)로만 건넌다. 휴대폰도 컴퓨터도 네트워크로 보내지 않고, 요청마다 이 값으로 만든
//!   서명(HMAC-SHA256)만 보낸다. HTTP 라 같은 와이파이에서 요청을 엿봐도 다른 요청을 만들지 못한다.
//! - 서명에는 서버를 켤 때마다 바뀌는 값(`run`)과 한 번만 쓰는 번호를 넣어, 엿본 요청을 다시 보내도 받지 않는다.
//! - 묶기 코드는 앱이 켜져 있는 동안만, 10분, 한 번만 쓴다. 묶고 나면 그 값이 그 휴대폰의 비밀값이 된다.

use ring::hmac;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};
use std::path::Path;

const FILE: &str = "phones.json";
/// 묶기 코드가 살아 있는 시간(초)
pub const CODE_TTL: i64 = 600;
/// 묶을 수 있는 휴대폰 수
const MAX: usize = 10;
/// 마지막으로 본 때를 파일에 다시 적는 간격(초). 휴대폰은 몇 초마다 물어보므로 매번 쓰지 않는다
const SEEN_EVERY: i64 = 600;
/// 이만큼 안 쓴 휴대폰은 켤 때 저절로 끊는다(초)
const IDLE_MAX: i64 = 90 * 24 * 3600;
/// 휴대폰마다 기억하는 최근 번호 수. 이보다 오래된 번호는 모두 쓴 것으로 본다
const USED: usize = 64;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Device {
    pub id: String,
    pub name: String,
    /// 서명을 확인할 비밀값. 파일은 권한 600 이고 화면에는 보내지 않는다
    secret: String,
    /// 묶을 때의 주소(`IP:포트`). 휴대폰은 비밀값을 이 주소에만 저장하므로 주소가 바뀌면 다시 묶어야 한다
    host: String,
    pub added: i64,
    pub seen: i64,
    /// 파일에 마지막으로 적은 때
    #[serde(skip)]
    saved: i64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Book {
    /// 지난번에 쓴 포트. 다음에 켤 때도 같은 주소가 되게 먼저 이 포트를 잡는다
    #[serde(default)]
    pub port: Option<u16>,
    #[serde(default)]
    pub devices: Vec<Device>,
}

/// 화면에 보일 휴대폰 한 대(비밀값은 보내지 않는다)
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

/// 요청에 붙어 온 서명과 서명한 내용
pub struct Signed<'a> {
    /// 한 번만 쓰는 번호(휴대폰 시계의 밀리초부터 커진다)
    pub n: u64,
    /// 서명(hex)
    pub mac: &'a str,
    pub method: &'a str,
    pub target: &'a str,
    pub body: &'a [u8],
}

impl Signed<'_> {
    fn by(&self, secret: &str, run: &str) -> bool {
        let Some(tag) = unhex(self.mac) else {
            return false;
        };
        let mut msg = format!("{run}\n{}\n{}\n{}\n", self.n, self.method, self.target).into_bytes();
        msg.extend_from_slice(self.body);
        hmac::verify(&key(secret), &msg, &tag).is_ok()
    }
}

fn key(secret: &str) -> hmac::Key {
    hmac::Key::new(hmac::HMAC_SHA256, secret.as_bytes())
}

fn unhex(s: &str) -> Option<Vec<u8>> {
    if s.len() != 64 || !s.is_ascii() {
        return None;
    }
    (0..32)
        .map(|i| u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok())
        .collect()
}

/// 이번에 켠 동안 쓴 번호. 켤 때마다 `run` 이 바뀌므로 파일에 적지 않는다
#[derive(Debug)]
pub struct Run {
    pub id: String,
    used: HashMap<String, Used>,
}

/// 휴대폰 하나가 쓴 번호
#[derive(Debug, Default)]
struct Used {
    /// 이 번호까지는 모두 쓴 것으로 본다
    floor: u64,
    recent: BTreeSet<u64>,
}

impl Run {
    pub fn new() -> Run {
        Run {
            id: uuid::Uuid::new_v4().simple().to_string(),
            used: HashMap::new(),
        }
    }

    /// 처음 보는 번호면 적고 Ok, 이미 썼거나 너무 옛 번호면 Err(이보다 큰 번호를 써야 함)
    fn spend(&mut self, device: &str, n: u64) -> Result<(), u64> {
        let used = self.used.entry(device.to_string()).or_default();
        if n <= used.floor || !used.recent.insert(n) {
            return Err(used.recent.last().copied().unwrap_or(used.floor));
        }
        if used.recent.len() > USED {
            used.floor = used.recent.pop_first().unwrap_or(used.floor);
        }
        Ok(())
    }
}

#[derive(Debug, PartialEq)]
pub enum Admit {
    Yes,
    /// 묶은 휴대폰의 서명이 아님
    No,
    /// 서명은 맞지만 이미 쓴 번호. 이보다 큰 번호로 다시 보내면 된다
    Used(u64),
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

    /// 오래 안 쓴 휴대폰을 뺀다
    pub fn sweep(&mut self, now: i64) {
        self.devices.retain(|d| now - d.seen <= IDLE_MAX);
    }

    /// 지금 코드로 서명한 요청이면 휴대폰을 더한다. 맞은 코드는 그 자리에서 버린다
    pub fn pair(
        &mut self,
        base: &Path,
        code: &mut Option<Code>,
        signed: &Signed,
        run: &mut Run,
        from: (&str, &str),
        now: i64,
    ) -> Result<(), PairError> {
        let (agent, host) = from;
        let Some(secret) = code
            .as_ref()
            .filter(|c| now <= c.until && signed.by(&c.text, &run.id))
            .map(|c| c.text.clone())
        else {
            return Err(PairError::Code);
        };
        if self.devices.len() >= MAX {
            return Err(PairError::Full);
        }
        let mut next = self.clone();
        next.devices.push(Device {
            id: uuid::Uuid::new_v4().simple().to_string(),
            name: device_name(agent).to_string(),
            secret,
            host: host.to_string(),
            added: now,
            seen: now,
            saved: now,
        });
        next.save(base).map_err(PairError::Save)?;
        *self = next;
        // 묶기 전에 같은 비밀값으로 서명한 요청을 엿봐 두었다가 이제 보내는 것을 막는다(보안 점검)
        if let Some(d) = self.devices.last() {
            let floor = signed.n;
            run.used.insert(
                d.id.clone(),
                Used {
                    floor,
                    ..Used::default()
                },
            );
        }
        *code = None;
        Ok(())
    }

    /// 묶은 휴대폰이 서명한 처음 보는 요청인지. 맞으면 마지막으로 본 때를 적는다
    pub fn admit(&mut self, base: &Path, signed: &Signed, run: &mut Run, now: i64) -> Admit {
        let Some(d) = self
            .devices
            .iter_mut()
            .find(|d| signed.by(&d.secret, &run.id))
        else {
            return Admit::No;
        };
        if let Err(last) = run.spend(&d.id, signed.n) {
            return Admit::Used(last);
        }
        d.seen = now;
        if now - d.saved >= SEEN_EVERY {
            d.saved = now;
            // 못 적어도 보여 주는 데는 문제가 없다
            let _ = self.save(base);
        }
        Admit::Yes
    }

    /// 이 요청에 서명한 휴대폰(그 휴대폰이 스스로 끊을 때)
    pub fn who(&self, signed: &Signed, run: &Run) -> Option<String> {
        self.devices
            .iter()
            .find(|d| signed.by(&d.secret, &run.id))
            .map(|d| d.id.clone())
    }

    /// 휴대폰 끊기. 파일에 적지 못하면 다시 켤 때 되살아나므로 오류로 알리되, 지금부터는 받지 않는다
    pub fn forget(&mut self, base: &Path, id: &str) -> Result<(), String> {
        self.devices.retain(|d| d.id != id);
        self.save(base).map_err(|e| {
            crate::tr!(
                "끊었지만 저장하지 못했어요. 앱을 다시 켜면 되살아날 수 있어요. ({e})",
                e = e
            )
        })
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

/// 시험에서 휴대폰이 하는 일: 요청에 서명하기
#[cfg(test)]
pub fn sign(secret: &str, run: &str, n: u64, method: &str, target: &str, body: &str) -> String {
    let msg = format!("{run}\n{n}\n{method}\n{target}\n{body}");
    hmac::sign(&key(secret), msg.as_bytes())
        .as_ref()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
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

    /// (서명, 번호)로 GET /chats 를 보낸 것
    fn get<'a>(mac: &'a str, n: u64) -> Signed<'a> {
        Signed {
            n,
            mac,
            method: "GET",
            target: "/chats",
            body: b"",
        }
    }

    fn join(
        book: &mut Book,
        dir: &Path,
        code: &mut Option<Code>,
        secret: &str,
        run: &mut Run,
        now: i64,
    ) -> Result<(), PairError> {
        let mac = sign(secret, &run.id, 1, "POST", "/pair", "");
        let signed = Signed {
            n: 1,
            mac: &mac,
            method: "POST",
            target: "/pair",
            body: b"",
        };
        book.pair(
            dir,
            code,
            &signed,
            run,
            ("Mozilla (iPhone; …)", "1.2.3.4:5"),
            now,
        )
    }

    #[test]
    fn a_code_pairs_one_phone_once() {
        let dir = base("once");
        let (mut book, mut run) = (Book::default(), Run::new());
        let mut code = Some(Code::new(100));
        let text = code.as_ref().unwrap().text.clone();
        let mut pair = |secret: &str, now| join(&mut book, &dir, &mut code, secret, &mut run, now);
        assert_eq!(pair("틀린 코드", 101), Err(PairError::Code));
        assert_eq!(pair("", 101), Err(PairError::Code));
        assert_eq!(
            pair(&text, 100 + CODE_TTL + 1),
            Err(PairError::Code),
            "지난 코드"
        );
        assert_eq!(pair(&text, 101), Ok(()));
        assert_eq!(pair(&text, 102), Err(PairError::Code), "이미 쓴 코드");
        assert_eq!(book.shown("1.2.3.4:5")[0].name, "iPhone");
        assert!(!book.shown("1.2.3.4:5")[0].moved);
        assert!(
            book.shown("1.2.3.9:5")[0].moved,
            "주소가 바뀌면 다시 묶어야 함"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    /// 같은 와이파이에서 엿본 요청으로는 아무것도 하지 못한다
    #[test]
    fn a_seen_request_is_useless() {
        let dir = base("replay");
        let (mut book, mut run) = (Book::default(), Run::new());
        let mut code = Some(Code::new(0));
        let secret = code.as_ref().unwrap().text.clone();
        // 묶기 전에 같은 비밀값으로 서명해 둔 요청(묶기 요청의 번호는 1)
        let early = sign(&secret, &run.id, 0, "GET", "/chats", "");
        join(&mut book, &dir, &mut code, &secret, &mut run, 1).unwrap();
        assert_eq!(
            book.admit(&dir, &get(&early, 0), &mut run, 2),
            Admit::Used(1),
            "묶기 전에 엿본 요청"
        );
        let mac = sign(&secret, &run.id, 500, "GET", "/chats", "");
        assert_eq!(book.admit(&dir, &get(&mac, 500), &mut run, 2), Admit::Yes);
        assert_eq!(
            book.admit(&dir, &get(&mac, 500), &mut run, 2),
            Admit::Used(500),
            "그대로 다시 보내기"
        );
        assert_eq!(
            book.admit(&dir, &get(&mac, 501), &mut run, 2),
            Admit::No,
            "번호만 바꾸기"
        );
        let other = Signed {
            method: "POST",
            target: "/answer",
            ..get(&mac, 500)
        };
        assert_eq!(
            book.admit(&dir, &other, &mut run, 2),
            Admit::No,
            "다른 요청에 붙이기"
        );
        // 서버를 다시 켜면 옛 요청은 서명부터 맞지 않는다
        assert_eq!(
            book.admit(&dir, &get(&mac, 500), &mut Run::new(), 2),
            Admit::No
        );
        // 순서가 조금 바뀌어 온 요청은 받고, 한참 옛 번호는 받지 않는다
        let ask = |n: u64| sign(&secret, &run.id, n, "GET", "/chats", "");
        let macs: Vec<(u64, String)> = (600..700)
            .chain([400, 690, 650])
            .map(|n| (n, ask(n)))
            .collect();
        let got: Vec<Admit> = macs
            .iter()
            .map(|(n, m)| book.admit(&dir, &get(m, *n), &mut run, 2))
            .collect();
        assert!(got[..100].iter().all(|a| *a == Admit::Yes));
        assert!(
            got[100..].iter().all(|a| *a == Admit::Used(699)),
            "{:?}",
            &got[100..]
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn stays_paired_until_forgotten_or_idle() {
        let dir = base("saved");
        let (mut book, mut run) = (Book::default(), Run::new());
        let mut code = Some(Code::new(0));
        let secret = code.as_ref().unwrap().text.clone();
        join(&mut book, &dir, &mut code, &secret, &mut run, 1).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(dir.join(FILE))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        assert!(
            !serde_json::to_string(&book.shown("h"))
                .unwrap()
                .contains(&secret)
        );
        let id = run.id.clone();
        let mac = |n| sign(&secret, &id, n, "GET", "/chats", "");
        let mut again = Book::open(&dir);
        again.sweep(IDLE_MAX);
        assert_eq!(
            again.admit(&dir, &get(&mac(2), 2), &mut run, 2),
            Admit::Yes,
            "앱을 다시 켜도 묶여 있음"
        );
        let phone = again.devices[0].id.clone();
        again.forget(&dir, &phone).unwrap();
        assert_eq!(again.admit(&dir, &get(&mac(3), 3), &mut run, 3), Admit::No);
        assert!(Book::open(&dir).devices.is_empty());
        book.sweep(IDLE_MAX + 2);
        assert!(book.devices.is_empty(), "오래 안 쓰면 끊김");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn no_more_than_ten_phones() {
        let dir = base("full");
        let (mut book, mut run) = (Book::default(), Run::new());
        for i in 0..=MAX {
            let mut code = Some(Code::new(0));
            let text = code.as_ref().unwrap().text.clone();
            let got = join(&mut book, &dir, &mut code, &text, &mut run, 1);
            assert_eq!(got.is_ok(), i < MAX, "{i}");
        }
        std::fs::remove_dir_all(&dir).ok();
    }
}
