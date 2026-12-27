//! 사용량 한도로 멈춘 일을 다른 AI 가 이어받는 흐름(이슈 481)을 가짜 CLI 로 끝까지 돌린다.
//! 가짜 CLI 가 움직이는 법은 `bench/mod.rs` 에 있다.

#![cfg(unix)]

mod bench;

use bench::*;
use calcifer_core::engine::ServiceId;
use calcifer_core::run::handoff::{Handoff, Kind, Source, State, Why};
use calcifer_core::run::{Ask, HANDOFF, Rewind, Sent, Status};
use std::time::Duration;

/// 갈래 1: 계획 전에 멈췄으면 같은 요청을 다른 AI 에게 다시 보낸다. 멈춘 답은 이전 판으로 남는다
#[tokio::test(flavor = "multi_thread")]
async fn before_a_plan_the_same_request_goes_to_the_other_ai() {
    let b = Bench::new("resend", &[("claude", "한도\n"), ("codex", "계획\n")]);
    b.first().await;
    let r = b.core.resume(&b.id).unwrap();
    assert_eq!((r.kind, r.state), (Kind::Resend, State::Before));
    b.core.save_draft(&b.id, "쓰던 글");
    b.core.submit(b.hand(ServiceId::Codex), None, None).unwrap();
    b.waiting().await; // '믿고 맡기기'여도 묻는다
    let msgs = b.msgs();
    let mine = &msgs[0];
    assert!(mine.title.contains("Codex"), "{}", mine.title);
    assert_eq!((mine.body.as_str(), mine.versions.len()), (ASK, 1));
    assert_eq!(b.mark().kind, Kind::Resend);
    assert_eq!(b.mark().tried.len(), 1);
    let got = b.got("codex", 1);
    assert!(got.contains(ASK) && !got.contains("이어받은 일"), "{got}");
    let st = b.core.store.lock().unwrap();
    assert_eq!(st.get(&b.id).unwrap().draft, "쓰던 글", "초안은 그대로");
}

/// 갈래 3: 바꾸던 중이면 새 요청으로 잇고, 이미 바뀐 파일·앞 계획·돌린 명령을 알린다. 된 파일은 그대로다
#[tokio::test(flavor = "multi_thread")]
async fn midway_the_other_ai_gets_what_was_done_and_continues() {
    let b = Bench::new(
        "continue",
        &[
            ("claude", "계획\n답\n쓰다한도 가.txt\n"),
            ("codex", "계획\n쓰기 나.txt\n답\n"),
        ],
    );
    b.first().await;
    assert_eq!(b.file("가.txt"), "claude\n");
    let r = b.core.resume(&b.id).unwrap();
    assert_eq!((r.kind, r.state), (Kind::Continue, State::Changed));
    b.core.submit(b.hand(ServiceId::Codex), None, None).unwrap();
    b.waiting().await;
    let got = b.got("codex", 1);
    for part in [
        ASK,
        "앞 AI 의 계획(참고, 지금은 허락 아님)",
        "구현 여기서 멈춤",
        "npm publish",
        r#"새 파일 "가.txt""#,
        "남은 일만 계획하세요",
    ] {
        assert!(got.contains(part), "{part}\n---\n{got}");
    }
    // 앞 계획의 지울 파일·명령은 넘기지 않는다. 화면이 보낸 글도 들어가지 않는다(S7)
    let past = got.split("앞 AI 의 계획").nth(1).unwrap();
    for part in ["옛.txt", "npm test"] {
        assert!(!past.contains(part), "{part}\n---\n{got}");
    }
    assert!(!got.contains("모델표시글"), "{got}");
    let last = b.msgs().into_iter().rfind(|m| m.title.starts_with("나 "));
    assert_eq!(last.unwrap().body, "Codex 로 이어 하기");
    b.pass().await;
    assert_eq!(b.stage("codex", 2), "쓰기", "설계는 앞에서 끝나 건너뛴다");
    let write = b.got("codex", 2);
    assert!(
        write.contains(ASK) && !write.contains("앞 AI 의 계획"),
        "{write}"
    );
    assert_eq!(b.file("가.txt"), "claude\n", "된 파일은 그대로");
    assert_eq!(b.file("나.txt"), "codex\n");
    assert!(b.core.resume(&b.id).is_none(), "끝난 일은 이어받지 않는다");
}

/// 두 번 이어받아도 처음 요청과 첫 AI 가 바꾼 파일이 셋째 AI 에게 간다
#[tokio::test(flavor = "multi_thread")]
async fn a_third_ai_still_gets_the_first_request_and_files() {
    let b = Bench::new(
        "twice",
        &[
            ("claude", "계획\n답\n쓰다한도 가.txt\n"),
            ("codex", "계획\n쓰다한도 나.txt\n"),
            ("gemini", "계획\n"),
        ],
    );
    b.first().await;
    b.core.submit(b.hand(ServiceId::Codex), None, None).unwrap();
    b.pass().await;
    b.core
        .submit(b.hand(ServiceId::Gemini), None, None)
        .unwrap();
    b.waiting().await;
    let got = b.got("gemini", 1);
    for part in [ASK, r#""가.txt""#, r#""나.txt""#, "Claude Code", "Codex"] {
        assert!(got.contains(part), "{part}\n---\n{got}");
    }
    let m = b.mark();
    assert_eq!((m.origin, m.tried.len()), (0, 2));
    let ai = b.core.chat_ai(&b.id).unwrap();
    assert_eq!(
        (ai.service.as_str(), ai.from.as_str()),
        ("Gemini CLI", "Claude Code")
    );
}

/// 갈래 2: 보안 검토만 남았으면 검토만 돈다. 되돌릴 사본·변경 요약·변경 횟수는 그대로다
#[tokio::test(flavor = "multi_thread")]
async fn only_the_safety_check_runs_when_everything_else_is_done() {
    let b = Bench::new(
        "check",
        &[
            ("claude", "계획\n답\n쓰기 가.txt\n한도\n"),
            ("codex", "답\n"),
        ],
    );
    b.first().await;
    let r = b.core.resume(&b.id).unwrap();
    assert_eq!((r.kind, r.state), (Kind::Check, State::Check));
    let facts = || {
        let sums = b.count("변경 요약");
        let st = b.core.store.lock().unwrap();
        let s = st.get(&b.id).unwrap();
        (sums, s.count, s.points())
    };
    let before = facts();
    b.core.submit(b.hand(ServiceId::Codex), None, None).unwrap();
    b.idle().await;
    assert_eq!(facts(), before);
    assert_eq!(b.stage("codex", 1), "읽기");
    let got = b.got("codex", 1);
    assert!(
        got.contains("보안 검토만") && got.contains(r#""가.txt""#),
        "{got}"
    );
    assert!(
        !b.root.join("ctl/codex-받음-2.txt").exists(),
        "검토 한 번만"
    );
    assert!(b.core.resume(&b.id).is_none());
}

/// 이어받은 계획을 거절하면 앞 카드에서 다시 고를 수 있고, 그 차례는 이전 판이 된다
#[tokio::test(flavor = "multi_thread")]
async fn a_declined_plan_can_go_to_another_ai() {
    let b = Bench::new(
        "decline",
        &[
            ("claude", "계획\n답\n쓰다한도 가.txt\n"),
            ("codex", "계획\n"),
            ("gemini", "계획\n"),
        ],
    );
    b.first().await;
    let card = b.core.resume(&b.id).unwrap().card;
    b.core.submit(b.hand(ServiceId::Codex), None, None).unwrap();
    b.waiting().await;
    let busy = b.core.submit(
        Ask {
            handoff: Some(Handoff { card, auto: false }),
            ..b.ask(ServiceId::Gemini, "")
        },
        None,
        None,
    );
    assert!(busy.is_err(), "일하는 중에는 받지 않는다");
    b.core.confirm(&b.id, false, false, false, false);
    b.idle().await;
    assert_eq!(b.core.resume(&b.id).map(|r| r.card), Some(card));
    b.core
        .submit(b.hand(ServiceId::Gemini), None, None)
        .unwrap();
    b.waiting().await;
    let msgs = b.msgs();
    let mine = msgs.iter().rfind(|m| m.title.starts_with("나 ")).unwrap();
    assert_eq!(mine.versions.len(), 1, "거절한 차례는 이전 판");
    assert_eq!(b.count(HANDOFF), 1);
    assert_eq!(b.mark().kind, Kind::Continue);
}

/// 이어받은 계획을 고쳐 달라고 해도 표시가 남고, 사용자가 적은 글이 현재 요청에 간다
#[tokio::test(flavor = "multi_thread")]
async fn revising_the_plan_keeps_the_mark_and_asks_again() {
    let b = Bench::new(
        "revise",
        &[
            ("claude", "계획\n답\n쓰다한도 가.txt\n"),
            ("codex", "계획\n계획\n"),
        ],
    );
    b.first().await;
    b.core.submit(b.hand(ServiceId::Codex), None, None).unwrap();
    b.waiting().await;
    b.core
        .revise(b.ask(ServiceId::Codex, "제목은 파랗게 해 줘"), None, None)
        .unwrap();
    assert!(until(|| b.root.join("ctl/codex-받음-2.txt").exists()).await);
    b.waiting().await;
    let m = b.mark();
    assert!(
        m.revise && m.origin == 0 && m.kind == Kind::Continue,
        "{m:?}"
    );
    let got = b.got("codex", 2);
    let current = got.split("현재 요청").last().unwrap();
    assert!(current.contains("제목은 파랗게 해 줘"), "{got}");
    assert!(got.contains(ASK) && got.contains(r#""가.txt""#), "{got}");
}

/// 이어받은 차례를 다시 보내도 표시가 남고 확인을 받는다(S8)
#[tokio::test(flavor = "multi_thread")]
async fn resending_a_handed_turn_still_asks() {
    let b = Bench::new(
        "again",
        &[
            ("claude", "계획\n답\n쓰다한도 가.txt\n"),
            ("codex", "실패\n계획\n"),
        ],
    );
    b.first().await;
    b.core.submit(b.hand(ServiceId::Codex), None, None).unwrap();
    b.idle().await;
    let msgs = b.msgs();
    let index = msgs
        .iter()
        .rposition(|m| m.title.starts_with("나 "))
        .unwrap();
    let mut again = b.ask(ServiceId::Codex, "Codex 로 이어 하기");
    again.rewind = Some(Rewind { index, body: None });
    b.core.submit(again, None, None).unwrap();
    b.waiting().await;
    assert_eq!(b.mark().kind, Kind::Continue);
    assert!(b.got("codex", 2).contains(r#""가.txt""#));
}

/// 바꾼 것을 되돌린 뒤에는 되돌렸다고 알리고 처음 상태에서 다시 계획한다
#[tokio::test(flavor = "multi_thread")]
async fn after_an_undo_the_next_ai_knows_it() {
    let b = Bench::new(
        "undone",
        &[
            ("claude", "계획\n답\n쓰다한도 가.txt\n"),
            ("codex", "계획\n"),
        ],
    );
    b.first().await;
    b.core.revert(&b.id, None).await.unwrap();
    assert_eq!(b.file("가.txt"), "");
    let r = b.core.resume(&b.id).unwrap();
    assert_eq!((r.kind, r.state), (Kind::Continue, State::Reverted));
    b.core.submit(b.hand(ServiceId::Codex), None, None).unwrap();
    b.waiting().await;
    let got = b.got("codex", 1);
    assert!(got.contains("앞 변경을 되돌렸어요"), "{got}");
}

/// 같은 AI 로 이어 해도 남은 일만 한다. 이 대화의 AI 는 바뀌지 않는다
#[tokio::test(flavor = "multi_thread")]
async fn the_same_ai_continues_too() {
    let b = Bench::new(
        "same",
        &[("claude", "계획\n답\n쓰다한도 가.txt\n한도\n계획\n")],
    );
    b.first().await;
    b.core
        .submit(b.hand(ServiceId::Claude), None, None)
        .unwrap();
    b.waiting().await;
    assert!(b.got("claude", 5).contains(r#""가.txt""#));
    let last = b.msgs().into_iter().rfind(|m| m.title.starts_with("나 "));
    assert_eq!(last.unwrap().body, "이어 하기");
    assert!(b.core.chat_ai(&b.id).is_none());
}

/// 다른 자리의 카드는 받지 않고, 저장하지 못하면 대화가 그대로다
#[tokio::test(flavor = "multi_thread")]
async fn a_wrong_card_or_a_failed_save_changes_nothing() {
    use std::os::unix::fs::PermissionsExt;
    let b = Bench::new("refuse", &[("claude", "계획\n답\n쓰다한도 가.txt\n")]);
    b.first().await;
    let before = b.msgs();
    let mut wrong = b.hand(ServiceId::Codex);
    wrong.handoff = Some(Handoff {
        card: 0,
        auto: false,
    });
    assert!(b.core.submit(wrong, None, None).is_err());
    assert_eq!(b.msgs(), before);
    let data = b.root.join("data");
    let mode = |m| std::fs::set_permissions(&data, std::fs::Permissions::from_mode(m)).unwrap();
    mode(0o500);
    let failed = b.core.submit(b.hand(ServiceId::Codex), None, None);
    mode(0o700);
    assert!(failed.is_err());
    assert_eq!(b.msgs(), before);
    assert!(b.core.chat_ai(&b.id).is_none() && !b.core.is_running(&b.id));
}

/// 후보: 걸린 AI 와 이 일에서 걸린 AI 는 빼고, 메신저 일에는 Codex 를 내지 않는다
#[tokio::test(flavor = "multi_thread")]
async fn offers_skip_used_up_ais() {
    let b = Bench::new(
        "offers",
        &[
            ("claude", "계획\n답\n쓰다한도 가.txt\n"),
            ("codex", "한도\n"),
        ],
    );
    b.first().await;
    let ids = |b: &Bench| -> Vec<ServiceId> {
        b.core.offers(&b.id).into_iter().map(|(s, _)| s).collect()
    };
    assert_eq!(ids(&b), [ServiceId::Codex, ServiceId::Gemini]);
    b.core.submit(b.hand(ServiceId::Codex), None, None).unwrap();
    b.idle().await;
    assert_eq!(
        ids(&b),
        [ServiceId::Gemini],
        "Claude Code 도 아직 안 풀렸다"
    );
}

// ── 자동으로 넘기기 ─────────────────────────────────

fn auto(b: &Bench, card: usize) -> Ask {
    Ask {
        handoff: Some(Handoff { card, auto: true }),
        ..b.ask(ServiceId::Codex, "")
    }
}

/// 고른 AI 를 확인하는 동안 자리를 쥐고, 그동안 온 요청은 대기열에 선다. 넘긴 뒤 또 걸리면 다시 넘기지 않는다
#[tokio::test(flavor = "multi_thread")]
async fn auto_holds_the_place_and_happens_once() {
    let b = Bench::new(
        "auto",
        &[
            ("claude", "계획\n답\n쓰다한도 가.txt\n"),
            ("codex", "계획\n쓰다한도 나.txt\n"),
        ],
    );
    b.pref("auto_handoff", serde_json::json!("Codex"));
    b.core
        .submit(b.ask(ServiceId::Claude, ASK), None, None)
        .unwrap();
    let held = || {
        if b.core
            .live(&b.id)
            .is_some_and(|l| l.status == Status::Waiting)
        {
            b.core.confirm(&b.id, true, false, false, false);
        }
        b.core.handing(&b.id).is_some()
    };
    assert!(until(held).await, "{:#?}", b.titles());
    tokio::time::sleep(Duration::from_millis(300)).await;
    let h = b.core.handing(&b.id).unwrap();
    assert!(b.core.is_running(&b.id));
    assert_eq!(b.core.live(&b.id).unwrap().handing, Some("Codex"));
    assert!(!b.seen.0.lock().unwrap().iter().any(|k| k == "done"));
    let next = b
        .core
        .send_or_queue(b.ask(ServiceId::Claude, "다음 일"), None, None);
    assert!(matches!(next, Ok(Sent::Queued)));
    b.core
        .hand_over(&b.id, h.seq, Ok((auto(&b, h.card), None, None)));
    b.waiting().await;
    assert!(b.mark().auto && b.mark().autoed);
    let last = b.msgs().into_iter().rfind(|m| m.title.starts_with("나 "));
    assert_eq!(last.unwrap().body, "Codex 로 이어 하기 (자동)");
    b.pref("auto_handoff", serde_json::json!("Gemini CLI"));
    b.pass().await;
    assert_eq!(b.card().auto_failed, Some(Why::Once));
}

/// 확인 중에 취소하거나 설정을 바꾸면 넘기지 않는다. 늦게 온 확인 결과는 버린다
#[tokio::test(flavor = "multi_thread")]
async fn auto_stops_when_cancelled_or_changed() {
    for cancel in [true, false] {
        let b = Bench::new(
            if cancel { "cancel" } else { "changed" },
            &[("claude", "한도\n")],
        );
        b.pref("auto_handoff", serde_json::json!("Codex"));
        b.core
            .submit(b.ask(ServiceId::Claude, ASK), None, None)
            .unwrap();
        assert!(until(|| b.core.handing(&b.id).is_some()).await);
        let h = b.core.handing(&b.id).unwrap();
        if cancel {
            b.core.stop(&b.id);
            assert!(!b.core.is_running(&b.id));
        } else {
            b.pref("auto_handoff", serde_json::Value::Null);
        }
        b.core
            .hand_over(&b.id, h.seq, Ok((auto(&b, h.card), None, None)));
        assert!(!b.core.is_running(&b.id));
        assert_eq!(b.count(HANDOFF), 0);
        assert_eq!(b.card().auto_failed, None);
        assert!(b.core.resume(&b.id).is_some(), "카드에서 고를 수 있다");
    }
}

/// 연결이 끊겼으면 까닭을 카드에 남기고 실패로 알린다
#[tokio::test(flavor = "multi_thread")]
async fn auto_leaves_the_reason_when_it_cannot() {
    let b = Bench::new("gone", &[("claude", "한도\n")]);
    b.pref("auto_handoff", serde_json::json!("Codex"));
    b.core
        .submit(b.ask(ServiceId::Claude, ASK), None, None)
        .unwrap();
    assert!(until(|| b.core.handing(&b.id).is_some()).await);
    let h = b.core.handing(&b.id).unwrap();
    b.core.hand_over(&b.id, h.seq, Err(Why::Gone));
    assert_eq!(b.card().auto_failed, Some(Why::Gone));
    assert_eq!(b.card().auto_to.as_deref(), Some("Codex"));
    assert!(b.seen.0.lock().unwrap().iter().any(|k| k == "done"));
}

/// 메신저가 맡긴 일과 풀리는 시각을 모르는 한도는 자동으로 넘기지 않는다. 직접 넘기면 제한이 남는다
#[tokio::test(flavor = "multi_thread")]
async fn auto_never_takes_messenger_work_or_unknown_limits() {
    let b = Bench::new("messenger", &[("claude", "한도\n"), ("gemini", "답\n")]);
    b.pref("auto_handoff", serde_json::json!("Codex"));
    let mut a = b.ask(ServiceId::Claude, ASK);
    a.source = Source::Messenger;
    a.readonly = true;
    b.core.submit(a, None, None).unwrap();
    b.idle().await;
    assert_eq!(b.card().auto_failed, Some(Why::Source));
    assert!(b.card().readonly);
    assert!(b.core.submit(b.hand(ServiceId::Codex), None, None).is_err());
    let mut hand = b.hand(ServiceId::Gemini);
    hand.web = true;
    b.core.submit(hand, None, None).unwrap();
    b.idle().await;
    let m = b.mark();
    assert!(m.readonly && m.source == Source::Messenger, "{m:?}");

    // 메신저로 시작한 대화는 직접 이어 써도 앞 기록이 함께 가므로 묻는다(이슈 482)
    let b = Bench::new("messenger-then", &[("claude", "답\n한도\n")]);
    b.pref("auto_handoff", serde_json::json!("Codex"));
    let mut a = b.ask(ServiceId::Claude, ASK);
    a.source = Source::Messenger;
    b.core.submit(a, None, None).unwrap();
    b.idle().await;
    b.first().await;
    assert_eq!(b.card().auto_failed, Some(Why::Source));

    let b = Bench::new("unknown", &[("claude", "한도\n")]);
    b.reset_at(None);
    b.pref("auto_handoff", serde_json::json!("Codex"));
    b.first().await;
    assert_eq!(b.card().auto_failed, Some(Why::Unknown));
}

/// 다시 보내기로도 메신저 일을 Codex 에 넘기지 못한다
#[tokio::test(flavor = "multi_thread")]
async fn messenger_work_never_reaches_codex_by_resending() {
    let b = Bench::new(
        "messenger-again",
        &[("claude", "한도\n"), ("gemini", "답\n")],
    );
    let mut a = b.ask(ServiceId::Claude, ASK);
    a.source = Source::Messenger;
    a.readonly = true;
    b.core.submit(a, None, None).unwrap();
    b.idle().await;
    b.core
        .submit(b.hand(ServiceId::Gemini), None, None)
        .unwrap();
    b.idle().await;
    let again = |service| Ask {
        rewind: Some(Rewind {
            index: 0,
            body: None,
        }),
        ..b.ask(service, ASK)
    };
    let before = b.titles();
    assert!(b.core.submit(again(ServiceId::Codex), None, None).is_err());
    assert_eq!(b.titles(), before);
    b.core.submit(again(ServiceId::Gemini), None, None).unwrap();
    b.idle().await;
    assert!(b.mark().readonly);
}

/// 요청에 붙은 제한은 한도로 끝나든 다른 오류로 끝나든 보통 다시 보내기 뒤에도 남는다
#[tokio::test(flavor = "multi_thread")]
async fn a_requests_limits_stay_however_it_ended() {
    for end in ["한도", "실패"] {
        for (source, readonly) in [
            (Source::Messenger, true),
            (Source::Schedule, true),
            (Source::Kid, false),
        ] {
            let b = Bench::new(
                &format!("limits-{end}-{source:?}"),
                &[("claude", &format!("{end}\n한도\n"))],
            );
            b.pref("auto_handoff", serde_json::json!("Codex"));
            let mut a = b.ask(ServiceId::Claude, ASK);
            a.source = source;
            a.readonly = readonly;
            // 예약은 자동으로 넘길 수 있는 일이라, 끄고 제한만 본다
            if source == Source::Schedule {
                b.pref("auto_handoff", serde_json::Value::Null);
            }
            b.core.submit(a, None, None).unwrap();
            b.idle().await;
            assert!(!b.mark().handed());
            let again = |service| Ask {
                rewind: Some(Rewind {
                    index: 0,
                    body: None,
                }),
                ..b.ask(service, ASK)
            };
            if source == Source::Messenger {
                let before = b.titles();
                assert!(b.core.submit(again(ServiceId::Codex), None, None).is_err());
                assert_eq!(b.titles(), before);
            }
            b.core.submit(again(ServiceId::Claude), None, None).unwrap();
            b.idle().await;
            let card = b.card();
            assert_eq!((card.source, card.readonly), (source, readonly));
            if source != Source::Schedule {
                assert_eq!(card.auto_failed, Some(Why::Source), "{end}");
            }
        }
    }
}

/// 풀리는 시각을 모른 채 넘긴 AI 는 그 일이 끝나면 다음 일에서 되살아나지 않는다
#[tokio::test(flavor = "multi_thread")]
async fn an_ai_for_one_job_does_not_come_back() {
    let b = Bench::new(
        "stale-ai",
        &[
            ("claude", "한도\n한도\n"),
            ("codex", "답\n"),
            ("gemini", "답\n"),
        ],
    );
    b.reset_at(None);
    b.core
        .submit(b.ask(ServiceId::Claude, ASK), None, None)
        .unwrap();
    b.idle().await;
    b.core.submit(b.hand(ServiceId::Codex), None, None).unwrap();
    b.idle().await;
    b.reset_at(Some(now() + 3600));
    b.core
        .submit(b.ask(ServiceId::Claude, "새 일"), None, None)
        .unwrap();
    assert_eq!(b.core.chat_ai(&b.id), None);
    b.idle().await;
    assert_eq!(b.core.chat_ai(&b.id), None);
    b.core
        .submit(b.hand(ServiceId::Gemini), None, None)
        .unwrap();
    b.idle().await;
    assert_eq!(b.core.chat_ai(&b.id).unwrap().service, "Gemini CLI");
}

/// 넘기는 중에 맡긴 요청은 넘기기를 그만두면 멈춘 채로 남아 '지금 보내기'가 보인다
#[tokio::test(flavor = "multi_thread")]
async fn work_queued_while_handing_waits_when_it_is_called_off() {
    for cancel in [true, false] {
        let b = Bench::new(&format!("held-{cancel}"), &[("claude", "한도\n")]);
        b.pref("auto_handoff", serde_json::json!("Codex"));
        b.core
            .submit(b.ask(ServiceId::Claude, ASK), None, None)
            .unwrap();
        assert!(until(|| b.core.handing(&b.id).is_some()).await);
        let h = b.core.handing(&b.id).unwrap();
        b.core
            .send_or_queue(b.ask(ServiceId::Claude, "다음 일"), None, None)
            .unwrap();
        if cancel {
            b.core.stop(&b.id);
        } else {
            b.core.hand_over(&b.id, h.seq, Err(Why::Gone));
        }
        assert!(!b.core.is_running(&b.id));
        assert!(b.core.queued(&b.id).held);
    }
}

/// 자동으로 이어받은 AI 가 다른 까닭으로 실패하면 '넘기지 못했다'고 하지 않는다
#[tokio::test(flavor = "multi_thread")]
async fn a_failure_after_taking_over_is_not_a_failed_handover() {
    for (end, limited) in [("실패", false), ("한도", true)] {
        let b = Bench::new(
            &format!("took-{limited}"),
            &[("claude", "한도\n"), ("codex", &format!("{end}\n"))],
        );
        b.pref("auto_handoff", serde_json::json!("Codex"));
        b.core
            .submit(b.ask(ServiceId::Claude, ASK), None, None)
            .unwrap();
        assert!(until(|| b.core.handing(&b.id).is_some()).await);
        let h = b.core.handing(&b.id).unwrap();
        let a = Ask {
            handoff: Some(Handoff {
                card: h.card,
                auto: true,
            }),
            ..b.ask(ServiceId::Codex, "")
        };
        b.core.hand_over(&b.id, h.seq, Ok((a, None, None)));
        b.idle().await;
        let got = b.core.auto_outcome(&b.id).unwrap();
        assert_eq!((got.took, got.limited), (true, limited));
        assert_eq!(
            (got.from.as_str(), got.ai.as_deref().unwrap()),
            ("Claude Code", "Codex")
        );
        if limited {
            // 같은 AI 라서가 아니라 이미 한 번 넘겨서다
            assert_eq!(b.card().auto_failed, Some(Why::Once));
            assert_eq!(b.core.resting(&b.id)[0].0, "Claude Code");
        }
    }
}

/// 먼저 멈춘 AI 가 풀리는 시각은 지금 고른 계정 것만: AI 마다 한 줄이고, 버튼이 나온 AI 는 뺀다
#[tokio::test(flavor = "multi_thread")]
async fn resting_follows_the_picked_account() {
    let b = Bench::new(
        "resting",
        &[("claude", "한도\n한도\n"), ("codex", "한도\n")],
    );
    let accounts = || calcifer_core::accounts::Accounts::open(&b.root.join("data"));
    let more = |name| accounts().add(ServiceId::Claude, name).unwrap().id.clone();
    let (second, third) = (more("둘째"), more("셋째"));
    b.core
        .submit(b.ask(ServiceId::Claude, ASK), None, None)
        .unwrap();
    b.idle().await;
    let mut h = b.hand(ServiceId::Claude);
    h.account = Some(second.clone());
    b.core.submit(h, None, None).unwrap();
    b.idle().await;
    b.core.submit(b.hand(ServiceId::Codex), None, None).unwrap();
    b.idle().await;
    let names = || -> Vec<String> {
        let got = b.core.resting(&b.id);
        got.into_iter().map(|r| r.0).collect()
    };
    assert_eq!(names(), ["Claude Code"]);
    b.pref("accounts", serde_json::json!({ "Claude Code": second }));
    assert_eq!(names(), ["Claude Code"]);
    b.pref("accounts", serde_json::json!({ "Claude Code": third }));
    assert!(names().is_empty());
    assert!(
        b.core
            .offers(&b.id)
            .iter()
            .any(|o| o.0 == ServiceId::Claude)
    );
}

/// 멈춘 대기열에 남은 계획 수정은 그사이 돈 예약의 제한을 물려받지 않는다
#[tokio::test(flavor = "multi_thread")]
async fn a_held_revision_does_not_take_another_requests_limits() {
    let b = Bench::new("held-revise", &[("claude", "답\n계획\n")]);
    let mut a = b.ask(ServiceId::Claude, "예약한 일");
    a.source = Source::Schedule;
    a.readonly = true;
    b.core.submit(a, None, None).unwrap();
    b.idle().await;
    let mut late = b.ask(ServiceId::Claude, "제목만 바꿔 줘");
    late.revise = true;
    b.core.submit(late, None, None).unwrap();
    b.waiting().await;
    assert_eq!(b.count(HANDOFF), 1, "예약에만 있어요: {:#?}", b.titles());
    b.core.stop(&b.id);
    b.idle().await;
}

/// 읽기만으로 보낸 요청은 읽기만 폴더에서 멈췄어도 그 제한이 남는다. 폴더 설정만이면 남기지 않는다
#[tokio::test(flavor = "multi_thread")]
async fn a_readonly_request_stays_readonly_after_the_folder_is_unlocked() {
    for own in [true, false] {
        let b = Bench::new(&format!("lock-{own}"), &[("claude", "한도\n")]);
        let mut a = b.ask(ServiceId::Claude, ASK);
        a.readonly = own;
        a.locked = true;
        b.core.submit(a, None, None).unwrap();
        b.idle().await;
        assert_eq!(b.card().readonly, own);
    }
}

/// 직접 넘겨받은 계획을 거절한 뒤에는 앞 카드로 저절로 넘어가지 않는다
#[tokio::test(flavor = "multi_thread")]
async fn auto_does_not_fire_after_a_declined_plan() {
    let b = Bench::new(
        "no-refire",
        &[
            ("claude", "계획\n답\n쓰다한도 가.txt\n"),
            ("codex", "계획\n"),
        ],
    );
    b.first().await;
    b.core.submit(b.hand(ServiceId::Codex), None, None).unwrap();
    b.waiting().await;
    b.pref("auto_handoff", serde_json::json!("Gemini CLI"));
    b.core.confirm(&b.id, false, false, false, false);
    b.idle().await;
    assert!(b.core.handing(&b.id).is_none());
    assert_eq!(b.card().auto_failed, None);
}
