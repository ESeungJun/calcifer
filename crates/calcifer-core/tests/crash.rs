//! panic hook 은 프로세스 전체에 걸려 다른 시험과 섞이지 않게 따로 둔다(이슈 459)

use calcifer_core::crash;

#[test]
fn panic_leaves_place_but_not_values() {
    let dir = std::env::temp_dir().join(format!("calcifer-crash-it-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    crash::install(dir.clone(), "2.0.0".into());

    let _ = std::thread::spawn(|| panic!("고정 문구")).join();
    let secret = String::from("비밀 대화");
    let _ = std::thread::spawn(move || panic!("못 읽었어요: {secret}")).join();

    let got = crash::recent(&dir, 10);
    assert_eq!(got.len(), 2);
    assert_eq!(got[0].what, "고정 문구");
    assert_eq!(got[0].version, "2.0.0");
    assert!(got[0].place.contains("tests/crash.rs:"), "{}", got[0].place);
    assert!(got[0].at > 0);
    assert_eq!(got[1].what, "");
    let raw = std::fs::read_to_string(dir.join("crash.log")).unwrap();
    assert!(!raw.contains("비밀"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(dir.join("crash.log"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
