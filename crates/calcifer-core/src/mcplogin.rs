//! 브라우저 로그인만으로 원격 연결 쓰기(이슈 234).
//!
//! 토큰 없이 브라우저 로그인(OAuth)만 받는 연결(Notion 등)을 AI 도구의 로그인 명령으로 미리 로그인해 둔다.
//! `claude -p`·`codex exec` 같은 대화 실행에서는 로그인 단계가 돌지 않기 때문이다(각 도구 공식 문서).
//!
//! - Codex: `codex -c mcp_servers.<이름>.url=<주소> mcp login <이름>`. `-c` 는 그 한 번에만 쓰여 사용자 설정
//!   파일을 고치지 않는다. 토큰은 "이름 + 주소 해시"로 저장돼 Calcifer 가 실행 때 넘기는 같은 연결에 맞는다.
//! - Claude Code: `mcp login` 은 설정에 등록된 연결만 본다(`--mcp-config` 로 넘긴 연결은 못 봄, 2026-12-16 확인).
//!   그래서 Calcifer 전용 폴더의 local 범위에만 `mcp add-json` 으로 등록하고 그 폴더에서 `mcp login` 한다.
//!   사용자의 다른 프로젝트와 사용자 범위 설정은 그대로다.
//!
//! 로그인 창은 각 도구가 직접 브라우저로 연다. Calcifer 는 토큰을 보지도 저장하지도 않는다.

use crate::connections::{Connection, toml};
use crate::engine::{self, ServiceId};
use serde_json::json;
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;
use tokio::io::AsyncReadExt;
use tokio::sync::Notify;

/// 로그인을 기다리는 최대 시간(브라우저에서 계정을 고르고 허락하는 동안)
pub const LIMIT: Duration = Duration::from_secs(300);
/// 등록 명령은 금방 끝난다
const ADD_LIMIT: Duration = Duration::from_secs(30);

/// 차례로 돌릴 명령 인자들. 로그인할 수 없는 연결이면 까닭을 돌려준다
pub fn steps(id: ServiceId, c: &Connection) -> Result<Vec<Vec<String>>, String> {
    if !c.login_ok() {
        return Err(crate::tr!(
            "이 연결은 브라우저 로그인으로 쓰지 않아요. 열쇠(토큰)를 넣어 주세요."
        )
        .into());
    }
    // 이름은 명령 인자와 `-c mcp_servers.<이름>` 열쇠에 들어간다: '-' 로 시작하면 옵션으로, '.' 이 있으면 다른 열쇠로 읽힌다
    let name = c.name.clone();
    let ok = name.len() <= 64
        && name.starts_with(|ch: char| ch.is_ascii_alphanumeric())
        && name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-');
    if !ok {
        return Err(crate::tr!("연결 이름이 로그인에 쓸 수 없는 꼴이에요. 영문·숫자로 시작하는 이름으로 다시 추가해 주세요.").into());
    }
    Ok(match id {
        ServiceId::Gemini => {
            return Err(crate::tr!("Gemini CLI 에는 아직 도구를 연결하지 않아요.").into());
        }
        ServiceId::Claude => {
            let kind = if c.transport == "sse" { "sse" } else { "http" };
            // 실행 때 넘기는 모양(type·url·headers)과 같게 등록한다
            let config = json!({"type": kind, "url": c.url, "headers": {}}).to_string();
            vec![
                vec![
                    "mcp".into(),
                    "add-json".into(),
                    "-s".into(),
                    "local".into(),
                    name.clone(),
                    config,
                ],
                vec!["mcp".into(), "login".into(), name],
            ]
        }
        ServiceId::Codex => {
            if c.transport == "sse" {
                return Err(
                    crate::tr!("Codex 는 옛 방식(SSE) 주소 연결에 로그인하지 못해요.").into(),
                );
            }
            vec![vec![
                "-c".into(),
                format!("mcp_servers.{name}.url={}", toml(&json!(c.url))),
                "mcp".into(),
                "login".into(),
                name,
            ]]
        }
    })
}

/// 등록 단계(`mcp add-json -s <범위> <이름> …`)를 되돌리는 명령
fn remove_args(add: &[String]) -> Option<Vec<String>> {
    match add {
        [mcp, verb, s, scope, name, ..] if mcp == "mcp" && verb == "add-json" && s == "-s" => Some(
            ["mcp", "remove", "-s", scope, name]
                .into_iter()
                .map(String::from)
                .collect(),
        ),
        _ => None,
    }
}

/// 이미 등록돼 있다는 실패인지
fn already(out: &str) -> bool {
    out.to_lowercase().contains("already exists")
}

enum Ran {
    Ok,
    Failed(String),
    Cancelled,
    TimedOut,
}

async fn run(exe: &Path, args: &[String], cwd: &Path, limit: Duration, stop: &Notify) -> Ran {
    let mut cmd = engine::command(exe);
    cmd.args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    let Ok(mut child) = cmd.spawn() else {
        return Ran::Failed(crate::tr!("로그인을 시작하지 못했어요.").into());
    };
    let mut out = child.stdout.take();
    let mut err = child.stderr.take();
    // 두 통로를 함께 읽는다(한쪽이 가득 차 멈추지 않게)
    let read = async {
        let mut text = String::new();
        let mut more = String::new();
        let a = async {
            if let Some(o) = out.as_mut() {
                let _ = o.read_to_string(&mut text).await;
            }
        };
        let b = async {
            if let Some(e) = err.as_mut() {
                let _ = e.read_to_string(&mut more).await;
            }
        };
        tokio::join!(a, b);
        text + &more
    };
    tokio::select! {
        (text, st) = async { let t = read.await; (t, child.wait().await) } => {
            if st.is_ok_and(|s| s.success()) {
                Ran::Ok
            } else {
                Ran::Failed(text)
            }
        }
        _ = stop.notified() => Ran::Cancelled,
        _ = tokio::time::sleep(limit) => Ran::TimedOut,
    }
}

/// 로그인한다. `cwd` 는 Calcifer 전용 폴더(Claude Code 의 local 범위 등록 자리). `stop` 이 울리면 멈춘다
pub async fn login(id: ServiceId, c: &Connection, cwd: &Path, stop: &Notify) -> Result<(), String> {
    let plan = steps(id, c)?;
    let s = engine::service(id);
    let exe = engine::executable(s.exe).ok_or(crate::tr!("먼저 이 AI 를 설치해 주세요."))?;
    std::fs::create_dir_all(cwd).map_err(|_| crate::tr!("로그인 준비 폴더를 만들지 못했어요."))?;
    let last = plan.len() - 1;
    for (i, args) in plan.iter().enumerate() {
        let limit = if i == last { LIMIT } else { ADD_LIMIT };
        let mut ran = run(&exe, args, cwd, limit, stop).await;
        // 같은 이름이 이미 등록돼 있으면 지우고 다시 등록한다(이슈 418). 그대로 넘어가면 주소를 바꾼 연결도
        // 예전 주소로 로그인했다
        if let (Ran::Failed(out), Some(remove)) = (&ran, remove_args(args))
            && i < last
            && already(out)
        {
            let _ = run(&exe, &remove, cwd, ADD_LIMIT, stop).await;
            ran = run(&exe, args, cwd, limit, stop).await;
        }
        match ran {
            Ran::Ok => {}
            Ran::Failed(out) => {
                let line = engine::last_line(&out);
                return Err(if line.is_empty() || line.contains("https://") {
                    crate::tr!("로그인하지 못했어요. 다시 눌러 주세요.").into()
                } else {
                    crate::tr!("로그인하지 못했어요: {line}", line)
                });
            }
            Ran::Cancelled => return Err(crate::tr!("로그인을 취소했어요.").into()),
            Ran::TimedOut => {
                return Err(
                    crate::tr!("로그인을 너무 오래 기다려 멈췄어요. 다시 눌러 주세요.").into(),
                );
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 이미 있는 등록을 지우는 명령은 등록 단계에서만 만든다(이슈 418)
    #[test]
    fn remove_args_only_for_add_step() {
        let add: Vec<String> = ["mcp", "add-json", "-s", "local", "notion", "{}"]
            .map(String::from)
            .to_vec();
        assert_eq!(
            remove_args(&add),
            Some(
                ["mcp", "remove", "-s", "local", "notion"]
                    .map(String::from)
                    .to_vec()
            )
        );
        let login: Vec<String> = ["mcp", "login", "notion"].map(String::from).to_vec();
        assert_eq!(remove_args(&login), None);
    }

    fn conn(url: &str, headers: &[(&str, &str)]) -> Connection {
        Connection {
            name: "notion".into(),
            url: url.into(),
            headers: headers
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            ..Default::default()
        }
    }

    #[test]
    fn builds_login_commands_without_touching_user_settings() {
        let c = conn("https://mcp.notion.com/mcp", &[]);
        assert_eq!(
            steps(ServiceId::Codex, &c).unwrap(),
            vec![vec![
                "-c".to_string(),
                r#"mcp_servers.notion.url="https://mcp.notion.com/mcp""#.into(),
                "mcp".into(),
                "login".into(),
                "notion".into(),
            ]]
        );
        let claude = steps(ServiceId::Claude, &c).unwrap();
        assert_eq!(
            &claude[0][..5],
            ["mcp", "add-json", "-s", "local", "notion"]
        );
        let cfg: serde_json::Value = serde_json::from_str(&claude[0][5]).unwrap();
        assert_eq!(
            cfg,
            json!({"type": "http", "url": "https://mcp.notion.com/mcp", "headers": {}})
        );
        assert_eq!(claude[1], ["mcp", "login", "notion"]);
    }

    #[test]
    fn refuses_token_links_plain_http_and_codex_sse() {
        let token = conn(
            "https://api.example.com/mcp",
            &[("Authorization", "Bearer x")],
        );
        assert!(steps(ServiceId::Codex, &token).is_err());
        assert!(!token.login_ok());
        assert!(steps(ServiceId::Claude, &conn("http://example.com/mcp", &[])).is_err());
        let mut sse = conn("https://example.com/sse", &[]);
        sse.transport = "sse".into();
        assert!(steps(ServiceId::Codex, &sse).is_err());
        assert!(steps(ServiceId::Claude, &sse).is_ok());
        assert!(already(
            "Error: MCP server notion already exists in local config"
        ));
        for bad in ["-h", "a.b", "", "노션"] {
            let mut c = conn("https://mcp.notion.com/mcp", &[]);
            c.name = bad.into();
            assert!(steps(ServiceId::Claude, &c).is_err(), "{bad}");
        }
    }
}
