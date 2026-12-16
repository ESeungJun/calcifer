//! 엔진 글 영어 사전(이슈 246). 영역마다 파일을 나누고 여기서 묶는다.
//! 각 파일은 `pub const ENTRIES: &[(&str, &str)]` 에 (한국어 문장, 영어) 짝을 둔다. 값 자리 `{이름}` 은 그대로 둔다.
//! 하나·여럿이 다르면 `"{n} file\u{1f}{n} files"` 처럼 `\u{1f}` 로 잇는다(n 이 1 이면 앞쪽).
//! 같은 문장은 모든 파일을 통틀어 한 번만 둔다(i18n 시험이 확인).
mod app;
mod common;
mod engine;
mod features;
mod git;
mod run;
mod services;

pub const PARTS: &[&[(&str, &str)]] = &[
    common::ENTRIES,
    run::ENTRIES,
    engine::ENTRIES,
    git::ENTRIES,
    services::ENTRIES,
    features::ENTRIES,
    app::ENTRIES,
];
