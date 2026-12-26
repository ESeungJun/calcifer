//! 일하는 중에 다음 요청 맡겨 두기(이슈 208). 대화마다 대기열을 메모리에 두고,
//! 지금 일이 잘 끝나면 맨 앞을 보낸다. 실패·중지면 보내지 않고 멈춰 사용자가 고르게 한다.
//!
//! 잠금 순서는 언제나 `runs` → `queue` 다. '도는 중인지 보고 넣기'와 '끝내고 다음 꺼내기'가
//! 같은 `runs` 잠금 안에서 일어나야, 끝나는 순간에 넣은 요청이 아무도 보내지 않은 채 남지 않는다.

use super::{AfterChange, Ask, Calcifer, Remember};
use crate::tr;
use serde::Serialize;
use std::collections::VecDeque;
use std::sync::Arc;

/// 대화 하나에 맡겨 둘 수 있는 요청 수
pub const QUEUE_MAX: usize = 5;

/// 맡겨 둔 요청(보낼 때 그대로 `submit` 에 넘긴다)
pub(super) struct Queued {
    ask: Ask,
    remember: Option<Remember>,
    after: Option<AfterChange>,
    /// 계획 수정(이슈 483): 대기열이 멈춰 있어도 이 요청은 바로 이어 보낸다
    revise: bool,
}

/// 대화 하나의 대기열. `held` 면 앞 일이 실패·중지돼 저절로 보내지 않는다
#[derive(Default)]
pub(super) struct Waiting {
    items: VecDeque<Queued>,
    held: bool,
    /// '바로 보내기'(이슈 259): 지금 일을 멈춘 뒤 멈추지 않고 맨 앞을 이어 보낸다
    jump: bool,
}

/// 고치려고 꺼낸 요청(이슈 259): 입력창에 다시 넣을 글과 첨부
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Taken {
    pub text: String,
    pub files: Vec<String>,
}

/// 화면에 보일 대기열(글과 첨부 수)
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct QueueView {
    pub items: Vec<QueuedItem>,
    pub held: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct QueuedItem {
    pub text: String,
    pub files: usize,
}

/// `send_or_queue` 결과
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Sent {
    /// 바로 보냈다
    Now,
    /// 지금 일이 끝나면 보낸다
    Queued,
}

impl Calcifer {
    /// 보내기. 이 대화가 일하는 중이면 대기열에 넣는다(다시 보내기·판 바꾸기는 넣지 않고 막는다).
    pub fn send_or_queue(
        self: &Arc<Self>,
        ask: Ask,
        remember: Option<Remember>,
        after: Option<AfterChange>,
    ) -> Result<Sent, String> {
        {
            let runs = self.runs.lock().unwrap();
            if runs.contains_key(&ask.id) {
                if ask.rewind.is_some() {
                    return Err(tr!("이 대화는 아직 작업 중이에요.").into());
                }
                let mut queue = self.queue.lock().unwrap();
                let w = queue.entry(ask.id.clone()).or_default();
                if w.items.len() >= QUEUE_MAX {
                    return Err(tr!(
                        "맡겨 둔 요청이 {QUEUE_MAX}개라 더 넣을 수 없어요. 앞 요청이 끝난 뒤 보내 주세요.",
                        QUEUE_MAX
                    ));
                }
                let id = ask.id.clone();
                w.items.push_back(Queued {
                    ask,
                    remember,
                    after,
                    revise: false,
                });
                drop(queue);
                drop(runs);
                self.emit(&id, "messages");
                return Ok(Sent::Queued);
            }
        }
        self.submit(ask, remember, after).map(|()| Sent::Now)
    }

    /// 계획 수정(이슈 483): 변경 확인을 기다리는 중에 적은 글이다. 지금 계획은 바꾸지 않고 접고, 그 글을
    /// 맡겨 둔 다른 요청보다 먼저 이어 보낸다. 그사이 답이 정해졌으면 보통 보내기와 같다(대기열로).
    /// 멈춰 둔 대기열은 멈춘 채로 둔다. '믿고 맡기기'여도 고친 계획은 다시 보여 준다: 고쳤는지 보려고 적은 글이다.
    pub fn revise(
        self: &Arc<Self>,
        mut ask: Ask,
        remember: Option<Remember>,
        after: Option<AfterChange>,
    ) -> Result<Sent, String> {
        let id = ask.id.clone();
        let tx = {
            let mut runs = self.runs.lock().unwrap();
            match runs.get_mut(&id).and_then(|r| r.confirm.take()) {
                Some(tx) => {
                    let mut queue = self.queue.lock().unwrap();
                    let w = queue.entry(id.clone()).or_default();
                    ask.trust = false;
                    ask.revise = true;
                    ask.guide = [ask.guide.as_str(), crate::engine::REVISE_GUIDE]
                        .join("\n")
                        .trim()
                        .into();
                    w.items.push_front(Queued {
                        ask,
                        remember,
                        after,
                        revise: true,
                    });
                    tx
                }
                None => {
                    drop(runs);
                    // 그사이 답이 정해졌으면 계획 수정이 아니라 보통 요청이다
                    ask.revise = false;
                    return self.send_or_queue(ask, remember, after);
                }
            }
        };
        let _ = tx.send(super::Answer {
            revise: true,
            ..Default::default()
        });
        self.emit(&id, "messages");
        Ok(Sent::Now)
    }

    /// 화면에 보일 대기열. 없으면 빈 것
    pub fn queued(&self, id: &str) -> QueueView {
        let queue = self.queue.lock().unwrap();
        queue
            .get(id)
            .map(|w| QueueView {
                items: w
                    .items
                    .iter()
                    .map(|q| QueuedItem {
                        text: q.ask.text.clone(),
                        files: q.ask.files.len(),
                    })
                    .collect(),
                held: w.held,
            })
            .unwrap_or_default()
    }

    /// 맡겨 둔 요청 하나를 뺀다(index 는 0부터).
    pub fn queue_remove(&self, id: &str, index: usize) -> Result<(), String> {
        {
            let mut queue = self.queue.lock().unwrap();
            let w = queue.get_mut(id).ok_or(tr!("맡겨 둔 요청이 없어요."))?;
            if w.items.remove(index).is_none() {
                return Err(tr!("그 요청을 찾지 못했어요.").into());
            }
            if w.items.is_empty() {
                queue.remove(id);
            }
        }
        self.emit(id, "messages");
        Ok(())
    }

    /// 맡겨 둔 요청 하나를 꺼내 돌려준다(고치기, 이슈 259). index 가 없으면 마지막 것
    pub fn queue_take(&self, id: &str, index: Option<usize>) -> Result<Taken, String> {
        let got = {
            let mut queue = self.queue.lock().unwrap();
            let w = queue.get_mut(id).ok_or(tr!("맡겨 둔 요청이 없어요."))?;
            let i = index.unwrap_or(w.items.len().saturating_sub(1));
            let q = w.items.remove(i).ok_or(tr!("그 요청을 찾지 못했어요."))?;
            if w.items.is_empty() {
                queue.remove(id);
            }
            Taken {
                text: q.ask.text,
                files: q
                    .ask
                    .files
                    .iter()
                    .map(|(p, _)| p.display().to_string())
                    .collect(),
            }
        };
        self.emit(id, "messages");
        Ok(got)
    }

    /// '바로 보내기'로 지금 일을 멈추는 중인지(이슈 326). 멈춘 이유를 실패처럼 말하지 않으려고 본다
    pub(crate) fn jumping(&self, id: &str) -> bool {
        self.queue.lock().unwrap().get(id).is_some_and(|w| w.jump)
    }

    /// 맡겨 둔 요청 하나를 맨 앞으로 당겨 바로 보낸다(이슈 259). 일하는 중이면 지금 일을 멈추고,
    /// 멈춘 뒤 대기열을 세우지 않고 그 요청부터 이어 보낸다.
    pub fn queue_now(self: &Arc<Self>, id: &str, index: usize) -> Result<(), String> {
        let running = {
            let runs = self.runs.lock().unwrap();
            let mut queue = self.queue.lock().unwrap();
            let w = queue.get_mut(id).ok_or(tr!("맡겨 둔 요청이 없어요."))?;
            let q = w
                .items
                .remove(index)
                .ok_or(tr!("그 요청을 찾지 못했어요."))?;
            w.items.push_front(q);
            // 자동으로 넘기는 중이면 멈출 작업이 없다. 넘기기를 취소하고 이 요청부터 보낸다(이슈 481)
            let handing = runs.get(id).is_some_and(|r| r.handing.is_some());
            let running = runs.contains_key(id) && !handing;
            if running {
                w.jump = true;
                w.held = false;
            }
            running
        };
        if running {
            self.stop(id);
            self.emit(id, "messages");
            Ok(())
        } else {
            self.cancel_handing(id);
            self.queue_resume(id)
        }
    }

    /// 멈춘 대기열의 맨 앞을 지금 보낸다. 남은 것은 그 일이 잘 끝나면 이어서 간다.
    pub fn queue_resume(self: &Arc<Self>, id: &str) -> Result<(), String> {
        let next = {
            let mut runs = self.runs.lock().unwrap();
            if runs.contains_key(id) {
                return Err(tr!("이 대화는 아직 작업 중이에요.").into());
            }
            let mut queue = self.queue.lock().unwrap();
            let w = queue.get_mut(id).ok_or(tr!("맡겨 둔 요청이 없어요."))?;
            w.held = false;
            let next = w.items.pop_front().ok_or(tr!("맡겨 둔 요청이 없어요."))?;
            if w.items.is_empty() {
                queue.remove(id);
            }
            // 꺼내는 잠금 안에서 자리를 잡는다(그사이 다른 보내기가 끼어들지 않게)
            runs.insert(id.to_string(), super::Run::new());
            next
        };
        self.start_queued(id, next)
    }

    /// 넘기기를 그만두고 자리를 놓을 때: 맡겨 둔 요청은 멈춘 채로 둔다. `runs` 를 쥔 채 부르면 그사이 끼어들지 않는다
    pub(super) fn hold_queue(&self, id: &str) {
        if let Some(w) = self.queue.lock().unwrap().get_mut(id) {
            w.held = true;
        }
    }

    /// 일 하나가 끝났을 때(`runs` 에서 빼는 자리). 잘 끝났으면 다음 요청을 꺼내 자리를 새로 잡아 두고,
    /// 아니면 자리를 놓고 대기열을 멈춘다. 자리를 이어 잡아야 그사이 들어온 보내기가 앞지르지 않는다.
    /// `hold` 를 주면(자동으로 넘기기, 이슈 481) 중지하지 않았을 때 자리를 '넘기는 중'으로 이어 잡고 대기열은 멈춘다.
    /// 돌려주는 값: (사용자가 중지했는지, 보낼 다음 요청)
    pub(super) fn end_run(
        &self,
        id: &str,
        ok: bool,
        hold: Option<super::handoff::Handing>,
    ) -> (bool, Option<Queued>) {
        let mut runs = self.runs.lock().unwrap();
        let stopped = runs
            .remove(id)
            .map(|r| r.stop.is_stopped())
            .unwrap_or(false);
        if let Some(h) = hold.filter(|_| !stopped) {
            runs.insert(id.to_string(), super::Run::handing(h));
        }
        let mut queue = self.queue.lock().unwrap();
        let Some(w) = queue.get_mut(id) else {
            return (stopped, None);
        };
        // '바로 보내기'로 멈춘 것이면 대기열을 세우지 않고 이어 보낸다
        let jump = std::mem::take(&mut w.jump);
        // 계획 수정(이슈 483)은 대기열이 멈춰 있어도 그 요청만 보내고, 나머지는 멈춘 채로 둔다
        let revise = w
            .items
            .front_mut()
            .is_some_and(|q| std::mem::take(&mut q.revise));
        let only = revise && ok && !stopped;
        if !jump && !only && (!ok || stopped || w.held) {
            w.held = true;
            return (stopped, None);
        }
        w.held &= only;
        let next = w.items.pop_front();
        if w.items.is_empty() {
            queue.remove(id);
        }
        if next.is_some() {
            runs.insert(id.to_string(), super::Run::new());
        }
        (stopped, next)
    }

    /// 맡겨 둔 요청을 보내기 직전에 설정을 다시 본다: 폴더 '읽기만'·확인 방식(이슈 418), 도구 연결·사이트·앱
    /// 허락과 스킬·웹 검색(이슈 422), 기억(이슈 449). 허락은 좁히기만 하고 넓히지는 않는다(맡길 때 본 것보다 더 허락하지 않게)
    pub(super) fn narrow_queued(&self, mut ask: Ask) -> Ask {
        let origin = self.store.lock().unwrap().get(&ask.id).map(|s| {
            s.workspace()
                .map(|w| w.1)
                .unwrap_or_else(|| s.folder.clone())
        });
        let guides = crate::folders::Guides::open(self.base.join(crate::folders::FILE));
        if origin.as_deref().is_some_and(|f| guides.readonly_for(f)) {
            ask.locked = true;
        }
        // 기억을 껐거나 지웠으면 따른다(이슈 449). 기억 없이 맡긴 요청(밖에서 온 글 등)에는 새로 붙이지 않는다
        if let Some(book) = &self.memory {
            let book = book.lock().unwrap();
            ask.remember &= book.on;
            ask.recall &= book.on;
            if !ask.taste.is_empty() {
                let own = origin.as_deref().is_some_and(|f| guides.get(f).own_memory);
                ask.taste = book.prompt_for(origin.as_deref(), own);
            }
        }
        let prefs = self.prefs.lock().unwrap().data.clone();
        ask.trust &= prefs.get("confirm").and_then(serde_json::Value::as_str) == Some("trust");
        // 보낼 때(src-tauri 의 send)와 같은 규칙: 정책이 잠근 값이 먼저, 조사 요청은 '웹 검색'을 꺼도 웹을 쓴다
        let policy = crate::policy::current();
        let on = |k: &str| {
            policy.locked(k).unwrap_or_else(|| {
                prefs
                    .get(k)
                    .and_then(serde_json::Value::as_bool)
                    .unwrap_or(true)
                    || (k == "web" && ask.text.starts_with(crate::engine::RESEARCH_PREFIX))
            })
        };
        let (extensions, web) = (on("extensions"), on("web"));
        ask.extensions &= extensions;
        ask.web &= web;
        ask.grants = ask
            .grants
            .narrow(&super::grants::Grants::now(&self.base, &prefs));
        (ask.read_links, ask.write_links) = ask.grants.links(ask.service, &self.base);
        ask
    }

    /// 자리를 잡아 둔 채 꺼낸 요청을 보낸다. 못 보내면(대화가 지워짐 등) 맨 앞에 되돌리고 멈춘다.
    pub(super) fn start_queued(self: &Arc<Self>, id: &str, next: Queued) -> Result<(), String> {
        let Queued {
            ask,
            remember,
            after,
            revise: _,
        } = next;
        let ask = self.narrow_queued(ask);
        // 스킬·에이전트를 껐으면 답이 만든 것을 설치하지도 않는다
        let after = after.filter(|_| ask.extensions);
        let back = ask.clone();
        let (r2, a2) = (remember.clone(), after.clone());
        match self.launch(ask, remember, after) {
            Ok(()) => Ok(()),
            Err(e) => {
                let mut queue = self.queue.lock().unwrap();
                let w = queue.entry(id.to_string()).or_default();
                w.items.push_front(Queued {
                    ask: back,
                    remember: r2,
                    after: a2,
                    revise: false,
                });
                w.held = true;
                drop(queue);
                self.emit(id, "messages");
                Err(e)
            }
        }
    }

    /// 앱을 끝낼 때: 맡겨 둔 요청이 새로 시작하지 않게 비운다.
    pub(super) fn clear_queue(&self) {
        self.queue.lock().unwrap().clear();
    }
}
