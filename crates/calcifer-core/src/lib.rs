//! Calcifer 엔진. 화면(Tauri)·웹뷰를 모른다(설계서 「구조 규칙 (2.0)」 S1).
//! 1.x 파이썬 판의 화면 아닌 모듈을 여기로 옮긴다(설계서 「옮기는 순서」).

pub mod apikeys;
pub mod attach;
pub mod connections;
pub mod engine;
pub mod exportdoc;
pub mod extensions;
pub mod files;
pub mod folders;
pub mod gitview;
pub mod imports;
pub mod install;
pub mod markdown;
pub mod mcplogin;
pub mod mcpprobe;
pub mod memory;
pub mod notice;
pub mod office;
pub mod paths;
pub mod policy;
pub mod preview;
pub mod progress;
pub mod routes;
pub mod run;
pub mod runbox;
pub mod schedule;
pub mod search;
pub mod share;
pub mod skillshop;
pub mod snapshot;
pub mod store;
pub mod teampack;
pub mod update;
pub mod usage;
pub mod view;
pub mod workspace;
