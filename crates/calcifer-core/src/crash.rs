//! 예기치 않게 꺼진 기록(이슈 459). 출시판은 `panic = "abort"` 라 꺼지기 직전에 도는 panic hook 에서 한 줄을 남긴다.
//!
//! 남기는 것은 시각·앱 버전·코드 위치·코드에 고정된 문구뿐이다. 값이 섞인 문구(글자 자르기 오류 등)에는
//! 대화 내용이 들어갈 수 있어 남기지 않는다. 자동으로 보내지 않고, 설정의 '문제 알리기' 글에만 붙는다.
//! 운영체제가 바로 끝낸 경우(메모리 접근 오류·강제 종료)는 여기까지 오지 않아 남지 않는다.

use std::fs;
use std::io::Write;
use std::panic::PanicHookInfo;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const FILE: &str = "crash.log";
const KEEP: usize = 20;

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Crash {
    /// 유닉스 시각(ms)
    pub at: u64,
    pub version: String,
    /// `src/run.rs:120`
    pub place: String,
    /// 코드에 고정된 문구. 값이 섞인 문구면 빈 글
    pub what: String,
}

/// 꺼질 때 `dir/crash.log` 에 남기게 한다. 앱을 켤 때 한 번 부른다.
pub fn install(dir: PathBuf, version: String) {
    trim(&dir);
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        write(&dir, &version, info);
        before(info);
    }));
}

/// 최근 기록. 오래된 것이 먼저다. 읽지 못하면 빈 목록.
pub fn recent(dir: &Path, n: usize) -> Vec<Crash> {
    let text = fs::read(dir.join(FILE)).unwrap_or_default();
    let mut all: Vec<Crash> = String::from_utf8_lossy(&text)
        .lines()
        .filter_map(parse)
        .collect();
    all.split_off(all.len().saturating_sub(n))
}

/// 켤 때 최근 것만 남긴다. 꺼지는 순간에는 한 줄 더하기만 해서 할 일을 줄인다.
fn trim(dir: &Path) {
    let path = dir.join(FILE);
    let Ok(text) = fs::read(&path) else { return };
    let text = String::from_utf8_lossy(&text);
    let lines: Vec<&str> = text.lines().collect();
    if lines.len() > KEEP {
        let last = lines[lines.len() - KEEP..].join("\n") + "\n";
        let _ = crate::store::write_atomic(&path, &last, true);
    }
}

// panic hook 안이라 다시 panic 하면 안 된다. 실패는 모두 넘긴다.
fn write(dir: &Path, version: &str, info: &PanicHookInfo) {
    let at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    let place = info
        .location()
        .map(|l| format!("{}:{}", short(l.file()), l.line()))
        .unwrap_or_default();
    // `panic!("고정 문구")` 만 &'static str 이다. 값이 섞이면 String 으로 온다
    let what = info.payload().downcast_ref::<&'static str>().copied();
    let what = what.unwrap_or_default().replace(['\t', '\n', '\r'], " ");
    let mut opts = fs::OpenOptions::new();
    opts.create(true).append(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    if let Ok(mut f) = opts.open(dir.join(FILE)) {
        // 한 번에 써서 두 스레드가 같이 꺼져도 줄이 섞이지 않게 한다
        let _ = f.write_all(format!("{at}\t{version}\t{place}\t{what}\n").as_bytes());
        let _ = f.sync_all();
    }
}

/// 빌드한 컴퓨터의 폴더 이름이 남지 않게 끝 세 칸만 쓴다
fn short(file: &str) -> String {
    let parts: Vec<&str> = file.split(['/', '\\']).collect();
    parts[parts.len().saturating_sub(3)..].join("/")
}

fn parse(line: &str) -> Option<Crash> {
    let mut it = line.splitn(4, '\t');
    Some(Crash {
        at: it.next()?.parse().ok()?,
        version: it.next()?.into(),
        place: it.next()?.into(),
        what: it.next()?.into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_last_lines_and_skips_broken_ones() {
        let dir = std::env::temp_dir().join(format!("calcifer-crash-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        assert!(recent(&dir, 5).is_empty());
        let text: String = (0..30)
            .map(|i| format!("{i}\t2.0.0\tsrc/a.rs:{i}\t\n"))
            .collect();
        fs::write(dir.join(FILE), text + "깨진 줄\n").unwrap();
        trim(&dir);
        let kept = fs::read_to_string(dir.join(FILE)).unwrap();
        assert_eq!(kept.lines().count(), KEEP);
        let last = recent(&dir, 3);
        assert_eq!(last.iter().map(|c| c.at).collect::<Vec<_>>(), [27, 28, 29]);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn place_hides_build_folder() {
        assert_eq!(
            short("/Users/me/.cargo/registry/src/x/zip-9.0/src/read.rs"),
            "zip-9.0/src/read.rs"
        );
        assert_eq!(short("src\\lib.rs"), "src/lib.rs");
    }
}
