//! 대화 기록(sessions.json)과 화면 설정(ui.json). 1.x `store.py` 와 같은 파일을 같은 모양으로 읽고 쓴다.
//!
//! - 대화 한 개: `{folder, title, messages, count, draft, ...}`. 메시지는 `[제목, 본문]` 또는 `[제목, 본문, [파일…]]`.
//! - 2.0 이 더하는 칸(`id`, `status`)과 1.x 가 쓰는 칸(`snapshot`, `marks`, `attaching`)은 모르는 칸과 함께
//!   그대로 보존한다(1.x 가 다시 읽어도 깨지지 않게).
//! - 깨진 파일은 옆에 `sessions.broken-<시각>.json` 으로 보관하고 읽은 만큼으로 시작한다.
//! - 1.x 와 같은 잠금 파일(`sessions.json.lock`)을 잡아 두 판이 같은 기록을 동시에 쓰지 않게 한다.

use serde::de::{self, Deserializer, SeqAccess, Visitor};
use serde::ser::{SerializeSeq, Serializer};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::fmt;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

/// 메시지 한 줄. 1.x 와 같이 JSON 배열로 저장한다.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    pub title: String,
    pub body: String,
    pub files: Vec<String>,
}

impl Message {
    pub fn new(title: impl Into<String>, body: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            body: body.into(),
            files: vec![],
        }
    }
    pub fn with_files(mut self, files: Vec<String>) -> Self {
        self.files = files;
        self
    }
}

impl Serialize for Message {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let n = if self.files.is_empty() { 2 } else { 3 };
        let mut seq = s.serialize_seq(Some(n))?;
        seq.serialize_element(&self.title)?;
        seq.serialize_element(&self.body)?;
        if !self.files.is_empty() {
            seq.serialize_element(&self.files)?;
        }
        seq.end()
    }
}

impl<'de> Deserialize<'de> for Message {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = Message;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("[제목, 본문] 또는 [제목, 본문, [파일…]]")
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Message, A::Error> {
                let title: String = seq
                    .next_element()?
                    .ok_or_else(|| de::Error::invalid_length(0, &self))?;
                let body: String = seq
                    .next_element()?
                    .ok_or_else(|| de::Error::invalid_length(1, &self))?;
                let files: Vec<String> = seq.next_element()?.unwrap_or_default();
                if seq.next_element::<Value>()?.is_some() {
                    return Err(de::Error::invalid_length(4, &self));
                }
                Ok(Message { title, body, files })
            }
        }
        d.deserialize_seq(V)
    }
}

/// 대화 한 개.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Session {
    #[serde(default = "new_id")]
    pub id: String,
    pub folder: String,
    pub title: String,
    pub messages: Vec<Message>,
    #[serde(default)]
    pub count: i64,
    #[serde(default)]
    pub draft: String,
    /// snapshot·marks·attaching·status 처럼 그 밖의 칸. 모르는 칸도 그대로 다시 쓴다.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

pub fn new_id() -> String {
    uuid::Uuid::new_v4().simple().to_string()
}

impl Session {
    pub fn new(folder: impl Into<String>) -> Self {
        Self {
            id: new_id(),
            folder: folder.into(),
            title: "새 대화".into(),
            messages: vec![],
            count: 0,
            draft: String::new(),
            extra: Map::new(),
        }
    }

    fn strings(v: Option<&Value>) -> Vec<String> {
        match v {
            Some(Value::Array(a)) => a
                .iter()
                .filter_map(|x| x.as_str().map(str::to_owned))
                .collect(),
            _ => vec![],
        }
    }

    /// 대화 목록 상태: "unread"·"failed" 만 기록에 남긴다(설계서 「실행 구조」).
    pub fn status(&self) -> Option<&str> {
        self.extra.get("status").and_then(Value::as_str)
    }
    pub fn set_status(&mut self, status: Option<&str>) {
        match status {
            Some(s) => self.extra.insert("status".into(), Value::String(s.into())),
            None => self.extra.remove("status"),
        };
    }

    /// 마지막으로 요청을 보내거나 답이 끝난 시각(유닉스 초). 1.x 기록처럼 없으면 0.
    pub fn updated(&self) -> u64 {
        self.extra
            .get("updated")
            .and_then(Value::as_u64)
            .unwrap_or(0)
    }
    pub fn set_updated(&mut self, at: u64) {
        self.extra.insert("updated".into(), Value::from(at));
    }

    /// 마지막 변경 전 사본 `(자리, 되돌렸는지)`.
    pub fn snapshot(&self) -> Option<(String, bool)> {
        let info = self.extra.get("snapshot")?.as_object()?;
        let place = info.get("place")?.as_str()?.to_owned();
        Some((
            place,
            info.get("restored")
                .and_then(Value::as_bool)
                .unwrap_or(false),
        ))
    }
    pub fn set_snapshot(&mut self, info: Option<(String, bool)>) {
        match info {
            Some((place, restored)) => {
                self.extra.insert(
                    "snapshot".into(),
                    serde_json::json!({"place": place, "restored": restored}),
                );
            }
            None => {
                self.extra.remove("snapshot");
            }
        }
    }

    /// 마지막 변경의 (만든 파일, 고친 파일).
    pub fn marks(&self) -> (Vec<String>, Vec<String>) {
        match self.extra.get("marks") {
            Some(Value::Array(a)) if a.len() == 2 => {
                (Self::strings(a.first()), Self::strings(a.get(1)))
            }
            _ => (vec![], vec![]),
        }
    }
    pub fn set_marks(&mut self, marks: Option<(Vec<String>, Vec<String>)>) {
        match marks {
            Some((a, m)) if !(a.is_empty() && m.is_empty()) => {
                self.extra.insert("marks".into(), serde_json::json!([a, m]));
            }
            _ => {
                self.extra.remove("marks");
            }
        }
    }

    /// 보내기 전 올려 둔 첨부.
    pub fn attaching(&self) -> Vec<String> {
        Self::strings(self.extra.get("attaching"))
    }
    pub fn set_attaching(&mut self, files: &[String]) {
        if files.is_empty() {
            self.extra.remove("attaching");
        } else {
            self.extra
                .insert("attaching".into(), serde_json::json!(files));
        }
    }
}

/// 한 대화 항목이 화면이 기대하는 모양인지 본다(1.x `_valid`).
fn valid(item: &Value) -> bool {
    let Some(o) = item.as_object() else {
        return false;
    };
    if !o.get("folder").is_some_and(Value::is_string)
        || !o.get("title").is_some_and(Value::is_string)
    {
        return false;
    }
    let Some(messages) = o.get("messages").and_then(Value::as_array) else {
        return false;
    };
    let ok_msg = |m: &Value| match m.as_array() {
        Some(a) if a.len() == 2 || a.len() == 3 => {
            a[0].is_string()
                && a[1].is_string()
                && (a.len() == 2
                    || a[2]
                        .as_array()
                        .is_some_and(|f| f.iter().all(Value::is_string)))
        }
        _ => false,
    };
    if !messages.iter().all(ok_msg) {
        return false;
    }
    if let Some(c) = o.get("count")
        && !(c.is_i64() || c.is_u64())
    {
        return false;
    }
    if let Some(d) = o.get("draft")
        && !d.is_string()
    {
        return false;
    }
    if let Some(id) = o.get("id")
        && !id.is_string()
    {
        return false;
    }
    true
}

fn stamp() -> String {
    chrono::Local::now().format("%Y%m%d-%H%M%S").to_string()
}

/// 깨진 파일을 옆에 보관한다. 보관한 이름을 돌려준다.
fn keep_broken(path: &Path) -> Option<String> {
    let stem = path.file_stem()?.to_string_lossy().to_string();
    let ext = path
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    let target = path.with_file_name(format!("{stem}.broken-{}{ext}", stamp()));
    fs::rename(path, &target).ok()?;
    Some(target.file_name()?.to_string_lossy().to_string())
}

/// 임시 파일에 쓴 뒤 바꿔 끼운다. `private` 면 권한 600.
pub fn write_atomic(path: &Path, text: &str, private: bool) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let temp = path.with_extension("tmp");
    {
        let mut opts = fs::OpenOptions::new();
        opts.write(true).create(true).truncate(true);
        #[cfg(unix)]
        if private {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut f = opts.open(&temp)?;
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
    }
    #[cfg(unix)]
    if private {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&temp, fs::Permissions::from_mode(0o600))?;
    }
    #[cfg(not(unix))]
    let _ = private;
    fs::rename(&temp, path)
}

/// sessions.json. 목록 맨 앞이 가장 최근 대화.
pub struct Store {
    pub path: PathBuf,
    pub sessions: Vec<Session>,
    /// 켤 때 보일 안내(깨진 기록을 보관함 등).
    pub notice: String,
    /// 읽지 못한 기록이 있었다(보관 파일이 쓰던 사본·첨부를 지우면 안 됨).
    pub broken: bool,
}

impl Store {
    pub fn open(path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        let mut store = Store {
            path,
            sessions: vec![],
            notice: String::new(),
            broken: false,
        };
        store.load();
        store
    }

    fn load(&mut self) {
        if !self.path.exists() {
            return;
        }
        let data = fs::read_to_string(&self.path)
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok());
        let Some(Value::Array(items)) = data else {
            self.broken = true;
            let kept = keep_broken(&self.path);
            self.notice = "대화 기록 파일을 읽지 못해 새 기록으로 시작했어요.".into();
            if let Some(k) = kept {
                self.notice += &format!("\n원래 파일은 {k} 로 보관했어요.");
            }
            return;
        };
        let total = items.len();
        let mut ids = std::collections::HashSet::new();
        for item in items.into_iter().filter(valid) {
            if let Ok(mut s) = serde_json::from_value::<Session>(item) {
                if !ids.insert(s.id.clone()) {
                    s.id = new_id(); // 손으로 고친 기록에 같은 id 가 둘이면 새로 준다
                }
                self.sessions.push(s);
            }
        }
        let dropped = total - self.sessions.len();
        if dropped > 0 {
            self.broken = true;
            let kept = keep_broken(&self.path);
            self.notice = format!("대화 기록 {dropped}개를 읽지 못해 건너뛰었어요.");
            if let Some(k) = kept {
                self.notice += &format!("\n원래 파일은 {k} 로 보관했어요.");
            }
            let _ = self.save();
        }
    }

    pub fn save(&self) -> std::io::Result<()> {
        let text = serde_json::to_string(&self.sessions).map_err(std::io::Error::other)?;
        write_atomic(&self.path, &text, false)
    }

    pub fn get(&self, id: &str) -> Option<&Session> {
        self.sessions.iter().find(|s| s.id == id)
    }
    pub fn get_mut(&mut self, id: &str) -> Option<&mut Session> {
        self.sessions.iter_mut().find(|s| s.id == id)
    }
}

/// 화면 설정(ui.json): 테마·열린 탭처럼 대화와 상관없는 작은 값. 못 읽으면 빈 설정.
pub struct Prefs {
    pub path: PathBuf,
    pub data: Map<String, Value>,
}

impl Prefs {
    pub fn open(path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        let data = fs::read_to_string(&path)
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .and_then(|v| v.as_object().cloned())
            .unwrap_or_default();
        Prefs { path, data }
    }
    pub fn save(&self) -> bool {
        serde_json::to_string(&self.data).is_ok_and(|t| write_atomic(&self.path, &t, false).is_ok())
    }
}

/// 1.x 와 같은 잠금 파일(`sessions.json.lock`, Qt QLockFile 꼴: "pid\n앱 이름\n호스트\n").
/// 1.x 나 다른 2.0 이 기록을 쓰고 있으면 잡지 못한다. 놓을 때 지운다.
pub struct Lock {
    path: PathBuf,
}

#[derive(Debug)]
pub enum LockError {
    /// 다른 Moru 가 기록을 쓰고 있다(그 프로세스 번호).
    Held(u32),
    Io(std::io::Error),
}

fn alive(pid: u32) -> bool {
    #[cfg(unix)]
    {
        // 0 신호는 보내지 않고 살아 있는지만 본다. EPERM 이면 다른 사용자 프로세스라 살아 있다.
        let r = unsafe { libc::kill(pid as libc::pid_t, 0) };
        r == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
    }
    #[cfg(not(unix))]
    {
        let _ = pid;
        true // Windows 는 보수적으로 살아 있다고 본다(오래된 잠금은 아래 시간 규칙으로)
    }
}

impl Lock {
    pub fn acquire(db: &Path) -> Result<Lock, LockError> {
        let path = PathBuf::from(format!("{}.lock", db.display()));
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(LockError::Io)?;
        }
        let me = std::process::id();
        let exe = std::env::current_exe()
            .ok()
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string()))
            .unwrap_or_else(|| "Moru".into());
        let host = hostname();
        for _ in 0..2 {
            match fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
            {
                Ok(mut f) => {
                    let _ = write!(f, "{me}\n{exe}\n{host}\n");
                    return Ok(Lock { path });
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                    let text = fs::read_to_string(&path).unwrap_or_default();
                    let mut lines = text.lines();
                    let pid = lines.next().and_then(|l| l.trim().parse::<u32>().ok());
                    let their_host = lines.nth(1).unwrap_or("");
                    let stale = match pid {
                        None => true,
                        Some(p) if p == me => true,
                        Some(p) => (their_host.is_empty() || their_host == host) && !alive(p),
                    };
                    if !stale {
                        return Err(LockError::Held(pid.unwrap_or(0)));
                    }
                    let _ = fs::remove_file(&path);
                }
                Err(e) => return Err(LockError::Io(e)),
            }
        }
        Err(LockError::Held(0))
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

fn hostname() -> String {
    #[cfg(unix)]
    {
        let mut buf = [0u8; 256];
        let r = unsafe { libc::gethostname(buf.as_mut_ptr() as *mut libc::c_char, buf.len()) };
        if r == 0 {
            let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
            return String::from_utf8_lossy(&buf[..end]).to_string();
        }
        String::new()
    }
    #[cfg(not(unix))]
    {
        std::env::var("COMPUTERNAME").unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("moru-store-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn reads_1x_records_and_keeps_unknown_fields() {
        let dir = temp("1x");
        let db = dir.join("sessions.json");
        let text = r#"[{"folder":"/a","title":"t","messages":[["나   ·   Claude Code","안녕"],["답변","반가워요",["/x.png"]]],
            "count":2,"draft":"쓰던 글","snapshot":{"place":"/s","restored":false},"marks":[["n.txt"],["m.txt"]],"future":1}]"#;
        fs::write(&db, text).unwrap();
        let store = Store::open(&db);
        assert!(store.notice.is_empty());
        let s = &store.sessions[0];
        assert_eq!(s.messages[1].files, vec!["/x.png"]);
        assert_eq!(s.snapshot(), Some(("/s".into(), false)));
        assert_eq!(s.marks(), (vec!["n.txt".into()], vec!["m.txt".into()]));
        store.save().unwrap();
        let back: Value = serde_json::from_str(&fs::read_to_string(&db).unwrap()).unwrap();
        let item = &back[0];
        assert_eq!(item["future"], 1);
        assert_eq!(
            item["messages"][0],
            serde_json::json!(["나   ·   Claude Code", "안녕"])
        );
        assert_eq!(item["messages"][1][2][0], "/x.png");
        assert!(item["id"].is_string());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn broken_file_is_kept_aside() {
        let dir = temp("broken");
        let db = dir.join("sessions.json");
        fs::write(&db, "{not json").unwrap();
        let store = Store::open(&db);
        assert!(store.broken);
        assert!(store.sessions.is_empty());
        assert!(store.notice.contains("보관"));
        assert!(
            fs::read_dir(&dir).unwrap().any(|e| e
                .unwrap()
                .file_name()
                .to_string_lossy()
                .contains("broken"))
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn bad_items_are_dropped_good_ones_kept() {
        let dir = temp("drop");
        let db = dir.join("sessions.json");
        fs::write(&db, r#"[{"folder":"/a","title":"t","messages":[]},{"folder":1},{"folder":"/b","title":"u","messages":[["x"]]},
            {"folder":"/c","title":"v","messages":[],"count":true}]"#)
            .unwrap();
        let store = Store::open(&db);
        assert_eq!(store.sessions.len(), 1);
        assert!(store.notice.contains("3개"));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn lock_blocks_second_and_releases() {
        let dir = temp("lock");
        let db = dir.join("sessions.json");
        // 살아 있는 다른 프로세스(부모 셸 같은 pid 1)가 잡은 잠금
        fs::write(
            format!("{}.lock", db.display()),
            format!("1\nMoru\n{}\n", hostname()),
        )
        .unwrap();
        assert!(matches!(Lock::acquire(&db), Err(LockError::Held(1))));
        // 죽은 프로세스의 잠금은 오래된 것으로 보고 가져온다
        fs::write(
            format!("{}.lock", db.display()),
            format!("999999\nMoru\n{}\n", hostname()),
        )
        .unwrap();
        let lock = Lock::acquire(&db).unwrap();
        assert!(Path::new(&format!("{}.lock", db.display())).exists());
        drop(lock);
        assert!(!Path::new(&format!("{}.lock", db.display())).exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn updated_is_zero_for_1x_and_survives_save() {
        let dir = temp("updated");
        let db = dir.join("sessions.json");
        fs::write(&db, r#"[{"folder":"/a","title":"t","messages":[]}]"#).unwrap();
        let mut store = Store::open(&db);
        assert_eq!(store.sessions[0].updated(), 0, "1.x 기록은 시각이 없어요");
        store.sessions[0].set_updated(1_700_000_000);
        store.save().unwrap();
        assert_eq!(Store::open(&db).sessions[0].updated(), 1_700_000_000);
        fs::remove_dir_all(dir).unwrap();
    }
}
