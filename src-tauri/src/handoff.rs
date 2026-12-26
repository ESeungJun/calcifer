//! 한도로 멈춘 일을 다른 AI 가 이어받는 명령과 자동으로 넘기기(이슈 481).
//! 넘기는 방법과 AI 에게 줄 글은 엔진(`calcifer_core::run::handoff`)이 정한다. 여기서는 고른 AI 에
//! 로그인돼 있는지 보고 보내기 준비만 한다.

use crate::commands::{Core, SendInput};
use crate::extras::Memory;
use calcifer_core::engine::{self, Readiness, ServiceId};
use calcifer_core::run::handoff::{Handing, Handoff, Prepared, Why};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};

/// 화면이 고른 것만 받는다. AI 에게 갈 글은 받지 않는다(모르는 칸이 오면 거절, S7)
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HandoffInput {
    id: String,
    /// 한도 카드 자리
    index: usize,
    service: ServiceId,
    model: Option<String>,
    model_label: String,
    effort: String,
    account: Option<String>,
}

/// 한도로 멈춘 일을 고른 AI 로 잇는다. 일하는 중이면 대기열에 넣지 않고 거절한다
#[tauri::command]
pub async fn handoff(
    core: State<'_, Core>,
    memory: State<'_, Memory>,
    input: HandoffInput,
) -> Result<(), String> {
    let card = Handoff {
        card: input.index,
        auto: false,
    };
    let send = SendInput::handing(
        input.id,
        input.service,
        input.model,
        input.model_label,
        input.effort,
        input.account,
        card,
    );
    crate::commands::send_with(&core, &memory, send)
        .await
        .map(|_| ())
}

/// 이어받을 수 있는 다른 AI
#[derive(Serialize)]
pub struct Target {
    service: &'static str,
    account: Option<String>,
}

/// 한도 카드가 보일 것: 버튼으로 낼 AI 들과, 하나도 없을 때 연결하면 쓸 수 있는 AI 가 있는지
#[derive(Default, Serialize)]
pub struct Targets {
    ready: Vec<Target>,
    connect: bool,
    /// 이 일에서 먼저 한도에 걸린 AI 들이 풀리는 시각
    resting: Vec<Resting>,
}

#[derive(Serialize)]
pub struct Resting {
    service: String,
    at: i64,
}

async fn readiness(core: &Core, service: ServiceId, account: Option<&str>) -> Readiness {
    match calcifer_core::accounts::resolve(&core.base, service, account) {
        Ok(dir) => engine::readiness(service, dir.as_deref()).await,
        Err(_) => Readiness::LoggedOut,
    }
}

/// 사용량이 남은 AI 들이 로그인돼 있는지 함께 확인한다(하나가 늦어도 차례로 기다리지 않게)
#[tauri::command]
pub async fn handoff_targets(core: State<'_, Core>, id: String) -> Result<Targets, String> {
    let core = core.inner().clone();
    let checks: Vec<_> = core
        .offers(&id)
        .into_iter()
        .map(|(service, account)| {
            let core = core.clone();
            tauri::async_runtime::spawn(async move {
                let state = readiness(&core, service, account.as_deref()).await;
                let service = engine::service(service).name;
                (state, Target { service, account })
            })
        })
        .collect();
    let mut out = Targets::default();
    for c in checks {
        match c.await {
            Ok((Readiness::Ready, target)) => out.ready.push(target),
            Ok((Readiness::Missing | Readiness::LoggedOut, _)) => out.connect = true,
            _ => {}
        }
    }
    out.connect &= out.ready.is_empty();
    let resting = core.resting(&id).into_iter();
    out.resting = resting
        .map(|(service, at)| Resting { service, at })
        .collect();
    Ok(out)
}

/// 입력창에서 AI 를 직접 골랐다: 이 대화에만 쓰던 AI 를 지운다
#[tauri::command]
pub fn chat_ai_clear(core: State<Core>, id: String) {
    core.clear_chat_ai(&id);
}

/// 엔진이 '넘기는 중'으로 자리를 잡았다("handoff"): 고른 AI 를 쓸 수 있으면 넘기고 아니면 까닭을 남긴다
pub fn on_handing(app: &AppHandle, id: &str) {
    let core = app.state::<Core>().inner().clone();
    let memory = app.state::<Memory>().inner().clone();
    let id = id.to_string();
    tauri::async_runtime::spawn(async move {
        let Some(h) = core.handing(&id) else {
            return;
        };
        let got = prepare(&core, &memory, &id, &h).await;
        core.hand_over(&id, h.seq, got);
    });
}

async fn prepare(core: &Core, memory: &Memory, id: &str, h: &Handing) -> Result<Prepared, Why> {
    let offers = core.offers(id);
    let (_, account) = offers
        .into_iter()
        .find(|(s, _)| *s == h.service)
        .ok_or(Why::Used)?;
    match readiness(core, h.service, account.as_deref()).await {
        Readiness::Ready => {}
        // 확인이 늦었을 뿐이면 연결이 끊겼다고 말하지 않는다
        Readiness::Unknown => return Err(Why::Failed),
        Readiness::Missing | Readiness::LoggedOut => return Err(Why::Gone),
    }
    let card = Handoff {
        card: h.card,
        auto: true,
    };
    let send = SendInput::handing(
        id.to_string(),
        h.service,
        None,
        "기본 모델".into(), // i18n-ok: 화면이 비교하는 모델 이름
        h.effort.clone(),
        account,
        card,
    );
    crate::commands::prepare_send(core, memory, send)
        .await
        .map_err(|_| Why::Failed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// S7: 화면이 글을 끼워 보내면 받지 않는다
    #[test]
    fn handoff_input_takes_no_text() {
        let ok = json!({"id": "a", "index": 3, "service": "Codex", "model": null,
            "model_label": "기본 모델", "effort": "자동", "account": null});
        assert!(serde_json::from_value::<HandoffInput>(ok.clone()).is_ok());
        for key in ["text", "guide", "files", "auto", "source"] {
            let mut bad = ok.clone();
            bad[key] = json!("x");
            assert!(
                serde_json::from_value::<HandoffInput>(bad).is_err(),
                "{key}"
            );
        }
    }
}
