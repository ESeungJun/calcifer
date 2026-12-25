//! 함께 쓰는 작업 공간(이슈 248). 서버 없이, 사용자가 이미 함께 쓰는 폴더(iCloud Drive·Dropbox·Google Drive·NAS 등)
//! 안의 `.calcifer-team/` 으로 나눈다.
//!
//! - `members/<내 id>.json`: 이 폴더에서 한 내 대화 목록과 요청·답(기록 남기지 않는 대화는 빼고, 개수·길이 상한).
//!   같은 폴더를 쓰는 사람의 Calcifer 가 읽어 읽기 전용으로 보여 준다. 나누기를 끊으면 내 파일을 지워 상대에게 보이지 않는다.
//! - `lock.json`: 누가 이 폴더를 바꾸는 중인지. 바꾸는 단계는 다른 사람의 잠금이 풀릴 때까지 기다려 서로 덮어쓰지 않는다.
//!   앱이 꺼져도 남지 않게 시간이 지나면(`LOCK_TTL`) 풀린 것으로 본다.
//!
//! 이 폴더는 되돌리기 사본·비교에서 뺀다(`snapshot::SKIP_DIRS`): 되돌릴 때 다른 사람의 파일을 옛것으로 덮지 않게.

use crate::spot::{Root, Spot};
use crate::store::Session;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const DIR: &str = ".calcifer-team";
/// 내보내는 대화 수·대화당 말 수·말 하나 길이
const SESSIONS_MAX: usize = 50;
const MESSAGES_MAX: usize = 40;
const BODY_MAX: usize = 4000;
/// 읽는 팀원 파일 크기 상한(5MB)과 팀원 수 상한
const FILE_MAX: u64 = 5 * 1024 * 1024;
const MEMBERS_MAX: usize = 20;
/// 잠금이 저절로 풀리는 시간(앱이 꺼져 풀지 못한 잠금이 남지 않게, 3시간)
pub const LOCK_TTL: i64 = 3 * 60 * 60;
pub const NAME_MAX: usize = 40;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Said {
    /// "mine" | "answer" | 그 밖의 보기 종류
    pub kind: String,
    pub title: String,
    pub body: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Shared {
    pub id: String,
    pub title: String,
    pub updated: i64,
    pub messages: Vec<Said>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Member {
    pub id: String,
    pub name: String,
    pub updated: i64,
    pub sessions: Vec<Shared>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Lock {
    pub member: String,
    pub name: String,
    pub until: i64,
    /// 잠금을 잡은 요청(같은 컴퓨터의 다른 대화가 끝나며 남의 잠금을 풀지 않게)
    #[serde(default)]
    pub run: String,
}

fn dir(folder: &Path) -> PathBuf {
    folder.join(DIR)
}

fn members_dir(folder: &Path) -> PathBuf {
    dir(folder).join("members")
}

/// 링크가 아닌가(없으면 참). 함께 쓰는 사람이나 AI 가 `.calcifer-team` 을 다른 곳으로 잇는 링크로 바꿔도 따라가 쓰지 않게
fn no_link(p: &Path) -> bool {
    !std::fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_symlink())
}

fn dirs_ok(folder: &Path) -> bool {
    no_link(&dir(folder)) && no_link(&members_dir(folder))
}

/// `.calcifer-team` 아래 자리. `folder` 는 대화가 정한 실제 경로고, 다른 곳을 가리키게 됐으면 열지 않는다(이슈 502)
fn spot(folder: &Path, path: &Path) -> std::io::Result<Spot> {
    Spot::new(&Root::open(folder)?, path)
}

/// 팀원 id 꼴(16진수 12자). 파일 이름이 되므로 이 꼴만 받는다
pub fn id_ok(id: &str) -> bool {
    id.len() == 12
        && id
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

/// 이 컴퓨터의 팀원 id 를 새로 만든다
pub fn new_id() -> String {
    uuid::Uuid::new_v4().simple().to_string()[..12].to_string()
}

/// 보이지 않는 서식 문자(폭 없는 글자·방향 바꾸기). 똑같아 보이는 이름으로 남인 척하지 못하게 뺀다
fn invisible(c: char) -> bool {
    matches!(c, '\u{00AD}' | '\u{180E}' | '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{2069}' | '\u{FEFF}')
}

/// 이름 다듬기: 줄바꿈 같은 제어 문자와 보이지 않는 서식 문자를 빼고 앞뒤 공백을 지운 뒤 40자까지
pub fn clean_name(name: &str) -> String {
    name.chars()
        .filter(|c| !c.is_control() && !invisible(*c))
        .collect::<String>()
        .trim()
        .chars()
        .take(NAME_MAX)
        .collect()
}

/// 폴더를 비교할 꼴(진짜 경로)
fn key(folder: &Path) -> String {
    std::fs::canonicalize(folder)
        .unwrap_or_else(|_| folder.to_path_buf())
        .to_string_lossy()
        .to_string()
}

/// 이 폴더를 팀과 함께 쓰는 중인가(누군가 나누기를 켰나)
pub fn is_on(folder: &Path) -> bool {
    members_dir(folder).is_dir()
}

/// 내가 이 폴더에서 나누기를 켰나. 이 컴퓨터 설정(`team_folders`)으로만 정한다:
/// 함께 쓰는 폴더에 내 파일을 남이 다시 만들어도 내 대화가 나눠지지 않게
pub fn joined(prefs: &crate::store::Prefs, folder: &Path) -> bool {
    let k = key(folder);
    prefs
        .data
        .get("team_folders")
        .and_then(|v| v.as_array())
        .is_some_and(|a| a.iter().any(|x| x.as_str() == Some(k.as_str())))
}

/// 이 폴더의 나누기를 켜거나 끈다(이 컴퓨터 설정)
pub fn set_joined(prefs: &mut crate::store::Prefs, folder: &Path, on: bool) {
    let k = key(folder);
    let mut list: Vec<String> = prefs
        .data
        .get("team_folders")
        .and_then(|v| v.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    list.retain(|x| *x != k);
    if on {
        list.push(k);
    }
    prefs.data.insert("team_folders".into(), list.into());
    prefs.save();
}

/// 이 대화가 바로 이 폴더의 대화인가(위·아래 폴더의 대화는 나누지 않는다)
pub fn in_folder(folder: &Path, s: &Session) -> bool {
    key(Path::new(&s.folder)) == key(folder)
}

/// 대화를 나눌 꼴로 줄인다. 기록 남기지 않는 대화는 None
pub fn shared_of(s: &Session) -> Option<Shared> {
    if s.secret() {
        return None;
    }
    let messages: Vec<Said> = s
        .messages
        .iter()
        .filter_map(|m| {
            let v = crate::view::view(m);
            if !KINDS.contains(&v.kind) {
                return None;
            }
            Some(Said {
                kind: v.kind.to_string(),
                title: m.title.chars().take(TITLE_MAX).collect(),
                body: v.body.chars().take(BODY_MAX).collect(),
            })
        })
        .collect();
    let skip = messages.len().saturating_sub(MESSAGES_MAX);
    Some(Shared {
        id: s.id.clone(),
        title: s.title.chars().take(TITLE_MAX).collect(),
        updated: s.updated() as i64,
        messages: messages.into_iter().skip(skip).collect(),
    })
}

const KINDS: &[&str] = &["mine", "answer", "plan", "summary"];
const TITLE_MAX: usize = 120;

/// 이 폴더에서 한 대화 중 나눌 것(최근 순, 50개까지)
pub fn shared_list<'a>(
    folder: &Path,
    sessions: impl IntoIterator<Item = &'a Session>,
) -> Vec<Shared> {
    let mut out: Vec<Shared> = sessions
        .into_iter()
        .filter(|s| in_folder(folder, s))
        .filter_map(shared_of)
        .collect();
    out.sort_by_key(|x| std::cmp::Reverse(x.updated));
    out.truncate(SESSIONS_MAX);
    out
}

/// 내 대화 목록을 내 파일로 쓴다(나누기를 켰을 때만 부른다). 읽는 쪽 상한(`FILE_MAX`)을 넘으면 오래된 대화부터 뺀다.
/// 내용이 그대로면 다시 쓰지 않는다(맞추는 서비스로 매번 올라가지 않게)
pub fn publish(
    folder: &Path,
    me: &str,
    name: &str,
    mut shared: Vec<Shared>,
    now: i64,
) -> Result<(), String> {
    if !id_ok(me) {
        return Err(crate::tr!("팀원 표시가 이상해요. 나누기를 다시 켜 주세요.").into());
    }
    if !dirs_ok(folder) {
        return Err(crate::tr!(
            "함께 쓰는 폴더의 '.calcifer-team' 이 다른 곳으로 이어져 있어 쓰지 않았어요."
        )
        .into());
    }
    let path = members_dir(folder).join(format!("{me}.json"));
    let text = loop {
        let member = Member {
            id: me.to_string(),
            name: clean_name(name),
            // 가장 최근 대화 시각(대화가 없으면 지금): 내용이 같으면 같은 글이 되게
            updated: shared.iter().map(|x| x.updated).max().unwrap_or(now),
            sessions: shared.clone(),
        };
        let text = serde_json::to_string(&member).unwrap_or_default();
        if text.len() as u64 <= FILE_MAX || shared.is_empty() {
            break text;
        }
        shared.pop();
    };
    if std::fs::symlink_metadata(&path).is_ok_and(|m| m.is_file() && m.len() == text.len() as u64)
        && spot(folder, &path).is_ok_and(|p| p.read().is_ok_and(|old| old == text.as_bytes()))
    {
        return Ok(());
    }
    let root =
        Root::open(folder).map_err(|e| crate::tr!("함께 쓰는 폴더에 쓰지 못했어요: {e}", e = e))?;
    let name = format!("{me}.json");
    crate::office::put_file(
        &root,
        &[DIR.into(), "members".into()],
        name.as_ref(),
        text.as_bytes(),
    )
    .map(drop)
    .map_err(|e| crate::tr!("함께 쓰는 폴더에 쓰지 못했어요: {e}", e = e))
}

/// 남이 쓴 대화를 내가 쓰는 것과 같은 상한으로 줄이고, 같은 id 는 하나만 남긴다
fn trim(sessions: Vec<Shared>) -> Vec<Shared> {
    let mut seen = std::collections::HashSet::new();
    sessions
        .into_iter()
        .filter(|s| seen.insert(s.id.clone()))
        .take(SESSIONS_MAX)
        .map(|s| {
            let skip = s.messages.len().saturating_sub(MESSAGES_MAX);
            Shared {
                id: s.id.chars().take(64).collect(),
                title: s.title.chars().take(TITLE_MAX).collect(),
                updated: s.updated,
                messages: s
                    .messages
                    .into_iter()
                    .skip(skip)
                    .filter(|m| KINDS.contains(&m.kind.as_str()))
                    .map(|m| Said {
                        kind: m.kind,
                        title: m.title.chars().take(TITLE_MAX).collect(),
                        body: m.body.chars().take(BODY_MAX).collect(),
                    })
                    .collect(),
            }
        })
        .collect()
}

/// 나 말고 이 폴더를 함께 쓰는 사람들(최근에 쓴 순, 20명까지)
pub fn others(folder: &Path, me: &str) -> Vec<Member> {
    if !dirs_ok(folder) {
        return vec![];
    }
    let Ok(entries) = std::fs::read_dir(members_dir(folder)) else {
        return vec![];
    };
    // 파일 정보만 보고 최근 20개를 고른 뒤 읽는다(파일이 많아도 다 읽지 않게)
    let mut files: Vec<(String, PathBuf, std::time::SystemTime)> = entries
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            let id = name.strip_suffix(".json")?;
            if !id_ok(id) || id == me {
                return None;
            }
            // 링크는 따라가지 않는다(폴더 밖 파일을 팀원 파일처럼 읽지 않게)
            let meta = std::fs::symlink_metadata(e.path()).ok()?;
            if !meta.is_file() || meta.len() > FILE_MAX {
                return None;
            }
            Some((
                id.to_string(),
                e.path(),
                meta.modified().unwrap_or(std::time::UNIX_EPOCH),
            ))
        })
        .collect();
    files.sort_by_key(|x| std::cmp::Reverse(x.2));
    files.truncate(MEMBERS_MAX);
    let mut out: Vec<Member> = files
        .into_iter()
        .filter_map(|(id, path, _)| {
            let m: Member = serde_json::from_slice(&spot(folder, &path).ok()?.read().ok()?).ok()?;
            // 파일 이름과 다른 id 를 적어 남인 척하지 못하게 이름의 id 를 쓴다
            Some(Member {
                id,
                name: clean_name(&m.name),
                updated: m.updated,
                sessions: trim(m.sessions),
            })
        })
        .collect();
    out.sort_by_key(|x| std::cmp::Reverse(x.updated));
    out
}

/// 나누기 끊기: 내 파일과 내 잠금을 지운다. 아무도 남지 않으면 폴더도 지운다
pub fn leave(folder: &Path, me: &str) {
    if !id_ok(me) || !dirs_ok(folder) {
        return;
    }
    let _ =
        spot(folder, &members_dir(folder).join(format!("{me}.json"))).and_then(|p| p.remove_file());
    unlock_mine(folder, me);
    for empty in [members_dir(folder), dir(folder)] {
        let _ = spot(folder, &empty).and_then(|p| p.remove_dir());
    }
}

fn read_lock(folder: &Path) -> Option<Lock> {
    if !dirs_ok(folder) {
        return None;
    }
    let p = dir(folder).join("lock.json");
    let meta = std::fs::symlink_metadata(&p).ok()?;
    if !meta.is_file() || meta.len() > 4096 {
        return None;
    }
    serde_json::from_slice(&spot(folder, &p).ok()?.read().ok()?).ok()
}

/// 잠금이 아직 살아 있나. 지금부터 `LOCK_TTL`(+시계 차이 10분)보다 먼 시각을 적은 잠금은 믿지 않는다
/// (먼 미래를 적은 잠금이나 시계가 크게 앞선 컴퓨터의 잠금이 영영 막지 않게)
fn alive(l: &Lock, now: i64) -> bool {
    l.until > now && l.until <= now.saturating_add(LOCK_TTL + 600)
}

/// 이 폴더를 바꾸는 잠금을 `run` 요청 몫으로 잡는다. 다른 사람이 쥐고 있으면 그 잠금을 돌려준다.
/// `Ok(false)` 는 표시를 남기지 못한 것(폴더가 링크이거나 쓰기 실패): 바꾸기는 하되 알린다.
/// 내 다른 요청이 남긴 잠금은 넘겨받는다(이 컴퓨터에서는 폴더 잠금이 같은 폴더의 동시 변경을 이미 막으므로 남은 것은 꺼진 앱의 것)
pub fn lock(folder: &Path, me: &str, name: &str, run: &str, now: i64) -> Result<bool, Lock> {
    if let Some(l) = read_lock(folder)
        && l.member != me
        && alive(&l, now)
    {
        return Err(Lock {
            name: clean_name(&l.name),
            ..l
        });
    }
    if !dirs_ok(folder) {
        return Ok(false);
    }
    let l = Lock {
        member: me.to_string(),
        name: clean_name(name),
        until: now + LOCK_TTL,
        run: run.to_string(),
    };
    let text = serde_json::to_string(&l).unwrap_or_default();
    Ok(Root::open(folder).is_ok_and(|root| {
        crate::office::put_file(&root, &[DIR.into()], "lock.json".as_ref(), text.as_bytes()).is_ok()
    }))
}

/// 지금 이 폴더를 바꾸는 다른 사람의 이름(없으면 None)
pub fn holder(folder: &Path, me: &str, now: i64) -> Option<String> {
    read_lock(folder)
        .filter(|l| l.member != me && alive(l, now))
        .map(|l| clean_name(&l.name))
}

/// 이 컴퓨터의 팀원 표시(설정 `team_id`, 아직 없으면 None)
pub fn my_id(prefs: &crate::store::Prefs) -> Option<String> {
    prefs
        .data
        .get("team_id")
        .and_then(|v| v.as_str())
        .filter(|v| id_ok(v))
        .map(str::to_string)
}

/// 다른 사람에게 보이는 내 이름(설정 `team_name`)
pub fn my_name(prefs: &crate::store::Prefs) -> String {
    prefs
        .data
        .get("team_name")
        .and_then(|v| v.as_str())
        .map(clean_name)
        .unwrap_or_default()
}

/// 이 컴퓨터의 팀원 표시와 이름. 표시가 없으면 새로 만들어 저장한다(나누기를 켤 때)
pub fn me(prefs: &mut crate::store::Prefs) -> (String, String) {
    let id = match my_id(prefs) {
        Some(id) => id,
        None => {
            let id = new_id();
            prefs.data.insert("team_id".into(), id.clone().into());
            prefs.save();
            id
        }
    };
    (id, my_name(prefs))
}

/// `run` 요청이 잡은 내 잠금이면 푼다
pub fn unlock(folder: &Path, me: &str, run: &str) {
    if read_lock(folder).is_some_and(|l| l.member == me && l.run == run) {
        let _ = spot(folder, &dir(folder).join("lock.json")).and_then(|p| p.remove_file());
    }
}

/// 내 잠금이면 어느 요청 것이든 푼다(나누기 끊기)
fn unlock_mine(folder: &Path, me: &str) {
    if read_lock(folder).is_some_and(|l| l.member == me) {
        let _ = spot(folder, &dir(folder).join("lock.json")).and_then(|p| p.remove_file());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let p = std::env::temp_dir()
            .canonicalize()
            .unwrap()
            .join(format!("calcifer-team-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    fn session(id: &str, title: &str, secret: bool) -> Session {
        let mut s = Session::new("/x");
        s.id = id.into();
        s.title = title.into();
        s.set_secret(secret);
        s.messages.push(crate::store::Message::new(
            crate::run::MINE,
            "메뉴 요약해 줘",
        ));
        s.messages.push(crate::store::Message::new(
            crate::run::ANSWER,
            "라떼 4500원이에요.",
        ));
        s
    }

    #[test]
    fn two_members_see_each_other_and_leave_hides() {
        // 두 사람(두 컴퓨터)이 같은 폴더를 쓴다: 각자 내 파일을 쓰고 상대 것을 읽는다
        let folder = temp("two");
        let (a, b) = ("aaaaaaaaaaaa", "bbbbbbbbbbbb");
        let f = folder.to_string_lossy().to_string();
        let mut s1 = session("s1", "메뉴 정리", false);
        let mut hidden = session("s2", "비밀 대화", true);
        s1.folder = f.clone();
        hidden.folder = f.clone();
        // 위·아래 폴더의 대화는 나누지 않는다(홈 폴더 대화가 함께 쓰는 하위 폴더로 새지 않게)
        let mut above = session("s3", "홈 대화", false);
        above.folder = folder.parent().unwrap().to_string_lossy().to_string();
        let mut below = session("s4", "하위 대화", false);
        below.folder = folder.join("하위").to_string_lossy().to_string();
        let list = shared_list(&folder, [&s1, &hidden, &above, &below]);
        assert_eq!(
            list.iter().map(|x| x.id.as_str()).collect::<Vec<_>>(),
            ["s1"]
        );
        publish(&folder, a, "민지", list, 100).unwrap();
        publish(&folder, b, "준호", vec![], 200).unwrap();
        assert!(is_on(&folder));

        let seen_by_b = others(&folder, b);
        assert_eq!(seen_by_b.len(), 1);
        assert_eq!(seen_by_b[0].name, "민지");
        assert_eq!(
            seen_by_b[0].sessions.len(),
            1,
            "기록 남기지 않는 대화는 나누지 않는다"
        );
        let msgs = &seen_by_b[0].sessions[0].messages;
        assert_eq!(
            msgs.iter().map(|m| m.kind.as_str()).collect::<Vec<_>>(),
            ["mine", "answer"]
        );
        assert_eq!(others(&folder, a)[0].name, "준호");

        // 나누기 끊기: 민지 파일이 지워져 준호에게 보이지 않는다
        leave(&folder, a);
        assert!(others(&folder, b).is_empty());
        // 남은 사람이 있으면 폴더는 그대로
        assert!(is_on(&folder));
        leave(&folder, b);
        assert!(!folder.join(DIR).exists(), "아무도 없으면 폴더도 지운다");
    }

    #[test]
    fn concurrent_change_waits_for_the_other_lock() {
        // 동시 수정 충돌: 다른 사람이 바꾸는 중이면 잠금을 못 잡고 기다린다(덮어쓰지 않음)
        let folder = temp("lock");
        let (a, b) = ("aaaaaaaaaaaa", "bbbbbbbbbbbb");
        assert!(lock(&folder, a, "민지", "r1", 1000).is_ok());
        let held = lock(&folder, b, "준호", "r9", 1001).unwrap_err();
        assert_eq!((held.member.as_str(), held.name.as_str()), (a, "민지"));
        assert_eq!(holder(&folder, b, 1001).as_deref(), Some("민지"));
        assert_eq!(
            holder(&folder, a, 1001),
            None,
            "내 잠금은 남이 바꾸는 중이 아니다"
        );
        // 같은 컴퓨터의 다른 대화가 끝나도 그 요청이 잡은 잠금이 아니면 풀지 않는다
        unlock(&folder, a, "r2");
        assert!(lock(&folder, b, "준호", "r9", 1002).is_err());
        // 남의 잠금은 풀지 못한다
        unlock(&folder, b, "r1");
        assert!(lock(&folder, b, "준호", "r9", 1003).is_err());
        unlock(&folder, a, "r1");
        assert!(lock(&folder, b, "준호", "r9", 1004).is_ok());
        // 꺼진 앱이 남긴 잠금은 시간이 지나면 풀린 것으로 본다
        assert!(lock(&folder, a, "민지", "r3", 1004 + LOCK_TTL + 1).is_ok());
        // 먼 미래를 적은 잠금은 믿지 않는다(영영 막지 못하게)
        std::fs::write(
            folder.join(DIR).join("lock.json"),
            format!(r#"{{"member":"{b}","name":"x","until":{}}}"#, i64::MAX),
        )
        .unwrap();
        assert!(lock(&folder, a, "민지", "r4", 5000).is_ok());
    }

    #[test]
    fn rejects_odd_files_and_names() {
        let folder = temp("odd");
        let d = members_dir(&folder);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("../../escape.json"), "{}").ok();
        std::fs::write(
            d.join("not-an-id.json"),
            r#"{"id":"x","name":"x","updated":1,"sessions":[]}"#,
        )
        .unwrap();
        // 파일 안 id 를 남의 것으로 적어도 파일 이름의 id 를 쓴다, 이름의 제어 문자는 뺀다
        std::fs::write(
            d.join("cccccccccccc.json"),
            r#"{"id":"aaaaaaaaaaaa","name":"가\n짜","updated":5,"sessions":[]}"#,
        )
        .unwrap();
        let got = others(&folder, "aaaaaaaaaaaa");
        assert_eq!(got.len(), 1);
        assert_eq!(
            (got[0].id.as_str(), got[0].name.as_str()),
            ("cccccccccccc", "가짜")
        );
        assert!(!id_ok("../x") && !id_ok("AAAAAAAAAAAA") && id_ok(&new_id()));
        assert!(publish(&folder, "../evil", "x", vec![], 1).is_err());
        // 보이지 않는 글자로 똑같아 보이는 이름을 만들지 못한다
        assert_eq!(clean_name("민\u{200B}지\u{202E}"), "민지");
        // 같은 id 대화를 둘 넣어도 하나만, 긴 글은 줄여서 보인다
        let long = "가".repeat(BODY_MAX + 10);
        std::fs::write(
            d.join("dddddddddddd.json"),
            serde_json::json!({"id":"x","name":"n","updated":9,"sessions":[
                {"id":"t","title":"a","updated":1,"messages":[{"kind":"answer","title":"","body":long},{"kind":"이상한","title":"","body":"x"}]},
                {"id":"t","title":"b","updated":1,"messages":[]}
            ]}).to_string(),
        )
        .unwrap();
        let got = others(&folder, "aaaaaaaaaaaa");
        let dd = got.iter().find(|m| m.id == "dddddddddddd").unwrap();
        assert_eq!(dd.sessions.len(), 1);
        assert_eq!(dd.sessions[0].messages.len(), 1);
        assert_eq!(dd.sessions[0].messages[0].body.chars().count(), BODY_MAX);
    }

    #[cfg(unix)]
    #[test]
    fn team_folder_link_is_not_followed() {
        // '.calcifer-team' 을 다른 곳으로 잇는 링크로 바꿔도 그곳에 쓰거나 읽지 않는다
        let folder = temp("link");
        let elsewhere = temp("link-target");
        std::os::unix::fs::symlink(&elsewhere, folder.join(DIR)).unwrap();
        assert!(publish(&folder, "aaaaaaaaaaaa", "민지", vec![], 1).is_err());
        assert_eq!(
            lock(&folder, "aaaaaaaaaaaa", "민지", "r", 1),
            Ok(false),
            "표시를 남기지 못했다고 알린다"
        );
        assert!(
            std::fs::read_dir(&elsewhere).unwrap().next().is_none(),
            "링크 너머에 아무것도 쓰지 않는다"
        );
    }

    #[test]
    fn joined_is_decided_on_this_computer() {
        // 나누기를 켰는지는 이 컴퓨터 설정으로만: 함께 쓰는 폴더에 내 파일이 있어도 켠 것이 아니다
        let folder = temp("joined");
        let mut prefs = crate::store::Prefs::open(folder.join("prefs.json"));
        let (me, _) = me(&mut prefs);
        publish(&folder, &me, "민지", vec![], 1).unwrap();
        assert!(!joined(&prefs, &folder));
        set_joined(&mut prefs, &folder, true);
        assert!(joined(&prefs, &folder));
        set_joined(&mut prefs, &folder, false);
        assert!(!joined(&prefs, &folder));
    }

    /// 폴더가 다른 곳을 가리키게 되면 거기에 쓰거나 지우지 않는다(이슈 502)
    #[cfg(unix)]
    #[test]
    fn moved_folder_is_not_written() {
        let base = temp("moved");
        let (folder, out) = (base.join("함께"), base.join("밖"));
        for d in [&folder, &out] {
            std::fs::create_dir_all(d).unwrap();
        }
        let me = "0123456789ab";
        assert!(lock(&folder, me, "나", "r", 1000).unwrap());
        publish(&folder, me, "나", vec![], 1000).unwrap();
        // 밖에도 같은 이름의 파일이 있다
        std::fs::create_dir_all(members_dir(&out)).unwrap();
        let theirs = [
            dir(&out).join("lock.json"),
            members_dir(&out).join(format!("{me}.json")),
        ];
        std::fs::copy(dir(&folder).join("lock.json"), &theirs[0]).unwrap();
        std::fs::write(&theirs[1], "밖의 것").unwrap();
        std::fs::rename(&folder, base.join("옮김")).unwrap();
        std::os::unix::fs::symlink(&out, &folder).unwrap();
        assert!(!lock(&folder, me, "나", "r2", 1000).unwrap());
        assert!(publish(&folder, me, "나", vec![], 1000).is_err());
        unlock(&folder, me, "r");
        leave(&folder, me);
        assert!(theirs[0].exists());
        assert_eq!(std::fs::read_to_string(&theirs[1]).unwrap(), "밖의 것");
        let _ = std::fs::remove_dir_all(&base);
    }
}
