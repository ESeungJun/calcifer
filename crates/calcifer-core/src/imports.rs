//! 쓰던 도구의 대화 가져오기(이슈 160). 이 컴퓨터의 Claude Code·Codex 기록에서 같은 폴더의 대화를 찾아
//! 글만 Calcifer 대화로 옮긴다. 도구 실행 기록·생각·시스템 안내문은 가져오지 않는다.
//!
//! - Claude Code: `~/.claude/projects/<폴더 경로의 영숫자 밖 글자를 '-' 로>/<id>.jsonl`
//! - Codex: `~/.codex/sessions/<연>/<월>/<일>/rollout-*.jsonl` (첫 줄 `session_meta` 의 `cwd`)

use crate::store::Message;
use serde::Serialize;
use serde_json::Value;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

/// 가져온 말 하나의 최대 글자 수, 대화 하나의 최대 말 수
const MAX_TEXT: usize = 20_000;
const MAX_MESSAGES: usize = 400;
/// 이보다 큰 기록 파일은 읽지 않는다(목록이 느려지지 않게)
const MAX_FILE: u64 = 64 * 1024 * 1024;
/// Codex 기록은 날짜 폴더가 많아 최근 것부터 이만큼만 본다
const MAX_CODEX_FILES: usize = 400;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
pub enum Tool {
    #[serde(rename = "Claude Code")]
    Claude,
    Codex,
}

impl Tool {
    pub fn name(self) -> &'static str {
        match self {
            Tool::Claude => "Claude Code",
            Tool::Codex => "Codex",
        }
    }
}

/// 찾은 대화 하나(목록에 보일 것)
#[derive(Clone, Debug, Serialize)]
pub struct Found {
    /// 기록 파일 이름(확장자 없이). 가져올 때 이것으로 다시 찾는다
    pub key: String,
    pub tool: Tool,
    pub title: String,
    /// 마지막으로 바뀐 때(유닉스 초)
    pub when: u64,
    /// 내 요청 수
    pub asks: usize,
    #[serde(skip)]
    pub path: PathBuf,
}

/// Claude Code 가 폴더 경로로 기록 폴더 이름을 만드는 방식(영숫자 밖은 '-')
pub(crate) fn claude_dir_name(folder: &Path) -> String {
    folder
        .display()
        .to_string()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect()
}

/// 앞뒤 공백을 걷고 너무 긴 글은 자른다
fn clip(s: &str) -> String {
    let t = s.trim();
    if t.chars().count() <= MAX_TEXT {
        return t.to_string();
    }
    let mut out: String = t.chars().take(MAX_TEXT).collect();
    out.push_str(crate::tr!("\n\n(길어서 여기까지만 가져왔어요)"));
    out
}

/// 사람이 쓴 요청이 아닌 것(명령 안내·시스템 알림·폴더 지침 등)
fn is_noise(text: &str) -> bool {
    let t = text.trim_start();
    t.is_empty()
        || t.starts_with('<')
        || t.starts_with("# AGENTS.md")
        || t.starts_with("Caveat:")
        || t.contains("<system-reminder>")
}

/// content(글자 또는 조각 목록)에서 사람이 읽는 글만 모은다. `kinds` 는 받는 조각 종류
fn text_of(content: &Value, kinds: &[&str]) -> String {
    match content {
        Value::String(s) => s.clone(),
        Value::Array(parts) => parts
            .iter()
            .filter(|p| {
                p.get("type")
                    .and_then(Value::as_str)
                    .is_some_and(|t| kinds.contains(&t))
            })
            .filter_map(|p| p.get("text").and_then(Value::as_str))
            .collect::<Vec<_>>()
            .join("\n\n"),
        _ => String::new(),
    }
}

/// 한 줄에서 (내 요청인지, 글)을 읽는다. 대화 글이 아니면 None
fn line_of(tool: Tool, d: &Value) -> Option<(bool, String)> {
    match tool {
        Tool::Claude => {
            let kind = d.get("type")?.as_str()?;
            if d.get("isSidechain").and_then(Value::as_bool) == Some(true)
                || d.get("isMeta").and_then(Value::as_bool) == Some(true)
            {
                return None;
            }
            let content = d.get("message")?.get("content")?;
            match kind {
                "user" => Some((true, text_of(content, &["text"]))),
                "assistant" => Some((false, text_of(content, &["text"]))),
                _ => None,
            }
        }
        Tool::Codex => {
            if d.get("type")?.as_str()? != "response_item" {
                return None;
            }
            let p = d.get("payload")?;
            if p.get("type")?.as_str()? != "message" {
                return None;
            }
            let content = p.get("content")?;
            match p.get("role")?.as_str()? {
                "user" => Some((true, text_of(content, &["input_text"]))),
                "assistant" => Some((false, text_of(content, &["output_text"]))),
                _ => None,
            }
        }
    }
}

/// 기록 파일에서 대화를 읽는다: 내 요청 하나 뒤에 답 하나(이어진 답 글은 합친다)
pub fn read_messages(tool: Tool, path: &Path) -> Vec<Message> {
    let Ok(f) = fs::File::open(path) else {
        return vec![];
    };
    let mut out: Vec<Message> = vec![];
    let mine_title = crate::tr!(
        "{mine}   ·   {tool}에서 가져옴",
        mine = crate::run::MINE,
        tool = tool.name()
    );
    for line in BufReader::new(f).lines().map_while(Result::ok) {
        let Ok(d) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let Some((mine, text)) = line_of(tool, &d) else {
            continue;
        };
        if mine {
            if is_noise(&text) {
                continue;
            }
            out.push(Message::new(mine_title.clone(), clip(&text)));
        } else {
            if text.trim().is_empty() {
                continue;
            }
            match out.last_mut() {
                // 앞이 답이면 이어 붙인다(도구를 쓰는 사이사이 나온 글)
                Some(m) if m.title == crate::run::ANSWER => {
                    m.body = clip(&format!("{}\n\n{}", m.body, text.trim()));
                }
                // 첫 요청보다 먼저 나온 답은 버린다
                None => continue,
                Some(_) => out.push(Message::new(crate::run::ANSWER, clip(&text))),
            }
        }
        if out.len() >= MAX_MESSAGES {
            break;
        }
    }
    out
}

/// 그 기록이 이 폴더에서 쓴 것인지(첫 `cwd` 로 본다)
fn cwd_of(tool: Tool, path: &Path) -> Option<String> {
    let f = fs::File::open(path).ok()?;
    for line in BufReader::new(f).lines().map_while(Result::ok).take(50) {
        let Ok(d) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let cwd = match tool {
            Tool::Claude => d.get("cwd"),
            Tool::Codex => d.get("payload").and_then(|p| p.get("cwd")),
        };
        if let Some(c) = cwd.and_then(Value::as_str) {
            return Some(c.to_string());
        }
    }
    None
}

fn modified(path: &Path) -> u64 {
    fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// 읽을 만한 기록 파일인지(링크가 아니고 너무 크지 않은 .jsonl)
pub(crate) fn readable(path: &Path) -> bool {
    path.extension().is_some_and(|e| e == "jsonl")
        && fs::symlink_metadata(path).is_ok_and(|m| m.is_file() && m.len() <= MAX_FILE)
}

fn found(tool: Tool, path: PathBuf, folder: &str) -> Option<Found> {
    if cwd_of(tool, &path).as_deref() != Some(folder) {
        return None;
    }
    let messages = read_messages(tool, &path);
    let first = messages.iter().find(|m| m.title != crate::run::ANSWER)?;
    let title: String = first
        .body
        .lines()
        .next()
        .unwrap_or("")
        .chars()
        .take(60)
        .collect();
    Some(Found {
        key: path.file_stem()?.to_string_lossy().to_string(),
        tool,
        title,
        when: modified(&path),
        asks: messages
            .iter()
            .filter(|m| m.title != crate::run::ANSWER)
            .count(),
        path,
    })
}

/// 이 폴더에서 쓰던 Claude Code·Codex 대화(최근 것이 앞). `home` 은 사용자 홈
pub fn list(home: &Path, folder: &Path) -> Vec<Found> {
    let key = folder.display().to_string();
    let mut out = vec![];
    let dir = home.join(".claude/projects").join(claude_dir_name(folder));
    if let Ok(rd) = fs::read_dir(&dir) {
        for e in rd.flatten() {
            let p = e.path();
            if readable(&p)
                && let Some(f) = found(Tool::Claude, p, &key)
            {
                out.push(f);
            }
        }
    }
    let mut codex: Vec<PathBuf> = vec![];
    let mut stack = vec![home.join(".codex/sessions")];
    while let Some(d) = stack.pop() {
        let Ok(rd) = fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let Ok(t) = e.file_type() else { continue };
            if t.is_dir() {
                stack.push(e.path());
            } else if t.is_file() && readable(&e.path()) {
                codex.push(e.path());
            }
        }
    }
    // 파일 이름에 시각이 들어 있어 이름 역순이 최근 순이다
    codex.sort();
    for p in codex.into_iter().rev().take(MAX_CODEX_FILES) {
        if let Some(f) = found(Tool::Codex, p, &key) {
            out.push(f);
        }
    }
    out.sort_by_key(|f| std::cmp::Reverse(f.when));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("calcifer-imp-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn finds_claude_and_codex_chats_for_this_folder_only() {
        let home = tmp("home");
        let folder = PathBuf::from("/Users/me/가게 홈");
        let other = "/Users/me/다른";
        // Claude Code
        let cdir = home.join(".claude/projects").join(claude_dir_name(&folder));
        fs::create_dir_all(&cdir).unwrap();
        let lines = [
            serde_json::json!({"type":"user","cwd":folder,"message":{"role":"user","content":"<command-name>/clear</command-name>"}}),
            serde_json::json!({"type":"user","cwd":folder,"message":{"role":"user","content":"메뉴판 가격을 정리해 줘"}}),
            serde_json::json!({"type":"assistant","message":{"content":[{"type":"thinking","thinking":"..."},{"type":"text","text":"가격표를 볼게요."}]}}),
            serde_json::json!({"type":"assistant","message":{"content":[{"type":"tool_use","name":"Read"}]}}),
            serde_json::json!({"type":"user","message":{"content":[{"type":"tool_result","content":"파일 내용"}]}}),
            serde_json::json!({"type":"assistant","message":{"content":[{"type":"text","text":"정리했어요."}]}}),
            serde_json::json!({"type":"user","isSidechain":true,"message":{"content":"도우미 요청"}}),
        ];
        let body: Vec<String> = lines.iter().map(|l| l.to_string()).collect();
        fs::write(cdir.join("s1.jsonl"), body.join("\n")).unwrap();
        // Codex: 이 폴더 하나, 다른 폴더 하나
        let xdir = home.join(".codex/sessions/2026/12/16");
        fs::create_dir_all(&xdir).unwrap();
        let codex = |cwd: &str, ask: &str| {
            [
                serde_json::json!({"type":"session_meta","payload":{"cwd":cwd}}),
                serde_json::json!({"type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"<environment_context>...</environment_context>"}]}}),
                serde_json::json!({"type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":ask}]}}),
                serde_json::json!({"type":"response_item","payload":{"type":"message","role":"assistant","content":[{"type":"output_text","text":"했어요."}]}}),
            ]
            .iter()
            .map(|l| l.to_string())
            .collect::<Vec<_>>()
            .join("\n")
        };
        fs::write(
            xdir.join("rollout-a.jsonl"),
            codex(&folder.display().to_string(), "소개 글 고쳐 줘"),
        )
        .unwrap();
        fs::write(xdir.join("rollout-b.jsonl"), codex(other, "다른 일")).unwrap();

        let got = list(&home, &folder);
        assert_eq!(got.len(), 2, "이 폴더 것만");
        let c = got.iter().find(|f| f.tool == Tool::Claude).unwrap();
        assert_eq!((c.title.as_str(), c.asks), ("메뉴판 가격을 정리해 줘", 1));
        let m = read_messages(Tool::Claude, &c.path);
        assert_eq!(m.len(), 2);
        assert!(m[0].title.contains("Claude Code에서 가져옴"));
        assert_eq!(m[1].body, "가격표를 볼게요.\n\n정리했어요.");
        let x = got.iter().find(|f| f.tool == Tool::Codex).unwrap();
        assert_eq!(x.title, "소개 글 고쳐 줘");
        assert_eq!(read_messages(Tool::Codex, &x.path)[1].body, "했어요.");
        let _ = fs::remove_dir_all(&home);
    }
}
