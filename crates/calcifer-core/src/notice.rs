//! 컴퓨터 알림 글과 Dock 숫자(#122). 띄우는 일은 앱(src-tauri)이 하고, 무엇을 띄울지만 여기서 정한다.

use crate::run::Status;

/// 알림 한 개. 제목은 대화 이름(끄면 Calcifer), 본문은 사용자가 할 일.
#[derive(Debug, PartialEq, Eq)]
pub struct Notice {
    pub title: String,
    pub body: String,
}

/// 설정 › 일반의 알림 스위치(기본 둘 다 켜짐).
#[derive(Debug, Clone, Copy)]
pub struct NoticePrefs {
    pub done: bool,
    pub ask: bool,
    /// 알림 제목에 대화 이름을 보일지. 이름은 기본으로 첫 요청 글이라 잠금 화면에 보일 수 있다
    pub name: bool,
}

/// 엔진이 알린 일(`kind`: "done" 끝남 · "ask" 확인 필요 · "handed" 자동으로 넘김)로 알림을 정한다.
/// `auto` 는 한도에 걸려 자동으로 넘겼거나 넘기려던 AI 이름(이슈 481).
/// Calcifer 창을 보고 있으면(`focused`) 화면에서 바로 보이므로 띄우지 않는다.
pub fn notice(
    kind: &str,
    title: &str,
    status: Status,
    focused: bool,
    prefs: NoticePrefs,
    auto: Option<&str>,
) -> Option<Notice> {
    if focused {
        return None;
    }
    let body: String = match kind {
        "ask" if prefs.ask => crate::tr!("변경을 시작할지 확인해 주세요.").into(),
        "handed" if prefs.done => {
            crate::tr!("사용량을 다 써서 {ai} 가 이어받았어요.", ai = auto?)
        }
        "done" if prefs.done && status == Status::Failed && auto.is_some() => crate::tr!(
            "사용량을 다 써서 멈췄어요. {ai} 로 넘기지 못했어요.",
            ai = auto?
        ),
        "done" if prefs.done && status == Status::Failed => {
            crate::tr!("요청이 실패했어요. 열어서 이유를 확인해 주세요.").into()
        }
        "done" if prefs.done => crate::tr!("답이 왔어요.").into(),
        _ => return None,
    };
    let shown = if prefs.name { title } else { "" };
    let mut title: String = shown.trim().chars().take(40).collect();
    if title.is_empty() {
        title = "Calcifer".into();
    }
    Some(Notice { title, body })
}

/// Dock 숫자: 사용자가 봐 줘야 하는 대화(확인 대기·새 답·실패) 수.
pub fn badge(statuses: impl IntoIterator<Item = Status>) -> i64 {
    statuses
        .into_iter()
        .filter(|s| matches!(s, Status::Waiting | Status::Unread | Status::Failed))
        .count() as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    const ON: NoticePrefs = NoticePrefs {
        done: true,
        ask: true,
        name: true,
    };

    #[test]
    fn notice_words_for_each_kind_only_when_not_looking() {
        let n = notice("ask", "가게 홈페이지", Status::Waiting, false, ON, None).unwrap();
        assert_eq!(n.title, "가게 홈페이지");
        assert_eq!(n.body, "변경을 시작할지 확인해 주세요.");
        assert_eq!(
            notice("done", "a", Status::Unread, false, ON, None)
                .unwrap()
                .body,
            "답이 왔어요."
        );
        assert!(
            notice("done", "a", Status::Failed, false, ON, None)
                .unwrap()
                .body
                .starts_with("요청이 실패했어요")
        );
        assert_eq!(notice("done", "a", Status::Unread, true, ON, None), None);
        assert_eq!(notice("live", "a", Status::Running, false, ON, None), None);
    }

    /// 자동으로 넘긴 결과(이슈 481)
    #[test]
    fn notice_tells_who_took_over() {
        let body = |kind, status| {
            notice(kind, "a", status, false, ON, Some("Codex"))
                .unwrap()
                .body
        };
        assert_eq!(
            body("handed", Status::Running),
            "사용량을 다 써서 Codex 가 이어받았어요."
        );
        assert_eq!(
            body("done", Status::Failed),
            "사용량을 다 써서 멈췄어요. Codex 로 넘기지 못했어요."
        );
        assert_eq!(body("done", Status::Unread), "답이 왔어요.");
    }

    #[test]
    fn notice_respects_switches_and_long_titles() {
        let off_done = NoticePrefs { done: false, ..ON };
        assert_eq!(
            notice("done", "a", Status::Unread, false, off_done, None),
            None
        );
        assert!(notice("ask", "a", Status::Waiting, false, off_done, None).is_some());
        let off_ask = NoticePrefs { ask: false, ..ON };
        assert_eq!(
            notice("ask", "a", Status::Waiting, false, off_ask, None),
            None
        );
        let long = "가".repeat(60);
        assert_eq!(
            notice("done", &long, Status::Unread, false, ON, None)
                .unwrap()
                .title
                .chars()
                .count(),
            40
        );
        assert_eq!(
            notice("done", " ", Status::Unread, false, ON, None)
                .unwrap()
                .title,
            "Calcifer"
        );
    }

    #[test]
    fn notice_hides_conversation_name_when_switched_off() {
        let no_name = NoticePrefs { name: false, ..ON };
        let n = notice(
            "done",
            "고객 계약서 금액 정리",
            Status::Unread,
            false,
            no_name,
            None,
        )
        .unwrap();
        assert_eq!(n.title, "Calcifer");
        assert_eq!(n.body, "답이 왔어요.");
    }

    #[test]
    fn badge_counts_what_needs_a_look() {
        use Status::*;
        assert_eq!(badge([Waiting, Unread, Failed, Running, Idle, Queued]), 3);
        assert_eq!(badge([]), 0);
    }
}
