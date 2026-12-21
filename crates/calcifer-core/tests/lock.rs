//! 기록 잠금(`store::Lock`) 시험. 엔진 단위 시험(`--lib`)과 따로 된 시험 프로세스로 돌린다(이슈 316).
//!
//! 단위 시험 프로세스에서는 다른 시험(엔진·git·연결 확인)이 동시에 자식 프로세스를 띄운다. 자식은 fork 된 뒤
//! exec 하기 전까지 부모가 연 파일을 물려받아, 그 사이에는 OS 파일 잠금(`sessions.json.guard`)이 풀리지 않는다.
//! 그래서 같은 프로세스에서 잠금을 놓고 바로 다시 잡는 이 시험들이 가끔 `Held` 로 실패했다
//! (자식을 띄우는 스레드를 곁에 두면 2000번 중 800~1000번 실패, 없으면 0번).
//! 실제 앱은 켤 때 한 번 잡고 끝날 때까지 쥐고 있어 이 길을 지나지 않는다.
//! 이 파일에는 자식 프로세스를 띄우는 시험을 두지 않는다.

use calcifer_core::store::{Lock, LockError, MARK, hostname};
use std::fs;
use std::path::{Path, PathBuf};

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("calcifer-lock-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn lock_blocks_second_and_releases() {
    let dir = temp("lock");
    let db = dir.join("sessions.json");
    // 살아 있는 다른 프로세스(부모 셸 같은 pid 1)가 잡은 잠금
    fs::write(
        format!("{}.lock", db.display()),
        format!("1\nCalcifer\n{}\n", hostname()),
    )
    .unwrap();
    assert!(matches!(Lock::acquire(&db), Err(LockError::Held(1))));
    // 죽은 프로세스의 잠금은 오래된 것으로 보고 가져온다. 리눅스는 pid 가 400만까지 올라가
    // 999999 가 살아 있을 수 있어(CI 에서 실패), 어느 OS 에서도 쓰이지 않는 최대값을 쓴다
    fs::write(
        format!("{}.lock", db.display()),
        format!("{}\nCalcifer\n{}\n", i32::MAX, hostname()),
    )
    .unwrap();
    let lock = Lock::acquire(&db).unwrap();
    assert!(Path::new(&format!("{}.lock", db.display())).exists());
    drop(lock);
    assert!(!Path::new(&format!("{}.lock", db.display())).exists());
    fs::remove_dir_all(dir).unwrap();
}

/// 이슈 277: 살아 있는 2.x 가 잡고 있으면 Held, 끝난 2.x 가 남긴 잠금은 다시 잡힌다
#[test]
fn live_owner_holds_and_dead_owner_is_taken() {
    let dir = temp("oslock");
    let db = dir.join("sessions.json");
    let first = Lock::acquire(&db).unwrap();
    // 같은 기기의 다른 2.x(여기서는 같은 프로세스의 다른 파일 열기)는 OS 잠금에 막힌다
    assert!(matches!(
        Lock::acquire(&db),
        Err(LockError::Held(p)) if p == std::process::id()
    ));
    drop(first);
    // 강제 종료처럼 .lock 만 남은 경우: 주인 번호가 살아 있어도(pid 1) 2.x 표시면 OS 잠금이 기준이다.
    // Windows 에서 alive() 가 늘 true 라 영영 안 켜지던 길(코드 리뷰, 이슈 251)
    fs::write(
        format!("{}.lock", db.display()),
        format!("1\n{MARK}\n{}\n", hostname()),
    )
    .unwrap();
    let again = Lock::acquire(&db).unwrap();
    let text = fs::read_to_string(format!("{}.lock", db.display())).unwrap();
    assert!(text.starts_with(&format!("{}\n{MARK}\n", std::process::id())));
    drop(again);
    fs::remove_dir_all(dir).unwrap();
}
