//! 실행 단추와 명령 창(이슈 151). AI 를 거치지 않고 사용자가 고른 명령을 그 폴더에서 바로 돌린다.
//!
//! - 단추는 사용자 폴더가 아니라 앱 데이터 폴더의 `runs.json` 에 폴더마다 둔다. 남이 만든 폴더를 열었을 때
//!   그 폴더 파일이 '누르면 도는 명령'을 정하지 못하게 하려는 것이다(folders.rs 와 같은 이유).
//! - 폴더 파일(package.json·requirements.txt)은 '제안'으로만 쓴다. 사용자가 '버튼으로 두기'를 눌러야 저장된다.
//! - 준비 단추(npm install 같은)는 저절로 돌지 않는다. 필요해 보이면(node_modules 없음) 화면이 권하기만 한다.
//! - 명령은 사용자 셸이 아니라 `sh -c`(Windows 는 `cmd /C`)로, 그 폴더를 작업 폴더로 해서 새 프로세스 묶음으로 띄운다.
//!   중지하면 묶음째 끝낸다. 출력은 마지막 `KEEP_LINES` 줄만 둔다.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

pub const FILE: &str = "runs.json";
/// 폴더 하나에 둘 단추 수
pub const MAX_BUTTONS: usize = 12;
pub const NAME_CHARS: usize = 30;
pub const COMMAND_CHARS: usize = 500;
/// 화면에 남길 출력 줄 수(오래 도는 개발 서버도 메모리가 늘지 않게)
pub const KEEP_LINES: usize = 2000;
/// 한 줄 최대 글자 수(진행 막대처럼 줄바꿈 없이 길게 찍는 출력)
const LINE_CHARS: usize = 2000;

/// 단추 하나.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Button {
    /// 화면 이름(예: 미리 띄워 보기(개발 서버))
    pub name: String,
    /// 돌릴 명령(예: npm run dev)
    pub command: String,
    /// 준비 단추(처음 한 번 돌리는 설치 같은 것)
    pub prep: bool,
}

/// 저장한 단추 모음(폴더 경로 → 단추들).
pub struct Buttons {
    path: PathBuf,
    map: Mutex<BTreeMap<String, Vec<Button>>>,
}

impl Buttons {
    pub fn open(path: PathBuf) -> Self {
        let map = crate::store::read_json_or_keep(&path).unwrap_or_default();
        Buttons {
            path,
            map: Mutex::new(map),
        }
    }

    pub fn get(&self, folder: &str) -> Vec<Button> {
        self.map
            .lock()
            .unwrap()
            .get(folder)
            .cloned()
            .unwrap_or_default()
    }

    /// 다듬어 저장한다. 비면 그 폴더 줄을 지운다.
    pub fn set(&self, folder: &str, buttons: Vec<Button>) -> Result<Vec<Button>, String> {
        let buttons = clean(buttons)?;
        let mut map = self.map.lock().unwrap();
        if buttons.is_empty() {
            map.remove(folder);
        } else {
            map.insert(folder.to_string(), buttons.clone());
        }
        let text = serde_json::to_string_pretty(&*map).map_err(|e| e.to_string())?;
        crate::store::write_atomic(&self.path, &text, true).map_err(|e| e.to_string())?;
        Ok(buttons)
    }
}

/// 이름·명령을 다듬고 검사한다. 비밀 값처럼 보이는 명령은 저장하지 않는다(runs.json 은 그냥 글 파일이라).
pub fn clean(buttons: Vec<Button>) -> Result<Vec<Button>, String> {
    let mut out: Vec<Button> = vec![];
    for b in buttons {
        let name = b.name.split_whitespace().collect::<Vec<_>>().join(" ");
        let command = b.command.trim().to_string();
        if command.is_empty() {
            continue;
        }
        if command.contains('\n') || command.contains('\r') {
            return Err(
                crate::tr!("명령은 한 줄로 적어 주세요. 여러 개면 && 로 이어 주세요.").into(),
            );
        }
        if command.chars().count() > COMMAND_CHARS {
            return Err(crate::tr!(
                "명령은 {COMMAND_CHARS}자까지 적을 수 있어요.",
                COMMAND_CHARS
            ));
        }
        if crate::share::SECRET_TEXT.is_match(&command) {
            return Err(crate::tr!(
                "비밀 값처럼 보이는 글이 있어요. 명령에 열쇠·비밀번호를 적지 말아 주세요."
            )
            .into());
        }
        let name = if name.is_empty() {
            command.chars().take(NAME_CHARS).collect()
        } else {
            name.chars().take(NAME_CHARS).collect()
        };
        if out.iter().any(|o| o.command == command) {
            continue;
        }
        out.push(Button {
            name,
            command,
            prep: b.prep,
        });
    }
    if out.len() > MAX_BUTTONS {
        return Err(crate::tr!(
            "버튼은 {MAX_BUTTONS}개까지 둘 수 있어요.",
            MAX_BUTTONS
        ));
    }
    Ok(out)
}

/// 폴더 파일을 보고 단추를 제안한다. 저장하지 않는다.
pub fn suggest(folder: &Path) -> Vec<Button> {
    let mut out = vec![];
    if let Some(scripts) = npm_scripts(folder) {
        let tool = if folder.join("pnpm-lock.yaml").is_file() {
            "pnpm"
        } else if folder.join("yarn.lock").is_file() {
            "yarn"
        } else if folder.join("bun.lockb").is_file() || folder.join("bun.lock").is_file() {
            "bun"
        } else {
            "npm"
        };
        out.push(Button {
            name: crate::tr!("준비하기(설치)").into(),
            command: format!("{tool} install"),
            prep: true,
        });
        for (key, name) in [
            // 하는 일을 쉬운 말로 먼저, 개발 이름은 괄호(이슈 400)
            ("dev", crate::tr!("미리 띄워 보기(개발 서버)")),
            ("start", crate::tr!("시작하기")),
            ("build", crate::tr!("완성본 만들기(빌드)")),
            ("test", crate::tr!("시험 돌리기")),
            ("lint", crate::tr!("검사하기")),
            ("preview", crate::tr!("완성본 미리 보기")),
        ] {
            if scripts.contains(&key.to_string()) {
                let command = if tool == "npm" && key != "start" && key != "test" {
                    format!("npm run {key}")
                } else {
                    format!("{tool} {key}")
                };
                out.push(Button {
                    name: name.into(),
                    command,
                    prep: false,
                });
            }
        }
    }
    if folder.join("requirements.txt").is_file() {
        out.push(Button {
            name: crate::tr!("준비하기(파이썬 설치)").into(),
            command: "python3 -m pip install -r requirements.txt".into(),
            prep: true,
        });
    }
    out
}

/// 준비가 필요해 보이는지(설치 폴더가 아직 없음)
pub fn needs_prep(folder: &Path) -> bool {
    folder.join("package.json").is_file() && !folder.join("node_modules").is_dir()
}

fn npm_scripts(folder: &Path) -> Option<Vec<String>> {
    let text = std::fs::read_to_string(folder.join("package.json")).ok()?;
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    Some(
        v.get("scripts")
            .and_then(|s| s.as_object())
            .map(|o| o.keys().cloned().collect())
            .unwrap_or_default(),
    )
}

/// 지금 도는 명령 하나의 상태.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Status {
    pub command: String,
    pub running: bool,
    /// 끝났으면 끝 번호(중지면 null)
    pub code: Option<i32>,
    pub lines: Vec<String>,
}

#[derive(Default)]
struct Job {
    command: String,
    pid: u32,
    running: bool,
    code: Option<i32>,
    lines: VecDeque<String>,
}

/// 폴더마다 한 번에 하나씩 도는 명령.
#[derive(Default, Clone)]
pub struct Runner {
    jobs: Arc<Mutex<HashMap<String, Arc<Mutex<Job>>>>>,
}

/// 출력이 생기거나 끝날 때 부르는 알림(폴더, 새 줄 또는 None=끝남)
pub type Notify = Arc<dyn Fn(&str, Option<&str>) + Send + Sync>;

impl Runner {
    pub fn status(&self, folder: &str) -> Status {
        let jobs = self.jobs.lock().unwrap();
        let Some(job) = jobs.get(folder) else {
            return Status::default();
        };
        let j = job.lock().unwrap();
        Status {
            command: j.command.clone(),
            running: j.running,
            code: j.code,
            lines: j.lines.iter().cloned().collect(),
        }
    }

    /// 명령을 `place`(확인한 실제 경로)에서 띄운다. `folder` 는 화면·목록이 쓰는 경로다.
    /// 이 폴더에서 이미 돌고 있으면 거절한다.
    pub fn start(
        &self,
        folder: &Path,
        place: &Path,
        command: &str,
        notify: Notify,
    ) -> Result<(), String> {
        let command = command.trim();
        if command.is_empty() {
            return Err(crate::tr!("돌릴 명령을 적어 주세요.").into());
        }
        if command.chars().count() > COMMAND_CHARS || command.contains('\n') {
            return Err(crate::tr!(
                "명령은 한 줄, {COMMAND_CHARS}자까지 돌릴 수 있어요.",
                COMMAND_CHARS
            ));
        }
        if !place.is_dir() {
            return Err(crate::tr!("폴더를 찾지 못했어요. 옮기거나 지웠을 수 있어요.").into());
        }
        let key = folder.display().to_string();
        let job = {
            let mut jobs = self.jobs.lock().unwrap();
            if jobs.get(&key).is_some_and(|j| j.lock().unwrap().running) {
                return Err(
                    crate::tr!("이 폴더에서 다른 명령이 돌고 있어요. 먼저 멈춰 주세요.").into(),
                );
            }
            let job = Arc::new(Mutex::new(Job {
                command: command.to_string(),
                running: true,
                ..Default::default()
            }));
            jobs.insert(key.clone(), job.clone());
            job
        };
        let mut child = match crate::engine::spawn_user_command(place, command) {
            Ok(c) => c,
            Err(e) => {
                let mut j = job.lock().unwrap();
                j.running = false;
                return Err(crate::tr!("명령을 띄우지 못했어요: {e}", e = e));
            }
        };
        job.lock().unwrap().pid = child.id();
        let readers: Vec<Box<dyn std::io::Read + Send>> = [
            child
                .stdout
                .take()
                .map(|s| Box::new(s) as Box<dyn std::io::Read + Send>),
            child
                .stderr
                .take()
                .map(|s| Box::new(s) as Box<dyn std::io::Read + Send>),
        ]
        .into_iter()
        .flatten()
        .collect();
        let mut threads = vec![];
        for r in readers {
            let job = job.clone();
            let notify = notify.clone();
            let key = key.clone();
            threads.push(std::thread::spawn(move || {
                let mut reader = BufReader::new(r);
                let mut buf = vec![];
                while reader.read_until(b'\n', &mut buf).unwrap_or(0) > 0 {
                    let text = String::from_utf8_lossy(&buf);
                    let line: String = strip_ansi(text.trim_end_matches(['\n', '\r']))
                        .chars()
                        .take(LINE_CHARS)
                        .collect();
                    buf.clear();
                    {
                        let mut j = job.lock().unwrap();
                        j.lines.push_back(line.clone());
                        while j.lines.len() > KEEP_LINES {
                            j.lines.pop_front();
                        }
                    }
                    notify(&key, Some(&line));
                }
            }));
        }
        std::thread::spawn(move || {
            for t in threads {
                let _ = t.join();
            }
            let status = child.wait().ok();
            {
                let mut j = job.lock().unwrap();
                j.running = false;
                j.code = status.and_then(|s| s.code());
                j.pid = 0;
            }
            notify(&key, None);
        });
        Ok(())
    }

    /// 이 폴더에서 도는 명령을 묶음째 멈춘다.
    pub fn stop(&self, folder: &str) {
        let pid = self
            .jobs
            .lock()
            .unwrap()
            .get(folder)
            .map(|j| j.lock().unwrap().pid)
            .unwrap_or(0);
        if pid != 0 {
            crate::engine::kill_tree(pid);
        }
    }

    /// 앱을 끌 때 모두 멈춘다(개발 서버가 남지 않게).
    pub fn stop_all(&self) {
        let pids: Vec<u32> = self
            .jobs
            .lock()
            .unwrap()
            .values()
            .map(|j| j.lock().unwrap().pid)
            .filter(|p| *p != 0)
            .collect();
        for pid in pids {
            crate::engine::kill_tree(pid);
        }
    }
}

/// 글자색 같은 터미널 제어 글자를 뺀다
fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            if chars.peek() == Some(&'[') {
                chars.next();
                for n in chars.by_ref() {
                    if ('@'..='~').contains(&n) {
                        break;
                    }
                }
            }
            continue;
        }
        if c.is_control() && c != '\t' {
            continue;
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("calcifer-runbox-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn suggests_from_package_json_and_saves_only_on_request() {
        let d = dir("suggest");
        std::fs::write(
            d.join("package.json"),
            r#"{"scripts":{"dev":"vite","build":"vite build","test":"vitest","odd":"x"}}"#,
        )
        .unwrap();
        let s = suggest(&d);
        let names: Vec<&str> = s.iter().map(|b| b.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "준비하기(설치)",
                "미리 띄워 보기(개발 서버)",
                "완성본 만들기(빌드)",
                "시험 돌리기"
            ]
        );
        assert_eq!(s[1].command, "npm run dev");
        assert_eq!(s[3].command, "npm test");
        assert!(s[0].prep && needs_prep(&d));
        std::fs::write(d.join("pnpm-lock.yaml"), "").unwrap();
        assert_eq!(suggest(&d)[1].command, "pnpm dev");
        std::fs::create_dir(d.join("node_modules")).unwrap();
        assert!(!needs_prep(&d));

        let b = Buttons::open(d.join("store").join(FILE));
        assert!(b.get("/f").is_empty());
        let saved = b
            .set(
                "/f",
                vec![Button {
                    name: "  켜기  ".into(),
                    command: "npm run dev".into(),
                    prep: false,
                }],
            )
            .unwrap();
        assert_eq!(saved[0].name, "켜기");
        assert_eq!(Buttons::open(d.join("store").join(FILE)).get("/f"), saved);
        b.set("/f", vec![]).unwrap();
        assert!(
            Buttons::open(d.join("store").join(FILE))
                .get("/f")
                .is_empty()
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn clean_refuses_secrets_and_multiline() {
        let one = |c: &str| {
            clean(vec![Button {
                name: String::new(),
                command: c.into(),
                prep: false,
            }])
        };
        assert!(one("a\nb").is_err());
        assert!(
            one(
                "curl -H 'Authorization: Bearer sk-ant-api03-abcdefghijklmnopqrstuvwxyz0123456789'"
            )
            .is_err()
        );
        assert_eq!(one("ls").unwrap()[0].name, "ls");
        assert!(one("   ").unwrap().is_empty());
        let many: Vec<Button> = (0..13)
            .map(|i| Button {
                name: String::new(),
                command: format!("echo {i}"),
                prep: false,
            })
            .collect();
        assert!(clean(many).is_err());
        assert_eq!(strip_ansi("\u{1b}[32m통과\u{1b}[0m 3"), "통과 3");
    }

    #[cfg(unix)]
    #[test]
    fn runs_in_folder_streams_and_stops() {
        let d = dir("run");
        std::fs::write(d.join("a.txt"), "x").unwrap();
        let r = Runner::default();
        let seen = Arc::new(Mutex::new(vec![]));
        let s2 = seen.clone();
        let notify: Notify = Arc::new(move |_, l| s2.lock().unwrap().push(l.map(str::to_string)));
        r.start(&d, &d, "ls && echo 끝 1>&2 && exit 3", notify.clone())
            .unwrap();
        let key = d.display().to_string();
        let until = Instant::now() + Duration::from_secs(10);
        while r.status(&key).running && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
        }
        let st = r.status(&key);
        assert_eq!(st.code, Some(3));
        assert!(st.lines.contains(&"a.txt".to_string()) && st.lines.contains(&"끝".to_string()));

        r.start(&d, &d, "sleep 30", notify.clone()).unwrap();
        assert!(
            r.start(&d, &d, "ls", notify).is_err(),
            "도는 중엔 두 번째를 거절"
        );
        r.stop(&key);
        let until = Instant::now() + Duration::from_secs(10);
        while r.status(&key).running && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(!r.status(&key).running);
        assert_eq!(r.status(&key).code, None, "중지는 끝 번호 없음");
        let _ = std::fs::remove_dir_all(&d);
    }
}
