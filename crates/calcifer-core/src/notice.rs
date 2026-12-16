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

/// 엔진이 알린 일(`kind`: "done" 끝남 · "ask" 확인 필요)로 알림을 정한다.
/// Calcifer 창을 보고 있으면(`focused`) 화면에서 바로 보이므로 띄우지 않는다.
pub fn notice(
    kind: &str,
    title: &str,
    status: Status,
    focused: bool,
    prefs: NoticePrefs,
) -> Option<Notice> {
    if focused {
        return None;
    }
    let body = match kind {
        "ask" if prefs.ask => crate::tr!("변경을 시작할지 확인해 주세요."),
        "done" if prefs.done && status == Status::Failed => {
            crate::tr!("요청이 실패했어요. 열어서 이유를 확인해 주세요.")
        }
        "done" if prefs.done => crate::tr!("답이 왔어요."),
        _ => return None,
    };
    let shown = if prefs.name { title } else { "" };
    let mut title: String = shown.trim().chars().take(40).collect();
    if title.is_empty() {
        title = "Calcifer".into();
    }
    Some(Notice {
        title,
        body: body.into(),
    })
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
        let n = notice("ask", "가게 홈페이지", Status::Waiting, false, ON).unwrap();
        assert_eq!(n.title, "가게 홈페이지");
        assert_eq!(n.body, "변경을 시작할지 확인해 주세요.");
        assert_eq!(
            notice("done", "a", Status::Unread, false, ON).unwrap().body,
            "답이 왔어요."
        );
        assert!(
            notice("done", "a", Status::Failed, false, ON)
                .unwrap()
                .body
                .starts_with("요청이 실패했어요")
        );
        assert_eq!(notice("done", "a", Status::Unread, true, ON), None);
        assert_eq!(notice("live", "a", Status::Running, false, ON), None);
    }

    #[test]
    fn notice_respects_switches_and_long_titles() {
        let off_done = NoticePrefs { done: false, ..ON };
        assert_eq!(notice("done", "a", Status::Unread, false, off_done), None);
        assert!(notice("ask", "a", Status::Waiting, false, off_done).is_some());
        let off_ask = NoticePrefs { ask: false, ..ON };
        assert_eq!(notice("ask", "a", Status::Waiting, false, off_ask), None);
        let long = "가".repeat(60);
        assert_eq!(
            notice("done", &long, Status::Unread, false, ON)
                .unwrap()
                .title
                .chars()
                .count(),
            40
        );
        assert_eq!(
            notice("done", " ", Status::Unread, false, ON)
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
