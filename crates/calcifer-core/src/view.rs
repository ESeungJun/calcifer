//! 기록 한 줄 → 화면이 그릴 모양. 사람이 읽을 답과 시스템 기록(작업 내역)을 여기서 나눈다(#99).
//! 마크다운은 여기서 HTML 로 바꿔 넘긴다(설계서 S6: 화면은 받은 HTML 만 넣는다).

use crate::engine::Role;
use crate::markdown;
use crate::run::{self, StageLog};
use crate::store::Message;
use serde::Serialize;
use std::collections::HashSet;
use std::path::Path;

#[derive(Clone, Debug, Serialize)]
pub struct FileRef {
    pub path: String,
    pub name: String,
    pub image: bool,
    pub page: bool,
    /// 내 요청의 첨부를 AI 가 열어 봤는지(이슈 139). 그 요청의 일이 끝나기 전에는 비운다
    #[serde(skip_serializing_if = "Option::is_none")]
    pub read: Option<bool>,
    /// 내 요청의 첨부가 AI 가 못 읽는 형식인지(이슈 139). 한글·옛 오피스 형식이나 글 사본을 못 만든 파일
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub unreadable: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Change {
    /// "new" | "mod" | "del"
    pub tag: &'static str,
    pub path: String,
    /// 새로 만든 파일인데 되돌리거나 지워서 지금은 없다(이슈 469)
    pub gone: bool,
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
    /// AI 가 고르라고 낸 보기(답 끝 `CALCIFER_CHOICES` 목록, #120 P1-3). 화면이 단추로 보인다
    pub choices: Vec<String>,
    /// 변경 계획이 지우겠다고 한 파일(계획 끝 `CALCIFER_DELETE` 목록, 이슈 140). 화면이 따로 확인받는다
    pub deletes: Vec<String>,
    /// 변경 계획이 돌리겠다고 한 명령(계획 끝 `CALCIFER_RUN` 목록, 이슈 150). 화면이 쉬운 설명과 함께 따로 확인받는다
    pub runs: Vec<RunCmd>,
    /// 안전을 위해 카드에서 뺀 명령 수(이어 붙인 명령·지우기·설치·서버 띄우기 등)
    pub runs_dropped: usize,
    /// 변경 계획이 연결한 도구로 하겠다고 한 일(계획 끝 `CALCIFER_TOOLS` 목록, 이슈 452)
    pub outs: Vec<String>,
    /// 목록이 길어 카드에 싣지 못해 하지 않는 일 수
    pub outs_left: usize,
    /// 보안 검토가 꼽은 고칠 것(보고서 끝 `CALCIFER_FIX` 목록, 이슈 149). 화면이 검토 결과 카드로 보인다
    pub fixes: Vec<String>,
    /// 목록이 길어 카드에 못 실은 고칠 것 수(보고서에서 본다)
    pub fixes_left: usize,
    /// 참고한 지난 대화 (id, 제목)(이슈 138, kind "recalled")
    pub recalled: Vec<(String, String)>,
    /// 아는 오류의 까닭과 할 일(이슈 483, kind "error"·실패한 단계). 모르는 오류면 None
    pub fault: Option<Fault>,
    /// 이어받은 차례의 표시(이슈 481, kind "handoff")
    pub handoff: Option<Handed>,
    /// 점검한 AI 가 고칠 것이 없다고 분명히 적었는지(이슈 482). 목록만 비었으면 단정하지 않는다
    pub fixes_none: bool,
    /// 점검에서 나온 것에 대한 만든 AI 의 의견(이슈 482, kind "opinion")
    pub opinion: Option<run::check::Opinion>,
}

/// 오류 카드가 원인을 제목으로, 원인에 맞는 버튼을 보이게 나눈 것(이슈 483)
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Fault {
    /// login · network · model · credit · busy · old · stop(직접 멈춤)
    pub cause: &'static str,
    pub title: &'static str,
    pub todo: String,
    /// AI 프로그램이 낸 원문
    pub raw: String,
}

fn fault(body: &str) -> Option<Fault> {
    crate::engine::fault_of(body).map(|(cause, title, todo, raw)| Fault {
        cause,
        title,
        todo,
        raw,
    })
}

/// 답 끝 보기 목록의 표식(engine::CHOICE_GUIDE 가 쓰게 한다)
/// 답의 첫 줄이 이것이면 파일을 바꾸자는 계획이다(run.rs). 옛 이름(Moru)의 표식도 읽는다(#183)
pub const EDIT_MARK: &str = "CALCIFER_EDIT";

/// 계획 표식 줄인지. 옛 표식 `MORU_EDIT` 도 받는다(#183)
pub fn is_edit_mark(line: &str) -> bool {
    let t = line.trim();
    t == EDIT_MARK || t == legacy(EDIT_MARK)
}

/// 앱 이름이 Moru 이던 때의 표식. 그때 저장한 대화·답을 계속 읽으려고 둔다(#183)
fn legacy(mark: &str) -> String {
    mark.replacen("CALCIFER_", "MORU_", 1)
}

pub const CHOICE_MARK: &str = "CALCIFER_CHOICES";
const MAX_CHOICES: usize = 6;
const CHOICE_CHARS: usize = 80;

/// 줄마다 코드 블록 안인지. 코드 블록 안 줄은 표식으로 보지 않는다
/// (파일·검색 결과를 인용만 해도 표식으로 읽지 않게, memory.rs 와 같은 규칙)
fn fenced_lines(lines: &[&str]) -> Vec<bool> {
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
    fenced
}

/// 목록 줄이면 글머리(`- ` `* ` `1. `)를 뗀 글
fn list_item(l: &str) -> Option<String> {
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
}

/// 글 끝 표식 줄과 그 뒤 목록 줄을 찾는다(코드 블록 밖의 마지막 표식).
/// 돌려주는 값: (표식 줄 번호, 목록 마지막 줄 번호, 목록 글). 목록 사이 빈 줄은 넘긴다.
fn marked_list(lines: &[&str], mark: &str) -> Option<(usize, usize, Vec<String>)> {
    let fenced = fenced_lines(lines);
    let old = legacy(mark);
    let is_mark = |l: &str| {
        let t = l
            .trim()
            .trim_start_matches(['#', '>', ' '])
            .trim_matches(|c| matches!(c, '`' | '*' | '_' | ':' | ' '));
        t == mark || t == old
    };
    let at = (0..lines.len())
        .rev()
        .find(|&i| !fenced[i] && is_mark(lines[i]))?;
    let mut picked = vec![];
    let mut last = at;
    let mut i = at + 1;
    while i < lines.len() && !fenced[i] {
        if !lines[i].trim().is_empty() {
            let Some(t) = list_item(lines[i]) else {
                break;
            };
            picked.push(t);
            last = i;
        }
        i += 1;
    }
    Some((at, last, picked))
}

/// 마지막 답이 보기를 내고 고르기를 기다리는지(목록의 '골라 주세요' 표시, 이슈 303).
/// 대화 화면이 고르기 상자를 띄우는 조건과 같다: 마지막 내 요청 뒤의 마지막 답에 보기가 있다.
pub fn asks(messages: &[Message]) -> bool {
    messages
        .iter()
        .rev()
        .take_while(|m| {
            !(m.title.starts_with(run::MINE) && (m.title == run::MINE || m.title.contains('·')))
        })
        .find(|m| m.title == run::ANSWER)
        // 목록은 진행 알림마다 다시 읽으므로 표식 낱말이 없으면 줄을 나누지 않는다
        .is_some_and(|m| m.body.contains("_CHOICES") && !take_choices(&m.body).1.is_empty())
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
pub const DELETE_MARK: &str = "CALCIFER_DELETE";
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
pub const RUN_MARK: &str = "CALCIFER_RUN";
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

/// 만든 것을 확인하는 명령 꼴만 받는다(허용 목록, 이슈 150 보안 검토). 거절할 낱말을 늘리는 방식은
/// `git -C x reset`·`node -p`·붙여 쓴 옵션처럼 빈틈이 계속 생겨서, 프로그램과 그 바로 뒤 낱말을 정해 둔 꼴만 연다.
/// 지우기·전역 설치·서버·셸은 목록에 없어서 받지 않는다. 의존성 설치(install·add)는 #214 부터 받는다. 시험 스크립트(`npm test`·`python3 x.py`)는 AI 가 만든
/// 코드를 돌릴 수 있지만 그것이 이 기능의 목적이고, 샌드박스가 폴더 밖 쓰기·비밀 읽기를 막는다(인터넷은 #214 부터 열림)
fn safe_shape(c: &str) -> bool {
    let words: Vec<&str> = c.split_whitespace().collect();
    let Some((first, rest)) = words.split_first() else {
        return false;
    };
    let w = |i: usize| rest.get(i).copied().unwrap_or("");
    // 머리 뒤에 오는 낱말: 이 폴더 안 경로나 옵션만(폴더 밖 경로·바로 실행할 코드 옵션 없이)
    let args_ok = |from: usize| rest.iter().skip(from).all(|a| plain_arg(a));
    let head = match *first {
        "npm" | "pnpm" | "yarn" | "bun" => match w(0) {
            "test" => 1,
            // 의존성 설치(#214). 전역 설치는 폴더 밖에 쓰므로 받지 않는다(샌드박스도 막지만 카드에 올리지 않게).
            // 꾸러미 관리자마다 있는 하위 명령만 받는다(yarn 에는 ci·i 가 없고 pnpm ci 는 돌지 않음, 코드 리뷰)
            sub if match *first {
                "npm" => ["install", "i", "ci", "add"].contains(&sub),
                "pnpm" | "bun" => ["install", "i", "add"].contains(&sub),
                _ => ["install", "add"].contains(&sub),
            } =>
            {
                // npm 은 `--global=true`·`-g=true` 와 줄임(`--glob`·`--locatio`)도 받아서, `=` 앞 이름으로 보고
                // 줄임까지 거른다(보안 리뷰). 짧은 옵션 묶음(`-gD`)에 g 가 있어도 거른다
                let global = rest.iter().any(|a| {
                    let a = a.to_ascii_lowercase();
                    let name = a.split('=').next().unwrap_or("");
                    let short = name.starts_with('-') && !name.starts_with("--");
                    a == "global"
                        || (short && name.contains('g'))
                        || (name.len() >= 4
                            && ("--global".starts_with(name) || "--location".starts_with(name)))
                });
                if global {
                    return false;
                }
                // `@types/node` 처럼 범위 이름이 붙은 꾸러미는 받는다(plain_arg 는 `@파일` 을 응답 파일로 보고 거절)
                return rest.iter().skip(1).all(|a| match a.strip_prefix('@') {
                    Some(scoped) => {
                        scoped
                            .split_once('/')
                            .is_some_and(|(s, n)| !s.is_empty() && !n.is_empty())
                            && plain_arg(scoped)
                    }
                    None => plain_arg(a),
                });
            }
            "run" if !w(1).is_empty() && !w(1).starts_with('-') => {
                let script = w(1).to_ascii_lowercase();
                // 끝나지 않는 서버 스크립트는 받지 않는다
                if ["start", "dev", "serve", "watch", "preview"].contains(&script.as_str()) {
                    return false;
                }
                2
            }
            _ => return false,
        },
        "node" => match w(0) {
            "--test" => 1,
            f if script_file(f, &[".js", ".mjs", ".cjs"]) => 1,
            _ => return false,
        },
        "python" | "python3" => match w(0) {
            "-m" if [
                "pytest",
                "unittest",
                "json.tool",
                "py_compile",
                "compileall",
                "doctest",
            ]
            .contains(&w(1)) =>
            {
                2
            }
            f if script_file(f, &[".py"]) => 1,
            _ => return false,
        },
        "pytest" | "mypy" | "flake8" | "tsc" | "ls" | "cat" | "head" | "tail" | "wc" | "diff"
        | "file" => 0,
        "ruff" if w(0) == "check" => 1,
        "cargo" if ["test", "check", "build", "clippy"].contains(&w(0)) => 1,
        "go" if ["test", "vet", "build"].contains(&w(0)) => 1,
        "swift" | "dotnet" | "mvn" if w(0) == "test" => 1,
        "git" if ["status", "diff", "log", "show"].contains(&w(0)) => 1,
        // 이 폴더 안 스크립트(./check.sh, ./gradlew)
        s if s.starts_with("./") && plain_arg(s) => 0,
        _ => return false,
    };
    args_ok(head)
}

/// 명령 머리 뒤에 와도 되는 낱말: 폴더 밖 경로(`/` `~` `..`)가 아니고, 코드를 바로 실행하는 옵션이 아닌 것
fn plain_arg(a: &str) -> bool {
    let lower = a.to_ascii_lowercase();
    let eval = [
        "-c", "-e", "-p", "--eval", "--print", "-exec", "-execdir", "-delete", "-ok", "--exec",
    ]
    .iter()
    .any(|f| lower == *f || lower.starts_with(&format!("{f}=")));
    // 옵션 값(--opt=/x, -I/x)과 목록(a:b,c)까지 나눠 본다: 어느 조각도 폴더 밖 경로면 안 된다(보안 검토)
    // 경로 조각 하나라도 ..(위 폴더)면 밖으로 본다
    let outside = |p: &str| p.starts_with(['/', '~']) || p.split('/').any(|seg| seg == "..");
    let joined = a.starts_with('-')
        && outside(
            a.trim_start_matches('-')
                .trim_start_matches(|c: char| c.is_ascii_alphabetic()),
        );
    // @파일(응답 파일)은 다른 파일의 내용을 인자로 읽어 와 무엇이 넘어갈지 알 수 없어 받지 않는다
    !eval && !joined && !a.starts_with('@') && !a.split(['=', ':', ',']).any(outside)
}

/// 이 폴더 안 스크립트 파일(정해 둔 확장자, 옵션이 아님)
fn script_file(f: &str, exts: &[&str]) -> bool {
    !f.starts_with('-') && plain_arg(f) && exts.iter().any(|e| f.to_ascii_lowercase().ends_with(e))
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

/// 변경 계획 끝 '연결한 도구로 할 일' 목록의 표식(engine::tools_guide 가 쓰게 한다, 이슈 452)
pub const TOOLS_MARK: &str = "CALCIFER_TOOLS";
const MAX_OUTS: usize = 20;
const OUT_CHARS: usize = 200;

/// 변경 계획에서 연결한 도구로 할 일을 떼어 낸다. 표식이 없으면 그대로.
/// 돌려주는 값: (남은 본문, 카드에 실을 일, 넘쳐서 하지 않는 일 수).
/// 지우기·명령과 달리 허락이 단계 전체에 걸려, 못 읽은 줄이 있으면 카드에 없는 일까지 허락하게 된다. 그래서 `marked_list` 보다
/// 넓게 읽는다: 표식이 여럿이면 모두 모으고, 글머리 없는 줄은 앞 일에 붙이고, 표식만 있고 읽을 것이 없으면 그렇다고 적어 꼭 묻게 한다
pub fn take_outs(body: &str) -> (String, Vec<String>, usize) {
    let lines: Vec<&str> = body.lines().collect();
    let fenced = fenced_lines(&lines);
    let is_mark = |l: &str| {
        let t = l
            .trim_start_matches(['#', '>', ' ', '*', '_', '`'])
            .strip_prefix(TOOLS_MARK);
        t.is_some_and(|rest| {
            let rest = rest.trim_start_matches(['*', '_', '`', ' ']);
            rest.is_empty() || rest.starts_with([':', '('])
        })
    };
    let mut rest: Vec<&str> = vec![];
    let mut all: Vec<String> = vec![];
    let mut found = false;
    let mut i = 0;
    while i < lines.len() {
        if fenced[i] || !is_mark(lines[i]) {
            rest.push(lines[i]);
            i += 1;
            continue;
        }
        found = true;
        i += 1;
        let mut gap = false;
        let mut first = true;
        while i < lines.len() && !fenced[i] && !is_mark(lines[i]) {
            let l = lines[i].trim();
            if l.is_empty() {
                gap = true;
            } else if l.starts_with("CALCIFER_") {
                break;
            } else if let Some(t) = list_item(l).or_else(|| {
                l.strip_prefix(['•', '+', '–', '·'])
                    .map(|t| t.trim().to_string())
            }) {
                all.push(t);
                (gap, first) = (false, false);
            } else if gap {
                break; // 빈 줄 뒤의 글은 목록이 끝난 뒤의 말이다. 본문에 남아 계획에 보인다
            } else {
                match all.last_mut().filter(|_| !first) {
                    Some(prev) => {
                        prev.push(' ');
                        prev.push_str(l);
                    }
                    None => all.push(l.to_string()),
                }
                first = false;
            }
            i += 1;
        }
    }
    if !found {
        return (body.to_string(), vec![], 0);
    }
    if all.is_empty() {
        all.push(crate::tr!("무엇을 할지 목록을 읽지 못했어요").to_string());
    }
    let left = all.len().saturating_sub(MAX_OUTS);
    let outs = all
        .iter()
        .take(MAX_OUTS)
        .map(|t| {
            if t.chars().count() > OUT_CHARS {
                t.chars().take(OUT_CHARS).chain(['…']).collect()
            } else {
                t.clone()
            }
        })
        .collect();
    (rest.join("\n").trim_end().to_string(), outs, left)
}

/// 보안 검토 보고서 끝 '고칠 것' 목록의 표식(engine Role::Check 가 쓰게 한다, 이슈 149)
pub const FIX_MARK: &str = "CALCIFER_FIX";
const MAX_FIXES: usize = 5;
const FIX_CHARS: usize = 200;

/// 고칠 것이 없다는 뜻으로 적은 항목인지. AI 가 화면 언어로 답할 수 있어 영어도 본다
fn is_none_word(item: &str) -> bool {
    let word = item.trim_matches(|c: char| !c.is_alphanumeric());
    // i18n-ok: AI 답과 비교
    ["없음", "없어요", "없습니다"].contains(&word) || word.eq_ignore_ascii_case("none")
}

/// 점검한 AI 가 목록 자리에 '없음'이라고 적었는지(이슈 482)
fn says_none(body: &str) -> bool {
    let lines: Vec<&str> = body.lines().collect();
    marked_list(&lines, FIX_MARK)
        .is_some_and(|(_, _, picked)| picked.iter().any(|f| is_none_word(f)))
}

/// 만드는 AI 에게 넘길 고칠 것 전부(이슈 482). 카드에 못 실은 것도 "보고서에 있어요"라고 안내하므로 함께 간다
pub fn all_fixes(body: &str) -> Vec<String> {
    let lines: Vec<&str> = body.lines().collect();
    let mut fixes =
        marked_list(&lines, FIX_MARK).map_or(vec![], |(_, _, picked)| real_fixes(picked));
    fixes.truncate(40);
    fixes.iter_mut().for_each(|f| *f = clip(f, 2000));
    fixes
}

/// '없음'과 같은 글을 뺀 목록. 의견 번호와 화면이 글로 구분하므로 같은 글은 하나만 둔다
fn real_fixes(mut picked: Vec<String>) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    picked.retain(|f| !is_none_word(f) && seen.insert(f.clone()));
    picked
}

fn clip(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    format!("{}…", text.chars().take(max).collect::<String>())
}

/// 검토 보고서에서 고칠 것 목록을 떼어 낸다. 표식이 없으면 그대로.
/// 돌려주는 값: (남은 본문, 카드에 실을 고칠 것, 못 실은 수). 긴 항목은 빼지 않고 줄인다(빠진 줄 모르게 사라지지 않게)
pub fn take_fixes(body: &str) -> (String, Vec<String>, usize) {
    let lines: Vec<&str> = body.lines().collect();
    let Some((at, last, picked)) = marked_list(&lines, FIX_MARK) else {
        return (body.to_string(), vec![], 0);
    };
    let picked = real_fixes(picked);
    let left = picked.len().saturating_sub(MAX_FIXES);
    let fixes: Vec<String> = picked
        .into_iter()
        .take(MAX_FIXES)
        .map(|f| clip(&f, FIX_CHARS))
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
        read: None,
        unreadable: false,
    }
}

/// 되돌리거나 지워서 이제 없는 파일은 변경 요약에서 미리보기·사진을 내놓지 않게 뺀다(이슈 469). 바뀐 목록에는 없다는 표시만 한다
pub fn drop_missing(views: &mut [View], folder: &Path) {
    if !folder.is_dir() {
        return; // 폴더째 안 보이면(외장 디스크를 뺌, 이름을 바꿈) 파일마다 없어진 것으로 말하지 않는다
    }
    for v in views.iter_mut().filter(|v| v.kind == "summary") {
        v.files.retain(|f| folder.join(&f.path).exists());
        for c in v.changes.iter_mut().filter(|c| c.tag == "new") {
            c.gone = !folder.join(&c.path).exists();
        }
    }
}

/// 도구 입력 원문(`raw`: 읽은 파일 경로나 명령 원문)이 첨부 `file` 의 내용을 읽는지(이슈 139).
/// 글 사본이 있는 오피스 파일은 사본을 읽어야 친다(원본은 AI 가 못 읽는다). AI 가 못 읽는 형식은 늘 거짓이다.
/// 전체 경로가 나오거나, 첨부 폴더 경로와 파일 이름이 함께 나오면(폴더로 옮겨 가서 이름만 쓴 명령) 읽은 것으로 본다.
/// 이름만 같은 작업 폴더 파일은 치지 않는다(맥은 한글 이름을 두 가지로 적을 수 있어 NFC 로 맞춰 본다)
pub fn touches(raw: &str, file: &Path) -> bool {
    touches_from(raw, file, std::env::home_dir().as_deref())
}

/// `touches` 의 몸통. 명령은 띄어쓰기를 `\ ` 로 쓰거나 홈을 `~/` 로 줄여 쓰므로(맥 첨부 폴더는
/// `Application Support` 아래) 펼친 뒤 맞춰 본다. 이름 뒤가 이어지는 글자면(data.csv.bak) 치지 않는다
fn touches_from(raw: &str, file: &Path, home: Option<&Path>) -> bool {
    use unicode_normalization::UnicodeNormalization;
    let side = crate::office::sidecar(file);
    let target = if side.exists() {
        side
    } else if crate::office::unreadable(file) {
        return false;
    } else {
        file.to_path_buf()
    };
    let nfc = |s: &str| -> String { s.nfc().collect() };
    let mut raw = nfc(raw).replace("\\ ", " ");
    if let Some(h) = home {
        let h = format!("{}/", nfc(&h.display().to_string()).trim_end_matches('/'));
        raw = raw
            .replace(" ~/", &format!(" {h}"))
            .replace("'~/", &format!("'{h}"))
            .replace("\"~/", &format!("\"{h}"));
        if let Some(rest) = raw.strip_prefix("~/") {
            raw = format!("{h}{rest}");
        }
    }
    // 맞은 자리 바로 뒤가 끝·공백·따옴표·명령 구분 글자여야 그 파일이다
    let ends = |at: usize| {
        raw[at..].chars().next().is_none_or(|c| {
            c.is_whitespace() || matches!(c, '\'' | '"' | ';' | '|' | '&' | ')' | '>' | '<')
        })
    };
    let full = nfc(&target.display().to_string());
    if raw.match_indices(&full).any(|(i, m)| ends(i + m.len())) {
        return true;
    }
    let (Some(dir), Some(name)) = (target.parent(), target.file_name()) else {
        return false;
    };
    let (dir, name) = (
        nfc(&dir.display().to_string()),
        nfc(&name.to_string_lossy()),
    );
    !dir.is_empty()
        && raw.contains(&dir)
        && raw.match_indices(&name).any(|(i, m)| {
            raw[..i]
                .chars()
                .next_back()
                .is_none_or(|c| matches!(c, '/' | ' ' | '\'' | '"' | '='))
                && ends(i + m.len())
        })
}

/// 내 요청의 첨부에 읽음 표시를 채운다(이슈 139). 그 요청 뒤 작업 내역들이 일하는 중에 남긴 '읽어 낸 첨부'를 모은다.
/// Codex 는 사진을 요청과 함께 받으므로(-i) 늘 읽음이다. 마지막 요청의 일이 도는 중(`running`)이거나, 실패·중지로
/// 끝났거나(답이 없음), 판정을 남기기 전의 예전 기록이면 비운다. 못 읽는 형식인지는 늘 채운다
pub fn mark_reads(views: &mut [View], running: bool) {
    let mines: Vec<usize> = (0..views.len())
        .filter(|&i| views[i].kind == "mine")
        .collect();
    for (n, &i) in mines.iter().enumerate() {
        let end = mines.get(n + 1).copied().unwrap_or(views.len());
        for f in &mut views[i].files {
            f.unreadable = crate::office::unreadable(Path::new(&f.path));
        }
        if views[i].files.is_empty() || (running && end == views.len()) {
            continue;
        }
        let logs: Vec<&StageLog> = views[i + 1..end]
            .iter()
            .filter_map(|v| v.log.as_ref())
            .collect();
        if logs.iter().any(|l| l.failed) || !logs.iter().any(|l| l.read.is_some()) {
            continue;
        }
        let seen: HashSet<String> = logs
            .iter()
            .filter_map(|l| l.read.as_ref())
            .flatten()
            .cloned()
            .collect();
        let codex = views[i].meta.starts_with("Codex");
        for f in &mut views[i].files {
            f.read = Some(seen.contains(&f.path) || (codex && f.image));
        }
    }
}

/// 이어받은 차례의 표시(이슈 481). 넘겨받은 AI 는 그 차례 내 요청의 `meta` 에 있다
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Handed {
    pub kind: run::handoff::Kind,
    /// 멈춘 AI 이름
    pub from: String,
    pub auto: bool,
    /// 이어받은 때(유닉스 초)
    pub at: i64,
}

impl From<run::handoff::Mark> for Handed {
    fn from(m: run::handoff::Mark) -> Handed {
        Handed {
            kind: m.kind,
            from: m.from,
            auto: m.auto,
            at: m.at,
        }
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
        outs: vec![],
        outs_left: 0,
        recalled: vec![],
        fault: None,
        handoff: None,
        fixes_none: false,
        opinion: None,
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
            let (body, outs, left) = take_outs(&body);
            v.html = Some(markdown::render(&body));
            v.body = body;
            v.deletes = deletes;
            v.runs = runs;
            v.runs_dropped = dropped;
            v.outs = outs;
            v.outs_left = left;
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
                // 저장된 변경 요약 글(snapshot::Changes::summary)을 다시 읽는다. 쓸 때의 언어가 한국어·영어 어느 쪽이어도 알아본다
                // i18n-ok-begin: 사전 키(원문)로 두 언어 꼴을 찾는다
                let (tag, rest) = if let Some(r) = strip_line(l, "새 파일  {p}") {
                    ("new", r)
                } else if let Some(r) =
                    strip_line(l, "바뀐 파일  {p}").or_else(|| strip_line(l, "고친 파일  {p}"))
                {
                    ("mod", r)
                } else if let Some(r) = strip_line(l, "지운 파일  {p}") {
                    ("del", r)
                } else {
                    if is_more_line(l) {
                        v.more = l.to_string();
                    }
                    continue;
                };
                // i18n-ok-end
                v.changes.push(Change {
                    tag,
                    path: rest.trim().to_string(),
                    gone: false,
                });
            }
            v
        }
        run::NOTE if m.body.starts_with(run::REMEMBERED) => {
            // 저장 표식(한국어)은 그대로 두고, 보일 때만 머리말을 지금 언어로 바꾼다
            let mut v = base("memory", m);
            v.body = format!(
                "{}{}",
                crate::tr!("기억했어요: "),
                &m.body[run::REMEMBERED.len()..]
            );
            v
        }
        run::RECALLED => {
            let mut v = base("recalled", m);
            v.recalled = m
                .body
                .lines()
                .filter_map(|l| l.split_once('\t'))
                .map(|(id, t)| (id.to_string(), t.to_string()))
                .collect();
            v
        }
        run::NOTE => {
            // '바로 보내기'로 멈춘 요청 확인은 안내로 남는다(이슈 326). 작업 내역이 실패로 보이지 않게(이슈 469)
            let mut v = base("note", m);
            v.fault = fault(&m.body).filter(|f| f.cause == "stop");
            v
        }
        run::REVERT => base("revert", m),
        run::LIMIT => base("limit", m),
        run::OPINION => {
            // 화면이 앞 점검 카드에 붙인다
            let mut v = base("opinion", m);
            v.body = String::new();
            v.opinion = serde_json::from_str(&m.body).ok();
            v
        }
        run::HANDOFF => {
            // 말풍선으로 보이지 않는다. 화면은 누가 언제 이어받았는지만 그린다(이슈 481)
            let mut v = base("handoff", m);
            v.body = String::new();
            let mark: Option<run::handoff::Mark> = serde_json::from_str(&m.body).ok();
            v.handoff = mark.filter(|m| m.handed()).map(Handed::from);
            v
        }
        // i18n-ok-begin: 대화 기록 제목 비교
        run::FAILED | "오류" => {
            let mut v = base("error", m);
            v.fault = fault(&m.body);
            v.html = Some(markdown::render(&m.body));
            v
        }
        // i18n-ok-end
        _ if Role::from_name(t).is_some() => {
            let mut v = base("report", m);
            v.fault = fault(&m.body);
            if Role::from_name(t) == Some(Role::Check) {
                let (body, fixes, left) = take_fixes(&m.body);
                v.html = Some(markdown::render(&body));
                v.body = body;
                v.fixes = fixes;
                v.fixes_none = v.fixes.is_empty() && says_none(&m.body);
                v.fixes_left = left;
            } else {
                v.html = Some(markdown::render(&m.body));
            }
            v
        }
        _ => base("note", m),
    }
}

/// 변경 요약 한 줄이 `ko`(예: "새 파일  {p}") 꼴이면 경로 부분. 한국어·영어 둘 다 본다
fn strip_line<'a>(line: &'a str, ko: &'static str) -> Option<&'a str> {
    [ko, crate::i18n::english(ko)].into_iter().find_map(|form| {
        let head = form.trim_end_matches("{p}").trim_end();
        line.strip_prefix(head)
    })
}

/// "외 {n}개" 처럼 다 보이지 못한 파일 수를 알리는 줄인지
fn is_more_line(line: &str) -> bool {
    const KO: &str = "\n외 {n}개"; // i18n-ok: 언어와 상관없이 두 말 모두 비교
    [KO, crate::i18n::english(KO)].into_iter().any(|form| {
        let head = form
            .trim_start_matches('\n')
            .split("{n}")
            .next()
            .unwrap_or("");
        !head.is_empty() && line.starts_with(head)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn recalled_lists_chats() {
        let v = view(&Message::new(
            run::RECALLED,
            "a1\t메뉴판 만들기\nb2\t가격표",
        ));
        assert_eq!(v.kind, "recalled");
        assert_eq!(
            v.recalled,
            [
                ("a1".to_string(), "메뉴판 만들기".to_string()),
                ("b2".to_string(), "가격표".to_string())
            ]
        );
    }

    /// 이슈 452: 지울 파일·명령·연결한 도구 목록이 함께 와도 각각 떼어 내고, 넘친 것은 몇 개인지 남긴다
    #[test]
    fn plan_lists_what_connected_tools_will_do() {
        let v = view(&Message::new(
            run::PLAN,
            "알릴게요\nCALCIFER_TOOLS\n- 채널에 글 보내기\nCALCIFER_DELETE\n- a.txt\nCALCIFER_RUN\n- `npm test` — 확인",
        ));
        assert_eq!(v.outs, ["채널에 글 보내기"]);
        assert_eq!(
            (v.deletes.len(), v.runs.len(), v.body.as_str()),
            (1, 1, "알릴게요")
        );
        let many = format!("알릴게요\nCALCIFER_TOOLS\n{}", "- 글 보내기\n".repeat(23));
        let (_, outs, left) = take_outs(&many);
        assert_eq!((outs.len(), left), (20, 3));
        assert_eq!(take_outs("그냥 계획"), ("그냥 계획".into(), vec![], 0));
    }

    /// 이슈 452 보안 검토: 허락이 단계 전체에 걸리므로, 형식이 조금 달라도 카드에서 빠지는 일이 없어야 한다
    #[test]
    fn connected_tool_list_never_hides_an_item() {
        let outs = |b: &str| take_outs(b).1;
        assert_eq!(
            outs("CALCIFER_TOOLS\n- 채널에 글 보내기\n  내용: 새 가격\n- 노션 페이지 지우기"),
            ["채널에 글 보내기 내용: 새 가격", "노션 페이지 지우기"]
        );
        assert_eq!(
            outs("CALCIFER_TOOLS (Slack)\n- 글 보내기\n\n**CALCIFER_TOOLS**:\n• 페이지 지우기"),
            ["글 보내기", "페이지 지우기"]
        );
        assert_eq!(outs("CALCIFER_TOOLS").len(), 1, "못 읽었으면 묻게 해요");
        let (rest, picked, _) = take_outs("할게요\nCALCIFER_TOOLS\n- 글 보내기\n\n이대로 할까요?");
        assert_eq!(picked, ["글 보내기"]);
        assert!(rest.contains("이대로 할까요?"));
        assert!(outs("```\nCALCIFER_TOOLS\n- 인용\n```").is_empty());
        let long = outs(&format!("CALCIFER_TOOLS\n- {}", "가".repeat(300)));
        assert!(long[0].ends_with('…'));
    }

    #[test]
    fn reads_new_marks_and_old_moru_marks() {
        // #183: 새 표식(CALCIFER_)을 읽고, 앱 이름이 Moru 이던 때 저장한 답의 옛 표식도 계속 읽는다
        for edit in ["CALCIFER_EDIT", "MORU_EDIT", " CALCIFER_EDIT "] {
            assert!(is_edit_mark(edit), "{edit}");
        }
        assert!(!is_edit_mark("OTHER_EDIT"));
        assert!(!is_edit_mark("CALCIFER_EDITS"));
        for mark in ["CALCIFER", "MORU"] {
            let body = format!("고칠게요\n{mark}_DELETE\n- a.txt\n{mark}_RUN\n- `npm test` — 확인");
            let (rest, deletes) = take_deletes(&body);
            assert_eq!(deletes, ["a.txt"], "{mark}");
            let (rest, runs, _) = take_runs(&rest);
            assert_eq!(runs.len(), 1, "{mark}");
            assert_eq!(rest.trim(), "고칠게요", "{mark}");
            let (text, picked) = take_choices(&format!("고를까요?\n{mark}_CHOICES\n- 가\n- 나"));
            assert_eq!(picked, ["가", "나"], "{mark}");
            assert_eq!(text.trim(), "고를까요?");
            let (_, fixes, _) =
                take_fixes(&format!("보고서\n{mark}_FIX\n- 비밀번호를 글자로 저장해요"));
            assert_eq!(fixes.len(), 1, "{mark}");
        }
    }

    #[test]
    fn attachments_are_marked_read_only_after_the_turn_logs() {
        let dir = "/m/attachments/a1/";
        let mine = |meta: &str| {
            let mut v = view(
                &Message::new("나   ·   Claude Code", "봐 줘").with_files(vec![
                    format!("{dir}표.xlsx"),
                    format!("{dir}사진.png"),
                    format!("{dir}메모.txt"),
                    format!("{dir}보고서.hwp"),
                ]),
            );
            v.meta = meta.into();
            v
        };
        let log = |read: Option<Vec<&str>>, failed: bool| {
            let body = serde_json::to_string(&StageLog {
                read: read.map(|r| r.iter().map(|n| format!("{dir}{n}")).collect()),
                failed,
                ..Default::default()
            })
            .unwrap();
            view(&Message::new(run::LOG, body))
        };
        let reads = |vs: &[View]| vs[0].files.iter().map(|f| f.read).collect::<Vec<_>>();
        // 일하는 중에 남긴 읽은 첨부만 읽음이다. 한글 파일은 못 읽는 형식으로 늘 표시한다
        let mut vs = vec![
            mine("Claude Code"),
            log(Some(vec!["메모.txt"]), false),
            log(Some(vec!["표.xlsx"]), false),
        ];
        mark_reads(&mut vs, false);
        assert_eq!(
            reads(&vs),
            vec![Some(true), Some(false), Some(true), Some(false)]
        );
        let unreadable: Vec<bool> = vs[0].files.iter().map(|f| f.unreadable).collect();
        assert_eq!(
            unreadable,
            vec![true, false, false, true],
            "사본이 없는 엑셀·한글 파일"
        );
        // 도는 중인 마지막 요청, 작업 내역이 없는 요청, 예전 기록, 실패·중지한 요청은 비운다
        for (mut vs, running) in [
            (vec![mine("Claude Code"), log(Some(vec![]), false)], true),
            (vec![mine("Claude Code")], false),
            (vec![mine("Claude Code"), log(None, false)], false),
            (
                vec![
                    mine("Claude Code"),
                    log(Some(vec!["메모.txt"]), false),
                    log(Some(vec![]), true),
                ],
                false,
            ),
        ] {
            mark_reads(&mut vs, running);
            assert_eq!(reads(&vs), vec![None; 4]);
            assert!(vs[0].files[3].unreadable);
        }
        // 앞 요청은 도는 중이어도 채운다. Codex 는 사진을 요청과 함께 받는다
        let mut vs = vec![
            mine("Codex, 기본 모델"),
            log(Some(vec![]), false),
            mine("Claude Code"),
        ];
        mark_reads(&mut vs, true);
        assert_eq!(
            reads(&vs),
            vec![Some(false), Some(true), Some(false), Some(false)]
        );
        assert_eq!(vs[2].files[0].read, None);
    }

    #[test]
    fn touches_needs_the_attachment_path_not_just_a_name() {
        let d = std::env::temp_dir().join(format!("calcifer-touch-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        let memo = d.join("a.csv");
        let sheet = d.join("표.xlsx");
        fs::write(&memo, "x").unwrap();
        fs::write(&sheet, "x").unwrap();
        fs::write(crate::office::sidecar(&sheet), "글").unwrap();
        let p = |f: &Path| f.display().to_string();
        assert!(touches(&p(&memo), &memo));
        assert!(touches(&format!("cat '{}'", p(&memo)), &memo));
        assert!(touches(
            &format!("cd {} && sed -n 1,50p a.csv", p(&d)),
            &memo
        ));
        assert!(
            !touches("python3 make.py data.csv", &memo),
            "이름 끝만 같은 다른 파일"
        );
        assert!(!touches("cat a.csv", &memo), "작업 폴더의 같은 이름 파일");
        assert!(
            !touches(&p(&sheet), &sheet),
            "사본이 있으면 원본 읽기는 치지 않는다"
        );
        assert!(touches(&p(&crate::office::sidecar(&sheet)), &sheet));
        assert!(!touches(&p(&d.join("보고서.hwp")), &d.join("보고서.hwp")));
        assert!(
            !touches(&format!("cat {}.bak", p(&memo)), &memo),
            "뒤에 글자가 붙은 다른 파일"
        );
        assert!(touches(&format!("head -5 {};", p(&memo)), &memo));
        // 띄어쓰기를 역슬래시로 쓰거나 홈을 ~ 로 줄인 명령(맥 첨부 폴더는 Application Support 아래)
        let home = d.join("집");
        let spaced = home.join("Library/Application Support/Calcifer/a1/메모.txt");
        fs::create_dir_all(spaced.parent().unwrap()).unwrap();
        fs::write(&spaced, "x").unwrap();
        let esc = p(&spaced).replace(' ', "\\ ");
        assert!(touches_from(&format!("cat {esc}"), &spaced, Some(&home)));
        assert!(touches_from(
            "cat ~/Library/Application\\ Support/Calcifer/a1/메모.txt",
            &spaced,
            Some(&home)
        ));
        // 맥이 한글 이름을 풀어 쓴(NFD) 경로로 와도 같은 파일
        use unicode_normalization::UnicodeNormalization;
        let nfd: String = p(&crate::office::sidecar(&sheet)).nfd().collect();
        assert!(touches(&nfd, &sheet));
    }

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
            "go test ./...",
            "python3 -m pytest tests",
            "npm run lint",
            "node --test",
            "ls src",
            // #214: 의존성 설치
            "npm install",
            "npm ci",
            "pnpm install",
            "pnpm add react",
            "yarn add -D vite",
            "bun install",
            "npm install --save-dev typescript",
            "npm install @types/node",
            "pnpm add -D @sveltejs/kit",
        ] {
            assert!(simple_cmd(ok), "받아야 함: {ok}");
        }
        for bad in [
            "rm old.html",
            "/bin/rm old.html",
            "git reset --hard",
            "git checkout .",
            "npm install -g serve",
            "npm i --global serve",
            "pnpm add -g serve",
            "yarn global add serve",
            "npm install --location=global serve",
            "npm install --global=true serve",
            "npm i -g=true serve",
            "npm i --locatio=global serve",
            "pnpm add --global=true serve",
            "npm i --glob serve",
            "npm i -gD serve",
            "yarn ci",
            "yarn i",
            "pnpm ci",
            "npm install @x",
            "npm install @../evil/x",
            "npm install @/etc/x",
            "npm install --prefix ../x",
            "npm install ../other",
            "pnpm add file:/etc",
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
            "git -C x reset --hard",
            "git -C . status",
            "git branch -D main",
            "printenv",
            "pytest --rootdir=/etc",
            "pytest -o cache_dir=~/x",
            "tsc -p/etc/x",
            "ls a:/etc",
            "tsc -I../x",
            "pytest -o../x",
            "tsc @args.txt",
            "npm --prefix x install",
            "node -p 1",
            "node --eval=1",
            "python3 -c print",
            "python3 -m pip install x",
            "python3 -m http.server",
            "make",
            "ls ../../",
            "cat a/../../b",
            "./../x.sh",
            "ruby a.rb",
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
    fn memory_note_head_follows_language() {
        // 저장 표식은 한국어 그대로, 보일 때 머리말만 지금 언어로(이슈 246)
        let m = Message::new(run::NOTE, format!("{}짧게 쓰기", run::REMEMBERED));
        assert_eq!(view(&m).kind, "memory");
        assert_eq!(view(&m).body, "기억했어요: 짧게 쓰기");
        let en = crate::i18n::with_lang(crate::i18n::Lang::En, || view(&m));
        assert_eq!(en.body, "Remembered: 짧게 쓰기");
    }

    #[test]
    fn missing_files_have_no_preview() {
        let dir = std::env::temp_dir().join(format!("calcifer-gone-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.html"), "x").unwrap();
        let mut m = Message::new(
            "변경 요약",
            "2개를 만들었어요.\n새 파일  a.html\n새 파일  b.html",
        );
        m.files = ["a.html", "b.html"]
            .map(|n| dir.join(n).display().to_string())
            .into();
        let mut views = [view(&m)];
        assert_eq!(views[0].files.len(), 2);
        drop_missing(&mut views, &dir);
        std::fs::remove_dir_all(&dir).ok();
        let mut away = [view(&m)];
        drop_missing(&mut away, &dir);
        assert!(away[0].files.len() == 2 && !away[0].changes[0].gone);
        assert_eq!(views[0].files.len(), 1);
        assert_eq!(views[0].files[0].name, "a.html");
        let gone: Vec<_> = views[0].changes.iter().map(|c| c.gone).collect();
        assert_eq!(gone, [false, true], "바뀐 목록은 그대로 두고 표시만");
        // '바로 보내기'로 멈춘 안내도 멈춤으로 알아본다. 다른 안내는 오류처럼 보이지 않는다
        let cause = |t: &str| view(&Message::new(run::NOTE, t)).fault.map(|f| f.cause);
        assert_eq!(
            cause("새 요청을 먼저 하려고 여기서 멈췄어요."),
            Some("stop")
        );
        assert_eq!(cause("로그인이 필요해요. 로그인해 주세요."), None);
    }

    #[test]
    fn summary_written_in_english_is_read_back() {
        // 영어로 바꾼 뒤 만든 변경 요약도 파일 목록으로 읽는다(이슈 246)
        let changes = crate::snapshot::Changes {
            added: vec!["a.html".into()],
            modified: (0..13).map(|i| format!("{i}.css")).collect(),
            ..Default::default()
        };
        let text = crate::i18n::with_lang(crate::i18n::Lang::En, || changes.summary());
        assert!(text.contains("New file  a.html"), "{text}");
        let v = view(&Message::new("변경 요약", &text));
        assert_eq!(v.changes.len(), 12, "{text}");
        assert_eq!(v.changes[0].tag, "new");
        assert_eq!(v.changes[0].path, "a.html");
        assert_eq!(v.changes[1].tag, "mod");
        assert_eq!(v.more, "and 2 more");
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
    fn asks_only_while_last_answer_offers_choices() {
        let mine = Message::new(format!("{} · Claude Code", run::MINE), "정리해 줘");
        let pick = Message::new(run::ANSWER, format!("고를까요?\n{CHOICE_MARK}\n- 가\n- 나"));
        let plain = Message::new(run::ANSWER, "끝냈어요");
        assert!(asks(&[mine.clone(), pick.clone()]));
        // 답 뒤에 붙는 안내 줄이 있어도 고르기는 남는다
        assert!(asks(&[
            mine.clone(),
            pick.clone(),
            Message::new(run::PLAN, "계획")
        ]));
        // 고르거나 새로 요청하면 사라진다
        assert!(!asks(&[mine.clone(), pick.clone(), mine.clone()]));
        assert!(!asks(&[mine.clone(), pick, mine.clone(), plain]));
        assert!(!asks(&[]));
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
        let twice = take_fixes("CALCIFER_FIX\n- 같은 글\n- 다른 글\n- 같은 글");
        assert_eq!(
            (twice.1, twice.2),
            (vec!["같은 글".into(), "다른 글".into()], 0)
        );
        let (_, fixes, left) = take_fixes(&body);
        assert_eq!(fixes.len(), 5);
        assert!(fixes[0].ends_with('…') && fixes[0].chars().count() == 201);
        assert_eq!(left, 2);
    }
}
