//! 대화 기록(sessions.json)과 화면 설정(ui.json). 1.x `store.py` 와 같은 파일을 같은 모양으로 읽고 쓴다.
//!
//! - 대화 한 개: `{folder, title, messages, count, draft, ...}`. 메시지는 `[제목, 본문]` 또는 `[제목, 본문, [파일…]]`.
//! - 내 요청의 다른 판(#129)은 메시지 배열 밖 `versions` 칸에 `{자리: {versions, at}}` 로 둔다. 메시지는 1.x 꼴 그대로라
//!   1.x 가 읽어도 대화가 빠지지 않는다.
//! - 2.0 이 더하는 칸(`id`, `status`)과 1.x 가 쓰는 칸(`snapshot`, `marks`, `attaching`)은 모르는 칸과 함께
//!   그대로 보존한다(1.x 가 다시 읽어도 깨지지 않게).
//! - 깨진 파일은 옆에 `sessions.broken-<시각>.json` 으로 보관하고 읽은 만큼으로 시작한다.
//! - 1.x 와 같은 잠금 파일(`sessions.json.lock`)을 잡아 두 판이 같은 기록을 동시에 쓰지 않게 한다.

use crate::spot::{self, Root};
use crate::tr;
use serde::de::{self, Deserializer, SeqAccess, Visitor};
use serde::ser::{SerializeSeq, Serializer};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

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

/// 저장된 판 칸들을 읽는다. 하나가 깨져도 나머지와 대화는 살린다(이슈 303: 칸 하나 때문에 대화 전체가 빠졌다)
fn read_slots(raw: Map<String, Value>) -> BTreeMap<usize, Slot> {
    raw.into_iter()
        .filter_map(|(k, v)| Some((k.parse().ok()?, serde_json::from_value(v).ok()?)))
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
            versions: Value,
            #[serde(flatten)]
            extra: Map<String, Value>,
        }
        let mut v = In::deserialize(d)?;
        if let Value::Object(raw) = v.versions {
            attach(&mut v.messages, read_slots(raw));
        }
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

/// 작업 폴더가 없을 때 보일 말
pub(crate) fn missing() -> String {
    crate::tr!("폴더를 찾지 못했어요. 폴더가 옮겨졌거나 지워졌는지 확인해 주세요.").into()
}

/// `folder` 가 처음 정한 실제 경로 `real` 을 아직 가리키는지. 아니면 까닭을 돌려준다(이슈 502)
pub fn still(folder: &Path, real: &Path) -> Result<(), String> {
    // 대소문자만 바꾼 이름처럼 글자가 달라도 같은 폴더일 수 있다
    if folder.canonicalize().is_ok_and(|now| now == real)
        || Root::open(real).is_ok_and(|r| r.is_at(folder))
    {
        return Ok(());
    }
    Err(spot::moved().into())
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

    /// 처음 쓸 때 정한 실제 폴더 경로를 적는다(이슈 502). 이미 있으면 바꾸지 않는다: 그 뒤 폴더가 다른 곳을 가리키게 되면
    /// [`Self::place`] 가 알아본다. 예전 기록은 앱을 켤 때 적힌다(`pin_all`)
    pub fn pin(&mut self) {
        if !self.extra.contains_key("real")
            && let Ok(real) = Path::new(&self.folder).canonicalize()
            && let Some(real) = real.to_str()
        {
            self.extra.insert("real".into(), real.into());
        }
    }

    /// 폴더 칸만 옮겨 담은 대화. 응답 없는 네트워크 폴더를 기다리는 동안 다른 대화가 멈추지 않게,
    /// 기록 잠금 안에서는 이것만 받아 두고 [`Self::pin`]·[`Self::place`]·[`Self::known_place`] 는 잠금 밖에서 부른다
    pub fn site(&self) -> Session {
        let mut s = Session::new(self.folder.clone());
        if let Some(real) = self.real() {
            s.extra.insert("real".into(), real.into());
        }
        s
    }

    /// `folder` 의 변경이 이 대화의 작업 폴더에 닿는지(같거나 한쪽이 다른 쪽 안).
    /// 처음 정한 자리에 링크가 들어와 있으면 따라가지 않는다: 그 링크가 가리키는 곳은 이 대화의 폴더가 아니다
    pub fn touched_by(&self, folder: &Path) -> bool {
        match self.real().map(Path::new) {
            Some(real) if cfg!(unix) && Root::open(real).is_err() => {
                let folder = crate::snapshot::resolve(folder);
                real.starts_with(&folder) || folder.starts_with(real)
            }
            _ => crate::snapshot::same_place(&self.known_place(), folder),
        }
    }

    /// 처음 정한 실제 경로. 아직 적지 않은 예전 기록이면 없다
    pub fn real(&self) -> Option<&str> {
        self.extra.get("real").and_then(Value::as_str)
    }

    /// 파일을 다룰 작업 폴더(실제 경로). 처음 정한 곳과 다른 곳을 가리키면 오류
    pub fn place(&self) -> Result<PathBuf, String> {
        let folder = Path::new(&self.folder);
        if !folder.is_dir() {
            return Err(missing());
        }
        if let Some(real) = self.real() {
            still(folder, Path::new(real))?;
        }
        Ok(self.known_place())
    }

    /// 확인하지 않은 작업 폴더. 여는 쪽(`Root::open`)이 링크로 바뀌었는지 본다
    pub fn known_place(&self) -> PathBuf {
        let folder = PathBuf::from(&self.folder);
        match self.real() {
            Some(real) if cfg!(unix) => PathBuf::from(real),
            _ => spot::real_of(&folder).unwrap_or(folder),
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

/// 깨진 파일을 옆에 보관한다. 보관한 이름을 돌려준다. 보관하지 못했으면(윈도에서 다른 앱이 잡고 있을 때 등)
/// 다음 저장이 하나뿐인 원본을 덮지 않게 이 파일의 저장을 막는다(이슈 303 리뷰)
fn keep_broken(path: &Path) -> Option<String> {
    let stem = path.file_stem()?.to_string_lossy().to_string();
    let ext = path
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    let target = path.with_file_name(format!("{stem}.broken-{}{ext}", stamp()));
    if fs::rename(path, &target).is_err() {
        unread().insert(path.to_path_buf());
        return None;
    }
    Some(target.file_name()?.to_string_lossy().to_string())
}

/// 있는데 읽지 못한 설정 파일(이슈 303). 빈 값으로 연 채 저장하면 안에 든 것을 덮어쓰므로, 다시 읽힐 때까지
/// `write_atomic` 이 저장을 거절한다
static UNREAD: Mutex<BTreeSet<PathBuf>> = Mutex::new(BTreeSet::new());

fn unread() -> MutexGuard<'static, BTreeSet<PathBuf>> {
    UNREAD.lock().unwrap_or_else(|e| e.into_inner())
}

/// 글 파일을 읽는다. 백신·동기화 앱이 잠깐 잡고 있을 때(윈도 공유 위반)를 넘기려고 몇 번 다시 해 본다
fn read_patient(path: &Path) -> std::io::Result<String> {
    use std::io::ErrorKind::{InvalidData, NotFound};
    let mut left = 3;
    loop {
        match fs::read_to_string(path) {
            Err(e) if left > 0 && !matches!(e.kind(), NotFound | InvalidData) => {
                left -= 1;
                std::thread::sleep(std::time::Duration::from_millis(40));
            }
            r => return r,
        }
    }
}

/// 앱 데이터 파일 하나를 읽은 결과
pub(crate) enum Kept<T> {
    Missing,
    /// 있는데 지금 읽지 못함(권한·공유 위반). 파일은 그대로 두고, 다시 읽힐 때까지 저장을 막는다
    Unreadable,
    /// 내용이 깨짐. 옆에 `<이름>.broken-<시각>` 으로 보관한 이름(보관하지 못했으면 None 이고 저장을 막는다)
    Broken(Option<String>),
    Read(T),
}

/// 앱 데이터 파일을 읽는다. 대화 기록·기억·설정이 모두 이것을 쓴다: 읽지 못한 것과 깨진 것을 섞으면
/// 멀쩡한 기록을 치우거나 빈 값으로 덮어쓴다(이슈 303·418). `ok` 는 형식이 맞는지 더 보는 조건
pub(crate) fn read_kept<T: serde::de::DeserializeOwned>(
    path: &Path,
    ok: impl Fn(&T) -> bool,
) -> Kept<T> {
    use std::io::ErrorKind::{InvalidData, NotFound};
    let text = match read_patient(path) {
        Ok(t) => t,
        Err(e) if e.kind() == InvalidData => String::new(), // UTF-8 이 아님: 깨진 것
        Err(e) if e.kind() == NotFound => {
            unread().remove(path);
            return Kept::Missing;
        }
        Err(_) => {
            unread().insert(path.to_path_buf());
            return Kept::Unreadable;
        }
    };
    unread().remove(path);
    match serde_json::from_str::<T>(&text).ok().filter(|v| ok(v)) {
        Some(v) => Kept::Read(v),
        None => Kept::Broken(keep_broken(path)),
    }
}

/// `read_kept` 에서 값만. 없거나 읽지 못했거나 깨졌으면 None
pub(crate) fn read_json_or_keep<T: serde::de::DeserializeOwned>(path: &Path) -> Option<T> {
    match read_kept(path, |_| true) {
        Kept::Read(v) => Some(v),
        _ => None,
    }
}

/// 있는데 읽지 못해 저장을 막아 둔 파일인지
pub(crate) fn is_unread(path: &Path) -> bool {
    unread().contains(path)
}

/// 비정상 종료로 남은 임시 파일(`<이름>.tmp-<pid>-<uuid>`)을 치운다(이슈 303). 앱 데이터 폴더 바로 아래만 보고,
/// 만든 프로세스가 살아 있으면 쓰는 중일 수 있어 둔다. 기록 잠금을 잡은 뒤에 부른다: 윈도는 프로세스가 살아 있는지
/// 보지 않고, 잠금을 잡았으니 이 앱이 만든 것이 아니면 끝난 실행이 남긴 것으로 본다
pub fn sweep_temps(dir: &Path) -> usize {
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    let mine = |name: &str| {
        let (_, rest) = name.rsplit_once(".tmp-")?;
        let (pid, id) = rest.split_once('-')?;
        (id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit()))
            .then(|| pid.parse::<u32>().ok())
            .flatten()
    };
    entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .filter(|e| {
            e.file_name()
                .to_str()
                .and_then(mine)
                .is_some_and(|pid| pid != std::process::id() && (cfg!(not(unix)) || !alive(pid)))
        })
        .filter(|e| fs::remove_file(e.path()).is_ok())
        .count()
}

/// 임시 파일에 쓴 뒤 바꿔 끼운다. `private` 면 권한 600.
pub fn write_atomic(path: &Path, text: &str, private: bool) -> std::io::Result<()> {
    if unread().contains(path) {
        return Err(std::io::Error::other(tr!(
            "켤 때 읽지 못한 파일이라 덮어쓰지 않았어요. 앱을 다시 켜 주세요."
        )));
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    // 임시 이름은 쓸 때마다 다르게(이슈 418): 같은 파일을 두 곳에서 동시에 써도 임시 파일을 서로 덮지 않게
    let temp = path.with_extension(format!(
        "tmp-{}-{}",
        std::process::id(),
        uuid::Uuid::new_v4().simple()
    ));
    let mut opts = fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    if private {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let f = opts.open(&temp)?;
    let done = (|| {
        let mut f = f;
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
        drop(f); // 바꿔 끼우기 전에 핸들을 놓는다
        #[cfg(unix)]
        if private {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&temp, fs::Permissions::from_mode(0o600))?;
        }
        #[cfg(not(unix))]
        let _ = private;
        fs::rename(&temp, path)
    })();
    if done.is_err() {
        let _ = fs::remove_file(&temp);
    }
    done
}

/// 깨진 대화 기록을 어디에 보관했는지. 보관하지 못했으면 원본을 지키려고 저장을 막았다는 안내
fn kept_note(kept: Option<String>) -> String {
    match kept {
        Some(k) => tr!("\n원래 파일은 {k} 로 보관했어요.", k),
        None => tr!("\n원래 파일을 보관하지 못해 새 대화는 저장되지 않아요. 앱을 다시 켜 주세요.")
            .into(),
    }
}

/// sessions.json. 목록 맨 앞이 가장 최근 대화.
pub struct Store {
    pub path: PathBuf,
    pub sessions: Vec<Session>,
    /// 켤 때 보일 안내(깨진 기록을 보관함 등).
    pub notice: String,
    /// 읽지 못한 기록이 있었다(보관 파일이 쓰던 사본·첨부를 지우면 안 됨).
    pub broken: bool,
    /// 파일에 아직 쓰지 않은 변경이 있다(이슈 429)
    dirty: Cell<bool>,
    /// 글로 만든 횟수. 파일에는 늘 더 나중 것이 남게 한다
    made: Cell<u64>,
    written: Arc<Mutex<Written>>,
}

/// 파일에 쓴 것: 마지막으로 쓴 글의 번호와 쓴 횟수
#[derive(Default)]
struct Written {
    last: u64,
    times: usize,
}

/// 파일에 쓸 글. 기록 잠금을 놓고 쓸 수 있게 따로 든다(fsync 를 기다리는 동안 보내기·진행 알림이 멈추지 않게)
pub struct Unwritten {
    path: PathBuf,
    text: String,
    number: u64,
    written: Arc<Mutex<Written>>,
}

impl Unwritten {
    /// 그사이 더 나중 글이 파일에 있으면 쓰지 않는다
    pub fn write(self) -> std::io::Result<()> {
        let mut w = self.written.lock().unwrap_or_else(|e| e.into_inner());
        if self.number <= w.last {
            return Ok(());
        }
        write_atomic(&self.path, &self.text, false)?;
        w.last = self.number;
        w.times += 1;
        Ok(())
    }
}

impl Store {
    pub fn open(path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        let mut store = Store {
            path,
            sessions: vec![],
            notice: String::new(),
            broken: false,
            dirty: Cell::new(false),
            made: Cell::new(0),
            written: Arc::default(),
        };
        store.load();
        store
    }

    fn load(&mut self) {
        let items = match read_kept::<Vec<Value>>(&self.path, |_| true) {
            Kept::Missing => return,
            Kept::Read(v) => v,
            Kept::Unreadable => {
                // 원래 파일은 그대로 있다. 빈 목록으로 저장하거나 사본·첨부를 정리하지 않는다
                self.broken = true;
                self.notice = tr!("대화 기록 파일을 지금 읽지 못했어요. 기록은 그대로 있어요. 다른 프로그램이 쓰고 있을 수 있으니 잠시 뒤 앱을 다시 켜 주세요. 그전까지 새 대화는 저장되지 않아요.").into();
                return;
            }
            Kept::Broken(kept) => {
                self.broken = true;
                self.notice = tr!("대화 기록 파일을 읽지 못해 새 기록으로 시작했어요.").into();
                self.notice += &kept_note(kept);
                return;
            }
        };
        let total = items.len();
        let mut ids = std::collections::HashSet::new();
        // 읽지 못해 뺀 이전 답 묶음 수(대화는 남는다)
        let mut lost = 0;
        for item in items.into_iter().filter(valid) {
            let slots = match item.get("versions") {
                Some(Value::Object(m)) => m.len(),
                None | Some(Value::Null) => 0,
                Some(_) => 1,
            };
            if let Ok(mut s) = serde_json::from_value::<Session>(item) {
                let kept = s.messages.iter().filter(|m| !m.versions.is_empty()).count();
                lost += slots.saturating_sub(kept);
                if !ids.insert(s.id.clone()) {
                    s.id = new_id(); // 손으로 고친 기록에 같은 id 가 둘이면 새로 준다
                }
                self.sessions.push(s);
            }
        }
        let dropped = total - self.sessions.len();
        if dropped > 0 || lost > 0 {
            self.broken = true;
            let kept = keep_broken(&self.path);
            self.notice = if dropped > 0 {
                tr!("대화 기록 {dropped}개를 읽지 못해 건너뛰었어요.", dropped)
            } else {
                tr!(
                    "대화의 이전 답 {lost}개를 읽지 못해 뺐어요. 대화는 그대로예요.",
                    lost
                )
            };
            self.notice += &kept_note(kept);
            let _ = self.save();
        }
    }

    /// 지금 바로 파일에 쓴다. 미뤄 둔 변경도 함께 나간다
    pub fn save(&self) -> std::io::Result<()> {
        let done = self.unwritten().and_then(Unwritten::write);
        // 못 썼으면 다음 저장이나 앱을 끌 때 다시 쓴다
        self.dirty.set(done.is_err());
        done
    }

    /// 바뀌었다고만 적는다. 곧 `take_dirty` 로 모아서 쓴다(이슈 429)
    pub fn mark(&self) {
        self.dirty.set(true);
    }

    /// 아직 쓰지 않은 변경이 있으면 쓸 글을 돌려준다
    pub fn take_dirty(&self) -> Option<Unwritten> {
        if !self.dirty.get() {
            return None;
        }
        let u = self.unwritten().ok()?;
        self.dirty.set(false);
        Some(u)
    }

    /// 앱을 끝낼 때: 아직 파일에 없는 변경이 있으면 바로 쓴다. 뒤에서 쓰는 중인 글(`take_dirty`)은 끝까지 갈지 알 수
    /// 없으니 그것도 아직 없는 것으로 본다
    pub fn finish(&self) -> std::io::Result<()> {
        let last = self.written.lock().unwrap_or_else(|e| e.into_inner()).last;
        if self.dirty.get() || last != self.made.get() {
            return self.save();
        }
        Ok(())
    }

    fn unwritten(&self) -> std::io::Result<Unwritten> {
        // 기록을 남기지 않는 대화는 파일에 쓰지 않는다(이슈 136)
        let kept: Vec<&Session> = self.sessions.iter().filter(|s| !s.secret()).collect();
        let text = serde_json::to_string(&kept).map_err(std::io::Error::other)?;
        self.made.set(self.made.get() + 1);
        Ok(Unwritten {
            path: self.path.clone(),
            text,
            number: self.made.get(),
            written: Arc::clone(&self.written),
        })
    }

    /// 파일에 쓴 횟수(시험용)
    #[cfg(test)]
    pub(crate) fn writes(&self) -> usize {
        self.written.lock().unwrap().times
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
        let data = read_json_or_keep::<Map<String, Value>>(&path).unwrap_or_default();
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

/// 2.x 가 `.lock` 의 앱 이름 칸에 쓰는 표시(잠금 시험 `tests/lock.rs` 도 쓴다)
pub const MARK: &str = "Calcifer-2";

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

/// 이 기기 이름(`.lock` 의 세 번째 칸). 잠금 시험 `tests/lock.rs` 도 쓴다
pub fn hostname() -> String {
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

    /// 깨진 설정 파일은 옆에 보관하고 빈 값으로 연다(이슈 418). 다음 저장이 원래 내용을 덮어쓰지 않게
    #[test]
    fn broken_settings_file_is_kept_aside() {
        let dir = temp("broken-json");
        let path = dir.join("connections.json");
        assert!(read_json_or_keep::<Value>(&path).is_none(), "없으면 None");
        fs::write(&path, "[1, 2").unwrap();
        assert!(read_json_or_keep::<Value>(&path).is_none());
        assert!(!path.exists(), "깨진 파일은 옆으로 옮겼다");
        let kept: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        assert!(
            kept.iter()
                .any(|n| n.starts_with("connections.broken-") && n.ends_with(".json"))
        );
        fs::write(&path, "[1, 2]").unwrap();
        assert_eq!(read_json_or_keep::<Vec<i32>>(&path), Some(vec![1, 2]));
        let _ = fs::remove_dir_all(&dir);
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

    /// 이슈 303: 이전 답 묶음 하나가 깨져도 대화와 나머지 묶음은 남고, 원래 파일은 옆에 보관한다
    #[test]
    fn broken_version_slot_does_not_drop_the_chat() {
        let dir = temp("slot");
        let db = dir.join("sessions.json");
        fs::write(&db, r#"[{"folder":"/a","title":"t","messages":[["나","1"],["답변","2"],["나","3"]],
            "versions":{"0":{"versions":[{"mine":["나","옛"],"after":[]}],"at":1},"2":{"versions":"깨짐"},"x":{}}}]"#)
            .unwrap();
        let store = Store::open(&db);
        assert_eq!(store.sessions.len(), 1);
        assert_eq!(store.sessions[0].messages.len(), 3);
        assert_eq!(store.sessions[0].messages[0].versions.len(), 1);
        assert!(store.notice.contains("2개"), "{}", store.notice);
        let aside = fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .any(|e| e.file_name().to_string_lossy().contains("broken"));
        assert!(aside);
        fs::remove_dir_all(dir).unwrap();
    }

    /// 이슈 303: 있는데 읽지 못한 설정 파일은 다음 저장이 덮어쓰지 않고, 다시 읽히면 저장된다
    #[cfg(unix)]
    #[test]
    fn unreadable_settings_file_is_not_overwritten() {
        use std::os::unix::fs::PermissionsExt;
        let dir = temp("unread");
        let path = dir.join("folders.json");
        fs::write(&path, r#"{"a":1}"#).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();
        if fs::read(&path).is_ok() {
            return; // 관리자 계정으로 돌면 권한이 막지 못한다
        }
        assert_eq!(read_json_or_keep::<Value>(&path), None);
        assert!(write_atomic(&path, "{}", true).is_err());
        assert!(write_atomic(&dir.join("other.json"), "{}", true).is_ok());
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        assert_eq!(read_json_or_keep::<Value>(&path).unwrap()["a"], 1);
        write_atomic(&path, r#"{"a":2}"#, true).unwrap();
        fs::remove_dir_all(dir).unwrap();
    }

    /// 이슈 429: 미룬 글보다 나중에 바로 쓴 것이 있으면 미룬 글이 덮지 않고, 못 쓴 변경은 남아 다시 쓴다
    #[test]
    fn late_writes_never_replace_newer_ones() {
        let dir = temp("order");
        let path = dir.join("sessions.json");
        let mut store = Store::open(&path);
        assert!(store.take_dirty().is_none());
        store.sessions.push(Session::new("/tmp/하나"));
        store.mark();
        let old = store.take_dirty().unwrap();
        store.sessions.push(Session::new("/tmp/둘"));
        store.save().unwrap();
        old.write().unwrap();
        assert_eq!(Store::open(&path).sessions.len(), 2);
        assert_eq!(store.writes(), 1);
        // 뒤에서 쓰는 중에 앱을 끝내면 그 글까지 바로 쓰고, 다 썼으면 다시 쓰지 않는다
        store.sessions.push(Session::new("/tmp/셋"));
        store.mark();
        let writing = store.take_dirty().unwrap();
        store.finish().unwrap();
        assert_eq!(Store::open(&path).sessions.len(), 3);
        writing.write().unwrap();
        store.finish().unwrap();
        assert_eq!(store.writes(), 2);
        // 폴더가 사라진 자리에 파일이 있으면 쓰지 못한다
        fs::remove_dir_all(&dir).unwrap();
        fs::write(&dir, "").unwrap();
        assert!(store.save().is_err());
        fs::remove_file(&dir).unwrap();
        store.take_dirty().expect("못 쓴 변경").write().unwrap();
        assert_eq!(Store::open(&path).sessions.len(), 3);
        fs::remove_dir_all(dir).unwrap();
    }

    /// 이슈 303 리뷰: 읽지 못한 대화 기록은 치우지도 덮어쓰지도 않고, 다음에 켜면 그대로 열린다
    #[cfg(unix)]
    #[test]
    fn unreadable_chats_stay_in_place() {
        use std::os::unix::fs::PermissionsExt;
        let dir = temp("unread-chats");
        let path = dir.join("sessions.json");
        let mut first = Store::open(&path);
        first.sessions.push(Session::new("/tmp/가게"));
        first.save().unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();
        if fs::read(&path).is_ok() {
            return; // 관리자 계정으로 돌면 권한이 막지 못한다
        }
        let store = Store::open(&path);
        assert!(store.broken && store.sessions.is_empty());
        assert!(store.notice.contains("다시 켜"), "{}", store.notice);
        assert!(store.save().is_err());
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1, "옮기지 않는다");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        let again = Store::open(&path);
        assert_eq!(again.sessions.len(), 1);
        again.save().unwrap();
        fs::remove_dir_all(dir).unwrap();
    }

    /// 이슈 303 리뷰: 깨진 파일을 옆에 보관하지 못하면 하나뿐인 원본을 덮어쓰지 않는다
    #[cfg(unix)]
    #[test]
    fn broken_file_that_cannot_be_kept_is_not_overwritten() {
        use std::os::unix::fs::PermissionsExt;
        let dir = temp("keep-fails");
        let path = dir.join("sessions.json");
        fs::write(&path, "{깨짐").unwrap();
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o500)).unwrap();
        let store = Store::open(&path);
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).unwrap();
        if !path.exists() {
            return; // 관리자 계정
        }
        assert!(store.notice.contains("보관하지 못해"), "{}", store.notice);
        assert!(store.save().is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "{깨짐");
        fs::remove_dir_all(dir).unwrap();
    }

    /// 이슈 303: 죽은 프로세스가 남긴 임시 파일만 치운다
    #[test]
    fn leftover_temps_are_swept() {
        let dir = temp("sweep");
        let id = "0123456789abcdef0123456789abcdef";
        let dead = dir.join(format!("sessions.tmp-4294967-{id}"));
        let live = dir.join(format!("ui.tmp-{}-{id}", std::process::id()));
        let other = dir.join("내 글.tmp-4294967-메모");
        for p in [&dead, &live, &other] {
            fs::write(p, "x").unwrap();
        }
        assert_eq!(sweep_temps(&dir), 1);
        assert!(!dead.exists() && live.exists() && other.exists());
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

    /// 대화는 처음 정한 실제 폴더를 기억하고, 다른 곳을 가리키게 되면 알아본다(이슈 502)
    #[cfg(unix)]
    #[test]
    fn place_remembers_the_first_real_folder() {
        use std::os::unix::fs::symlink;
        let base = std::env::temp_dir().canonicalize().unwrap();
        let base = base.join(format!("calcifer-place-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let (a, b, link) = (base.join("a"), base.join("b"), base.join("고른 것"));
        fs::create_dir_all(&a).unwrap();
        fs::create_dir_all(&b).unwrap();
        symlink(&a, &link).unwrap();
        let mut s = Session::new(link.to_str().unwrap());
        // 예전 기록에는 없다: 지금 가리키는 곳을 쓴다
        assert_eq!(s.place().unwrap(), a);
        s.pin();
        assert_eq!(s.place().unwrap(), a);
        // 기록을 저장했다 읽어도 남고, 고른 경로는 그대로다
        let mut s: Session = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(s.folder, link.to_str().unwrap());
        // 고른 링크가 다른 폴더로 바뀌면 멈춘다. 다시 적어도 처음 것이 남는다
        fs::remove_file(&link).unwrap();
        symlink(&b, &link).unwrap();
        s.pin();
        assert_eq!(s.place().unwrap_err(), spot::moved());
        // 지웠다 다시 만든 폴더는 같은 자리라 그대로 쓴다
        fs::remove_file(&link).unwrap();
        symlink(&a, &link).unwrap();
        fs::remove_dir(&a).unwrap();
        assert_ne!(
            s.place().unwrap_err(),
            spot::moved(),
            "없어진 것은 따로 알린다"
        );
        fs::create_dir(&a).unwrap();
        assert_eq!(s.place().unwrap(), a);
        fs::remove_dir_all(&base).unwrap();
    }
}
