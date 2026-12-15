//! 1.1.3 이 남긴 기록을 2.0 이 그대로 여는지(#108).
//! 견본 `fixtures/v1.1.3/` 은 v1.1.3 태그의 store.py 로 만들었다(sessions.json·ui.json, 개인 경로 대신 /Users/someone).

use std::fs;
use std::path::PathBuf;

use calcifer_core::store::{Prefs, Store};
use calcifer_core::update;
use serde_json::Value;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/v1.1.3")
        .join(name)
}

/// 견본을 시험마다 따로 복사한다(저장해도 견본은 그대로).
fn copy_to_temp(tag: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("legacy-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    for f in ["sessions.json", "ui.json"] {
        fs::copy(fixture(f), dir.join(f)).unwrap();
    }
    dir
}

#[test]
fn legacy_records_open_as_is() {
    let dir = copy_to_temp("open");
    let store = Store::open(dir.join("sessions.json"));
    assert!(
        store.notice.is_empty(),
        "버린 대화가 없어야 해요: {}",
        store.notice
    );
    assert_eq!(store.sessions.len(), 3);

    let cafe = &store.sessions[0];
    assert_eq!(cafe.title, "작은 카페 홈페이지 만들어 줘");
    assert_eq!(cafe.messages.len(), 8);
    assert!(cafe.messages[0].title.starts_with("나   ·   Claude Code"));
    assert!(cafe.messages[0].files[0].ends_with("메뉴.png"));
    assert!(cafe.messages[1].body.contains("| index.html | 새로 |"));
    assert!(cafe.messages[6].files[0].ends_with("index.html"));
    assert_eq!(cafe.count, 8);
    assert_eq!(cafe.draft, "메뉴 사진도 넣어 줘");
    assert_eq!(cafe.snapshot().map(|(_, restored)| restored), Some(false));
    assert_eq!(
        cafe.marks(),
        (vec!["index.html".into()], vec!["style.css".into()])
    );

    let empty = &store.sessions[1];
    assert!(empty.messages.is_empty());
    assert!(empty.attaching()[0].ends_with("표.xlsx"));
    assert_eq!(store.sessions[2].snapshot().map(|(_, r)| r), Some(true));

    let ids: std::collections::HashSet<_> = store.sessions.iter().map(|s| &s.id).collect();
    assert_eq!(ids.len(), 3, "2.0 이 붙이는 id 는 대화마다 달라야 해요");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn legacy_records_keep_1x_fields_after_save() {
    let dir = copy_to_temp("save");
    let db = dir.join("sessions.json");
    Store::open(&db).save().unwrap();

    let before: Value =
        serde_json::from_str(&fs::read_to_string(fixture("sessions.json")).unwrap()).unwrap();
    let after: Value = serde_json::from_str(&fs::read_to_string(&db).unwrap()).unwrap();
    // 2.0 이 더하는 칸(id)만 빼면 1.x 가 쓴 칸은 모두 같은 값으로 남아야 1.x 가 다시 읽어도 깨지지 않는다
    assert_eq!(
        before.as_array().unwrap().len(),
        after.as_array().unwrap().len(),
        "다시 저장해도 대화 수가 같아야 해요(빈 대화 포함)"
    );
    for (old, new) in before
        .as_array()
        .unwrap()
        .iter()
        .zip(after.as_array().unwrap())
    {
        for (key, value) in old.as_object().unwrap() {
            assert_eq!(&new[key], value, "칸 {key} 이 바뀌었어요");
        }
        assert!(new["id"].is_string());
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn legacy_prefs_keep_theme_and_update_record() {
    let dir = copy_to_temp("prefs");
    let prefs = Prefs::open(dir.join("ui.json"));
    assert_eq!(prefs.data["theme"], "dark");
    let saved = update::saved(prefs.data.get("update"), "2.0.0");
    assert_eq!(saved.checked, Some(1797000000.5));
    assert_eq!(saved.found.map(|u| u.version).as_deref(), Some("9.9.9"));
    assert!(prefs.save());
    let before: Value =
        serde_json::from_str(&fs::read_to_string(fixture("ui.json")).unwrap()).unwrap();
    let back: Value =
        serde_json::from_str(&fs::read_to_string(dir.join("ui.json")).unwrap()).unwrap();
    // 테마·새 버전 알림 기록·2.0 이 안 쓰는 칸(collapsed 등) 모두 같은 값으로 남아야 해요
    for (key, value) in before.as_object().unwrap() {
        assert_eq!(&back[key], value, "칸 {key} 이 바뀌었어요");
    }
    fs::remove_dir_all(dir).unwrap();
}
