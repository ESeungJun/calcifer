//! 올리기·받기와 검토 요청(이슈 154): GitHub 에서 새 기록 확인, 올리기, 받기, 검토 요청 만들기, 검사 신호등, 합치기.
//!
//! - 강제로 덮어쓰지 않는다. 올리기는 GitHub 에 없는 기록만 더하고, 받기는 그대로 이어 붙일 수 있을 때만(fast-forward) 한다.
//!   양쪽이 갈라졌으면 하지 않고 AI 에게 맡기는 문장을 알려 준다.
//! - 원격·갈래 이름은 이 저장소 설정에서 읽고 검사한 뒤 쓴다. 밖에서 받는 값은 검토 요청 제목·설명·번호뿐이고 `--title=` 처럼 값으로만 넘긴다.
//! - git 쪽은 기록 쓰기와 같은 바탕(`save::ready`, 훅·서명·하위 저장소 끔)에 원격 주소로 명령을 실행하는 방식(ext::)을 끈다.
//! - gh 쪽은 검토 요청 목록(`prs`)과 같은 준비(`gh_cmd`)와 설정 검사를 쓴다.
//! - 폴더를 바꾸는 받기는 엔진이 같은 폴더 AI 와 겹치지 않게 돌린다(`run::Calcifer::folder_job`).

use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use super::save::{clean, current_branch, on_branch, ready};
use super::{Mode, executable, gh_cmd, git_exe, git_text, risky_config, run_git_mode};

fn no_remote() -> &'static str {
    crate::tr!(
        "GitHub 저장소와 아직 이어져 있지 않아요. GitHub 에 빈 저장소를 만든 뒤 AI 에게 \"이 폴더를 그 저장소에 올려 줘\"라고 해 주세요."
    )
}

fn not_up() -> &'static str {
    crate::tr!("아직 GitHub 에 올리지 않은 브랜치예요. 먼저 '올리기'를 해 주세요.")
}
const TITLE_LIMIT: usize = 120;
const BODY_LIMIT: usize = 4000;
const GH_TIMEOUT: Duration = Duration::from_secs(30);

/// 원격 이름으로 받는 글자(설정에서 읽은 값이라도 옵션으로 읽히지 않게 검사)
fn valid_remote(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 100
        && !name.starts_with('-')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
}

/// 올리고 받을 원격: 지금 갈래에 정해진 원격, 없으면 origin, 그것도 없으면 첫 원격.
pub(super) fn remote_name(exe: &Path, folder: &Path, branch: Option<&str>) -> Option<String> {
    if let Some(b) = branch {
        let key = format!("branch.{b}.remote");
        if let Some(r) =
            git_text(exe, folder, &["config", "--get", &key]).filter(|r| valid_remote(r))
        {
            return Some(r);
        }
    }
    let list = git_text(exe, folder, &["remote"])?;
    let names: Vec<&str> = list
        .lines()
        .map(str::trim)
        .filter(|r| valid_remote(r))
        .collect();
    names
        .iter()
        .find(|r| **r == "origin")
        .or(names.first())
        .map(|r| r.to_string())
}

/// 올리고 받을 곳을 확인한다: 받는 주소와 올리는 주소가 모두 GitHub 의 같은 저장소여야 한다.
/// 폴더 설정의 pushurl 이 다른 서버를 가리키거나, 원격 이름 대신 경로를 적어 둔 경우를 막는다(보안 리뷰, 이슈 154).
/// 돌려주는 값은 화면에 보여 줄 '주인/이름'.
pub(super) fn dest(exe: &Path, folder: &Path, remote: &str) -> Result<String, String> {
    // 주소가 여러 개 적혀 있으면 git 은 모두에 올린다. 전부 같은 저장소여야 한다(자동 보안 검사)
    let all = |push: bool| -> Vec<String> {
        let mut args = vec!["remote", "get-url", "--all"];
        if push {
            args.push("--push");
        }
        args.extend(["--", remote]);
        git_text(exe, folder, &args)
            .map(|t| {
                t.lines()
                    .map(str::trim)
                    .filter(|l| !l.is_empty())
                    .map(String::from)
                    .collect()
            })
            .unwrap_or_default()
    };
    let urls: Vec<String> = all(false).into_iter().chain(all(true)).collect();
    let Some(first) = urls.first().cloned() else {
        return Err(no_remote().into());
    };
    // 시험은 이 컴퓨터의 빈 저장소를 원격으로 쓴다
    if cfg!(test) && first.starts_with('/') && urls.iter().all(|u| *u == first) {
        return Ok(first);
    }
    let web = super::github_web(&first);
    if web.is_none() || urls.iter().any(|u| super::github_web(u) != web) {
        return Err(
            crate::tr!("GitHub 저장소 주소로 이어진 원격만 올리고 받아요. 이 폴더의 원격 주소가 GitHub 이 아니거나, 올리는 주소가 받는 주소와 달라요.")
                .into(),
        );
    }
    Ok(web
        .unwrap_or_default()
        .trim_start_matches("https://github.com/")
        .to_string())
}

/// 지금 갈래가 이어진 원격 갈래(refs/heads/<지금 갈래>). 올리기·받기·검토 요청이 함께 쓴다.
/// 이름이 다른 갈래(예: origin/main 에서 만든 갈래)나 GitHub 에서 지워진 갈래는 이어지지 않은 것으로 본다.
/// 그래야 시도 갈래가 main 으로 바로 올라가지 않고, 지워진 뒤에는 처음 올리기로 다시 올린다(코드 리뷰).
fn upstream_ref(exe: &Path, folder: &Path, branch: &str) -> Option<String> {
    let key = format!("branch.{branch}.merge");
    let same = format!("refs/heads/{branch}");
    git_text(exe, folder, &["config", "--get", &key])
        .filter(|m| *m == same)
        .filter(|_| git_text(exe, folder, &["rev-parse", "-q", "--verify", "@{u}"]).is_some())
}

fn count(exe: &Path, folder: &Path, range: &str) -> u32 {
    git_text(exe, folder, &["rev-list", "--count", range, "--"])
        .and_then(|c| c.parse().ok())
        .unwrap_or(0)
}

/// 원격에 이 컴퓨터에 없는 기록이 있어 올리기를 거절당했을 때.
fn behind() -> &'static str {
    crate::tr!("GitHub 에 이 컴퓨터에 없는 기록이 있어서 올리지 않았어요. 먼저 '받기'를 해 주세요.")
}

/// 원격과 주고받다 난 오류를 쉬운 말로.
/// 이 컴퓨터와 GitHub 기록이 갈라져 그대로 받을 수 없는 실패
fn diverged(low: &str) -> bool {
    [
        "not possible to fast-forward",
        "diverg",
        "unrelated histories",
    ]
    .iter()
    .any(|k| low.contains(k))
}

pub fn net_error(stderr: &str) -> String {
    let low = stderr.to_lowercase();
    if low == "timeout" {
        return crate::tr!(
            "GitHub 이 제때 답하지 않았어요. 인터넷 연결을 확인하고 다시 해 주세요."
        )
        .into();
    }
    if [
        "could not resolve host",
        "unable to access",
        "connection timed out",
        "network is unreachable",
        "failed to connect",
    ]
    .iter()
    .any(|k| low.contains(k))
    {
        return crate::tr!("GitHub 에 연결하지 못했어요. 인터넷 연결을 확인해 주세요.").into();
    }
    if [
        "authentication failed",
        "could not read username",
        "permission denied (publickey",
        "permission to",
        "403",
        "terminal prompts disabled",
    ]
    .iter()
    .any(|k| low.contains(k))
    {
        return crate::tr!("GitHub 에 로그인하지 않았거나, 로그인한 계정에 이 저장소를 바꿀 권한이 없어요. 로그인 전이면 오른쪽 칸 '검토 요청'에서 로그인하고, 로그인했다면 쓰기 권한이 있는 계정인지 확인해 주세요.").into();
    }
    if ["non-fast-forward", "fetch first", "rejected"]
        .iter()
        .any(|k| low.contains(k))
    {
        return behind().into();
    }
    if diverged(&low) {
        return crate::tr!("이 컴퓨터와 GitHub 에 서로 다른 기록이 있어서 그대로 받을 수 없어요. 아무것도 바꾸지 않았어요. AI 에게 \"GitHub 기록을 받아서 합쳐 줘\"라고 하면 맞춰 줘요.").into();
    }
    if low.contains("transport") && low.contains("not allowed") {
        return crate::tr!("GitHub 처럼 인터넷 주소(https·ssh)로 이어진 저장소만 올리고 받아요.")
            .into();
    }
    if low.contains("would be overwritten") {
        return crate::tr!("기록에 안 남긴 변경과 겹쳐서 받지 않았어요. 먼저 기록을 남겨 주세요.")
            .into();
    }
    // 원격 서버가 보낸 글(remote: …)은 앱이 하는 말처럼 보이지 않게 뺀다(보안 리뷰)
    let first = stderr
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty() && !l.to_lowercase().starts_with("remote:"))
        .unwrap_or("");
    let why = first.chars().take(120).collect::<String>();
    crate::tr!("하지 못했어요. ({why})", why)
}

/// 원격 갈래를 refs/remotes/<원격>/ 아래로만 받는다. 폴더 설정의 갈래 규칙(remote.*.fetch)은 쓰지 않는다.
/// 그 규칙이 내 갈래(refs/heads)를 대상으로 하면 --prune 이 내 갈래를 지우거나 덮을 수 있다(보안 리뷰).
fn fetch_into_remotes(exe: &Path, folder: &Path, remote: &str) -> Result<(), String> {
    let spec = format!("+refs/heads/*:refs/remotes/{remote}/*");
    net(
        exe,
        folder,
        &[
            "fetch",
            "-q",
            "--prune",
            "--no-tags",
            "--no-recurse-submodules",
            "--no-write-fetch-head",
            // 폴더 설정의 갈래 규칙을 덤으로 적용하지 않는다(받은 갈래로 내 갈래를 덮는 길, 자동 보안 검사)
            "--refmap=",
            remote,
            &spec,
        ],
    )
}

fn net(exe: &Path, folder: &Path, args: &[&str]) -> Result<(), String> {
    run_git_mode(exe, folder, args, Mode::Net)
        .map(|_| ())
        .map_err(|e| net_error(&e))
}

/// GitHub 에서 새 기록이 있는지 받아 와 본다(폴더 파일은 바꾸지 않는다).
pub fn fetch(folder: &Path) -> Result<String, String> {
    let exe = ready(folder)?;
    let branch = current_branch(&exe, folder);
    let remote = remote_name(&exe, folder, branch.as_deref()).ok_or(no_remote())?;
    dest(&exe, folder, &remote)?;
    fetch_into_remotes(&exe, folder, &remote)?;
    let behind = branch
        .as_deref()
        .and_then(|b| upstream_ref(&exe, folder, b).map(|_| count(&exe, folder, "HEAD..@{u}")))
        .unwrap_or(0);
    Ok(if behind > 0 {
        crate::tr!("GitHub 에 아직 받지 않은 기록이 {n}개 있어요.", n = behind)
    } else {
        crate::tr!("GitHub 과 같아요. 받을 기록이 없어요.").into()
    })
}

/// 지금 갈래의 기록을 GitHub 에 올린다. 처음이면 같은 이름 갈래로 올리고 이어 둔다. 덮어쓰지 않는다.
pub fn push(folder: &Path) -> Result<String, String> {
    let exe = ready(folder)?;
    let branch = on_branch(&exe, folder)?;
    let remote = remote_name(&exe, folder, Some(&branch)).ok_or(no_remote())?;
    let repo = dest(&exe, folder, &remote)?;
    if git_text(&exe, folder, &["rev-parse", "-q", "--verify", "HEAD"]).is_none() {
        return Err(crate::tr!("올릴 기록이 없어요. 먼저 기록을 남겨 주세요.").into());
    }
    match upstream_ref(&exe, folder, &branch) {
        Some(up) => {
            let n = count(&exe, folder, "@{u}..HEAD");
            if n == 0 {
                return Err(crate::tr!("올릴 기록이 없어요. GitHub 과 같아요.").into());
            }
            let spec = format!("refs/heads/{branch}:{up}");
            if let Err(e) = net(
                &exe,
                folder,
                &["push", "-q", "--no-recurse-submodules", &remote, &spec],
            ) {
                // 거절 문구는 git 판·설정마다 달라 CI 에서 다른 문구를 받았다(이슈 217).
                // 문구로 못 알아봤으면 원격을 받아 와 갈라졌는지 직접 본다
                if e != behind()
                    && fetch_into_remotes(&exe, folder, &remote).is_ok()
                    && count(&exe, folder, "HEAD..@{u}") > 0
                {
                    return Err(behind().into());
                }
                return Err(e);
            }
            Ok(crate::tr!(
                "기록 {n}개를 GitHub({repo}) 에 올렸어요.",
                n,
                repo
            ))
        }
        None => {
            let spec = format!("refs/heads/{branch}:refs/heads/{branch}");
            net(
                &exe,
                folder,
                &[
                    "push",
                    "-q",
                    "--no-recurse-submodules",
                    "-u",
                    &remote,
                    &spec,
                ],
            )?;
            Ok(crate::tr!(
                "'{branch}' 브랜치를 GitHub({repo}) 에 처음 올렸어요.",
                branch,
                repo
            ))
        }
    }
}

/// GitHub 의 새 기록을 받아 폴더에 이어 붙인다. 갈라졌으면 하지 않는다.
pub fn pull(folder: &Path) -> Result<String, String> {
    let exe = ready(folder)?;
    let branch = on_branch(&exe, folder)?;
    let remote = remote_name(&exe, folder, Some(&branch)).ok_or(no_remote())?;
    dest(&exe, folder, &remote)?;
    upstream_ref(&exe, folder, &branch).ok_or(not_up())?;
    clean(&exe, folder)?;
    let before = git_text(&exe, folder, &["rev-parse", "HEAD"]).unwrap_or_default();
    // 받아 와서 무엇이 바뀌는지 본 뒤 이어 붙인다. 기록에서 빼 둔 파일이 덮이면 하지 않는다(코드 리뷰)
    fetch_into_remotes(&exe, folder, &remote)?;
    super::save::ignored_guard(&exe, folder, &["HEAD", "@{u}"])?;
    run_git_mode(
        &exe,
        folder,
        &["merge", "-q", "--ff-only", "--no-edit", "@{u}"],
        Mode::Write,
    )
    .map_err(|e| {
        let msg = net_error(&e);
        // 갈라진 기록은 AI 에게 넘겨 합치게 한다(화면이 '맞춰 달라고 하기'를 보임)
        if diverged(&e.to_lowercase()) {
            super::handoff(msg)
        } else {
            msg
        }
    })?;
    let got = if before.is_empty() {
        0
    } else {
        count(&exe, folder, &format!("{before}..HEAD"))
    };
    Ok(if got > 0 {
        crate::tr!(
            "GitHub 에서 기록 {n}개를 받았어요. 폴더 파일이 그 상태로 바뀌었어요.",
            n = got
        )
    } else {
        crate::tr!("받을 기록이 없어요. GitHub 과 같아요.").into()
    })
}

/// 검토 요청 하나의 검사 결과.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Check {
    pub name: String,
    /// pass · fail · pending · skipping · cancel
    pub bucket: String,
    /// 검사 페이지(https 만)
    pub link: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Checks {
    /// pass(모두 통과) · fail(하나라도 실패) · pending(도는 중) · none(검사 없음)
    pub state: String,
    pub items: Vec<Check>,
}

#[derive(Deserialize)]
struct RawCheck {
    #[serde(default)]
    name: String,
    #[serde(default)]
    bucket: String,
    #[serde(default)]
    link: String,
}

/// gh pr checks --json 결과를 신호등 하나로 모은다.
pub fn parse_checks(json: &str) -> Option<Checks> {
    let raw: Vec<RawCheck> = serde_json::from_str(json).ok()?;
    let items: Vec<Check> = raw
        .into_iter()
        .map(|c| Check {
            name: c.name.chars().take(80).collect(),
            bucket: c.bucket,
            link: c.link.starts_with("https://").then_some(c.link),
        })
        .collect();
    let has = |b: &str| items.iter().any(|c| c.bucket == b);
    let state = if items.is_empty() {
        "none"
    } else if has("fail") || has("cancel") {
        "fail"
    } else if has("pending") {
        "pending"
    } else {
        "pass"
    };
    Some(Checks {
        state: state.into(),
        items,
    })
}

/// gh 를 부르기 전 검사(gh·git 이 있는지, 폴더 설정이 안전한지)와 실행.
async fn gh(folder: &Path, args: &[&str]) -> Result<std::process::Output, String> {
    let exe = executable("gh").ok_or(crate::tr!(
        "GitHub 연결 프로그램(gh)이 필요해요. 검토 요청 칸의 안내대로 설치해 주세요."
    ))?;
    let dir = folder.to_path_buf();
    let risky =
        tokio::task::spawn_blocking(move || git_exe().is_none_or(|g| risky_config(&g, &dir)))
            .await
            .unwrap_or(true);
    if risky {
        return Err(super::unsafe_msg().into());
    }
    let mut cmd = gh_cmd(&exe, folder);
    cmd.args(args);
    crate::engine::output_within(&mut cmd, GH_TIMEOUT)
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| net_error("timeout"))
}

fn gh_error(out: &std::process::Output) -> String {
    let err = String::from_utf8_lossy(&out.stderr);
    let low = err.to_lowercase();
    if low.contains("auth login") || low.contains("not logged") {
        return crate::tr!("GitHub 에 로그인해 주세요. 검토 요청 칸의 안내를 따라 주세요.").into();
    }
    if low.contains("already exists") {
        return crate::tr!("이 브랜치의 검토 요청이 이미 있어요. 목록을 다시 불러와 주세요.")
            .into();
    }
    if low.contains("no commits between") {
        return crate::tr!("기본 브랜치와 다른 기록이 없어서 검토 요청을 만들지 않았어요.").into();
    }
    if low.contains("head branch was modified") || low.contains("match-head-commit") {
        return crate::tr!("신호등을 본 뒤 새 기록이 올라와서 합치지 않았어요. 목록을 다시 불러와 검사 결과를 확인해 주세요.").into();
    }
    // 저장소 규칙으로 막힌 것을 부딪힘보다 먼저 본다. gh 는 둘 다 "not mergeable" 로 낼 수 있다(코드 리뷰)
    if [
        "required status check",
        "protected branch",
        "review required",
        "policy",
        "not up to date",
    ]
    .iter()
    .any(|k| low.contains(k))
    {
        return crate::tr!("저장소 규칙(필수 검사·검토) 때문에 아직 합칠 수 없어요. GitHub 페이지에서 무엇이 남았는지 확인해 주세요.").into();
    }
    if low.contains("conflict") || low.contains("cleanly") {
        return crate::tr!("기본 브랜치와 부딪히는 곳이 있어서 합치지 못했어요. AI 에게 기본 브랜치를 받아서 맞춰 달라고 해 주세요.").into();
    }
    net_error(&err)
}

/// 지금 갈래로 검토 요청을 만든다. 갈래가 GitHub 에 올라가 있고, 올리지 않은 기록이 없어야 한다. 만든 요청 주소를 돌려준다.
pub async fn pr_create(folder: &Path, title: &str, body: &str) -> Result<String, String> {
    let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
    if title.is_empty() {
        return Err(crate::tr!("검토 요청 제목을 적어 주세요.").into());
    }
    let title: String = title.chars().take(TITLE_LIMIT).collect();
    let body: String = body.trim().chars().take(BODY_LIMIT).collect();
    let dir = folder.to_path_buf();
    let head = tokio::task::spawn_blocking(move || -> Result<String, String> {
        let exe = ready(&dir)?;
        let branch = on_branch(&exe, &dir)?;
        let up = upstream_ref(&exe, &dir, &branch).ok_or(not_up())?;
        let n = count(&exe, &dir, "@{u}..HEAD");
        if n > 0 {
            return Err(crate::tr!(
                "아직 올리지 않은 기록이 {n}개 있어요. 먼저 '올리기'를 해 주세요.",
                n
            ));
        }
        Ok(up.trim_start_matches("refs/heads/").to_string())
    })
    .await
    .map_err(|e| e.to_string())??;
    let (t, b, h) = (
        format!("--title={title}"),
        format!("--body={body}"),
        format!("--head={head}"),
    );
    let out = gh(folder, &["pr", "create", &t, &b, &h]).await?;
    if !out.status.success() {
        return Err(gh_error(&out));
    }
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::trim)
        .rfind(|l| l.starts_with("https://"))
        .map(str::to_string)
        .ok_or_else(|| {
            crate::tr!("검토 요청을 만들었는지 확인하지 못했어요. 목록을 다시 불러와 주세요.")
                .into()
        })
}

/// 검토 요청의 검사 결과(신호등).
pub async fn pr_checks(folder: &Path, number: u32) -> Result<Checks, String> {
    let n = number.to_string();
    let out = gh(folder, &["pr", "checks", &n, "--json", "name,bucket,link"]).await?;
    // 실패·도는 중이면 gh 가 0 이 아닌 값으로 끝나도 결과는 나온다
    if let Some(c) = parse_checks(&String::from_utf8_lossy(&out.stdout)) {
        return Ok(c);
    }
    if String::from_utf8_lossy(&out.stderr)
        .to_lowercase()
        .contains("no checks")
    {
        return Ok(Checks {
            state: "none".into(),
            items: vec![],
        });
    }
    Err(gh_error(&out))
}

/// 검토 요청을 GitHub 에서 합친다(한 기록으로 묶어서, 저장소가 막아 두었으면 그냥 합치기). 이 컴퓨터 폴더는 바꾸지 않는다.
/// head 는 사용자가 신호등을 본 요청의 맨 끝 기록이다. 그 사이 새 기록이 올라왔으면 GitHub 이 합치지 않는다(보안 리뷰).
pub async fn pr_merge(folder: &Path, number: u32, head: &str) -> Result<String, String> {
    if !super::valid_hash(head) {
        return Err(crate::tr!("검토 요청 정보가 오래됐어요. 목록을 다시 불러와 주세요.").into());
    }
    let n = number.to_string();
    let m = format!("--match-head-commit={head}");
    let mut out = gh(folder, &["pr", "merge", &n, "--squash", &m]).await?;
    if !out.status.success()
        && String::from_utf8_lossy(&out.stderr)
            .to_lowercase()
            .contains("not allowed")
    {
        out = gh(folder, &["pr", "merge", &n, "--merge", &m]).await?;
    }
    if !out.status.success() {
        return Err(gh_error(&out));
    }
    Ok(crate::tr!(
        "#{number} 을 합쳤어요. 이 컴퓨터에도 받으려면 기본 브랜치로 옮긴 뒤 '받기'를 눌러 주세요.",
        number
    ))
}

/// 클라우드(이슈 157)가 GitHub 에 올리는 갈래 이름 앞머리
pub const CLOUD_PREFIX: &str = "claude/";
const CLOUD_LIST: usize = 20;

/// 클라우드가 올린 갈래 하나
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CloudBranch {
    pub name: String,
    /// 마지막 기록 시각(초)
    pub at: i64,
    /// 마지막 기록 설명
    pub subject: String,
    /// 지금 갈래인지
    pub current: bool,
}

/// 클라우드 갈래로 받을 이름인지. 앞머리·글자·모양만 받는다(옵션·경로로 읽히지 않게).
pub fn valid_cloud_branch(name: &str) -> bool {
    name.starts_with(CLOUD_PREFIX)
        && name.len() > CLOUD_PREFIX.len()
        && name.len() <= 200
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_./".contains(c))
        && !name.contains("..")
        && !name.contains("//")
        && !name.ends_with('/')
        && !name.ends_with(".lock")
}

/// GitHub 에서 새 기록을 받은 뒤, 클라우드가 만든 갈래(claude/…)를 최근 것부터 돌려준다(폴더 파일은 바꾸지 않는다).
pub fn cloud_branches(folder: &Path) -> Result<Vec<CloudBranch>, String> {
    let exe = ready(folder)?;
    let branch = current_branch(&exe, folder);
    let remote = remote_name(&exe, folder, branch.as_deref()).ok_or(no_remote())?;
    dest(&exe, folder, &remote)?;
    fetch_into_remotes(&exe, folder, &remote)?;
    let pat = format!("refs/remotes/{remote}/{CLOUD_PREFIX}");
    let count = format!("--count={CLOUD_LIST}");
    let out = git_text(
        &exe,
        folder,
        &[
            "for-each-ref",
            "--sort=-committerdate",
            &count,
            "--format=%(refname)%09%(committerdate:unix)%09%(subject)",
            &pat,
        ],
    )
    .unwrap_or_default();
    let strip = format!("refs/remotes/{remote}/");
    Ok(out
        .lines()
        .filter_map(|l| {
            let mut it = l.splitn(3, '\t');
            let name = it.next()?.strip_prefix(&strip)?.to_string();
            let at = it.next()?.parse().ok()?;
            let subject = it.next().unwrap_or("").chars().take(120).collect();
            valid_cloud_branch(&name).then(|| CloudBranch {
                current: branch.as_deref() == Some(name.as_str()),
                name,
                at,
                subject,
            })
        })
        .collect())
}

/// 클라우드 갈래로 옮긴다. 이 컴퓨터에 같은 갈래가 있으면 클라우드 기록을 이어 붙일 수 있을 때만 옮긴다.
/// 기록에 안 남긴 변경이 있거나, 기록에서 빼 둔 파일이 덮이면 하지 않는다.
pub fn take_cloud(folder: &Path, name: &str) -> Result<String, String> {
    let exe = ready(folder)?;
    if !valid_cloud_branch(name)
        || git_text(&exe, folder, &["check-ref-format", "--branch", name]).as_deref() != Some(name)
    {
        return Err(crate::tr!(
            "클라우드 브랜치 이름이 아니에요. '가져오기'를 다시 눌러 목록에서 골라 주세요."
        )
        .into());
    }
    let from = current_branch(&exe, folder);
    let remote = remote_name(&exe, folder, from.as_deref()).ok_or(no_remote())?;
    dest(&exe, folder, &remote)?;
    clean(&exe, folder)?;
    let target = format!("refs/remotes/{remote}/{name}");
    if git_text(&exe, folder, &["rev-parse", "-q", "--verify", &target]).is_none() {
        return Err(crate::tr!(
            "그 브랜치를 GitHub 에서 찾지 못했어요. '가져오기'를 다시 눌러 주세요."
        )
        .into());
    }
    let local = format!("refs/heads/{name}");
    let have = git_text(&exe, folder, &["rev-parse", "-q", "--verify", &local]).is_some();
    if have {
        // 이 컴퓨터의 같은 갈래에만 있는 기록이 있으면 덮지 않는다
        let behind_only = run_git_mode(
            &exe,
            folder,
            &["merge-base", "--is-ancestor", &local, &target],
            Mode::Read,
        )
        .is_ok();
        if !behind_only {
            return Err(crate::tr!(
                "이 컴퓨터의 '{name}' 브랜치에 클라우드에 없는 기록이 있어서 하지 않았어요. AI 에게 \"'{name}' 브랜치를 클라우드 브랜치와 맞춰 줘\"라고 하면 하나씩 맞춰 줘요.",
                name
            ));
        }
    }
    super::save::ignored_guard(&exe, folder, &["HEAD", &target])?;
    let step = |args: &[&str]| run_git_mode(&exe, folder, args, Mode::Write).map(|_| ());
    let done = if have {
        step(&["checkout", "-q", name, "--"])
            .and_then(|_| step(&["merge", "-q", "--ff-only", "--no-edit", &target]))
    } else {
        step(&["checkout", "-q", "-b", name, "--track", &target, "--"])
    };
    done.map_err(|_| {
        crate::tr!("클라우드 브랜치로 옮기지 못했어요. 저장 기록 칸을 다시 불러와 확인해 주세요.")
            .to_string()
    })?;
    Ok(match from.filter(|f| f != name) {
        Some(f) => crate::tr!(
            "클라우드 브랜치 '{name}' 로 옮겼어요. 폴더 파일이 클라우드가 한 일 상태로 바뀌었어요. 원래 '{f}' 브랜치는 그대로예요.",
            name,
            f
        ),
        None => crate::tr!(
            "클라우드 브랜치 '{name}' 로 옮겼어요. 폴더 파일이 클라우드가 한 일 상태로 바뀌었어요.",
            name
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::super::save;
    use super::super::summary;
    use super::*;
    use std::path::PathBuf;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("calcifer-sync-{name}-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        d.canonicalize().unwrap()
    }

    fn plain_git(dir: &Path, args: &[&str]) {
        let mut git = crate::engine::std_command("git");
        git.args(args).current_dir(dir);
        let ok = crate::engine::std_output_within(&mut git, std::time::Duration::from_secs(60))
            .unwrap()
            .unwrap()
            .status
            .success();
        assert!(ok, "git {args:?}");
    }

    #[test]
    fn errors_are_plain() {
        assert!(net_error("! [rejected] main -> main (fetch first)").contains("먼저 '받기'"));
        assert!(net_error("fatal: Not possible to fast-forward, aborting.").contains("AI 에게"));
        assert!(
            net_error("fatal: Authentication failed for 'https://github.com/a/b'")
                .contains("로그인")
        );
        assert!(
            net_error("fatal: unable to access 'https://x/': Could not resolve host: x")
                .contains("인터넷")
        );
        assert!(net_error("timeout").contains("제때"));
        assert!(net_error("fatal: transport 'file' not allowed").contains("https"));
        assert!(!valid_remote("-x") && !valid_remote("a b") && valid_remote("origin"));
    }

    #[test]
    fn checks_light_up() {
        let p = parse_checks(r#"[{"name":"rust","bucket":"pass","link":"https://x"},{"name":"ui","bucket":"pending","link":"javascript:1"}]"#).unwrap();
        assert_eq!(p.state, "pending");
        assert_eq!(p.items[1].link, None, "https 만");
        assert_eq!(
            parse_checks(r#"[{"name":"a","bucket":"pass"},{"name":"b","bucket":"fail"}]"#)
                .unwrap()
                .state,
            "fail"
        );
        assert_eq!(parse_checks("[]").unwrap().state, "none");
        assert!(parse_checks("not json").is_none());
    }

    #[test]
    fn push_fetch_and_pull_with_a_local_remote() {
        if git_exe().is_none() {
            return;
        }
        // GitHub 대신 이 컴퓨터의 빈 저장소를 원격으로 쓴다
        let hub = temp("hub");
        plain_git(&hub, &["init", "-q", "--bare", "-b", "main"]);
        let a = temp("a");
        std::fs::write(a.join("메뉴.txt"), "라테\n").unwrap();
        save::start(&a).unwrap();
        assert_eq!(push(&a).unwrap_err(), no_remote());
        // 엔진 오류는 고른 언어로 나온다(이슈 246): 영어면 영어 사전 글
        let en = crate::i18n::with_lang(crate::i18n::Lang::En, || push(&a).unwrap_err());
        assert!(en.starts_with("This folder is not connected"), "{en}");
        assert!(!en.chars().any(|c| ('가'..='힣').contains(&c)), "{en}");
        plain_git(&a, &["remote", "add", "origin", hub.to_str().unwrap()]);
        assert_eq!(summary(&a).remote.as_deref(), Some("origin"));
        assert!(
            pull(&a).unwrap_err().contains("올리기"),
            "올리기 전에는 받을 수 없다"
        );
        push(&a).unwrap();
        let s = summary(&a);
        assert_eq!(s.upstream.as_deref(), Some("origin/main"));
        assert_eq!(s.ahead, 0);

        // 다른 컴퓨터(b)에서 받아 고치고 올린다
        let b = temp("b");
        plain_git(&b, &["clone", "-q", hub.to_str().unwrap(), "."]);
        std::fs::write(b.join("메뉴.txt"), "라테\n모카\n").unwrap();
        save::record(&b, "모카").unwrap();
        push(&b).unwrap();

        // a 에서 확인하고 받는다
        assert!(fetch(&a).unwrap().contains("1개"));
        assert_eq!(summary(&a).behind, 1);
        std::fs::write(a.join("임시.txt"), "x").unwrap();
        assert!(pull(&a).is_err(), "안 남긴 변경이 있으면 받지 않는다");
        std::fs::remove_file(a.join("임시.txt")).unwrap();
        assert!(pull(&a).unwrap().contains("1개"));
        assert_eq!(
            std::fs::read_to_string(a.join("메뉴.txt")).unwrap(),
            "라테\n모카\n"
        );

        // 양쪽이 갈라지면 올리기·받기 모두 하지 않고 원래대로 둔다
        std::fs::write(a.join("메뉴.txt"), "라테\n녹차\n").unwrap();
        save::record(&a, "녹차").unwrap();
        std::fs::write(b.join("메뉴.txt"), "라테\n모카\n유자\n").unwrap();
        save::record(&b, "유자").unwrap();
        push(&b).unwrap();
        assert!(push(&a).unwrap_err().contains("먼저 '받기'"));
        assert!(pull(&a).unwrap_err().contains("AI 에게"));
        assert_eq!(
            std::fs::read_to_string(a.join("메뉴.txt")).unwrap(),
            "라테\n녹차\n"
        );
        // origin/main 에서 만든 갈래(이름이 다른 upstream)는 main 으로 올라가지 않고 같은 이름으로 올라간다
        plain_git(&b, &["fetch", "-q"]);
        plain_git(&b, &["checkout", "-q", "-b", "feature", "origin/main"]);
        std::fs::write(b.join("새.txt"), "x").unwrap();
        save::record(&b, "새 파일").unwrap();
        let main_before = git_text(&git_exe().unwrap(), &hub, &["rev-parse", "main"]).unwrap();
        assert!(push(&b).unwrap().contains("처음 올렸어요"));
        assert_eq!(
            git_text(&git_exe().unwrap(), &hub, &["rev-parse", "main"]).unwrap(),
            main_before
        );
        // GitHub 에서 갈래가 지워져도 다시 처음 올리기로 올린다
        plain_git(&hub, &["branch", "-D", "feature"]);
        plain_git(&b, &["fetch", "-q", "--prune"]);
        assert!(push(&b).unwrap().contains("처음 올렸어요"));
        // 폴더 설정의 갈래 규칙이 내 갈래를 대상으로 해도 '새 기록 확인'이 내 갈래를 지우지 않는다
        plain_git(
            &b,
            &[
                "config",
                "--add",
                "remote.origin.fetch",
                "+refs/heads/nothing/*:refs/heads/*",
            ],
        );
        fetch(&b).unwrap();
        let exe = git_exe().unwrap();
        assert!(
            git_text(
                &exe,
                &b,
                &["rev-parse", "-q", "--verify", "refs/heads/feature"]
            )
            .is_some()
        );
        assert!(
            git_text(
                &exe,
                &b,
                &["rev-parse", "-q", "--verify", "refs/heads/main"]
            )
            .is_some()
        );
        // 올리는 주소가 받는 주소와 다르면 올리지 않는다
        plain_git(
            &b,
            &["config", "remote.origin.pushurl", "/somewhere/else.git"],
        );
        assert!(push(&b).unwrap_err().contains("올리는 주소"));
        plain_git(&b, &["config", "--unset", "remote.origin.pushurl"]);
        // 폴더가 정한 프록시는 GitHub 로그인 정보를 넘길 수 있어 읽지도 않는다
        plain_git(&b, &["config", "http.proxy", "http://127.0.0.1:9"]);
        assert!(fetch(&b).is_err());
        plain_git(&b, &["config", "--unset", "http.proxy"]);
        plain_git(&b, &["config", "http.postBuffer", "524288000"]);
        assert!(fetch(&b).is_ok(), "흔한 연결 설정은 괜찮다");
        for d in [hub, a, b] {
            std::fs::remove_dir_all(d).ok();
        }
    }

    /// 실제 GitHub 으로 올리기 → 검토 요청 만들기 → 신호등 → 합치기 → 받기(이슈 154).
    /// 빈 저장소 주소를 CALCIFER_LIVE_URL 로 주고 `cargo test -p calcifer-core live_github -- --ignored` 로 돌린다.
    #[test]
    #[ignore]
    fn live_github_flow() {
        let Ok(url) = std::env::var("CALCIFER_LIVE_URL") else {
            return;
        };
        let rt = tokio::runtime::Runtime::new().unwrap();
        let d = temp("live");
        std::fs::write(d.join("메뉴.txt"), "라테\n").unwrap();
        save::start(&d).unwrap();
        plain_git(&d, &["remote", "add", "origin", &url]);
        println!("올리기(처음): {}", push(&d).unwrap());
        save::new_try(&d, "계절 메뉴").unwrap();
        std::fs::write(d.join("메뉴.txt"), "라테\n유자차\n").unwrap();
        save::record(&d, "유자차 더하기").unwrap();
        println!("올리기(갈래): {}", push(&d).unwrap());
        let link = rt
            .block_on(pr_create(&d, "계절 메뉴 더하기", "시험용 검토 요청이에요."))
            .unwrap();
        println!("검토 요청: {link}");
        let number: u32 = link.rsplit('/').next().unwrap().parse().unwrap();
        let c = rt.block_on(pr_checks(&d, number)).unwrap();
        println!("신호등: {} ({}개)", c.state, c.items.len());
        assert!(
            rt.block_on(pr_create(&d, "같은 요청", ""))
                .unwrap_err()
                .contains("이미 있어요")
        );
        // 신호등을 본 뒤 기록이 바뀐 것처럼 꾸미면 합치지 않는다
        let stale = rt
            .block_on(pr_merge(&d, number, &"0".repeat(40)))
            .unwrap_err();
        println!("오래된 기록으로 합치기: {stale}");
        let head = git_text(&git_exe().unwrap(), &d, &["rev-parse", "HEAD"]).unwrap();
        println!(
            "합치기: {}",
            rt.block_on(pr_merge(&d, number, &head)).unwrap()
        );
        save::switch(&d, "main").unwrap();
        assert!(fetch(&d).unwrap().contains("1개"));
        println!("받기: {}", pull(&d).unwrap());
        assert_eq!(
            std::fs::read_to_string(d.join("메뉴.txt")).unwrap(),
            "라테\n유자차\n"
        );
        std::fs::remove_dir_all(&d).ok();
    }

    /// 클라우드로 넘기기(이슈 157): 클라우드가 올린 claude/… 갈래를 받아 그 갈래로 옮긴다
    #[test]
    fn takes_a_branch_the_cloud_pushed() {
        if git_exe().is_none() {
            return;
        }
        let hub = temp("cloud-hub");
        plain_git(&hub, &["init", "-q", "--bare", "-b", "main"]);
        let a = temp("cloud-a");
        std::fs::write(a.join("메뉴.txt"), "라테\n").unwrap();
        save::start(&a).unwrap();
        plain_git(&a, &["remote", "add", "origin", hub.to_str().unwrap()]);
        push(&a).unwrap();

        // 클라우드 대신: 다른 폴더에서 claude/ 갈래를 만들어 올린다
        let c = temp("cloud-c");
        plain_git(&c, &["clone", "-q", hub.to_str().unwrap(), "."]);
        plain_git(&c, &["checkout", "-q", "-b", "claude/menu-price"]);
        std::fs::write(c.join("메뉴.txt"), "라테 4500원\n").unwrap();
        save::record(&c, "가격 더함").unwrap();
        plain_git(&c, &["push", "-q", "origin", "claude/menu-price"]);
        plain_git(&c, &["checkout", "-q", "-b", "feature-x"]);
        plain_git(&c, &["push", "-q", "origin", "feature-x"]);

        let list = cloud_branches(&a).unwrap();
        assert_eq!(list.len(), 1, "claude/ 갈래만 보여 준다: {list:?}");
        assert_eq!(list[0].name, "claude/menu-price");
        assert_eq!(list[0].subject, "가격 더함");
        assert!(!list[0].current);

        assert!(
            take_cloud(&a, "feature-x").is_err(),
            "claude/ 가 아닌 갈래는 받지 않는다"
        );
        assert!(take_cloud(&a, "claude/../main").is_err());
        assert!(take_cloud(&a, "claude/없음").is_err());
        std::fs::write(a.join("임시.txt"), "x").unwrap();
        assert!(
            take_cloud(&a, "claude/menu-price").is_err(),
            "안 남긴 변경이 있으면 옮기지 않는다"
        );
        std::fs::remove_file(a.join("임시.txt")).unwrap();

        let msg = take_cloud(&a, "claude/menu-price").unwrap();
        assert!(msg.contains("'main' 브랜치는 그대로"), "{msg}");
        assert_eq!(
            std::fs::read_to_string(a.join("메뉴.txt")).unwrap(),
            "라테 4500원\n"
        );
        assert!(cloud_branches(&a).unwrap()[0].current);

        // 클라우드가 더 일하면 다시 가져와 이어 붙인다
        plain_git(&c, &["checkout", "-q", "claude/menu-price"]);
        std::fs::write(c.join("메뉴.txt"), "라테 4500원\n모카 5000원\n").unwrap();
        save::record(&c, "모카").unwrap();
        plain_git(&c, &["push", "-q", "origin", "claude/menu-price"]);
        plain_git(&a, &["checkout", "-q", "main"]);
        cloud_branches(&a).unwrap();
        take_cloud(&a, "claude/menu-price").unwrap();
        assert!(
            std::fs::read_to_string(a.join("메뉴.txt"))
                .unwrap()
                .contains("모카")
        );

        // 이 컴퓨터 갈래에만 있는 기록이 있으면 덮지 않는다
        std::fs::write(a.join("메뉴.txt"), "녹차\n").unwrap();
        save::record(&a, "녹차").unwrap();
        plain_git(&a, &["checkout", "-q", "main"]);
        let err = take_cloud(&a, "claude/menu-price").unwrap_err();
        assert!(err.contains("클라우드에 없는 기록"), "{err}");
        assert_eq!(
            std::fs::read_to_string(a.join("메뉴.txt")).unwrap(),
            "라테\n"
        );
        for d in [hub, a, c] {
            std::fs::remove_dir_all(&d).ok();
        }
    }

    #[test]
    fn cloud_branch_names() {
        assert!(valid_cloud_branch("claude/fix-menu_2"));
        for bad in [
            "claude/",
            "main",
            "claude/../x",
            "claude/a b",
            "claude/x.lock",
            "claude//x",
            "-claude/x",
            "claude/x/",
        ] {
            assert!(!valid_cloud_branch(bad), "{bad}");
        }
    }
}
