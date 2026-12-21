//! Claude 데스크톱 앱(Code 탭)에서 쓰던 Claude Code 세션을 왼쪽 목록에 복사본으로 보인다(이슈 407).
//!
//! - 세션 정보: `<앱 자료>/Claude/claude-code-sessions/<계정>/<조직>/local_<id>.json`
//!   (cwd·cliSessionId·title·isArchived·lastActivityAt). 지운 세션은 `deleted_<id>` 라 읽지 않는다.
//! - 본문: `~/.claude/projects/<폴더 이름>/<cliSessionId>.jsonl`(쓰던 도구의 대화 가져오기와 같은 곳, [`crate::imports`]).
//! - 두 파일 꼴은 공개 약속이 아니다. 꼴이 다르면 그 세션을 조용히 건너뛴다. 데스크톱 앱 파일은 읽기만 한다.
//! - 이어 쓰기는 복사본으로 한다(2026-12-21 사용자 결정): 같은 세션에 두 앱이 동시에 쓰면 기록이 엉키므로
//!   Calcifer 는 글을 복사한 자기 대화로 이어 간다. 손대지 않은 복사본만 데스크톱 앱을 따라간다
//!   (새 글이 생기면 다시 읽고, 보관·지우면 목록에서 뺀다). 한 번이라도 보낸 복사본은 사용자 대화로 남는다.

use crate::imports::{self, Tool};
use crate::store::Message;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

/// 목록에 올릴 최대 세션 수(최근 것부터)
const MAX_SESSIONS: usize = 50;
/// 세션 정보 파일 크기 한도(설정 꼴이 커도 몇백 KB)
const MAX_INFO: u64 = 4 << 20;
/// 대화 기록의 `extra` 칸 이름
pub const MARK: &str = "desktop";

/// 데스크톱 앱 세션 하나
#[derive(Clone, Debug, PartialEq)]
pub struct DesktopSession {
    /// Claude Code 세션 id(본문 파일 이름)
    pub id: String,
    pub cwd: String,
    pub title: String,
    /// 마지막 활동(밀리초)
    pub last: u64,
    pub path: PathBuf,
}

/// 복사본에 남기는 표시: 어느 세션을, 언제 활동까지, 몇 개 글로, 어떤 제목으로 복사했는지
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub id: String,
    pub at: u64,
    pub n: usize,
    pub title: String,
}

impl Mark {
    pub fn to_value(&self) -> Value {
        serde_json::json!({ "id": self.id, "at": self.at, "n": self.n, "t": self.title })
    }
    pub fn from_value(v: &Value) -> Option<Mark> {
        Some(Mark {
            id: v.get("id")?.as_str()?.to_string(),
            at: v.get("at")?.as_u64()?,
            n: v.get("n")?.as_u64()? as usize,
            title: v.get("t").and_then(Value::as_str).unwrap_or("").to_string(),
        })
    }
}

/// 세션 정보 폴더(운영체제마다 앱 자료 폴더 아래)
pub fn info_root(home: &Path) -> PathBuf {
    if cfg!(target_os = "macos") {
        home.join("Library/Application Support/Claude/claude-code-sessions")
    } else if cfg!(windows) {
        std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join("AppData/Roaming"))
            .join("Claude/claude-code-sessions")
    } else {
        home.join(".config/Claude/claude-code-sessions")
    }
}

/// 세션 id 는 영숫자와 '-' 만(본문 파일 경로에 들어가므로)
fn id_ok(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

fn read_info(path: &Path, home: &Path) -> Option<DesktopSession> {
    let meta = fs::symlink_metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_INFO {
        return None;
    }
    let v: Value = serde_json::from_str(&fs::read_to_string(path).ok()?).ok()?;
    if v.get("isArchived").and_then(Value::as_bool) != Some(false) {
        return None; // 보관했거나 꼴이 다름
    }
    let id = v.get("cliSessionId")?.as_str()?;
    let cwd = v.get("cwd")?.as_str()?;
    if !id_ok(id) || !Path::new(cwd).is_absolute() {
        return None;
    }
    let body = home
        .join(".claude/projects")
        .join(imports::claude_dir_name(Path::new(cwd)))
        .join(format!("{id}.jsonl"));
    if !imports::readable(&body) {
        return None;
    }
    let title: String = v
        .get("title")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .chars()
        .take(80)
        .collect();
    Some(DesktopSession {
        id: id.to_string(),
        cwd: cwd.to_string(),
        title,
        last: v.get("lastActivityAt").and_then(Value::as_u64).unwrap_or(0),
        path: body,
    })
}

/// 보관·지우지 않은 데스크톱 앱 세션(최근 것이 앞, 최대 [`MAX_SESSIONS`]개). 폴더가 없으면 빈 목록
pub fn sessions(root: &Path, home: &Path) -> Vec<DesktopSession> {
    let mut out = vec![];
    let dirs = |p: &Path| -> Vec<PathBuf> {
        fs::read_dir(p)
            .map(|rd| {
                rd.flatten()
                    .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
                    .map(|e| e.path())
                    .collect()
            })
            .unwrap_or_default()
    };
    for account in dirs(root) {
        for org in dirs(&account) {
            let Ok(rd) = fs::read_dir(&org) else { continue };
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                if name.starts_with("local_")
                    && name.ends_with(".json")
                    && let Some(s) = read_info(&e.path(), home)
                {
                    out.push(s);
                }
            }
        }
    }
    out.sort_by_key(|s| std::cmp::Reverse(s.last));
    // 같은 세션이 두 조직 폴더에 있으면 최근 것 하나만
    let mut seen = std::collections::HashSet::new();
    out.retain(|s| seen.insert(s.id.clone()));
    out.truncate(MAX_SESSIONS);
    out
}

/// 복사본 대화 하나의 지금 상태(엔진이 대화 기록에서 모은 것)
#[derive(Clone, Debug)]
pub struct Copy {
    pub chat: String,
    pub mark: Mark,
    /// 복사한 뒤 Calcifer 에서 보냈거나 글이 바뀌었는지(그러면 사용자 대화로 남긴다)
    pub touched: bool,
}

/// 맞출 일
#[derive(Debug, Default, PartialEq)]
pub struct Plan {
    /// 새로 복사할 세션
    pub add: Vec<DesktopSession>,
    /// 손대지 않은 복사본을 새 글로 다시 읽을 것(대화 id, 세션)
    pub refresh: Vec<(String, DesktopSession)>,
    /// 목록에서 뺄 손대지 않은 복사본(보관·지운 세션, 또는 꺼짐)
    pub remove: Vec<String>,
}

/// 세션 목록과 지금 복사본으로 할 일을 정한다. `on` 이 거짓이면 손대지 않은 복사본을 모두 뺀다
pub fn plan(on: bool, sessions: &[DesktopSession], copies: &[Copy]) -> Plan {
    let mut p = Plan::default();
    for c in copies {
        let live = sessions.iter().find(|s| s.id == c.mark.id);
        if c.touched {
            continue;
        }
        match live {
            Some(s) if on => {
                if s.last > c.mark.at {
                    p.refresh.push((c.chat.clone(), s.clone()));
                }
            }
            _ => p.remove.push(c.chat.clone()),
        }
    }
    if on {
        p.add = sessions
            .iter()
            .filter(|s| !copies.iter().any(|c| c.mark.id == s.id))
            .cloned()
            .collect();
    }
    p
}

/// 복사할 글. 첫 요청이 없으면(빈 세션) 빈 목록
pub fn messages(s: &DesktopSession) -> Vec<Message> {
    imports::read_messages(Tool::Claude, &s.path)
}

/// 목록에 보일 제목: 데스크톱 앱 제목, 없으면 첫 요청 첫 줄
pub fn title(s: &DesktopSession, messages: &[Message]) -> String {
    if !s.title.is_empty() {
        return s.title.clone();
    }
    messages
        .iter()
        .find(|m| m.title != crate::run::ANSWER)
        .and_then(|m| m.body.lines().next())
        .unwrap_or("")
        .chars()
        .take(60)
        .collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn scratch(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "calcifer-desktop-sessions-{}-{tag}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    /// 흉내 홈: 세션 정보 폴더와 본문 파일
    pub(crate) fn fake(home: &Path, file: &str, id: &str, cwd: &Path, archived: bool, last: u64) {
        let org = info_root(home).join("acct").join("org");
        fs::create_dir_all(&org).unwrap();
        fs::write(
            org.join(file),
            serde_json::json!({
                "sessionId": format!("local_{id}"), "cliSessionId": id, "cwd": cwd,
                "title": format!("제목 {id}"), "isArchived": archived, "lastActivityAt": last,
                "enabledMcpTools": {"x": true}
            })
            .to_string(),
        )
        .unwrap();
        let dir = home
            .join(".claude/projects")
            .join(imports::claude_dir_name(cwd));
        fs::create_dir_all(&dir).unwrap();
        let cwd = cwd.display().to_string();
        let lines = [
            serde_json::json!({"type":"user","cwd":cwd,"message":{"role":"user","content":"메뉴판 정리해 줘"}}),
            serde_json::json!({"type":"assistant","cwd":cwd,"message":{"role":"assistant","content":[{"type":"text","text":"정리했어요."}]}}),
        ];
        fs::write(
            dir.join(format!("{id}.jsonl")),
            lines.map(|l| l.to_string()).join("\n"),
        )
        .unwrap();
    }

    fn mtimes(root: &Path) -> Vec<(PathBuf, std::time::SystemTime)> {
        let mut out = vec![];
        let mut stack = vec![root.to_path_buf()];
        while let Some(d) = stack.pop() {
            for e in fs::read_dir(&d).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    stack.push(p);
                } else {
                    out.push((p.clone(), fs::metadata(&p).unwrap().modified().unwrap()));
                }
            }
        }
        out.sort();
        out
    }

    #[test]
    fn 보관_지운_꼴이_다른_세션은_빼고_최근_것부터() {
        let home = scratch("list");
        let cwd = home.join("카페");
        fs::create_dir_all(&cwd).unwrap();
        fake(&home, "local_a.json", "aaaa-1", &cwd, false, 100);
        fake(&home, "local_b.json", "bbbb-2", &cwd, false, 300);
        fake(&home, "local_c.json", "cccc-3", &cwd, true, 200); // 보관
        fake(&home, "deleted_d.json", "dddd-4", &cwd, false, 400); // 지움
        fake(&home, "local_e.json", "../../x", &cwd, false, 500); // 이상한 id
        let org = info_root(&home).join("acct/org");
        fs::write(org.join("local_f.json"), "꼴이 다름").unwrap();
        let before = mtimes(&home);
        let got = sessions(&info_root(&home), &home);
        assert_eq!(
            got.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(),
            ["bbbb-2", "aaaa-1"]
        );
        assert_eq!(got[0].title, "제목 bbbb-2");
        assert_eq!(messages(&got[0]).len(), 2);
        assert_eq!(before, mtimes(&home), "데스크톱 앱 파일을 바꾸지 않음");
        assert!(sessions(&home.join("없음"), &home).is_empty());
    }

    fn ses(id: &str, last: u64) -> DesktopSession {
        DesktopSession {
            id: id.into(),
            cwd: "/c".into(),
            title: id.into(),
            last,
            path: PathBuf::new(),
        }
    }

    fn copy(chat: &str, id: &str, at: u64, touched: bool) -> Copy {
        Copy {
            chat: chat.into(),
            mark: Mark {
                id: id.into(),
                at,
                n: 2,
                title: String::new(),
            },
            touched,
        }
    }

    #[test]
    fn 할_일_정하기() {
        let live = [ses("a", 10), ses("b", 20), ses("c", 30)];
        let copies = [
            copy("ca", "a", 10, false), // 그대로
            copy("cb", "b", 15, false), // 새 글 → 다시 읽기
            copy("cx", "x", 5, false),  // 보관·지움 → 빼기
            copy("cy", "y", 5, true),   // 보냈던 복사본 → 남김
        ];
        let p = plan(true, &live, &copies);
        assert_eq!(p.add, vec![ses("c", 30)]);
        assert_eq!(p.refresh, vec![("cb".to_string(), ses("b", 20))]);
        assert_eq!(p.remove, vec!["cx".to_string()]);
        // 끄면 손대지 않은 복사본은 모두 빼고, 보낸 것은 남긴다
        let off = plan(false, &live, &copies);
        assert!(off.add.is_empty() && off.refresh.is_empty());
        assert_eq!(off.remove, vec!["ca", "cb", "cx"]);
    }

    #[test]
    fn 표시는_읽고_쓴_그대로() {
        let m = Mark {
            id: "a-1".into(),
            at: 9,
            n: 3,
            title: "메뉴".into(),
        };
        assert_eq!(Mark::from_value(&m.to_value()), Some(m));
        assert_eq!(Mark::from_value(&serde_json::json!({"id": 1})), None);
    }
}
