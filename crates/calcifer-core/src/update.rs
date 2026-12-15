//! 새 버전 확인(#42). 1.x `update.py` 를 옮겼다. 화면을 모른다(설계서 S1).
//!
//! GitHub 의 최신 릴리스를 하루 한 번 읽어, 지금보다 새 버전이면 내 컴퓨터에 맞는 설치 파일 주소를 돌려준다.
//! 자동으로 내려받거나 실행하지 않는다. 화면은 주소를 브라우저로 열기만 한다.
//! 저장소가 비공개면 응답이 404 라 아무것도 보이지 않는다(docs/배포.md).
//!
//! 나눔: 언제 확인할지(`due`)·화면 설정(ui.json 의 `update` 칸) 읽고 쓰기(`Saved`·`record`)·응답 고르기(`pick`)는
//! 순수 함수이고, 네트워크는 `fetch`·`check` 만 쓴다. `fetch`·`check` 는 막히는(blocking) 함수라 앱이
//! `spawn_blocking` 으로 부른다.

use serde::Serialize;
use serde_json::{Map, Value, json};
use std::io::Read;
use std::time::Duration;

pub const REPO: &str = "ESeungJun/calcifer";
pub const LATEST: &str = "https://api.github.com/repos/ESeungJun/calcifer/releases/latest";
/// 확인 간격(초).
pub const INTERVAL: f64 = 24.0 * 3600.0;
/// 연결·읽기 시간 한도(초).
pub const TIMEOUT: u64 = 8;
/// 응답은 이만큼만 읽는다.
pub const MAX_BYTES: u64 = 1 << 20;
/// 브라우저로 열 주소는 이 저장소의 릴리스 아래로만(`safe`). 예전 이름(`moru`, #179)으로 저장해 둔 알림 주소도
/// 받는다. GitHub 이 새 이름으로 넘겨 주고, 두 이름 모두 같은 계정 저장소라 남이 가로챌 수 없다.
const RELEASES: [&str; 2] = ["/ESeungJun/calcifer/releases/", "/ESeungJun/moru/releases/"];
/// 지금 앱 버전(워크스페이스 버전).
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");

/// 찾은 새 버전. 화면에 보낸다.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Update {
    /// 새 버전 "1.1.0"
    pub version: String,
    /// 내 컴퓨터에 맞는 설치 파일, 없으면 릴리스 페이지
    pub url: String,
}

/// 브라우저로 열어도 되는 이 저장소의 릴리스 주소인지(`https://github.com/ESeungJun/calcifer/releases/…`).
/// 앞부분 문자열만 비교하면 `…/moru/../../다른곳` 도 통과해 브라우저가 `..` 를 정리한 다른 곳을 연다(#75).
/// 그래서 scheme·host 를 정확히 보고, 경로에 `..`·`.`·인코딩(`%`)·역슬래시·제어 문자·쿼리(`?`)·조각(`#`)이 있으면 거른다.
pub fn safe(url: &str) -> bool {
    if url.chars().any(|c| {
        c == '\\' || c == '%' || c == '?' || c == '#' || (c as u32) <= 32 || c as u32 == 127
    }) {
        return false;
    }
    // host 가 정확히 github.com 이고 바로 / 가 오면 사용자 정보(@)·포트(:)·다른 호스트(github.com.evil)도 없다
    let Some(path) = url
        .strip_prefix("https://github.com")
        .filter(|p| p.starts_with('/'))
    else {
        return false;
    };
    if path.split('/').any(|seg| seg == "." || seg == "..") {
        return false;
    }
    RELEASES.iter().any(|r| path.starts_with(r))
}

/// `v1.2.3`·`1.2.3` → (1, 2, 3). 모양이 다르면 `None`.
pub fn parse(text: &str) -> Option<(u64, u64, u64)> {
    let text = text.trim();
    let text = text.strip_prefix('v').unwrap_or(text);
    let parts: Vec<&str> = text.split('.').collect();
    if parts.len() != 3
        || !parts
            .iter()
            .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
    {
        return None;
    }
    Some((
        parts[0].parse().ok()?,
        parts[1].parse().ok()?,
        parts[2].parse().ok()?,
    ))
}

/// `latest` 가 `current` 보다 새 버전인지. 둘 중 하나라도 모양이 다르면 거짓.
pub fn newer(latest: &str, current: &str) -> bool {
    matches!((parse(latest), parse(current)), (Some(a), Some(b)) if a > b)
}

/// 내 컴퓨터에 맞는 설치 파일 이름 끝. `os`·`arch` 는 Rust(`macos`·`aarch64`)나 1.x(`darwin`·`arm64`) 이름 모두 받는다.
/// Rosetta 로 도는 Intel 판은 x86_64 라 Intel dmg 를 고른다(그래도 돈다).
pub fn wanted(os: &str, arch: &str) -> Option<&'static str> {
    let arch = arch.to_ascii_lowercase();
    if os == "macos" || os == "darwin" {
        return Some(if arch == "arm64" || arch == "aarch64" {
            "-mac-apple-silicon.dmg"
        } else {
            "-mac-intel.dmg"
        });
    }
    if os.starts_with("win") {
        return Some("-windows.zip");
    }
    None
}

/// 1.x 처럼 값이 '참' 인지(null·false·0·빈 글·빈 목록·빈 객체는 거짓).
fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|f| f != 0.0),
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Array(a)) => !a.is_empty(),
        Some(Value::Object(o)) => !o.is_empty(),
    }
}

/// 릴리스 응답에서 새 버전과 받을 주소를 고른다. 새 버전이 아니거나 모양이 이상하면 `None`.
pub fn pick(data: &Value, current: &str, os: &str, arch: &str) -> Option<Update> {
    let data = data.as_object()?;
    if truthy(data.get("draft")) || truthy(data.get("prerelease")) {
        return None;
    }
    let tag = data.get("tag_name")?.as_str()?;
    if !newer(tag, current) {
        return None;
    }
    let page = data.get("html_url")?.as_str().filter(|p| safe(p))?;
    let (a, b, c) = parse(tag)?;
    let version = format!("{a}.{b}.{c}");
    if let (Some(end), Some(Value::Array(assets))) = (wanted(os, arch), data.get("assets")) {
        for asset in assets.iter().filter_map(Value::as_object) {
            let url = asset.get("browser_download_url").and_then(Value::as_str);
            let name = asset.get("name").and_then(Value::as_str);
            if let (Some(url), Some(name)) = (url, name)
                && name.ends_with(end)
                && safe(url)
            {
                return Some(Update {
                    version,
                    url: url.to_string(),
                });
            }
        }
    }
    Some(Update {
        version,
        url: page.to_string(),
    })
}

/// 마지막 확인 시각(초)에서 하루가 지났는지. 기록이 없거나 시계가 거꾸로 갔으면 확인한다.
pub fn due(checked: Option<f64>, now: f64) -> bool {
    match checked {
        None => true,
        Some(last) => now - last >= INTERVAL || now < last,
    }
}

/// 화면 설정(ui.json)의 `update` 칸: `{"checked": 초, "version": "1.2.0", "url": "…"}`(1.x 와 같은 모양).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Saved {
    /// 마지막으로 확인에 성공한 시각(초).
    pub checked: Option<f64>,
    /// 지난번에 찾은 새 버전. 아직 지금보다 새 버전이고 주소가 안전할 때만.
    pub found: Option<Update>,
}

/// `update` 칸을 읽는다. 모양이 다르면 빈 기록(곧 다시 확인).
pub fn saved(value: Option<&Value>, current: &str) -> Saved {
    let Some(map) = value.and_then(Value::as_object) else {
        return Saved::default();
    };
    let checked = map.get("checked").and_then(Value::as_f64);
    let version = map.get("version").and_then(Value::as_str);
    let url = map.get("url").and_then(Value::as_str);
    let found = match (version, url) {
        (Some(v), Some(u)) if safe(u) && newer(v, current) => Some(Update {
            version: v.into(),
            url: u.into(),
        }),
        _ => None,
    };
    Saved { checked, found }
}

/// 확인에 성공했을 때 `update` 칸에 넣을 값. 연결하지 못했으면 부르지 않는다(다음 실행 때 다시 확인).
pub fn record(now: f64, found: Option<&Update>) -> Value {
    let mut map = Map::new();
    map.insert("checked".into(), json!(now));
    if let Some(u) = found {
        map.insert("version".into(), json!(u.version));
        map.insert("url".into(), json!(u.url));
    }
    Value::Object(map)
}

/// 최신 릴리스 응답(JSON 객체). 연결 실패·비공개(404)·깨진 응답이면 `None`. 막히는 함수다.
pub fn fetch(url: &str, timeout: Duration) -> Option<Value> {
    let agent = ureq::AgentBuilder::new().timeout(timeout).build();
    let resp = agent
        .get(url)
        .set("Accept", "application/vnd.github+json")
        .set("User-Agent", &format!("Calcifer/{CURRENT}"))
        .call()
        .ok()?;
    let mut buf = Vec::new();
    resp.into_reader()
        .take(MAX_BYTES)
        .read_to_end(&mut buf)
        .ok()?;
    serde_json::from_slice::<Value>(&buf)
        .ok()
        .filter(Value::is_object)
}

/// 확인 결과.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Checked {
    /// 연결하지 못했다. 기록하지 않고 다음 실행 때 다시 확인한다.
    Unreached,
    /// 확인했고 새 버전이 없다.
    UpToDate,
    /// 새 버전이 있다.
    Found(Update),
}

/// GitHub 에 물어 이 컴퓨터용 새 버전을 찾는다. 막히는 함수다.
pub fn check(current: &str) -> Checked {
    match fetch(LATEST, Duration::from_secs(TIMEOUT)) {
        None => Checked::Unreached,
        Some(data) => match pick(&data, current, std::env::consts::OS, std::env::consts::ARCH) {
            Some(u) => Checked::Found(u),
            None => Checked::UpToDate,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = "https://github.com/ESeungJun/calcifer/releases/tag/v1.1.0";

    fn release(tag: &str) -> Value {
        let base = format!("https://github.com/ESeungJun/calcifer/releases/download/{tag}/");
        let v = &tag[1..];
        let names = [
            format!("Calcifer-{v}-mac-apple-silicon.dmg"),
            format!("Calcifer-{v}-mac-intel.dmg"),
            format!("Calcifer-{v}-windows.zip"),
            "SHA256SUMS".into(),
        ];
        let assets: Vec<Value> = names
            .iter()
            .map(|n| json!({"name": n, "browser_download_url": format!("{base}{n}")}))
            .collect();
        json!({"tag_name": tag, "html_url": PAGE, "draft": false, "prerelease": false, "assets": assets})
    }

    fn with(mut data: Value, key: &str, value: Value) -> Value {
        data[key] = value;
        data
    }

    fn url(data: &Value, os: &str, arch: &str) -> String {
        pick(data, "1.0.0", os, arch).unwrap().url
    }

    #[test]
    fn newer_release() {
        // 1.0.0 앱이 1.1.0 응답을 받으면 새 버전과 내 기종 파일 주소가 나온다
        let got = pick(&release("v1.1.0"), "1.0.0", "darwin", "arm64").unwrap();
        assert_eq!(got.version, "1.1.0");
        assert!(got.url.ends_with("Calcifer-1.1.0-mac-apple-silicon.dmg"));
        assert_eq!(serde_json::to_value(&got).unwrap()["version"], "1.1.0");
    }

    #[test]
    fn fixed_names() {
        // 1.1.0 부터 파일 이름에 버전이 없어도(#56) 내 기종 파일을 고른다
        let base = "https://github.com/ESeungJun/calcifer/releases/download/v1.1.0/";
        let names = [
            "Calcifer-mac-apple-silicon.dmg",
            "Calcifer-mac-intel.dmg",
            "Calcifer-windows.zip",
            "SHA256SUMS",
        ];
        let assets: Vec<Value> = names
            .iter()
            .map(|n| json!({"name": n, "browser_download_url": format!("{base}{n}")}))
            .collect();
        let data = with(release("v1.1.0"), "assets", json!(assets));
        for ((os, arch), name) in [
            (("darwin", "arm64"), names[0]),
            (("macos", "x86_64"), names[1]),
            (("windows", "x86_64"), names[2]),
        ] {
            assert_eq!(url(&data, os, arch), format!("{base}{name}"));
        }
    }

    #[test]
    fn pick_per_platform() {
        // 맥 Apple 칩·Intel·Windows 에서 맞는 파일을 고르고, 모르는 OS 는 릴리스 페이지다
        let data = release("v1.1.0");
        for ((os, arch), end) in [
            (("darwin", "arm64"), "-mac-apple-silicon.dmg"),
            (("macos", "aarch64"), "-mac-apple-silicon.dmg"),
            (("darwin", "x86_64"), "-mac-intel.dmg"),
            (("win32", "AMD64"), "-windows.zip"),
        ] {
            assert!(url(&data, os, arch).ends_with(end), "{os}");
        }
        assert_eq!(url(&data, "linux", "x86_64"), PAGE);
    }

    #[test]
    fn nothing_when_not_newer() {
        // 같은 버전·더 낮은 버전·초안·미리 보기·깨진 응답이면 아무것도 없다
        let cases = [
            release("v1.0.0"),
            release("v0.9.9"),
            with(release("v1.1.0"), "draft", json!(true)),
            with(release("v1.1.0"), "prerelease", json!(true)),
            Value::Null,
            json!([]),
            json!({"tag_name": "v1.1"}),
            json!({"tag_name": "latest"}),
            with(release("v1.1.0"), "tag_name", Value::Null),
            with(release("v1.1.0"), "html_url", Value::Null),
        ];
        for data in cases {
            assert_eq!(pick(&data, "1.0.0", "darwin", "arm64"), None, "{data}");
        }
    }

    #[test]
    fn only_this_repo_urls() {
        // 다른 곳을 가리키는 주소는 열지 않는다
        assert_eq!(
            pick(
                &with(
                    release("v1.1.0"),
                    "html_url",
                    json!("https://evil.example/x")
                ),
                "1.0.0",
                "darwin",
                "arm64"
            ),
            None
        );
        let mut bad = release("v1.1.0");
        for a in bad["assets"].as_array_mut().unwrap() {
            a["browser_download_url"] = json!(format!(
                "https://evil.example/{}",
                a["name"].as_str().unwrap()
            ));
        }
        assert_eq!(url(&bad, "darwin", "arm64"), PAGE);
    }

    #[test]
    fn tricky_urls() {
        // 앞부분만 이 저장소처럼 보이는 주소는 열지 않는다(#75)
        let base = "https://github.com/ESeungJun/calcifer/";
        let tricky = [
            format!("{base}../../evil/r/Calcifer-mac-intel.dmg"),
            format!("{base}releases/download/v1.1.0/../../../../evil/Calcifer-mac-intel.dmg"),
            format!("{base}releases/%2e%2e/%2E%2E/evil/Calcifer-mac-intel.dmg"),
            format!("{base}releases\\..\\evil/Calcifer-mac-intel.dmg"),
            "https://github.com@evil.example/ESeungJun/calcifer/releases/Calcifer-mac-intel.dmg".into(),
            "https://github.com:8443/ESeungJun/calcifer/releases/download/v1.1.0/Calcifer-mac-intel.dmg".into(),
            "http://github.com/ESeungJun/calcifer/releases/download/v1.1.0/Calcifer-mac-intel.dmg".into(),
            "https://github.com.evil.example/ESeungJun/calcifer/releases/download/v1.1.0/Calcifer-mac-intel.dmg".into(),
            "https://github.com/ESeungJun/calcifer-evil/releases/download/v1.1.0/Calcifer-mac-intel.dmg".into(),
            "https://github.com/ESeungJun/calcifer/issues/../releases/download/v1.1.0/Calcifer-mac-intel.dmg".into(),
            "https://github.com/ESeungJun/calcifer/releases/download/v1.1.0/Calcifer-mac-intel.dmg#x\n".into(),
            "https://github.com/ESeungJun/calcifer/releases/download/v1.1.0/Calcifer-mac-intel.dmg?x=1".into(),
        ];
        for bad in &tricky {
            let data = with(
                release("v1.1.0"),
                "assets",
                json!([{"name": "Calcifer-mac-intel.dmg", "browser_download_url": bad}]),
            );
            assert_eq!(url(&data, "darwin", "x86_64"), PAGE, "{bad}");
            assert_eq!(
                pick(
                    &with(release("v1.1.0"), "html_url", json!(bad)),
                    "1.0.0",
                    "darwin",
                    "x86_64"
                ),
                None,
                "{bad}"
            );
        }
        let ok =
            "https://github.com/ESeungJun/calcifer/releases/download/v1.1.0/Calcifer-mac-intel.dmg";
        let data = with(
            release("v1.1.0"),
            "assets",
            json!([{"name": "Calcifer-mac-intel.dmg", "browser_download_url": ok}]),
        );
        assert_eq!(url(&data, "darwin", "x86_64"), ok);
    }

    #[test]
    fn odd_assets() {
        // assets 가 목록이 아니어도 예외 없이 릴리스 페이지로 간다
        for odd in [json!(5), json!("x"), json!({"a": 1}), json!([5, null])] {
            assert_eq!(
                url(&with(release("v1.1.0"), "assets", odd), "darwin", "arm64"),
                PAGE
            );
        }
    }

    #[test]
    fn version_compare() {
        assert!(newer("v1.10.0", "1.9.9"));
        assert!(!newer("v1.0.0", "1.0.0"));
        assert!(!newer("abc", "1.0.0"));
        assert!(!newer("v1.0.0.1", "1.0.0"));
        assert!(parse(CURRENT).is_some(), "앱 버전은 a.b.c 꼴");
        assert_eq!(parse(" v1.2.3 "), Some((1, 2, 3)));
        assert_eq!(parse("1.2."), None);
        assert_eq!(parse("1.-2.3"), None);
    }

    #[test]
    fn due_once_a_day() {
        assert!(due(None, 100.0));
        assert!(!due(Some(100.0), 100.0 + 3600.0));
        assert!(due(Some(100.0), 100.0 + INTERVAL));
        assert!(due(Some(1000.0), 10.0)); // 시계가 거꾸로 갔으면 다시 확인
    }

    #[test]
    fn saved_and_record_match_1x_shape() {
        let found = Update {
            version: "9.0.0".into(),
            url: PAGE.into(),
        };
        let value = record(1234.5, Some(&found));
        assert_eq!(
            value,
            json!({"checked": 1234.5, "version": "9.0.0", "url": PAGE})
        );
        assert_eq!(
            saved(Some(&value), "1.0.0"),
            Saved {
                checked: Some(1234.5),
                found: Some(found)
            }
        );
        assert_eq!(record(7.0, None), json!({"checked": 7.0}));
        // 1.x 가 쓴 정수 시각도 읽고, 이미 그 버전 이상이거나 주소가 이상하면 찾은 것으로 보지 않는다
        assert_eq!(
            saved(
                Some(&json!({"checked": 7, "version": "9.0.0", "url": PAGE})),
                "9.0.0"
            )
            .found,
            None
        );
        assert_eq!(
            saved(
                Some(&json!({"version": "9.0.0", "url": "https://evil.example/x"})),
                "1.0.0"
            )
            .found,
            None
        );
        assert_eq!(
            saved(Some(&json!({"checked": 7})), "1.0.0").checked,
            Some(7.0)
        );
        assert_eq!(saved(Some(&json!("깨짐")), "1.0.0"), Saved::default());
        assert_eq!(saved(None, "1.0.0"), Saved::default());
    }
}
