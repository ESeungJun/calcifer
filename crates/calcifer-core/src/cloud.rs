//! 클라우드로 넘기기(이슈 157): 지금 폴더의 일을 Claude Code 클라우드 대화로 넘긴다.
//!
//! - 클라우드는 GitHub 에 올린 갈래에서 시작한다. 이 컴퓨터에만 있는 기록·안 남긴 변경은 가져가지 않는다(공식 문서).
//!   그래서 넘기기 전에 준비가 됐는지 쉬운 말로 알려 주고(`problems`), 하나라도 남으면 넘기지 않는다.
//! - 넘기기는 `claude --cloud=<할 일>` 한 번이다. 출력에서 대화 ID 를 읽고, 주소는 그 ID 로 직접 만든다
//!   (출력에 든 다른 주소를 열지 않게).
//! - 결과 받기는 `claude --teleport`(터미널에서 이어 쓰는 대화형 명령) 대신, 클라우드가 GitHub 에 올린
//!   claude/… 갈래를 받아 옮긴다(`gitview::sync::cloud_branches`·`take_cloud`).

use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::io::AsyncReadExt;

use crate::gitview::{GitState, Summary};

/// 할 일 글자 수 한도
pub const TASK_LIMIT: usize = 4000;
/// 대화 하나에 남겨 두는 넘긴 기록 수
pub const KEEP: usize = 20;
const START_TIMEOUT: Duration = Duration::from_secs(180);
const AUTH_TIMEOUT: Duration = Duration::from_secs(20);
const WEB: &str = "https://claude.ai/code/";

/// 넘긴 기록 하나. 대화의 `cloud` 칸에 쌓는다.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Handoff {
    /// 클라우드 대화 ID(session_… 또는 cse_…)
    pub id: String,
    /// claude.ai 에서 보는 주소(ID 로 만든 것)
    pub url: String,
    /// 넘긴 시각(ms)
    pub at: u64,
    /// 넘긴 할 일(앞 200자)
    pub task: String,
    /// 넘길 때의 갈래
    #[serde(default)]
    pub branch: String,
}

/// 클라우드 대화 ID 로 받을 모양인지
pub fn valid_id(id: &str) -> bool {
    let rest = id
        .strip_prefix("session_")
        .or_else(|| id.strip_prefix("cse_"));
    rest.is_some_and(|r| (6..=110).contains(&r.len()))
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// 넘기기 전 준비와, 그 준비를 어디서 하는지
pub struct Ready {
    pub problems: Vec<String>,
    /// 저장 기록 칸에서 할 일이 있는지
    pub record: bool,
    /// claude.ai 계정으로 로그인해야 하는지(다른 방식으로 로그인된 때도). 창 안에서 바로 로그인한다
    pub login: bool,
}

pub fn ready(s: &Summary, auth: Option<&str>) -> Ready {
    const OK: &str = "claude.ai";
    let folder = problems(s, Some(OK));
    Ready {
        problems: problems(s, auth),
        // 위험한 git 설정은 그 칸에서 풀 수 없다
        record: !folder.is_empty() && s.state != GitState::Unsafe,
        login: auth != Some(OK),
    }
}

/// 넘기기 전에 남은 준비. 비었으면 넘길 수 있다.
/// auth 는 `claude auth status --json` 의 로그인 방식(로그인 안 했으면 None).
pub fn problems(s: &Summary, auth: Option<&str>) -> Vec<String> {
    let mut p = vec![];
    match s.state {
        GitState::Ok => {}
        GitState::NoGit => p.push(crate::tr!("git 이 없어요. 저장 기록 칸의 안내대로 설치해 주세요.").into()),
        GitState::NotRepo | GitState::Empty => p.push(
            crate::tr!("이 폴더는 아직 저장 기록을 남기지 않았어요. 저장 기록 칸에서 기록을 시작하고 GitHub 에 올려 주세요.")
                .into(),
        ),
        GitState::Unsafe => p.push(
            crate::tr!("이 폴더의 git 설정에 명령을 실행하는 항목이 있어 넘기지 않아요.").into(),
        ),
    }
    if s.state == GitState::Ok {
        let unsent = s.web.is_some() && s.branch.is_some() && (s.upstream.is_none() || s.ahead > 0);
        // 남기기와 올리기가 둘 다 남았으면 한 줄로 알린다: 순서대로 하면 한 번만 올린다
        let both = unsent && !s.changed.is_empty();
        if s.web.is_none() {
            p.push(crate::tr!("GitHub 저장소와 이어져 있지 않아요. 클라우드는 GitHub 에 올린 기록에서 일을 시작해요.").into());
        } else if s.branch.is_none() {
            p.push(
                crate::tr!("지난 기록 하나를 꺼내 보는 중이에요. 브랜치로 돌아간 뒤 넘겨 주세요.")
                    .into(),
            );
        } else if both {
            let n = s.changed.len();
            p.push(crate::tr!(
                "기록에 안 남긴 변경이 {n}개 있고, GitHub 에 아직 올리지 않은 것도 있어요. 변경을 기록으로 남긴 뒤 '올리기'를 눌러 주세요.",
                n
            ));
        } else if s.upstream.is_none() {
            p.push(crate::tr!("이 브랜치를 아직 GitHub 에 올리지 않았어요. 저장 기록 칸에서 '올리기'를 먼저 해 주세요.").into());
        } else if s.ahead > 0 {
            let n = s.ahead;
            p.push(crate::tr!(
                "GitHub 에 아직 올리지 않은 기록이 {n}개 있어요. 클라우드는 올린 기록까지만 봐요. '올리기'를 먼저 해 주세요.",
                n
            ));
        }
        if !s.changed.is_empty() && !both {
            let n = s.changed.len();
            p.push(crate::tr!(
                "기록에 안 남긴 변경이 {n}개 있어요. 클라우드로 가져가지 않으니 기록을 남기고 올린 뒤 넘겨 주세요.",
                n
            ));
        }
    }
    match auth {
        Some("claude.ai") => {}
        Some(_) => p.push(
            crate::tr!("클라우드는 claude.ai 계정(Pro·Max·Team 등)으로 로그인했을 때만 써요. 지금은 다른 방식(API 키 등)으로 로그인돼 있으니 claude.ai 계정으로 로그인해 주세요.")
                .into(),
        ),
        None => p.push(crate::tr!("Claude Code 에 로그인돼 있지 않아요. claude.ai 계정으로 로그인해 주세요.").into()),
    }
    p
}

/// `claude auth status --json` 결과에서 로그인 방식을 읽는다(로그인 안 했으면 None).
pub fn parse_auth(json: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(json.trim()).ok()?;
    if v.get("loggedIn").and_then(|x| x.as_bool()) != Some(true) {
        return None;
    }
    v.get("authMethod")
        .and_then(|x| x.as_str())
        .map(str::to_owned)
}

/// `claude --cloud` 출력에서 만든 대화 ID 를 읽는다.
/// "Created cloud session: https://claude.ai/code/session_…", "Resume with: claude --teleport session_…" 꼴.
pub fn parse_created(out: &str) -> Option<String> {
    let clean = strip_ansi(out);
    let words: Vec<&str> = clean
        .split(|c: char| {
            c.is_whitespace() || c == '"' || c == '\'' || c == '`' || c == '(' || c == ')'
        })
        .filter(|w| !w.is_empty())
        .collect();
    let tidy = |w: &str| -> Option<String> {
        let id: String = w
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
            .collect();
        valid_id(&id).then_some(id)
    };
    for w in &words {
        if let Some(i) = w.find("claude.ai/code/")
            && let Some(id) = tidy(&w[i + "claude.ai/code/".len()..])
        {
            return Some(id);
        }
    }
    words
        .windows(2)
        .find(|p| p[0] == "--teleport")
        .and_then(|p| tidy(p[1]))
}

/// 색·커서 같은 터미널 제어 글자를 뺀다
fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\u{1b}' {
            if it.peek() == Some(&'[') {
                it.next();
                for d in it.by_ref() {
                    if ('@'..='~').contains(&d) {
                        break;
                    }
                }
            }
            continue;
        }
        if c == '\r' {
            out.push('\n');
        } else if !c.is_control() || c == '\n' || c == '\t' {
            out.push(c);
        }
    }
    out
}

/// 할 일을 넘길 모양으로 다듬는다. ID·주소처럼 보이면 새 대화가 아니라 그 대화에 붙으므로 받지 않는다.
pub fn tidy_task(task: &str) -> Result<String, String> {
    let t = task.trim();
    if t.is_empty() {
        return Err(crate::tr!("클라우드에서 할 일을 적어 주세요.").into());
    }
    if t.chars().count() > TASK_LIMIT {
        return Err(crate::tr!(
            "할 일은 {TASK_LIMIT}자까지 적어 주세요.",
            TASK_LIMIT
        ));
    }
    let one = !t.contains(char::is_whitespace);
    if one && (valid_id(t) || t.contains("claude.ai/")) {
        return Err(crate::tr!(
            "할 일을 문장으로 적어 주세요. 대화 주소·ID 만 적으면 새로 넘기지 않아요."
        )
        .into());
    }
    Ok(t.to_string())
}

/// claude 의 로그인 방식(claude.ai·API 키 등). 로그인 안 했거나 읽지 못하면 None.
pub async fn auth_method(exe: &Path) -> Option<String> {
    let mut cmd = crate::engine::command(exe);
    cmd.args(["auth", "status", "--json"]);
    let out = crate::engine::output_within(&mut cmd, AUTH_TIMEOUT)
        .await
        .ok()??;
    parse_auth(&String::from_utf8_lossy(&out.stdout))
}

/// `claude --cloud=<할 일>` 로 클라우드 대화를 만든다. 출력에서 ID 를 읽으면 바로 돌아온다(그 뒤 이 컴퓨터의 claude 는 닫는다).
pub async fn start(
    exe: &Path,
    folder: &Path,
    task: &str,
    at: u64,
    branch: &str,
) -> Result<Handoff, String> {
    let task = tidy_task(task)?;
    let mut cmd = crate::engine::command(exe);
    cmd.arg(format!("--cloud={task}"))
        .current_dir(folder)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = crate::engine::spawn(&mut cmd)
        .map_err(|e| crate::tr!("Claude Code 를 시작하지 못했어요: {e}", e = e))?;
    let mut so = child
        .stdout
        .take()
        .ok_or(crate::tr!("Claude Code 출력을 읽지 못했어요."))?;
    let mut se = child
        .stderr
        .take()
        .ok_or(crate::tr!("Claude Code 출력을 읽지 못했어요."))?;
    let mut text = String::new();
    let read = async {
        let (mut a, mut b) = ([0u8; 4096], [0u8; 4096]);
        let (mut a_done, mut b_done) = (false, false);
        let mut raw: Vec<u8> = vec![];
        loop {
            if a_done && b_done {
                break;
            }
            tokio::select! {
                n = so.read(&mut a), if !a_done => match n { Ok(0) | Err(_) => a_done = true, Ok(n) => raw.extend_from_slice(&a[..n]) },
                n = se.read(&mut b), if !b_done => match n { Ok(0) | Err(_) => b_done = true, Ok(n) => raw.extend_from_slice(&b[..n]) },
            }
            if raw.len() > 256 * 1024 {
                break;
            }
            text = String::from_utf8_lossy(&raw).into_owned();
            if let Some(id) = parse_created(&text) {
                return Some(id);
            }
        }
        parse_created(&text)
    };
    let got = tokio::time::timeout(START_TIMEOUT, read).await;
    crate::engine::stop(&mut child).await;
    let _ = child.wait().await;
    match got {
        Ok(Some(id)) => Ok(Handoff {
            url: format!("{WEB}{id}"),
            id,
            at,
            task: task.chars().take(200).collect(),
            branch: branch.chars().take(200).collect(),
        }),
        Ok(None) => Err(fail_text(&text)),
        Err(_) => Err(crate::tr!(
            "클라우드 대화를 만들지 못했어요. 3분 동안 답이 없었어요. 잠시 뒤 다시 해 주세요."
        )
        .into()),
    }
}

/// 실패했을 때 보여 줄 글: 알려진 까닭은 쉬운 말로, 나머지는 원문 끝 몇 줄.
fn fail_text(out: &str) -> String {
    let clean = strip_ansi(out);
    let low = clean.to_lowercase();
    if low.contains("github")
        && (low.contains("connect") || low.contains("install") || low.contains("web-setup"))
    {
        return crate::tr!("클라우드가 GitHub 저장소에 들어가지 못했어요. claude.ai/code 에서 GitHub 를 연결하고 이 저장소를 허용한 뒤 다시 해 주세요.").into();
    }
    if low.contains("not available") || low.contains("plan") && low.contains("upgrade") {
        return crate::tr!(
            "이 계정에서는 클라우드를 쓸 수 없어요. claude.ai 의 Pro·Max·Team 계정이 필요해요."
        )
        .into();
    }
    if low.contains("log in") || low.contains("login") || low.contains("authenticat") {
        return crate::tr!("claude.ai 계정으로 로그인한 뒤 다시 해 주세요.").into();
    }
    let tail: Vec<&str> = clean
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let tail = tail[tail.len().saturating_sub(4)..].join(" / ");
    if tail.is_empty() {
        crate::tr!("클라우드 대화를 만들지 못했어요. Claude Code 가 아무것도 알려 주지 않았어요.")
            .into()
    } else {
        let detail = tail.chars().take(400).collect::<String>();
        crate::tr!(
            "클라우드 대화를 만들지 못했어요. Claude Code 가 알려 준 내용: {detail}",
            detail
        )
    }
}

/// 대화의 `cloud` 칸(넘긴 기록 목록)을 읽는다
pub fn list(extra: &serde_json::Map<String, serde_json::Value>) -> Vec<Handoff> {
    extra
        .get("cloud")
        .and_then(|v| serde_json::from_value::<Vec<Handoff>>(v.clone()).ok())
        .unwrap_or_default()
        .into_iter()
        .filter(|h| valid_id(&h.id) && h.url == format!("{WEB}{}", h.id))
        .collect()
}

/// 넘긴 기록을 맨 앞에 더하고 KEEP 개까지 남긴다
pub fn remember(extra: &mut serde_json::Map<String, serde_json::Value>, h: Handoff) {
    let mut all = list(extra);
    all.retain(|x| x.id != h.id);
    all.insert(0, h);
    all.truncate(KEEP);
    extra.insert("cloud".into(), serde_json::json!(all));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn summary() -> Summary {
        Summary {
            state: GitState::Ok,
            branch: Some("main".into()),
            upstream: Some("origin/main".into()),
            ahead: 0,
            behind: 0,
            changed: vec![],
            commits: vec![],
            web: Some("https://github.com/someone/cafe".into()),
            branches: vec![],
            remote: Some("origin".into()),
        }
    }

    #[test]
    fn readiness_lists_what_is_left() {
        assert!(problems(&summary(), Some("claude.ai")).is_empty());
        let mut s = summary();
        s.ahead = 2;
        s.changed = vec![crate::gitview::Change {
            kind: "modified",
            path: "메뉴.md".into(),
        }];
        let p = problems(&s, None);
        assert_eq!(p.len(), 2, "남기기와 올리기는 한 줄: {p:?}");
        assert!(p[0].contains("1개") && p[0].contains("올리기") && p[1].contains("로그인"));
        s.ahead = 0;
        let p = problems(&s, Some("claude.ai"));
        assert!(p.len() == 1 && p[0].contains("1개"), "{p:?}");
        let mut s = summary();
        s.web = None;
        assert!(problems(&s, Some("claude.ai"))[0].contains("GitHub 저장소"));
        let mut s = summary();
        s.upstream = None;
        assert!(problems(&s, Some("claude.ai"))[0].contains("올리기"));
        assert!(problems(&summary(), Some("api_key"))[0].contains("claude.ai 계정"));
        let mut s = summary();
        s.state = GitState::NotRepo;
        assert_eq!(problems(&s, Some("claude.ai")).len(), 1);
        // 남은 준비를 하는 곳(이슈 483)
        let at = |s: &Summary, auth| {
            let r = ready(s, auth);
            (r.record, r.login)
        };
        assert_eq!(at(&s, Some("claude.ai")), (true, false));
        assert_eq!(at(&summary(), None), (false, true));
        assert_eq!(
            at(&summary(), Some("api_key")),
            (false, true),
            "다른 방식 로그인"
        );
        assert_eq!(at(&summary(), Some("claude.ai")), (false, false));
        s.state = GitState::Unsafe;
        assert_eq!(at(&s, Some("claude.ai")), (false, false));
    }

    #[test]
    fn reads_login_method() {
        assert_eq!(
            parse_auth(r#"{"loggedIn":true,"authMethod":"claude.ai"}"#).as_deref(),
            Some("claude.ai")
        );
        assert_eq!(
            parse_auth(r#"{"loggedIn":false,"authMethod":"claude.ai"}"#),
            None
        );
        assert_eq!(parse_auth("Not logged in"), None);
    }

    #[test]
    fn reads_the_created_session() {
        let out = "\u{1b}[32mCreating cloud session\u{1b}[0m\rCreated cloud session: https://claude.ai/code/session_01AbC-x_9\nResume with: claude --teleport session_01AbC-x_9\n";
        assert_eq!(parse_created(out).as_deref(), Some("session_01AbC-x_9"));
        assert_eq!(
            parse_created("Resume with: claude --teleport cse_12345678").as_deref(),
            Some("cse_12345678")
        );
        // 다른 곳 주소·모양이 틀린 ID 는 읽지 않는다
        assert_eq!(
            parse_created("see https://evil.example/code/session_x and session_1"),
            None
        );
        assert_eq!(parse_created("claude --teleport session_"), None);
        assert_eq!(
            parse_created("Error: --cloud requires an interactive terminal"),
            None
        );
    }

    #[test]
    fn tidies_the_task() {
        assert_eq!(
            tidy_task("  메뉴판에 가격을 넣어 줘 ").unwrap(),
            "메뉴판에 가격을 넣어 줘"
        );
        assert!(tidy_task("   ").is_err());
        assert!(
            tidy_task("session_01234567").is_err(),
            "ID 만 적으면 그 대화에 붙으므로 받지 않는다"
        );
        assert!(tidy_task("https://claude.ai/code/session_01234567").is_err());
        assert!(tidy_task(&"가".repeat(TASK_LIMIT + 1)).is_err());
        assert!(
            tidy_task("--help 를 보여 줘").is_ok(),
            "= 로 붙여 넘기니 옵션으로 읽히지 않는다"
        );
    }

    #[test]
    fn keeps_the_handoffs() {
        let mut extra = serde_json::Map::new();
        for i in 0..(KEEP + 3) {
            let id = format!("session_{i:08}");
            remember(
                &mut extra,
                Handoff {
                    url: format!("{WEB}{id}"),
                    id,
                    at: i as u64,
                    task: "할 일".into(),
                    branch: "main".into(),
                },
            );
        }
        let l = list(&extra);
        assert_eq!(l.len(), KEEP);
        assert_eq!(l[0].at, (KEEP + 2) as u64, "최근 것이 맨 앞");
        // 다른 주소로 바뀐 기록은 버린다
        extra.insert("cloud".into(), serde_json::json!([{ "id": "session_00000001", "url": "https://evil.example/", "at": 1, "task": "x" }]));
        assert!(list(&extra).is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn starts_with_a_fake_claude() {
        use std::os::unix::fs::PermissionsExt;
        let d = std::env::temp_dir().join(format!("calcifer-cloud-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        let exe = d.join("claude");
        // 받은 인자를 남기고, 세션을 만든 뒤에도 끝나지 않는다(앱이 ID 를 읽으면 닫아야 한다)
        std::fs::write(
            &exe,
            "#!/bin/sh\nprintf '%s\\n' \"$@\" > \"$PWD/인자.txt\"\necho 'Creating cloud session'\necho 'Created cloud session: https://claude.ai/code/session_fake0001'\nsleep 30\n",
        )
        .unwrap();
        std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
        let rt = tokio::runtime::Runtime::new().unwrap();
        let t0 = std::time::Instant::now();
        let h = rt
            .block_on(start(&exe, &d, "--help 메뉴판 고쳐 줘", 7, "main"))
            .unwrap();
        assert!(
            t0.elapsed() < Duration::from_secs(10),
            "ID 를 읽으면 기다리지 않는다"
        );
        assert_eq!(h.id, "session_fake0001");
        assert_eq!(h.url, "https://claude.ai/code/session_fake0001");
        assert_eq!(h.branch, "main");
        let args = std::fs::read_to_string(d.join("인자.txt")).unwrap();
        assert_eq!(args.trim(), "--cloud=--help 메뉴판 고쳐 줘");

        std::fs::write(
            &exe,
            "#!/bin/sh\necho 'Error: GitHub is not connected. Run /web-setup' >&2\nexit 1\n",
        )
        .unwrap();
        let err = rt
            .block_on(start(&exe, &d, "고쳐 줘", 7, "main"))
            .unwrap_err();
        assert!(
            err.contains("claude.ai/code") && !err.contains("터미널"),
            "{err}"
        );
        std::fs::remove_dir_all(&d).ok();
    }
}
