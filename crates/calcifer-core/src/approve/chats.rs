//! 휴대폰에 보일 대화 목록과 내용(이슈 399). 읽기만 한다. 기록에 남기지 않는 대화는 싣지 않는다.

use crate::run::{Calcifer, Status};
use crate::store::Session;
use crate::view;
use serde::Serialize;

use super::Asking;

/// 목록에 싣는 대화 수(최근 것부터)
pub const CHATS: usize = 50;
/// 대화 하나에 싣는 글 수(마지막 것부터)
const LINES: usize = 40;

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Chat {
    pub id: String,
    pub title: String,
    pub folder: String,
    pub status: Status,
    /// 진행 중일 때: 지금 단계 이름과 몇 번째인지
    pub stage: Option<String>,
    pub step: usize,
    pub steps: usize,
    /// 마지막 활동(유닉스 초, 모르면 0)
    pub updated: u64,
}

/// 글 하나. `html` 은 엔진이 마크다운에서 만든 것(원문 태그는 글자로 바뀌어 있다)
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Line {
    /// mine · answer · plan · summary · error · limit
    pub kind: &'static str,
    pub text: String,
    pub html: Option<String>,
    /// 내 요청의 첨부 이름, 변경 요약의 파일 경로
    pub files: Vec<String>,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Thread {
    pub chat: Chat,
    pub lines: Vec<Line>,
    /// 앞에 더 있는지
    pub more: bool,
    /// 지금 기다리는 확인
    pub ask: Option<Asking>,
}

/// 폴더 이름만(전체 경로는 보내지 않는다)
pub(crate) fn folder_label(folder: &str) -> String {
    std::path::Path::new(folder)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| folder.to_string())
}

fn chat(core: &Calcifer, s: &Session) -> Chat {
    let live = core.live(&s.id);
    Chat {
        id: s.id.clone(),
        title: s.title.clone(),
        folder: folder_label(&s.folder),
        status: core.status_of(s),
        stage: live.as_ref().map(|l| l.stage.clone()),
        step: live.as_ref().map_or(0, |l| l.step),
        steps: live.as_ref().map_or(0, |l| l.steps),
        updated: s.updated(),
    }
}

/// 손이 필요한 것(확인 → 진행 중)을 위로, 나머지는 최근 것부터
pub fn list(core: &Calcifer) -> Vec<Chat> {
    let st = core.store.lock().unwrap();
    let mut out: Vec<Chat> = st
        .sessions
        .iter()
        .filter(|s| !s.secret() && !s.messages.is_empty())
        .map(|s| chat(core, s))
        .collect();
    let rank = |c: &Chat| match c.status {
        Status::Waiting => 0,
        Status::Running | Status::Queued => 1,
        _ => 2,
    };
    out.sort_by(|a, b| rank(a).cmp(&rank(b)).then(b.updated.cmp(&a.updated)));
    out.truncate(CHATS);
    out
}

pub fn thread(core: &Calcifer, id: &str) -> Option<Thread> {
    // 확인 번호를 글보다 먼저 읽는다. 그사이 계획이 바뀌면 번호가 옛것이라 답이 거절된다(반대 순서면 보지 않은 계획에 답한다)
    let ask = core.asking().into_iter().find(|a| a.id == id);
    let st = core.store.lock().unwrap();
    let s = st.get(id).filter(|s| !s.secret())?;
    // 뒤에서부터 보낼 만큼만 바꾼다. 휴대폰마다 3초에 한 번 부르고 그동안 기록 잠금을 쥔다(코드 리뷰)
    let mut found = s.messages.iter().rev().filter_map(line);
    let mut lines: Vec<Line> = found.by_ref().take(LINES).collect();
    let more = found.next().is_some();
    lines.reverse();
    Some(Thread {
        chat: chat(core, s),
        lines,
        more,
        ask,
    })
}

/// 휴대폰에 보일 글만. 작업 내역·역할별 보고서·안내는 컴퓨터에서 본다
fn line(m: &crate::store::Message) -> Option<Line> {
    let v = view::view(m);
    let (text, files) = match v.kind {
        "mine" => (v.body, v.files.into_iter().map(|f| f.name).collect()),
        "answer" | "plan" | "error" => (String::new(), vec![]),
        "summary" => (v.head, v.changes.into_iter().map(|c| c.path).collect()),
        "limit" => (String::new(), vec![]),
        _ => return None,
    };
    // 직접 멈춘 것에 '끝내지 못했어요' 제목을 붙이지 않는다(이슈 469)
    let stopped = v.fault.as_ref().is_some_and(|f| f.cause == "stop");
    Some(Line {
        kind: if stopped { "answer" } else { v.kind },
        text,
        html: v.html,
        files,
    })
}
