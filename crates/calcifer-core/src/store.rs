//! 대화 기록(sessions.json)과 화면 설정(ui.json). 1.x `store.py` 와 같은 파일을 같은 모양으로 읽고 쓴다.
//!
//! - 대화 한 개: `{folder, title, messages, count, draft, ...}`. 메시지는 `[제목, 본문]` 또는 `[제목, 본문, [파일…]]`.
//! - 내 요청의 다른 판(#129)은 메시지 배열 밖 `versions` 칸에 `{자리: {versions, at}}` 로 둔다. 메시지는 1.x 꼴 그대로라
//!   1.x 가 읽어도 대화가 빠지지 않는다.
//! - 2.0 이 더하는 칸(`id`, `status`)과 1.x 가 쓰는 칸(`snapshot`, `marks`, `attaching`)은 모르는 칸과 함께
//!   그대로 보존한다(1.x 가 다시 읽어도 깨지지 않게).
//! - 깨진 파일은 옆에 `sessions.broken-<시각>.json` 으로 보관하고 읽은 만큼으로 시작한다.
//! - 1.x 와 같은 잠금 파일(`sessions.json.lock`)을 잡아 두 판이 같은 기록을 동시에 쓰지 않게 한다.

use crate::tr;
use serde::de::{self, Deserializer, SeqAccess, Visitor};
use serde::ser::{SerializeSeq, Serializer};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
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
    /// 내 요청에만: 고쳐 보내거나 다시 받기 전의 다른 판들(지금 보이는 판은 빠짐, #129)
    pub versions: Vec<Version>,
    /// 지금 보이는 판이 모든 판 중 몇 번째인지(0부터)
    pub at: usize,
}

/// 내 요청 한 판: 그때의 요청과 그 뒤 기록 전부.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Version {
    pub mine: Message,
    pub after: Vec<Message>,
}

/// 판 겹침 한도. 앞 요청을 거슬러 다시 보낼 때마다 판 안에 판이 생기는데, 너무 깊으면 JSON 을 읽지 못해
/// 기록 전체를 잃는다(serde_json 재귀 한도 128). 이보다 깊은 안쪽 판은 지금 보이던 판만 남긴다.
pub const MAX_NEST: usize = 12;

/// 판 칸 하나(저장 꼴). 쓸 때는 빌려 쓰고, 읽을 때는 가져온다.
#[derive(Serialize)]
struct SlotRef<'a> {
    versions: &'a [Version],
    at: usize,
}

#[derive(Deserialize)]
struct Slot {
    #[serde(default)]
    versions: Vec<Version>,
    #[serde(default)]
    at: usize,
}

/// 메시지 목록에서 판이 있는 자리만 뽑는다(저장용).
fn slots(messages: &[Message]) -> BTreeMap<usize, SlotRef<'_>> {
    messages
        .iter()
        .enumerate()
        .filter(|(_, m)| !m.versions.is_empty())
        .map(|(i, m)| {
            (
                i,
                SlotRef {
                    versions: &m.versions,
                    at: m.at,
                },
            )
        })
        .collect()
}

/// 저장된 판 칸을 메시지에 다시 붙인다. 자리가 없거나 내 요청이 아니어도 대화는 살린다(판만 버림).
fn attach(messages: &mut [Message], slots: BTreeMap<usize, Slot>) {
    for (i, s) in slots {
        if let Some(m) = messages.get_mut(i) {
            m.at = s.at.min(s.versions.len());
            m.versions = s.versions;
        }
    }
}

/// 안쪽 판을 `budget` 겹까지만 남긴다. 더 깊은 것은 지금 보이던 판만 남긴다.
pub fn trim_nest(messages: &mut [Message], budget: usize) {
    for m in messages.iter_mut().filter(|m| !m.versions.is_empty()) {
        if budget == 0 {
            m.versions.clear();
            m.at = 0;
        } else {
            for v in &mut m.versions {
                trim_nest(&mut v.after, budget - 1);
            }
        }
    }
}

impl Serialize for Version {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        #[derive(Serialize)]
        struct Out<'a> {
            mine: &'a Message,
            after: &'a [Message],
            #[serde(skip_serializing_if = "BTreeMap::is_empty")]
            versions: BTreeMap<usize, SlotRef<'a>>,
        }
        Out {
            mine: &self.mine,
            after: &self.after,
            versions: slots(&self.after),
        }
        .serialize(s)
    }
}

impl<'de> Deserialize<'de> for Version {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct In {
            mine: Message,
            #[serde(default)]
            after: Vec<Message>,
            #[serde(default)]
            versions: BTreeMap<usize, Slot>,
        }
        let mut v = In::deserialize(d)?;
        attach(&mut v.after, v.versions);
        Ok(Version {
            mine: v.mine,
            after: v.after,
        })
    }
}

impl Message {
    pub fn new(title: impl Into<String>, body: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            body: body.into(),
            files: vec![],
            versions: vec![],
            at: 0,
        }
    }
    pub fn with_files(mut self, files: Vec<String>) -> Self {
        self.files = files;
        self
    }
}

impl Serialize for Message {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        // 1.x 와 같은 [제목, 본문(, 파일)] 꼴. 판은 여기 넣지 않고 대화의 versions 칸에 둔다(#129)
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
                f.write_str("[제목, 본문] 또는 [제목, 본문, [파일…]]") // i18n-ok: 개발자용 형식 설명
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
                Ok(Message {
                    title,
                    body,
                    files,
                    versions: vec![],
                    at: 0,
                })
            }
        }
        d.deserialize_seq(V)
    }
}

/// 대화 한 개. 판(#129)은 메시지에 들고 있다가 저장할 때만 `versions` 칸으로 뺀다.
#[derive(Clone, Debug)]
pub struct Session {
    pub id: String,
    pub folder: String,
    pub title: String,
    pub messages: Vec<Message>,
    pub count: i64,
    pub draft: String,
    /// snapshot·marks·attaching·status 처럼 그 밖의 칸. 모르는 칸도 그대로 다시 쓴다.
    pub extra: Map<String, Value>,
}

impl Serialize for Session {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        #[derive(Serialize)]
        struct Out<'a> {
            id: &'a str,
            folder: &'a str,
            title: &'a str,
            messages: &'a [Message],
            count: i64,
            draft: &'a str,
            #[serde(skip_serializing_if = "BTreeMap::is_empty")]
            versions: BTreeMap<usize, SlotRef<'a>>,
            #[serde(flatten)]
            extra: &'a Map<String, Value>,
        }
        Out {
            id: &self.id,
            folder: &self.folder,
            title: &self.title,
            messages: &self.messages,
            count: self.count,
            draft: &self.draft,
            versions: slots(&self.messages),
            extra: &self.extra,
        }
        .serialize(s)
    }
}

impl<'de> Deserialize<'de> for Session {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct In {
            #[serde(default = "new_id")]
            id: String,
            folder: String,
            title: String,
            messages: Vec<Message>,
            #[serde(default)]
            count: i64,
            #[serde(default)]
            draft: String,
            #[serde(default)]
            versions: BTreeMap<usize, Slot>,
            #[serde(flatten)]
            extra: Map<String, Value>,
        }
        let mut v = In::deserialize(d)?;
        attach(&mut v.messages, v.versions);
        Ok(Session {
            id: v.id,
            folder: v.folder,
            title: v.title,
            messages: v.messages,
            count: v.count,
            draft: v.draft,
            extra: v.extra,
        })
    }
}

pub fn new_id() -> String {
    uuid::Uuid::new_v4().simple().to_string()
}

impl Session {
    pub fn new(folder: impl Into<String>) -> Self {
        Self {
            id: new_id(),
            folder: folder.into(),
            title: tr!("새 대화").into(),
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

    /// 기록을 남기지 않는 대화(이슈 136). 기록 파일에 쓰지 않고, 탭을 닫거나 앱을 끄면 사라진다.
    pub fn secret(&self) -> bool {
        self.extra
            .get("secret")
            .and_then(Value::as_bool)
            .unwrap_or(false)
    }
    /// 따로 된 작업 공간의 대화면 (작업 공간 id, 원래 폴더, 이름)(이슈 144)
    pub fn workspace(&self) -> Option<(String, String, String)> {
        let w = self.extra.get("workspace")?;
        let get = |k: &str| w.get(k).and_then(Value::as_str).map(String::from);
        Some((get("id")?, get("origin")?, get("label").unwrap_or_default()))
    }
    /// 이 작업 공간 대화가 갈라져 나온 대화 id(이슈 327). 그 전에 만든 대화에는 없다
    pub fn workspace_parent(&self) -> Option<String> {
        let w = self.extra.get("workspace")?;
        w.get("parent").and_then(Value::as_str).map(String::from)
    }
    /// 도구 연결 도우미 대화면 (연결 이름, 화면이 정리한 그 연결의 사실: 이름·여는 주소·순서)(이슈 348).
    /// 보낼 때마다 엔진이 도우미 안내와 함께 붙인다.
    pub fn link_helper(&self) -> Option<(String, String)> {
        let h = self.extra.get("link_helper")?;
        let get = |k: &str| h.get(k).and_then(Value::as_str).map(String::from);
        Some((get("name")?, get("facts").unwrap_or_default()))
    }
    pub fn set_link_helper(&mut self, name: &str, facts: &str) {
        self.extra.insert(
            "link_helper".into(),
            serde_json::json!({ "name": name, "facts": facts }),
        );
    }
    pub fn set_secret(&mut self, on: bool) {
        if on {
            self.extra.insert("secret".into(), Value::Bool(true));
        } else {
            self.extra.remove("secret");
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
    /// 앞선 변경들의 사본(오래된 것부터, 마지막 변경은 `snapshot`, 이슈 210). 옛 기록에는 없다
    pub fn earlier(&self) -> Vec<Point> {
        self.extra
            .get("earlier")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Point::read).collect())
            .unwrap_or_default()
    }
    pub fn set_earlier(&mut self, points: &[Point]) {
        if points.is_empty() {
            self.extra.remove("earlier");
        } else {
            self.extra.insert(
                "earlier".into(),
                Value::Array(points.iter().map(Point::to_value).collect()),
            );
        }
    }
    /// 마지막 변경 사본이 가리키는 변경 요약 메시지 자리
    pub fn snapshot_msg(&self) -> Option<usize> {
        self.extra
            .get("snapshot")?
            .get("msg")?
            .as_u64()
            .map(|n| n as usize)
    }
    pub fn set_snapshot_msg(&mut self, msg: Option<usize>) {
        if let Some(Value::Object(o)) = self.extra.get_mut("snapshot") {
            match msg {
                Some(m) => o.insert("msg".into(), Value::from(m)),
                None => o.remove("msg"),
            };
        }
    }
    /// 마지막 사본의 요약 카드가 판 바꾸기·다시 보내기로 사라졌는지(#211 리뷰).
    /// 옛 기록은 자리(`msg`)도 이 표시도 없어 마지막 요약 카드를 쓴다
    pub fn snapshot_unlinked(&self) -> bool {
        self.extra
            .get("snapshot")
            .and_then(|v| v.get("unlinked"))
            .and_then(Value::as_bool)
            .unwrap_or(false)
    }
    pub fn set_snapshot_unlinked(&mut self) {
        if let Some(Value::Object(o)) = self.extra.get_mut("snapshot") {
            o.insert("unlinked".into(), Value::Bool(true));
        }
    }
    /// 마지막 변경까지 모든 변경 사본(오래된 것부터)
    pub fn points(&self) -> Vec<Point> {
        let mut all = self.earlier();
        if let Some((place, restored)) = self.snapshot() {
            all.push(Point {
                place,
                restored,
                msg: self.snapshot_msg(),
            });
        }
        all
    }
    /// 모든 변경 사본을 이 목록으로 바꾼다(마지막이 `snapshot`)
    pub fn set_points(&mut self, mut points: Vec<Point>) {
        let last = points.pop();
        self.set_earlier(&points);
        match last {
            Some(p) => {
                self.set_snapshot(Some((p.place, p.restored)));
                self.set_snapshot_msg(p.msg);
            }
            None => self.set_snapshot(None),
        }
    }

    pub fn set_snapshot(&mut self, info: Option<(String, bool)>) {
        match info {
            Some((place, restored)) => {
                // 같은 사본의 표시만 바꾸면 요약 메시지 자리(끊긴 표시 포함)는 그대로 둔다(이슈 210)
                let same = self.snapshot().is_some_and(|(p, _)| p == place);
                let msg = self.snapshot_msg().filter(|_| same);
                let unlinked = same && self.snapshot_unlinked();
                self.extra.insert(
                    "snapshot".into(),
                    serde_json::json!({"place": place, "restored": restored}),
                );
                self.set_snapshot_msg(msg);
                if unlinked {
                    self.set_snapshot_unlinked();
                }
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
pub(crate) fn keep_broken(path: &Path) -> Option<String> {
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
            self.notice = tr!("대화 기록 파일을 읽지 못해 새 기록으로 시작했어요.").into();
            if let Some(k) = kept {
                self.notice += &tr!("\n원래 파일은 {k} 로 보관했어요.", k);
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
            self.notice = tr!("대화 기록 {dropped}개를 읽지 못해 건너뛰었어요.", dropped);
            if let Some(k) = kept {
                self.notice += &tr!("\n원래 파일은 {k} 로 보관했어요.", k);
            }
            let _ = self.save();
        }
    }

    pub fn save(&self) -> std::io::Result<()> {
        // 기록을 남기지 않는 대화는 파일에 쓰지 않는다(이슈 136)
        let kept: Vec<&Session> = self.sessions.iter().filter(|s| !s.secret()).collect();
        let text = serde_json::to_string(&kept).map_err(std::io::Error::other)?;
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

/// 기록 잠금(이슈 277). 두 겹이다.
/// - OS 파일 잠금(`sessions.json.guard`): 2.x 끼리는 이것이 기준이다. 잡은 프로세스가 어떻게 끝나든
///   (강제 종료·전원·충돌·Windows 업데이트) OS 가 풀어 주므로 잠금이 남아 앱이 안 켜지는 일이 없다.
/// - 1.x 와 같은 잠금 파일(`sessions.json.lock`, Qt QLockFile 꼴: "pid\n앱 이름\n호스트\n"): 1.x 와 함께
///   켜지지 않게 그대로 둔다. 2.x 는 앱 이름 칸에 [`MARK`] 를 쓰고, OS 잠금을 잡은 뒤 이 표시가 있는 파일은
///   주인이 끝난 것으로 본다(살아 있었다면 OS 잠금을 쥐고 있었을 것이다).
///
/// 놓을 때 `.lock` 을 지우고 OS 잠금을 푼다.
pub struct Lock {
    path: PathBuf,
    _guard: fs::File,
}

/// 2.x 가 `.lock` 의 앱 이름 칸에 쓰는 표시
const MARK: &str = "Calcifer-2";

#[derive(Debug)]
pub enum LockError {
    /// 다른 Calcifer 가 기록을 쓰고 있다(그 프로세스 번호, 모르면 0).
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
        // 1.x·예전 2.0 이 남긴 잠금만 여기로 온다(2.x 는 OS 잠금으로 판단). 모르면 살아 있다고 본다
        let _ = pid;
        true
    }
}

/// 파일 시스템이 잠금을 지원하지 않는다는 오류인지
fn unsupported(e: &std::io::Error) -> bool {
    if e.kind() == std::io::ErrorKind::Unsupported {
        return true;
    }
    #[cfg(unix)]
    {
        // 맥은 ENOTSUP 와 EOPNOTSUPP 가 다르다(리눅스는 같음)
        e.raw_os_error()
            .is_some_and(|c| [libc::ENOTSUP, libc::EOPNOTSUPP, libc::ENOLCK].contains(&c))
    }
    #[cfg(not(unix))]
    {
        false
    }
}

fn holder(path: &Path) -> u32 {
    fs::read_to_string(path)
        .ok()
        .and_then(|t| t.lines().next().and_then(|l| l.trim().parse().ok()))
        .unwrap_or(0)
}

impl Lock {
    pub fn acquire(db: &Path) -> Result<Lock, LockError> {
        let path = PathBuf::from(format!("{}.lock", db.display()));
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(LockError::Io)?;
        }
        let guard = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(format!("{}.guard", db.display()))
            .map_err(LockError::Io)?;
        // 파일 잠금을 못 쓰는 디스크(일부 네트워크 홈)면 예전처럼 .lock 만으로 판단한다(2회차 리뷰)
        let os_locked = match guard.try_lock() {
            Ok(()) => true,
            Err(fs::TryLockError::WouldBlock) => return Err(LockError::Held(holder(&path))),
            Err(fs::TryLockError::Error(e)) if unsupported(&e) => false,
            Err(fs::TryLockError::Error(e)) => return Err(LockError::Io(e)),
        };
        let me = std::process::id();
        let host = hostname();
        for _ in 0..2 {
            match fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
            {
                Ok(mut f) => {
                    let _ = write!(f, "{me}\n{MARK}\n{host}\n");
                    return Ok(Lock {
                        path,
                        _guard: guard,
                    });
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                    let text = fs::read_to_string(&path).unwrap_or_default();
                    let mut lines = text.lines();
                    let pid = lines.next().and_then(|l| l.trim().parse::<u32>().ok());
                    let app = lines.next().unwrap_or("").trim();
                    let their_host = lines.next().unwrap_or("");
                    let stale = match pid {
                        None => true,
                        Some(p) if p == me => true,
                        // OS 잠금을 우리가 쥐었으니 이 표시를 쓴 2.x 는 이미 끝났다
                        Some(_) if os_locked && app == MARK => true,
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
        // .lock 을 먼저 지운 뒤 OS 잠금을 푼다(필드가 끝나며 파일이 닫힘)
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

/// 변경 하나의 '변경 전' 사본(이슈 210). msg 는 그 변경 요약 메시지 자리(판을 바꿔 사라졌으면 None)
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Point {
    pub place: String,
    pub restored: bool,
    pub msg: Option<usize>,
}

impl Point {
    fn read(v: &Value) -> Option<Point> {
        Some(Point {
            place: v.get("place")?.as_str()?.to_owned(),
            restored: v.get("restored").and_then(Value::as_bool).unwrap_or(false),
            msg: v.get("msg").and_then(Value::as_u64).map(|n| n as usize),
        })
    }
    fn to_value(&self) -> Value {
        let mut o = serde_json::json!({"place": self.place, "restored": self.restored});
        if let Some(m) = self.msg {
            o["msg"] = Value::from(m);
        }
        o
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn message_versions_roundtrip_and_old_shape_stays() {
        use super::Message;
        // 메시지는 판이 있어도 1.x 와 같은 꼴, 네 번째 칸은 받지 않는다
        let plain = Message::new("답변", "안녕");
        assert_eq!(serde_json::to_string(&plain).unwrap(), r#"["답변","안녕"]"#);
        assert!(serde_json::from_str::<Message>(r#"["a","b",[],{}]"#).is_err());
    }

    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("calcifer-store-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// 변경 사본 여러 개(이슈 210): 마지막은 옛 `snapshot` 칸에 두어 옛 버전도 읽고, 표시를 바꿔도 요약 자리는 남아요
    #[test]
    fn points_keep_last_in_snapshot_field() {
        let mut s = Session::new("/f".to_string());
        assert!(s.points().is_empty());
        let p = |place: &str, msg| Point {
            place: place.into(),
            restored: false,
            msg,
        };
        s.set_points(vec![p("/a", Some(2)), p("/b", Some(5)), p("/c", None)]);
        assert_eq!(s.snapshot(), Some(("/c".into(), false)));
        assert_eq!(s.earlier(), vec![p("/a", Some(2)), p("/b", Some(5))]);
        s.set_snapshot_msg(Some(9));
        s.set_snapshot(Some(("/c".into(), true)));
        assert_eq!(s.snapshot_msg(), Some(9), "같은 사본이면 자리를 남겨요");
        s.set_snapshot(Some(("/d".into(), false)));
        assert_eq!(s.snapshot_msg(), None, "다른 사본이면 자리를 지워요");
        s.set_points(vec![]);
        assert!(s.points().is_empty() && s.extra.get("earlier").is_none());
    }

    /// 딸린 대화는 갈라져 나온 대화 id 를 든다. 그 전에 만든 작업 공간 대화에는 없다(이슈 327)
    #[test]
    fn workspace_parent_is_optional() {
        let mut s = Session::new("/copy".to_string());
        assert_eq!(s.workspace_parent(), None);
        s.extra.insert(
            "workspace".into(),
            serde_json::json!({ "id": "w1", "origin": "/a", "label": "안 1" }),
        );
        assert_eq!(s.workspace_parent(), None);
        assert_eq!(s.workspace().unwrap().1, "/a");
        s.extra.insert(
            "workspace".into(),
            serde_json::json!({ "id": "w1", "origin": "/a", "label": "안 1", "parent": "p1" }),
        );
        assert_eq!(s.workspace_parent().as_deref(), Some("p1"));
    }

    /// 기록을 남기지 않는 대화(이슈 136)는 기록 파일에 쓰지 않아요. 다시 열면 보통 대화만 남아요
    #[test]
    fn secret_sessions_are_not_written() {
        let dir = temp("secret");
        let db = dir.join("sessions.json");
        let mut store = Store::open(&db);
        let mut hidden = Session::new("/a".to_string());
        hidden.set_secret(true);
        hidden.messages.push(Message::new("답변", "비밀 답"));
        store.sessions.push(hidden);
        store.sessions.push(Session::new("/b".to_string()));
        store.save().unwrap();
        let text = fs::read_to_string(&db).unwrap();
        assert!(!text.contains("비밀 답") && !text.contains("secret"));
        let again = Store::open(&db);
        assert_eq!(again.sessions.len(), 1);
        assert_eq!(again.sessions[0].folder, "/b");
        let mut s = Session::new("/c".to_string());
        s.set_secret(true);
        s.set_secret(false);
        assert!(!s.secret() && s.extra.get("secret").is_none());
        fs::remove_dir_all(&dir).ok();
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
            format!("1\nCalcifer\n{}\n", hostname()),
        )
        .unwrap();
        assert!(matches!(Lock::acquire(&db), Err(LockError::Held(1))));
        // 죽은 프로세스의 잠금은 오래된 것으로 보고 가져온다. 리눅스는 pid 가 400만까지 올라가
        // 999999 가 살아 있을 수 있어(CI 에서 실패), 어느 OS 에서도 쓰이지 않는 최대값을 쓴다
        fs::write(
            format!("{}.lock", db.display()),
            format!("{}\nCalcifer\n{}\n", i32::MAX, hostname()),
        )
        .unwrap();
        let lock = Lock::acquire(&db).unwrap();
        assert!(Path::new(&format!("{}.lock", db.display())).exists());
        drop(lock);
        assert!(!Path::new(&format!("{}.lock", db.display())).exists());
        fs::remove_dir_all(dir).unwrap();
    }

    /// 잠금을 못 쓰는 디스크의 오류만 예전 방식으로 넘긴다(다른 오류는 그대로 실패)
    #[test]
    fn lock_unsupported_errors() {
        assert!(unsupported(&std::io::Error::from(
            std::io::ErrorKind::Unsupported
        )));
        #[cfg(unix)]
        assert!(unsupported(&std::io::Error::from_raw_os_error(
            libc::ENOLCK
        )));
        assert!(!unsupported(&std::io::Error::from(
            std::io::ErrorKind::PermissionDenied
        )));
    }

    /// 이슈 277: 살아 있는 2.x 가 잡고 있으면 Held, 끝난 2.x 가 남긴 잠금은 다시 잡힌다
    #[test]
    fn live_owner_holds_and_dead_owner_is_taken() {
        let dir = temp("oslock");
        let db = dir.join("sessions.json");
        let first = Lock::acquire(&db).unwrap();
        // 같은 기기의 다른 2.x(여기서는 같은 프로세스의 다른 파일 열기)는 OS 잠금에 막힌다
        assert!(matches!(
            Lock::acquire(&db),
            Err(LockError::Held(p)) if p == std::process::id()
        ));
        drop(first);
        // 강제 종료처럼 .lock 만 남은 경우: 주인 번호가 살아 있어도(pid 1) 2.x 표시면 OS 잠금이 기준이다.
        // Windows 에서 alive() 가 늘 true 라 영영 안 켜지던 길(코드 리뷰, 이슈 251)
        fs::write(
            format!("{}.lock", db.display()),
            format!("1\n{MARK}\n{}\n", hostname()),
        )
        .unwrap();
        let again = Lock::acquire(&db).unwrap();
        let text = fs::read_to_string(format!("{}.lock", db.display())).unwrap();
        assert!(text.starts_with(&format!("{}\n{MARK}\n", std::process::id())));
        drop(again);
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

    fn nested(depth: usize) -> Message {
        // 판 안에 판이 depth 겹 들어간 내 요청
        let mut mine = Message::new("나", format!("요청 {depth}"));
        if depth > 0 {
            mine.versions = vec![Version {
                mine: Message::new("나", "옛 요청"),
                after: vec![Message::new("답변", "옛 답"), nested(depth - 1)],
            }];
            mine.at = 1;
        }
        mine
    }

    #[test]
    fn versions_survive_reopen_and_messages_keep_1x_shape() {
        // 코드 리뷰: 판이 있는 대화를 저장 → 다시 열면 통째로 빠지던 문제(#129)
        let dir = temp("versions");
        let db = dir.join("sessions.json");
        let mut store = Store::open(&db);
        let mut s = Session::new("/a");
        s.messages = vec![
            Message::new("나", "처음"),
            Message::new("답변", "답"),
            nested(3),
        ];
        store.sessions.push(s);
        store.save().unwrap();
        let raw: Value = serde_json::from_str(&fs::read_to_string(&db).unwrap()).unwrap();
        let msgs = raw[0]["messages"].as_array().unwrap();
        assert!(
            msgs.iter().all(|m| m.as_array().unwrap().len() <= 3),
            "메시지는 1.x 꼴"
        );
        assert!(
            raw[0]["versions"]["2"].is_object(),
            "판은 대화의 versions 칸에"
        );
        let again = Store::open(&db);
        assert!(again.notice.is_empty(), "{}", again.notice);
        assert_eq!(again.sessions.len(), 1);
        assert_eq!(again.sessions[0].messages[2], nested(3));
    }

    #[test]
    fn deep_versions_are_trimmed_so_the_file_stays_readable() {
        // 코드 리뷰: 판이 25겹을 넘으면 JSON 을 못 읽어 기록 전체를 잃던 문제
        let mut msgs = vec![nested(40)];
        trim_nest(&mut msgs, MAX_NEST);
        let dir = temp("deep");
        let db = dir.join("sessions.json");
        let mut store = Store::open(&db);
        let mut s = Session::new("/a");
        s.messages = msgs;
        store.sessions.push(s);
        store.save().unwrap();
        let again = Store::open(&db);
        assert!(again.notice.is_empty(), "{}", again.notice);
        assert_eq!(again.sessions.len(), 1);
        assert_eq!(again.sessions[0].messages[0].body, "요청 40");
    }
}
