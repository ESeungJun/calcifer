//! 보내기 전에 붙이는 것: 첨부 보관, 기억한 취향, 도구 연결, 스킬·에이전트 설치. 엔진 모듈을 엮기만 한다.

use crate::commands::Core;
use calcifer_core::connections::{self, Book as Links};
use calcifer_core::memory::{self, Book, By};
use calcifer_core::run::{AfterChange, Ask, LinkSet, Remember};
use calcifer_core::{attach, extensions, folders, mcpprobe};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// 기억(memory.json). 앱 상태로 하나만 둔다.
pub type Memory = Arc<Mutex<Book>>;

pub struct Kept {
    pub files: Vec<(PathBuf, bool)>,
    pub dirs: Vec<PathBuf>,
    pub note: String,
}

/// 첨부를 앱 데이터 폴더(attachments/<id>/)에 보관한다(원본이 옮겨져도 대화에서 보이게).
pub fn keep_files(core: &Core, files: &[String]) -> Result<Kept, String> {
    if files.is_empty() {
        return Ok(Kept {
            files: vec![],
            dirs: vec![],
            note: String::new(),
        });
    }
    let (ok, problems) = attach::check(files, 0);
    if let Some(p) = problems.first() {
        return Err(p.clone());
    }
    let kept = attach::keep(&ok, &core.base.join(attach::FOLDER))
        .map_err(|e| calcifer_core::tr!("첨부를 보관하지 못해 보내지 않았어요. ({e})", e = e))?;
    Ok(Kept {
        files: kept
            .iter()
            .map(|p| (PathBuf::from(p), attach::is_image(p)))
            .collect(),
        dirs: attach::dirs(&kept).into_iter().map(PathBuf::from).collect(),
        note: attach::describe(&kept),
    })
}

/// 설정에서 글자 목록 하나(없거나 꼴이 다르면 빈 목록)
fn pref_list(core: &Core, key: &str) -> Vec<String> {
    core.prefs
        .lock()
        .unwrap()
        .data
        .get(key)
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default()
}

/// 켜진 도구 연결을 단계에 넘길 꼴로(읽기 단계·쓰기 단계).
fn links(core: &Core, service: calcifer_core::engine::ServiceId) -> (LinkSet, LinkSet) {
    let book = Links::open(core.base.join("connections.json"));
    // 관리자 정책이 도구 연결을 막으면 아무 연결도 넘기지 않는다(이슈 232). 브라우저 연결도 마찬가지
    let links_ok = calcifer_core::policy::current().links_ok();
    let mut items: Vec<connections::Connection> =
        if links_ok { book.items.clone() } else { vec![] };
    // 웹사이트 대신 조작(이슈 148): 허락한 사이트가 있으면 앱이 만든 브라우저 연결을 더한다
    let saved = pref_list(core, "browse_sites");
    if links_ok
        && let Some(c) = calcifer_core::browse::connection(&saved, &core.base.join("browser"))
        && !items.iter().any(|i| i.name == c.name)
    {
        items.push(c);
    }
    // 컴퓨터 앱 대신 조작(이슈 256): 허락한 앱이 있으면 이 실행 파일을 조작 연결로 더한다(맥만)
    // 질문 단계와 확인 뒤 단계의 연결이 다르다: '읽기도 확인 받기'를 켠 앱은 질문 단계에 넘기지 않는다(이슈 298)
    let apps = calcifer_core::desktop::saved(core.prefs.lock().unwrap().data.get("desktop_apps"));
    // 조작 연결은 따로 서명한 도우미 실행 파일을 띄운다(이슈 297). 빌드에 도우미가 없으면 연결을 만들지 않는다
    let exe = std::env::current_exe()
        .ok()
        .and_then(|e| calcifer_core::desktop_helper::helper(&e))
        .filter(|_| links_ok);
    let desk = |write: bool| {
        exe.as_ref()
            .and_then(|e| calcifer_core::desktop::connection(&apps, e, write))
    };
    // 쓰기 단계 연결에는 요청마다 새 단계 표를 붙인다(이슈 310). 엔진이 그 단계 동안만 도우미에 등록한다
    let stage = calcifer_core::desktop::stage_token();
    let (desk_read, desk_write) = (
        desk(false),
        desk(true).map(|c| calcifer_core::desktop::with_stage(c, &stage)),
    );
    if desk_write.is_some() {
        // 같은 이름(desktop)의 사용자 연결은 뺀다: '허락한 앱을 조작하는 중' 띠가 허락 목록 없는 연결에 붙지 않게
        items.retain(|i| i.name != calcifer_core::desktop::NAME);
    }
    // 조작 연결도 프로그램 경로 찾기에 넣는다(예전처럼 items 에 있던 때와 같게)
    let mut found = items.clone();
    found.extend(desk_write.clone());
    let paths: Vec<PathBuf> = connections::commands(&found)
        .iter()
        .filter_map(|c| mcpprobe::find_program(c))
        .filter_map(|p| p.parent().map(Path::to_path_buf))
        .collect();
    let make = |write: bool| {
        let mut staged = items.clone();
        staged.extend(if write { &desk_write } else { &desk_read }.clone());
        let usable: Vec<connections::Connection> = connections::usable(&staged, write)
            .into_iter()
            .cloned()
            .collect();
        let (args, env) = match service {
            calcifer_core::engine::ServiceId::Claude => connections::for_claude(&usable, write),
            calcifer_core::engine::ServiceId::Codex => connections::for_codex(&usable, write),
            // Gemini CLI 에는 아직 연결 도구를 붙이지 않는다(#253, 실행 인자가 연결을 모두 끔)
            calcifer_core::engine::ServiceId::Gemini => (vec![], vec![]),
        };
        LinkSet {
            args,
            env,
            paths: if usable.is_empty() {
                vec![]
            } else {
                paths.clone()
            },
            // 조작 연결이 실제로 이 단계에 붙을 때만(정책·승인으로 빠지면 등록하지 않는다)
            desktop_stage: desk_write
                .as_ref()
                .filter(|_| {
                    write
                        && usable
                            .iter()
                            .any(|c| c.name == calcifer_core::desktop::NAME)
                })
                .map(|c| (stage.clone(), calcifer_core::desktop::bundles_of(c))),
        }
    };
    (make(false), make(true))
}

/// 기억·연결·설치를 붙인다.
pub fn prepare(
    core: &Core,
    memory: &Memory,
    mut ask: Ask,
) -> (Ask, Option<Remember>, Option<AfterChange>) {
    // 이 폴더 설정(이슈 137): 지침은 모든 단계에, 기억 범위는 기억 고르기·더하기에
    // 따로 된 작업 공간(이슈 144)의 대화는 사본에서 일하지만 지침·읽기만·기억 범위는 원래 폴더 것을 따른다
    let (work, folder) = core
        .store
        .lock()
        .unwrap()
        .get(&ask.id)
        .map(|s| {
            let origin = s
                .workspace()
                .map(|w| w.1)
                .unwrap_or_else(|| s.folder.clone());
            (s.folder.clone(), origin)
        })
        .unzip();
    let guides = folders::Guides::open(core.base.join(folders::FILE));
    let fg = folder.as_deref().map(|f| guides.get(f)).unwrap_or_default();
    let locked = folder.as_deref().is_some_and(|f| guides.readonly_for(f));
    if let Some(f) = work.as_deref() {
        ask.folder_note = folders::prompt(Path::new(f), &fg);
        // 여러 폴더(이슈 178): 붙인 폴더가 있으면 폴더마다 나눠 맡기는 안내를 더한다
        let linked = core
            .store
            .lock()
            .unwrap()
            .get(&ask.id)
            .map(|s| calcifer_core::routes::linked(&s.extra))
            .unwrap_or_default();
        let guide = calcifer_core::routes::guide(Path::new(f), &linked);
        if !guide.is_empty() {
            ask.folder_note = if ask.folder_note.is_empty() {
                guide
            } else {
                format!("{}\n{guide}", ask.folder_note)
            };
        }
    }
    // 읽기만 폴더(이슈 140): 답만 하고 바꾸는 단계로 가지 않는다
    if locked {
        ask.readonly = true;
        ask.locked = true;
    }
    // 고르기에는 늘 그 폴더를 넘긴다(전에 '따로'로 배운 기억도 그 폴더에서는 쓰게).
    // '이 폴더 기억만 따로'면 새로 배운 것도 그 폴더에만 둔다
    let scope = folder.clone().filter(|_| fg.own_memory);
    {
        let book = memory.lock().unwrap();
        // 스킬 추천·점검 요청에서는 취향을 새로 기억하지 않는다(1.x 와 같음)
        ask.remember = book.on && ask.guide.is_empty();
        // 같은 폴더 지난 대화 참고(이슈 138): 기억을 켰을 때만. 스킬 추천·점검 요청에는 넣지 않는다
        ask.recall = book.on && ask.guide.is_empty();
        ask.taste = book.prompt_for(folder.as_deref(), fg.own_memory);
    }
    let (read, write) = links(core, ask.service);
    ask.read_links = read;
    ask.write_links = write;
    let m = Arc::clone(memory);
    let remember: Remember = Arc::new(move |notes: &[String]| {
        let mut b = m.lock().unwrap();
        notes
            .iter()
            .filter_map(|n| b.add_in(n, By::Ai, None, scope.as_deref()))
            .collect()
    });
    // 스킬·에이전트: 변경 전 거치는 폴더 상태를 적어 두고, 변경 뒤 새로 생긴 것만 .claude/ 로 옮긴다.
    // 사용자가 설정의 '만들기'로 보낸 요청(ADVISE 안내)일 때만 설치한다. 보통 요청에서 AI 가(또는 폴더 속 글이)
    // calcifer-new 에 만든 것이 다음 요청부터 쓰이는 스킬로 자리 잡지 않게 하려는 것이다(보안 검토).
    let after: Option<AfterChange> = if ask.extensions && ask.guide == calcifer_core::engine::ADVISE
    {
        let folder = core
            .store
            .lock()
            .unwrap()
            .get(&ask.id)
            .map(|s| PathBuf::from(&s.folder));
        folder.map(|f| {
            let before = extensions::staged(&f);
            Arc::new(move |folder: &Path| {
                let (done, left) = extensions::install(folder, &before);
                let mut lines = vec![];
                if !done.is_empty() {
                    lines.push(calcifer_core::tr!(
                        "이 폴더에 설치했어요: {names}",
                        names = done.join(", ")
                    ));
                }
                if !left.is_empty() {
                    lines.push(calcifer_core::tr!(
                        "설치하지 않고 남겨 뒀어요: {names}",
                        names = left.join(", ")
                    ));
                }
                (!lines.is_empty()).then(|| lines.join("\n"))
            }) as AfterChange
        })
    } else {
        None
    };
    (ask, Some(remember), after)
}

/// 답 끝 기억 표식 줄 떼기(엔진에 넘긴다).
pub fn take_notes(answer: &str) -> (String, Vec<String>) {
    memory::take(answer)
}
