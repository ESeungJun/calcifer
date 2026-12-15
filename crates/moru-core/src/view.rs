//! 기록 한 줄 → 화면이 그릴 모양. 사람이 읽을 답과 시스템 기록(작업 내역)을 여기서 나눈다(#99).
//! 마크다운은 여기서 HTML 로 바꿔 넘긴다(설계서 S6: 화면은 받은 HTML 만 넣는다).

use crate::engine::Role;
use crate::markdown;
use crate::run::{self, StageLog};
use crate::store::Message;
use serde::Serialize;
use std::path::Path;

#[derive(Clone, Debug, Serialize)]
pub struct FileRef {
    pub path: String,
    pub name: String,
    pub image: bool,
    pub page: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Change {
    /// "new" | "mod" | "del"
    pub tag: &'static str,
    pub path: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct View {
    /// mine · answer · plan · report · log · summary · note · memory · error · revert
    pub kind: &'static str,
    pub title: String,
    pub body: String,
    /// 마크다운을 바꾼 HTML(answer·plan·report·error)
    pub html: Option<String>,
    /// 말풍선 아래 작은 글(내 요청: 서비스·모델·생각할 시간)
    pub meta: String,
    pub files: Vec<FileRef>,
    pub log: Option<StageLog>,
    /// 변경 요약: 첫 줄과 파일 목록
    pub head: String,
    pub changes: Vec<Change>,
    pub more: String,
    /// 기록 안 자리(다시 보내기·판 바꾸기에 씀, conversation 이 채움)
    pub index: usize,
    /// 내 요청의 판 수(1이면 판 없음)와 지금 보이는 판(0부터)
    pub versions: usize,
    pub at: usize,
    /// AI 가 고르라고 낸 보기(답 끝 `MORU_CHOICES` 목록, #120 P1-3). 화면이 단추로 보인다
    pub choices: Vec<String>,
    /// 변경 계획이 지우겠다고 한 파일(계획 끝 `MORU_DELETE` 목록, 이슈 140). 화면이 따로 확인받는다
    pub deletes: Vec<String>,
    /// 변경 계획이 돌리겠다고 한 명령(계획 끝 `MORU_RUN` 목록, 이슈 150). 화면이 쉬운 설명과 함께 따로 확인받는다
    pub runs: Vec<RunCmd>,
    /// 안전을 위해 카드에서 뺀 명령 수(이어 붙인 명령·지우기·설치·서버 띄우기 등)
    pub runs_dropped: usize,
    /// 보안 검토가 꼽은 고칠 것(보고서 끝 `MORU_FIX` 목록, 이슈 149). 화면이 검토 결과 카드로 보인다
    pub fixes: Vec<String>,
    /// 목록이 길어 카드에 못 실은 고칠 것 수(보고서에서 본다)
    pub fixes_left: usize,
}

/// 답 끝 보기 목록의 표식(engine::CHOICE_GUIDE 가 쓰게 한다)
pub const CHOICE_MARK: &str = "MORU_CHOICES";
const MAX_CHOICES: usize = 6;
const CHOICE_CHARS: usize = 80;

/// 글 끝 표식 줄과 그 뒤 목록 줄을 찾는다(코드 블록 밖의 마지막 표식).
/// 돌려주는 값: (표식 줄 번호, 목록 마지막 줄 번호, 목록 글). 목록 사이 빈 줄은 넘긴다.
fn marked_list(lines: &[&str], mark: &str) -> Option<(usize, usize, Vec<String>)> {
    // 코드 블록 안 줄은 표식으로 보지 않는다(파일·검색 결과를 인용만 해도 표식으로 읽지 않게, memory.rs 와 같은 규칙)
    let mut fenced = vec![false; lines.len()];
    let mut open = false;
    for (i, l) in lines.iter().enumerate() {
        let t = l.trim_start();
        if t.starts_with("```") || t.starts_with("~~~") {
            fenced[i] = true;
            open = !open;
        } else {
            fenced[i] = open;
        }
    }
    let is_mark = |l: &str| {
        l.trim()
            .trim_start_matches(['#', '>', ' '])
            .trim_matches(|c| matches!(c, '`' | '*' | '_' | ':' | ' '))
            == mark
    };
    let at = (0..lines.len())
        .rev()
        .find(|&i| !fenced[i] && is_mark(lines[i]))?;
    let item = |l: &str| -> Option<String> {
        let l = l.trim();
        let t = l
            .strip_prefix("- ")
            .or_else(|| l.strip_prefix("* "))
            .or_else(|| {
                let i = l.find(['.', ')'])?;
                (i > 0 && l[..i].chars().all(|c| c.is_ascii_digit()))
                    .then(|| l[i + 1..].strip_prefix(' '))
                    .flatten()
            })?;
        Some(t.trim().to_string()).filter(|t| !t.is_empty())
    };
    let mut picked = vec![];
    let mut last = at;
    let mut i = at + 1;
    while i < lines.len() && !fenced[i] {
        if !lines[i].trim().is_empty() {
            let Some(t) = item(lines[i]) else { break };
            picked.push(t);
            last = i;
        }
        i += 1;
    }
    Some((at, last, picked))
}

/// 답에서 보기 목록(표식 줄과 바로 뒤 목록 줄)을 떼어 낸다. 표식이 없으면 그대로.
pub fn take_choices(body: &str) -> (String, Vec<String>) {
    let lines: Vec<&str> = body.lines().collect();
    let Some((at, last, picked)) = marked_list(&lines, CHOICE_MARK) else {
        return (body.to_string(), vec![]);
    };
    // 너무 긴 보기는 끊어 보내지 않고 뺀다
    let choices: Vec<String> = picked
        .into_iter()
        .filter(|c| c.chars().count() <= CHOICE_CHARS)
        .take(MAX_CHOICES)
        .collect();
    // 보기가 둘 미만이면 단추 없이 표식 줄만 지운다(낯선 표식 낱말이 답에 남지 않게, 목록은 글로 남김)
    let cut = if choices.len() < 2 { at + 1 } else { last + 1 };
    let rest: Vec<&str> = lines[..at].iter().chain(&lines[cut..]).copied().collect();
    let choices = if choices.len() < 2 { vec![] } else { choices };
    (rest.join("\n").trim_end().to_string(), choices)
}

/// 변경 계획 끝 '지울 파일' 목록의 표식(engine::DELETE_GUIDE 가 쓰게 한다, 이슈 140)
pub const DELETE_MARK: &str = "MORU_DELETE";
const MAX_DELETES: usize = 50;

/// AI 가 적은 경로를 폴더 기준 상대 경로 꼴로 맞춘다(따옴표·`./`·역슬래시)
pub fn clean_path(p: &str) -> String {
    p.trim()
        .trim_matches(|c| matches!(c, '`' | '"' | '\''))
        .trim()
        .replace('\\', "/")
        .trim_start_matches("./")
        .trim_end_matches('/')
        .to_string()
}

/// 폴더 안 상대 경로인지(.. · 절대 경로 · 드라이브 문자 거절)
pub fn safe_rel(p: &str) -> bool {
    let path = Path::new(p);
    !p.is_empty()
        && !p.contains(':')
        && path.components().all(|c| {
            matches!(
                c,
                std::path::Component::Normal(_) | std::path::Component::CurDir
            )
        })
}

/// 경로 비교 키: `//`·`./` 를 정리한다. 맥(APFS 는 NFC/NFD 를 같은 이름으로 봄)에서만 NFC 로 모은다.
/// 대소문자는 구분한다(대소문자를 가리는 볼륨에서 다른 파일을 허락한 것으로 보지 않게, 보안 검토)
pub fn rel_key(p: &str) -> String {
    let cleaned = clean_path(p);
    #[cfg(target_os = "macos")]
    let cleaned: String = {
        use unicode_normalization::UnicodeNormalization;
        cleaned.nfc().collect()
    };
    cleaned
        .split('/')
        .filter(|s| !s.is_empty() && *s != ".")
        .collect::<Vec<_>>()
        .join("/")
}

/// 변경 계획에서 지울 파일 목록을 떼어 낸다. 표식이 없으면 그대로. 폴더 밖을 가리키는 경로는 뺀다.
pub fn take_deletes(body: &str) -> (String, Vec<String>) {
    let lines: Vec<&str> = body.lines().collect();
    let Some((at, last, picked)) = marked_list(&lines, DELETE_MARK) else {
        return (body.to_string(), vec![]);
    };
    let mut files: Vec<String> = vec![];
    for p in picked.iter().map(|p| clean_path(p)) {
        if safe_rel(&p) && !files.contains(&p) && files.len() < MAX_DELETES {
            files.push(p);
        }
    }
    let rest: Vec<&str> = lines[..at]
        .iter()
        .chain(&lines[last + 1..])
        .copied()
        .collect();
    (rest.join("\n").trim_end().to_string(), files)
}

/// 변경 계획 끝 '돌릴 명령' 목록의 표식(engine::RUN_GUIDE 가 쓰게 한다, 이슈 150)
pub const RUN_MARK: &str = "MORU_RUN";
const MAX_RUNS: usize = 8;
const RUN_CHARS: usize = 200;

/// AI 가 돌리겠다고 한 명령 하나와 쉬운 설명
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RunCmd {
    pub cmd: String,
    pub why: String,
}

/// 허락 규칙 `Bash(명령)` 에 그대로 넣을 수 있는 단순한 명령인지.
/// 잇기(`&&` `;` `|`)·바꿔 넣기(`$(` 백틱)·넘기기(`>` `<`)·와일드카드(`*`)·괄호·쉼표가 든 명령은
/// 허락 규칙이 뜻과 다르게 넓어지거나 나뉘므로 받지 않는다(그런 일은 명령을 나눠 적게 한다)
pub fn simple_cmd(c: &str) -> bool {
    !c.is_empty()
        && c.chars().count() <= RUN_CHARS
        // 보이는 글자만: ASCII 출력 문자와 한글 같은 글자·숫자. 방향 바꾸기·폭 없는 글자·제어 문자는 받지 않는다(보안 검토)
        && c.chars().all(|ch| (' '..='~').contains(&ch) || (!ch.is_ascii() && ch.is_alphanumeric()))
        && !c.chars().any(|ch| {
            matches!(
                ch,
                ';' | '|' | '&' | '`' | '$' | '>' | '<' | '*' | '(' | ')' | ',' | '\\' | '"' | '\''
            )
        })
        && safe_shape(c)
}

/// 셸·코드 바로 실행, 지우기·옮기기, 설치·내려받기·인터넷, 끝나지 않는 서버, 폴더 밖 경로가 아닌지(이슈 150, 리뷰).
/// 허락 규칙이 넓어지지 않아도 이런 명령은 카드의 '이 폴더 안에서 확인만' 약속과 맞지 않아 받지 않는다
fn safe_shape(c: &str) -> bool {
    let words: Vec<&str> = c.split_whitespace().collect();
    let Some(first) = words.first() else {
        return false;
    };
    // 절대 경로·홈 경로로 부르는 프로그램, 환경 변수 붙이기(A=b 명령)는 받지 않는다
    if first.starts_with(['/', '~']) || first.contains('=') || first.contains("..") {
        return false;
    }
    let name = first
        .rsplit('/')
        .next()
        .unwrap_or(first)
        .to_ascii_lowercase();
    let sub = words
        .get(1)
        .map(|w| w.to_ascii_lowercase())
        .unwrap_or_default();
    const NEVER: &[&str] = &[
        // 셸·다른 명령 실행
        "sh",
        "bash",
        "zsh",
        "fish",
        "dash",
        "ksh",
        "csh",
        "tcsh",
        "env",
        "xargs",
        "eval",
        "exec",
        "source",
        ".",
        "sudo",
        "su",
        "doas",
        "osascript",
        "open",
        "nohup",
        "timeout",
        "nice",
        "time",
        "watch",
        "command",
        "builtin",
        "powershell",
        "pwsh",
        "cmd",
        // 지우기·옮기기(지울 파일은 MORU_DELETE 로 따로 묻는다)
        "rm",
        "rmdir",
        "mv",
        "unlink",
        "shred",
        "truncate",
        "dd",
        // 인터넷·설치
        "curl",
        "wget",
        "ssh",
        "scp",
        "sftp",
        "rsync",
        "nc",
        "ftp",
        "telnet",
        "brew",
        "apt",
        "apt-get",
        "yum",
        "dnf",
        "port",
        "winget",
        "choco",
        "npx",
        "pnpx",
        "bunx",
        // 끝나지 않는 서버
        "serve",
        "http-server",
        "live-server",
    ];
    if NEVER.contains(&name.as_str()) {
        return false;
    }
    let pkg = matches!(name.as_str(), "npm" | "pnpm" | "yarn" | "bun");
    let pkg_bad = [
        "install",
        "i",
        "add",
        "ci",
        "update",
        "up",
        "upgrade",
        "remove",
        "rm",
        "uninstall",
        "publish",
        "exec",
        "dlx",
        "x",
        "create",
        "init",
        "link",
        "start",
        "dev",
        "serve",
        "watch",
    ];
    if pkg && pkg_bad.contains(&sub.as_str()) {
        return false;
    }
    if pkg && sub == "run" {
        let script = words
            .get(2)
            .map(|w| w.to_ascii_lowercase())
            .unwrap_or_default();
        if ["start", "dev", "serve", "watch", "preview"].contains(&script.as_str()) {
            return false;
        }
    }
    if matches!(name.as_str(), "pip" | "pip3" | "cargo" | "gem" | "go")
        && ["install", "uninstall", "get", "publish"].contains(&sub.as_str())
    {
        return false;
    }
    if name == "git"
        && [
            "push",
            "pull",
            "fetch",
            "clone",
            "reset",
            "checkout",
            "clean",
            "restore",
            "rm",
            "mv",
            "rebase",
            "switch",
            "stash",
            "submodule",
            "remote",
            "config",
        ]
        .contains(&sub.as_str())
    {
        return false;
    }
    words.iter().skip(1).all(|w| {
        let w = w.to_ascii_lowercase();
        // 바로 실행하는 코드·찾아서 실행·지우기
        !matches!(
            w.as_str(),
            "-c" | "-e" | "--eval" | "-exec" | "-execdir" | "-delete" | "-ok" | "--exec" | "pip"
                | "http.server" | "--watch"
        )
            // 폴더 밖 경로
            && !w.starts_with(['/', '~'])
            && !w.contains("..")
    })
}

/// 변경 계획에서 돌릴 명령 목록을 떼어 낸다. 줄 꼴은 "`명령` — 쉬운 설명".
/// 돌려주는 값: (남은 본문, 카드에 실을 명령, 안전을 위해 뺀 명령 수). 뺀 것도 세어 말없이 사라지지 않게 한다(리뷰).
/// 명령을 안전하게 돌릴 수 없는 컴퓨터(`engine::COMMANDS_OK` 가 거짓)면 모두 뺀다
pub fn take_runs(body: &str) -> (String, Vec<RunCmd>, usize) {
    let lines: Vec<&str> = body.lines().collect();
    let Some((at, last, picked)) = marked_list(&lines, RUN_MARK) else {
        return (body.to_string(), vec![], 0);
    };
    let mut runs: Vec<RunCmd> = vec![];
    let mut dropped = 0;
    for p in &picked {
        let p = p.trim();
        // 백틱으로 감싼 앞부분이 명령, 나머지가 설명. 백틱이 없으면 어디까지가 명령인지 알 수 없어 받지 않는다
        let Some((cmd, why)) = p.strip_prefix('`').and_then(|r| r.split_once('`')) else {
            dropped += 1;
            continue;
        };
        let cmd = cmd.trim();
        let why = why
            .trim()
            .trim_start_matches(['—', '–', '-', ':', ' '])
            .trim();
        if runs.iter().any(|r| r.cmd == cmd) {
            continue;
        }
        if crate::engine::COMMANDS_OK && simple_cmd(cmd) && runs.len() < MAX_RUNS {
            runs.push(RunCmd {
                cmd: cmd.to_string(),
                why: why.chars().take(RUN_CHARS).collect(),
            });
        } else {
            dropped += 1;
        }
    }
    let rest: Vec<&str> = lines[..at]
        .iter()
        .chain(&lines[last + 1..])
        .copied()
        .collect();
    (rest.join("\n").trim_end().to_string(), runs, dropped)
}

/// 보안 검토 보고서 끝 '고칠 것' 목록의 표식(engine Role::Check 가 쓰게 한다, 이슈 149)
pub const FIX_MARK: &str = "MORU_FIX";
const MAX_FIXES: usize = 5;
const FIX_CHARS: usize = 200;

/// 검토 보고서에서 고칠 것 목록을 떼어 낸다. 표식이 없으면 그대로.
/// 돌려주는 값: (남은 본문, 카드에 실을 고칠 것, 못 실은 수). 긴 항목은 빼지 않고 줄인다(빠진 줄 모르게 사라지지 않게)
pub fn take_fixes(body: &str) -> (String, Vec<String>, usize) {
    let lines: Vec<&str> = body.lines().collect();
    let Some((at, last, picked)) = marked_list(&lines, FIX_MARK) else {
        return (body.to_string(), vec![], 0);
    };
    let left = picked.len().saturating_sub(MAX_FIXES);
    let fixes: Vec<String> = picked
        .into_iter()
        .take(MAX_FIXES)
        .map(|f| {
            if f.chars().count() <= FIX_CHARS {
                f
            } else {
                format!("{}…", f.chars().take(FIX_CHARS).collect::<String>())
            }
        })
        .collect();
    let rest: Vec<&str> = lines[..at]
        .iter()
        .chain(&lines[last + 1..])
        .copied()
        .collect();
    (rest.join("\n").trim_end().to_string(), fixes, left)
}

fn file_ref(p: &str) -> FileRef {
    let path = Path::new(p);
    let low = p.to_lowercase();
    FileRef {
        path: p.to_string(),
        name: path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| p.to_string()),
        image: crate::files::is_image(path),
        page: low.ends_with(".html") || low.ends_with(".htm"),
    }
}

fn base(kind: &'static str, m: &Message) -> View {
    View {
        kind,
        title: m.title.clone(),
        body: m.body.clone(),
        html: None,
        meta: String::new(),
        files: m.files.iter().map(|f| file_ref(f)).collect(),
        log: None,
        head: String::new(),
        changes: vec![],
        more: String::new(),
        index: 0,
        versions: 1,
        at: 0,
        choices: vec![],
        deletes: vec![],
        runs: vec![],
        fixes: vec![],
        fixes_left: 0,
        runs_dropped: 0,
    }
}

/// "나   ·   Claude Code   /   Opus 5.5   /   균형" → "Claude Code, Opus 5.5, 균형"
pub fn mine_meta(title: &str) -> String {
    let rest = title.split_once('·').map(|(_, r)| r).unwrap_or("");
    rest.split('/')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn view(m: &Message) -> View {
    let t = m.title.as_str();
    if t.starts_with(run::MINE) && (t == run::MINE || t.contains('·')) {
        let mut v = base("mine", m);
        v.meta = mine_meta(t);
        v.versions = m.versions.len() + 1;
        v.at = m.at.min(m.versions.len());
        return v;
    }
    match t {
        run::ANSWER => {
            let mut v = base("answer", m);
            let (body, choices) = take_choices(&m.body);
            v.html = Some(markdown::render(&body));
            v.body = body;
            v.choices = choices;
            v
        }
        run::PLAN => {
            let mut v = base("plan", m);
            let (body, deletes) = take_deletes(&m.body);
            let (body, runs, dropped) = take_runs(&body);
            v.html = Some(markdown::render(&body));
            v.body = body;
            v.deletes = deletes;
            v.runs = runs;
            v.runs_dropped = dropped;
            v
        }
        run::LOG => {
            let mut v = base("log", m);
            v.log = serde_json::from_str(&m.body).ok();
            v.body.clear();
            v
        }
        run::SUMMARY => {
            let mut v = base("summary", m);
            let mut lines = m.body.lines();
            v.head = lines.next().unwrap_or("").to_string();
            for line in lines {
                let l = line.trim();
                let (tag, rest) = if let Some(r) = l.strip_prefix("새 파일") {
                    ("new", r)
                } else if let Some(r) = l
                    .strip_prefix("바뀐 파일")
                    .or_else(|| l.strip_prefix("고친 파일"))
                {
                    ("mod", r)
                } else if let Some(r) = l.strip_prefix("지운 파일") {
                    ("del", r)
                } else {
                    if l.starts_with("외 ") {
                        v.more = l.to_string();
                    }
                    continue;
                };
                v.changes.push(Change {
                    tag,
                    path: rest.trim().to_string(),
                });
            }
            v
        }
        run::NOTE if m.body.starts_with(run::REMEMBERED) => base("memory", m),
        run::NOTE => base("note", m),
        run::REVERT => base("revert", m),
        run::LIMIT => base("limit", m),
        run::FAILED | "오류" => {
            let mut v = base("error", m);
            v.html = Some(markdown::render(&m.body));
            v
        }
        _ if Role::from_name(t).is_some() => {
            let mut v = base("report", m);
            if Role::from_name(t) == Some(Role::Check) {
                let (body, fixes, left) = take_fixes(&m.body);
                v.html = Some(markdown::render(&body));
                v.body = body;
                v.fixes = fixes;
                v.fixes_left = left;
            } else {
                v.html = Some(markdown::render(&m.body));
            }
            v
        }
        _ => base("note", m),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simple_cmd_takes_only_safe_folder_commands() {
        for ok in [
            "npm test",
            "node --test",
            "python3 -m json.tool menu.json",
            "pnpm run test",
            "./check.sh",
            "cargo test",
            "git status",
            "python3 검사.py",
        ] {
            assert!(simple_cmd(ok), "받아야 함: {ok}");
        }
        for bad in [
            "rm old.html",
            "/bin/rm old.html",
            "git reset --hard",
            "git checkout .",
            "npm install",
            "pip install requests",
            "npx linkinator index.html",
            "curl https://example.com",
            "python3 -m http.server 8000",
            "npm start",
            "pnpm run dev",
            "sh -c ls",
            "bash run.sh",
            "node -e 1",
            "find . -delete",
            "cat ~/.ssh/id_rsa",
            "cat ../secret",
            "NODE_OPTIONS=x npm test",
            "echo 'hi'",
            "npm test\u{202e}",
            "npm\u{200b} test",
            "npm\u{a0}test",
        ] {
            assert!(!simple_cmd(bad), "빼야 함: {bad}");
        }
    }

    #[test]
    fn sorts_messages_into_kinds() {
        let k = |t: &str, b: &str| view(&Message::new(t, b)).kind;
        assert_eq!(
            k("나   ·   Claude Code   /   기본 모델   /   자동", "x"),
            "mine"
        );
        assert_eq!(k("답변", "**a**"), "answer");
        assert_eq!(k("변경 계획", "a"), "plan");
        assert_eq!(k("구현", "a"), "report");
        assert_eq!(k("작업 내역", "{}"), "log");
        assert_eq!(k("안내", "기억했어요: 짧게"), "memory");
        assert_eq!(k("안내", "파일을 바꾸지 않았어요."), "note");
        assert_eq!(k("요청 확인 실패", "x"), "error");
        assert_eq!(k("나중에", "x"), "note");
        assert_eq!(k("한도", "{\"resets_at\":null}"), "limit");
    }

    #[test]
    fn mine_meta_reads_1x_title() {
        assert_eq!(
            mine_meta("나   ·   Claude Code   /   Opus 5.5   /   균형"),
            "Claude Code, Opus 5.5, 균형"
        );
    }

    #[test]
    fn summary_lists_changes_with_new_words() {
        let v = view(&Message::new(
            "변경 요약",
            "파일 2개를 만들고, 1개를 고쳤어요.\n새 파일  a.html\n고친 파일  b.css\n외 3개",
        ));
        assert_eq!(v.head, "파일 2개를 만들고, 1개를 고쳤어요.");
        assert_eq!(v.changes.len(), 2);
        assert_eq!(v.changes[1].tag, "mod");
        assert_eq!(v.more, "외 3개");
    }

    #[test]
    fn answer_html_is_safe() {
        let v = view(&Message::new(
            "답변",
            "**굵게** <script>x</script>\n\n<script>y</script> 줄 첫머리",
        ));
        let h = v.html.unwrap();
        assert!(h.contains("<strong>굵게</strong>"), "{h}");
        assert!(!h.contains("<script"), "{h}");
    }

    #[test]
    fn deletes_are_taken_off_the_plan() {
        let (body, d) = take_deletes(
            "메뉴판을 새로 만들고 옛 파일을 지울게요.\nMORU_DELETE\n- `./옛 메뉴.txt`\n- 사진\\a.png\n- 옛 메뉴.txt",
        );
        assert_eq!(body, "메뉴판을 새로 만들고 옛 파일을 지울게요.");
        assert_eq!(
            d,
            ["옛 메뉴.txt", "사진/a.png"],
            "따옴표·./·역슬래시를 맞추고 겹친 것은 하나로"
        );
        assert_eq!(take_deletes("지울 파일 없음").1.len(), 0);
        // 명령 목록(이슈 150): 설명을 떼고, 잇기·넘기기·와일드카드·백틱 없는 줄은 빼고 센다
        let (body, r, dropped) = take_runs(
            "페이지를 만들게요.\nMORU_RUN\n- `npm test` — 잘 도는지 확인해요\n- `rm -rf / ; echo` — 나쁨\n- `ls *` — 넓음\n- `cat a > b`\n- node --test — 백틱 없음",
        );
        assert_eq!(body, "페이지를 만들게요.");
        assert_eq!(
            r,
            vec![RunCmd {
                cmd: "npm test".into(),
                why: "잘 도는지 확인해요".into()
            }]
        );
        assert_eq!(dropped, 4, "뺀 명령도 센다(말없이 사라지지 않게)");
        // 명령 목록이 지울 파일 목록보다 먼저 와도 둘 다 떼어진다
        let both = view(&Message::new(
            run::PLAN,
            "고칠게요\nMORU_RUN\n- `node --test` — 확인\nMORU_DELETE\n- a.txt",
        ));
        assert_eq!(
            (both.deletes.len(), both.runs.len(), both.body.as_str()),
            (1, 1, "고칠게요")
        );
        let both = view(&Message::new(
            run::PLAN,
            "고칠게요\nMORU_DELETE\n- a.txt\nMORU_RUN\n- `npm test` — 확인",
        ));
        assert_eq!(
            (both.deletes.len(), both.runs.len(), both.body.as_str()),
            (1, 1, "고칠게요")
        );
        // 코드 블록 안 표식은 인용이라 그대로
        let quoted = "```\nMORU_DELETE\n- a\n```";
        assert_eq!(take_deletes(quoted), (quoted.into(), vec![]));
        let v = view(&Message::new(run::PLAN, "고칠게요\nMORU_DELETE\n- b.txt"));
        assert_eq!(
            (v.body.as_str(), v.deletes.as_slice()),
            ("고칠게요", &["b.txt".to_string()][..])
        );
    }

    #[test]
    fn choices_are_taken_off_the_answer() {
        let (body, c) = take_choices(
            "어느 쪽이 좋을까요?\n\nMORU_CHOICES\n- 따뜻한 말투\n- 짧고 단정한 말투\n2. 둘 다 써 보기",
        );
        assert_eq!(body, "어느 쪽이 좋을까요?");
        assert_eq!(c, ["따뜻한 말투", "짧고 단정한 말투", "둘 다 써 보기"]);
        // 표식 뒤 목록이 끝나면 뒷글은 남겨요. 꾸밈 기호가 붙어도 알아봐요
        let (body, c) =
            take_choices("고르세요\n**MORU_CHOICES**\n- 가\n- 나\n\n더 궁금하면 물어보세요");
        assert_eq!(
            (body.as_str(), c.len()),
            ("고르세요\n\n더 궁금하면 물어보세요", 2)
        );
        // 보기가 하나뿐이면 단추 없이 표식 줄만 지워요. 표식이 없으면 그대로
        assert_eq!(
            take_choices("고르세요\nMORU_CHOICES\n- 하나"),
            ("고르세요\n- 하나".into(), vec![])
        );
        assert_eq!(take_choices("- 가\n- 나").0, "- 가\n- 나");
        // 목록 사이 빈 줄, '1)' 꼴, 제목 꼴 표식도 알아봐요
        assert_eq!(
            take_choices("## MORU_CHOICES\n1) 가\n\n2) 나").1,
            ["가", "나"]
        );
        // 코드 블록 안 표식은 인용일 뿐이라 그대로 둬요
        let quoted = "예시:\n```\nMORU_CHOICES\n- a\n- b\n```\n끝";
        assert_eq!(take_choices(quoted), (quoted.into(), vec![]));
        // 80자를 넘는 보기는 빼요(끊긴 말을 보내지 않게)
        let long = "가".repeat(CHOICE_CHARS + 1);
        let (_, c) = take_choices(&format!("MORU_CHOICES\n- 짧은 것\n- {long}\n- 또 짧은 것"));
        assert_eq!(c, ["짧은 것", "또 짧은 것"]);
    }

    #[test]
    fn fixes_are_taken_off_the_check_report() {
        let body = "확인: 입력 검증\n\nMORU_FIX\n- 비밀번호를 글자로 저장해요\n- 오류 문구에 경로가 보여요";
        let v = view(&Message::new(Role::Check.name(), body));
        assert_eq!(
            v.fixes,
            ["비밀번호를 글자로 저장해요", "오류 문구에 경로가 보여요"]
        );
        assert!(!v.body.contains("MORU_FIX") && v.body.contains("입력 검증"));
        // 다른 단계 보고서는 그대로 둔다
        let v = view(&Message::new(Role::Build.name(), body));
        assert!(v.fixes.is_empty() && v.body.contains("MORU_FIX"));
    }

    #[test]
    fn long_or_many_fixes_are_cut_not_dropped() {
        let long = "가".repeat(250);
        let body = format!("MORU_FIX\n- {long}\n- 둘\n- 셋\n- 넷\n- 다섯\n- 여섯\n- 일곱");
        let (_, fixes, left) = take_fixes(&body);
        assert_eq!(fixes.len(), 5);
        assert!(fixes[0].ends_with('…') && fixes[0].chars().count() == 201);
        assert_eq!(left, 2);
    }
}
