//! 폰 앱 화면 보기(이슈 152): 켜져 있는 안드로이드 에뮬레이터·폰(adb)과 iOS 시뮬레이터(맥 xcrun simctl)를 찾고,
//! 고른 기기의 화면을 PNG 로 받아 온다. 1단계는 보기만 한다(누르기·입력은 넘기지 않는다).
//! - 기기 이름은 명령 인자로만 넘기고(셸을 거치지 않음), 꼴을 먼저 확인한다.
//! - 명령마다 시간 제한을 둔다(기기가 멈춰도 화면이 기다리지 않게).

use base64::Engine as _;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

/// 화면 한 장 크기 상한
const MAX_PNG: usize = 20 * 1024 * 1024;
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Device {
    /// "android" | "ios"
    pub kind: String,
    pub id: String,
    pub name: String,
}

/// adb 기기 이름·시뮬레이터 UDID 꼴(영숫자와 . _ : -)
pub fn id_ok(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && !id.starts_with('-')
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | ':' | '-'))
}

/// `adb devices -l` 출력에서 쓸 수 있는(device 상태) 기기만
pub fn parse_adb(text: &str) -> Vec<Device> {
    text.lines()
        .skip_while(|l| !l.starts_with("List of devices"))
        .skip(1)
        .filter_map(|l| {
            let mut parts = l.split_whitespace();
            let id = parts.next()?;
            if parts.next()? != "device" || !id_ok(id) {
                return None;
            }
            let model = parts
                .find_map(|p| p.strip_prefix("model:"))
                .map(|m| m.replace('_', " "))
                .unwrap_or_else(|| id.to_string());
            let name = if id.starts_with("emulator-") {
                crate::tr!("안드로이드 에뮬레이터 ({model})", model)
            } else {
                crate::tr!("안드로이드 폰 ({model})", model)
            };
            Some(Device {
                kind: "android".into(),
                id: id.into(),
                name,
            })
        })
        .collect()
}

/// `xcrun simctl list devices booted -j` 출력에서 켜진 시뮬레이터만
pub fn parse_simctl(json: &str) -> Vec<Device> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else {
        return vec![];
    };
    let mut out = vec![];
    if let Some(map) = v.get("devices").and_then(|d| d.as_object()) {
        for list in map.values() {
            for d in list.as_array().into_iter().flatten() {
                let booted = d.get("state").and_then(|s| s.as_str()) == Some("Booted");
                let id = d.get("udid").and_then(|s| s.as_str()).unwrap_or("");
                let name = d.get("name").and_then(|s| s.as_str()).unwrap_or("iPhone");
                if booted && id_ok(id) {
                    out.push(Device {
                        kind: "ios".into(),
                        id: id.into(),
                        name: {
                            let shown = name.chars().take(60).collect::<String>();
                            crate::tr!("iOS 시뮬레이터 ({name})", name = shown)
                        },
                    });
                }
            }
        }
    }
    out
}

/// adb 위치: ANDROID_HOME·ANDROID_SDK_ROOT, 안드로이드 스튜디오 기본 자리, 그다음 PATH
pub fn adb_path() -> Option<PathBuf> {
    let exe = if cfg!(windows) { "adb.exe" } else { "adb" };
    let mut roots: Vec<PathBuf> = ["ANDROID_HOME", "ANDROID_SDK_ROOT"]
        .iter()
        .filter_map(|k| std::env::var_os(k).map(PathBuf::from))
        .collect();
    if let Some(home) = std::env::home_dir() {
        roots.push(home.join("Library/Android/sdk"));
        roots.push(home.join("Android/Sdk"));
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        roots.push(PathBuf::from(local).join("Android/Sdk"));
    }
    roots
        .into_iter()
        .map(|r| r.join("platform-tools").join(exe))
        .find(|p| p.is_file())
        .or_else(|| crate::mcpprobe::find_program("adb"))
}

async fn run(exe: &Path, args: &[&str], secs: u64) -> Option<Vec<u8>> {
    let mut cmd = crate::engine::command(exe);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let child = cmd.spawn().ok()?;
    let out = tokio::time::timeout(Duration::from_secs(secs), child.wait_with_output())
        .await
        .ok()?
        .ok()?;
    out.status.success().then_some(out.stdout)
}

/// simctl 은 `-` 를 표준 출력이 아니라 파일 이름으로 보고 작업 폴더에 저장한다(#267).
/// 매번 새 이름의 임시 파일에 받게 하고, 읽은 뒤 성공·실패와 상관없이 지운다
async fn via_file(exe: &Path, args: &[&str], dir: &Path, secs: u64) -> Option<Vec<u8>> {
    let file = dir.join(format!(
        "calcifer-shot-{}.png",
        uuid::Uuid::new_v4().simple()
    ));
    let path = file.to_string_lossy().into_owned();
    let mut all = args.to_vec();
    all.push(&path);
    let ok = run(exe, &all, secs).await.is_some();
    let bytes = if ok {
        tokio::fs::read(&file).await.ok()
    } else {
        None
    };
    let _ = tokio::fs::remove_file(&file).await;
    bytes
}

/// 켜져 있는 기기들. 도구가 없으면 그쪽은 빈 목록
pub async fn list() -> Vec<Device> {
    let mut out = vec![];
    if let Some(adb) = adb_path()
        && let Some(o) = run(&adb, &["devices", "-l"], 5).await
    {
        out.extend(parse_adb(&String::from_utf8_lossy(&o)));
    }
    if cfg!(target_os = "macos")
        && let Some(o) = run(
            Path::new("/usr/bin/xcrun"),
            &["simctl", "list", "devices", "booted", "-j"],
            8,
        )
        .await
    {
        out.extend(parse_simctl(&String::from_utf8_lossy(&o)));
    }
    out
}

/// 받은 바이트가 PNG 면 화면에 바로 넣을 data URL
pub fn data_url(bytes: &[u8]) -> Option<String> {
    (bytes.starts_with(PNG) && bytes.len() <= MAX_PNG).then(|| {
        format!(
            "data:image/png;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(bytes)
        )
    })
}

/// 고른 기기의 지금 화면
pub async fn shot(kind: &str, id: &str) -> Result<String, String> {
    if !id_ok(id) {
        return Err(crate::tr!("기기 이름이 올바르지 않아요.").into());
    }
    let bytes = match kind {
        "android" => {
            let adb = adb_path().ok_or(crate::tr!(
                "adb 를 찾지 못했어요. 안드로이드 스튜디오를 설치해 주세요."
            ))?;
            run(&adb, &["-s", id, "exec-out", "screencap", "-p"], 8).await
        }
        "ios" if cfg!(target_os = "macos") => {
            via_file(
                Path::new("/usr/bin/xcrun"),
                &["simctl", "io", id, "screenshot", "--type=png"],
                &std::env::temp_dir(),
                8,
            )
            .await
        }
        _ => return Err(crate::tr!("모르는 기기예요.").into()),
    };
    bytes
        .as_deref()
        .and_then(data_url)
        .ok_or_else(|| crate::tr!("화면을 받지 못했어요. 기기가 켜져 있는지 확인해 주세요.").into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_adb_and_simctl_and_refuses_odd_ids() {
        let adb = "* daemon started *\nList of devices attached\nemulator-5554          device product:sdk model:sdk_gphone64_arm64 device:emu64a\n192.168.0.3:5555 device model:Pixel_8\nR5CT offline\n-evil device\n\n";
        let got = parse_adb(adb);
        assert_eq!(got.len(), 2);
        assert_eq!(got[0].name, "안드로이드 에뮬레이터 (sdk gphone64 arm64)");
        assert_eq!(got[1].id, "192.168.0.3:5555");

        let sim = r#"{"devices":{"iOS-26":[{"udid":"A1B2-C3","name":"iPhone 17","state":"Booted"},{"udid":"X","name":"iPad","state":"Shutdown"}]}}"#;
        let ios = parse_simctl(sim);
        assert_eq!(
            ios,
            vec![Device {
                kind: "ios".into(),
                id: "A1B2-C3".into(),
                name: "iOS 시뮬레이터 (iPhone 17)".into()
            }]
        );
        assert!(parse_simctl("깨짐").is_empty());

        assert!(!id_ok("-s") && !id_ok("a b") && !id_ok("a;rm") && id_ok("emulator-5554"));
        assert!(
            data_url(b"\x89PNG\r\n\x1a\nxx")
                .unwrap()
                .starts_with("data:image/png;base64,")
        );
        assert!(data_url(b"<html>").is_none());
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn simctl_shot_goes_through_a_temp_file_that_is_removed() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!(
            "calcifer-phone-test-{}",
            uuid::Uuid::new_v4().simple()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        // 마지막 인자(파일 경로)에 PNG 머리를 쓰는 가짜 simctl
        let fake = dir.join("fake-simctl");
        std::fs::write(
            &fake,
            "#!/bin/sh\nfor a; do last=$a; done\nprintf '\\211PNG\\r\\n\\032\\nxx' > \"$last\"\n",
        )
        .unwrap();
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
        let out = dir.join("out");
        std::fs::create_dir_all(&out).unwrap();
        let got = via_file(&fake, &["io", "X", "screenshot", "--type=png"], &out, 5)
            .await
            .unwrap();
        assert!(data_url(&got).is_some(), "받은 바이트가 PNG 여야 해요");
        assert_eq!(
            std::fs::read_dir(&out).unwrap().count(),
            0,
            "임시 파일이 남으면 안 돼요"
        );
        // 실패해도 남기지 않는다
        let none = via_file(Path::new("/nonexistent/simctl"), &["x"], &out, 5).await;
        assert!(none.is_none());
        assert_eq!(std::fs::read_dir(&out).unwrap().count(), 0);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
