//! Calcifer 로 쓴 양(#97). 단계마다 CLI 결과의 토큰·추정 비용을 날짜별로 usage.json 에 쌓는다.
//! 요금제 한도(5시간·주간 %)는 CLI 가 단계 중에 알려 주는 값(Claude Code `rate_limit_event`,
//! Codex `rate_limits`)을 limits.json 에 마지막 값으로 남긴다. 열쇠·토큰은 읽지 않는다(설계서 「사용량」).

use crate::engine::{ServiceId, Usage};
use crate::tr;
use serde::Serialize;
use serde_json::{Map, Value, json};
use std::path::Path;
use std::sync::Mutex;

static WRITE: Mutex<()> = Mutex::new(());
const KEEP_DAYS: usize = 60;

fn key(s: ServiceId) -> &'static str {
    match s {
        ServiceId::Claude => "claude",
        ServiceId::Codex => "codex",
        ServiceId::Gemini => "gemini",
    }
}

fn read(base: &Path) -> Map<String, Value> {
    crate::store::read_json_or_keep(&base.join("usage.json")).unwrap_or_default()
}

/// 오늘 칸에 더한다. 실패해도 대화는 이어진다.
pub fn record(base: &Path, service: ServiceId, u: &Usage) {
    record_on(
        base,
        &chrono::Local::now().format("%Y-%m-%d").to_string(),
        service,
        u,
    );
}

pub fn record_on(base: &Path, day: &str, service: ServiceId, u: &Usage) {
    if u.total() == 0 && u.cost == 0.0 {
        return;
    }
    let _g = WRITE.lock().unwrap();
    let mut all = read(base);
    let slot = all.entry(day.to_string()).or_insert_with(|| json!({}));
    let mut cur: Usage = slot
        .get(key(service))
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default();
    cur.add(u);
    if let Some(o) = slot.as_object_mut() {
        o.insert(
            key(service).into(),
            serde_json::to_value(&cur).unwrap_or_default(),
        );
    }
    // 오래된 날은 지운다
    let mut days: Vec<String> = all.keys().cloned().collect();
    days.sort();
    if days.len() > KEEP_DAYS {
        for d in &days[..days.len() - KEEP_DAYS] {
            all.remove(d);
        }
    }
    let _ = crate::store::write_atomic(
        &base.join("usage.json"),
        &Value::Object(all).to_string(),
        false,
    );
}

#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct Summary {
    pub today: u64,
    pub week: u64,
    pub week_cost: f64,
}

/// 오늘·최근 7일 합계.
pub fn summary(base: &Path) -> Summary {
    summary_on(base, chrono::Local::now().date_naive())
}

pub fn summary_on(base: &Path, today: chrono::NaiveDate) -> Summary {
    let all = read(base);
    let mut out = Summary::default();
    for (day, v) in &all {
        let Ok(d) = chrono::NaiveDate::parse_from_str(day, "%Y-%m-%d") else {
            continue;
        };
        let age = (today - d).num_days();
        if !(0..7).contains(&age) {
            continue;
        }
        for (_, u) in v.as_object().into_iter().flatten() {
            let u: Usage = serde_json::from_value(u.clone()).unwrap_or_default();
            out.week += u.total();
            out.week_cost += u.cost;
            if age == 0 {
                out.today += u.total();
            }
        }
    }
    out
}

/// 요금제 한도 창 하나. `used` 는 0~100(%), `resets_at` 은 초기화 시각(유닉스 초).
#[derive(Clone, Debug, PartialEq, Serialize, serde::Deserialize)]
pub struct Window {
    pub name: String,
    pub used: f64,
    pub resets_at: Option<i64>,
}

/// 서비스 하나의 마지막 한도 값과 받은 시각.
#[derive(Clone, Debug, PartialEq, Serialize, serde::Deserialize)]
pub struct Limits {
    pub service: String,
    pub at: i64,
    pub windows: Vec<Window>,
}

fn window_name(key: &str) -> String {
    match key {
        "five_hour" => "5시간".into(), // i18n-ok: 사용량 칸 이름(화면이 비교)
        "seven_day" => "주간".into(),  // i18n-ok: 사용량 칸 이름(화면이 비교)
        "seven_day_opus" => "주간 (Opus)".into(), // i18n-ok: 사용량 칸 이름(화면이 비교)
        "seven_day_sonnet" => "주간 (Sonnet)".into(), // i18n-ok: 사용량 칸 이름(화면이 비교)
        other => other.replace('_', " "),
    }
}

fn minutes_name(m: u64) -> String {
    // i18n-ok-begin: 사용량 칸 이름(화면이 비교)
    if m == 300 {
        return "5시간".into();
    }
    if m == 10080 {
        return "주간".into();
    }
    // i18n-ok-end
    match m {
        m if m % 1440 == 0 => tr!("{n}일", n = m / 1440),
        m if m % 60 == 0 => tr!("{n}시간", n = m / 60),
        m => tr!("{m}분", m),
    }
}

/// Claude Code `rate_limit_event` 의 `rate_limit_info`.
pub fn from_claude(info: &Value) -> Vec<Window> {
    let mut out = vec![];
    if let Some(all) = info["unifiedWindows"].as_object() {
        for (k, w) in all {
            if let Some(u) = w["utilization"].as_f64() {
                out.push(Window {
                    name: window_name(k),
                    used: (u * 100.0).clamp(0.0, 100.0),
                    resets_at: w["resetsAt"].as_i64(),
                });
            }
        }
    } else if let (Some(k), Some(u)) =
        (info["rateLimitType"].as_str(), info["utilization"].as_f64())
    {
        out.push(Window {
            name: window_name(k),
            used: (u * 100.0).clamp(0.0, 100.0),
            resets_at: info["resetsAt"].as_i64(),
        });
    }
    out
}

/// Codex `rate_limits` (`primary`·`secondary`). 실계정으로 아직 확인하지 못한 꼴이라 칸이 없으면 건너뛴다.
pub fn from_codex(limits: &Value, now: i64) -> Vec<Window> {
    let mut out = vec![];
    for slot in ["primary", "secondary"] {
        let w = &limits[slot];
        let Some(used) = w["used_percent"].as_f64() else {
            continue;
        };
        let name = w["window_minutes"]
            .as_u64()
            .map_or_else(|| slot.to_string(), minutes_name);
        let resets_at = w["resets_at"]
            .as_i64()
            .or_else(|| w["resets_in_seconds"].as_i64().map(|s| now + s));
        out.push(Window {
            name,
            used: used.clamp(0.0, 100.0),
            resets_at,
        });
    }
    out
}

fn find_key<'a>(v: &'a Value, key: &str, depth: usize) -> Option<&'a Value> {
    if depth > 6 {
        return None;
    }
    match v {
        Value::Object(m) => m
            .get(key)
            .or_else(|| m.values().find_map(|x| find_key(x, key, depth + 1))),
        Value::Array(a) => a.iter().find_map(|x| find_key(x, key, depth + 1)),
        _ => None,
    }
}

/// CLI 출력 한 줄에서 한도 값을 찾는다. 없으면 빈칸.
pub fn windows_in(service: ServiceId, line: &str) -> Vec<Window> {
    let Ok(v) = serde_json::from_str::<Value>(line) else {
        return vec![];
    };
    match service {
        ServiceId::Claude if v["type"] == "rate_limit_event" => from_claude(&v["rate_limit_info"]),
        ServiceId::Codex => find_key(&v, "rate_limits", 0)
            .map(|l| from_codex(l, chrono::Utc::now().timestamp()))
            .unwrap_or_default(),
        _ => vec![],
    }
}

/// 한 단계에서 온 한도 값을 모은다. 창(5시간·주간)마다 따로 알려 오기도 해서, 같은 창만 새 값으로 바꾼다(이슈 303)
pub fn merge(into: &mut Vec<Window>, new: Vec<Window>) {
    for w in new {
        match into.iter_mut().find(|o| o.name == w.name) {
            Some(o) => *o = w,
            None => into.push(w),
        }
    }
}

/// 한도에 걸렸을 때 풀리는 시각(유닉스 초). 오류 글에 `…|1797243000` 꼴 시각이 있으면 그것,
/// 없으면 그 서비스의 마지막 한도 값 중 다 쓴 창(99.5% 이상)의 가장 늦은 초기화 시각. 모르면 빈칸.
/// `account` 는 고른 계정 id(#252). 한도는 계정마다 따로 남는다
pub fn reset_time(
    base: &Path,
    service: ServiceId,
    account: Option<&str>,
    error: &str,
    now: i64,
) -> Option<i64> {
    // 오류 글의 `|10자리` 중 앞으로 올 첫 시각. 8일보다 먼 값은 믿지 않는다(주간 한도보다 김, 코드 리뷰)
    let from_text = error.split('|').skip(1).find_map(|part| {
        let digits: String = part.chars().take_while(char::is_ascii_digit).collect();
        (digits.len() == 10)
            .then(|| digits.parse::<i64>().ok())
            .flatten()
            .filter(|t| *t > now && *t <= now + 8 * 86_400)
    });
    if let Some(t) = from_text {
        return Some(t);
    }
    full_until(base, service, account, now)
}

/// 저장된 한도 값에서 다 쓴 창(99.5% 이상)이 풀리는 가장 늦은 시각. 다 쓴 창이 없거나 모두 초기화됐으면 빈칸
fn full_until(base: &Path, service: ServiceId, account: Option<&str>, now: i64) -> Option<i64> {
    limits(base)
        .into_iter()
        .find(|l| l.service == crate::accounts::usage_key(key(service), account))?
        .windows
        .iter()
        .filter(|w| w.used >= 99.5)
        .filter_map(|w| w.resets_at)
        .filter(|t| *t > now)
        .max()
}

/// 저장된 한도 값으로 보아 지금 다 쓴 AI 인지(다른 AI 로 이어받을 후보에서 뺀다, 이슈 481)
pub fn used_up(base: &Path, service: ServiceId, account: Option<&str>, now: i64) -> bool {
    full_until(base, service, account, now).is_some()
}

/// 마지막 한도 값을 남긴다(limits.json). 더한 계정은 `claude@<id>` 처럼 따로 둔다(#252)
pub fn save_limits(base: &Path, service: ServiceId, account: Option<&str>, windows: &[Window]) {
    let name = crate::accounts::usage_key(key(service), account);
    let _g = WRITE.lock().unwrap();
    let path = base.join("limits.json");
    let mut all: Map<String, Value> = crate::store::read_json_or_keep(&path).unwrap_or_default();
    let now = chrono::Utc::now().timestamp();
    // 이번에 온 창만 바꾸고, 앞에 남긴 다른 창은 초기화 시각이 지나지 않았으면 둔다(이슈 303 리뷰)
    let mut kept: Vec<Window> = all
        .get(&name)
        .and_then(|v| serde_json::from_value::<Limits>(v.clone()).ok())
        .map(|l| l.windows)
        .unwrap_or_default();
    kept.retain(|w| w.resets_at.is_some_and(|t| t > now));
    merge(&mut kept, windows.to_vec());
    let item = Limits {
        service: name.clone(),
        at: now,
        windows: kept,
    };
    all.insert(name, serde_json::to_value(item).unwrap_or_default());
    let _ = crate::store::write_atomic(&path, &Value::Object(all).to_string(), false);
}

/// 지운 계정의 한도 값을 뺀다(#252). 서비스 이름 그대로인 기본 계정 값은 건드리지 않는다
pub fn forget_limits(base: &Path, service: ServiceId, account: &str) {
    let name = crate::accounts::usage_key(key(service), Some(account));
    let _g = WRITE.lock().unwrap();
    let path = base.join("limits.json");
    let Some(mut all) = std::fs::read_to_string(&path)
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v.as_object().cloned())
    else {
        return;
    };
    if all.remove(&name).is_some() {
        let _ = crate::store::write_atomic(&path, &Value::Object(all).to_string(), false);
    }
}

/// 서비스별 마지막 한도 값.
pub fn limits(base: &Path) -> Vec<Limits> {
    let Ok(t) = std::fs::read_to_string(base.join("limits.json")) else {
        return vec![];
    };
    let Ok(Value::Object(all)) = serde_json::from_str::<Value>(&t) else {
        return vec![];
    };
    let mut out: Vec<Limits> = all
        .values()
        .filter_map(|v| serde_json::from_value(v.clone()).ok())
        .collect();
    out.sort_by(|a, b| a.service.cmp(&b.service));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reset_time_from_error_or_full_window() {
        let base = std::env::temp_dir().join(format!("calcifer-reset-{}", std::process::id()));
        std::fs::create_dir_all(&base).unwrap();
        let now = 1_797_000_000;
        // 오류 글에 시각이 있으면 그것
        assert_eq!(
            reset_time(
                &base,
                ServiceId::Claude,
                None,
                "Claude AI usage limit reached|1797243000",
                now
            ),
            Some(1797243000)
        );
        // 지난 시각은 건너뛰고 뒤 후보, 8일보다 먼 값은 믿지 않음
        assert_eq!(
            reset_time(
                &base,
                ServiceId::Claude,
                None,
                "limit|1700000000 then|1797243000",
                now
            ),
            Some(1797243000)
        );
        assert_eq!(
            reset_time(&base, ServiceId::Claude, None, "limit|9999999999", now),
            None
        );
        // 기록이 없으면 모름
        assert_eq!(
            reset_time(&base, ServiceId::Claude, None, "rate limit", now),
            None
        );
        // 다 쓴 창의 초기화 시각(지난 시각은 빼고 가장 늦은 것)
        save_limits(
            &base,
            ServiceId::Claude,
            None,
            &[
                Window {
                    name: "5시간".into(),
                    used: 100.0,
                    resets_at: Some(now + 600),
                },
                Window {
                    name: "주간".into(),
                    used: 40.0,
                    resets_at: Some(now + 9_000),
                },
                Window {
                    name: "옛".into(),
                    used: 100.0,
                    resets_at: Some(now - 5),
                },
            ],
        );
        assert_eq!(
            reset_time(&base, ServiceId::Claude, None, "rate limit", now),
            Some(now + 600)
        );
        // 다른 서비스 기록은 보지 않는다
        assert_eq!(
            reset_time(&base, ServiceId::Codex, None, "rate limit", now),
            None
        );
        std::fs::remove_dir_all(&base).ok();
    }

    /// 이슈 303: 창마다 따로 온 한도 값을 모두 남기고, 같은 창은 새 값으로 바꾼다
    #[test]
    fn limit_events_are_merged_by_window() {
        let w = |name: &str, used: f64| Window {
            name: name.into(),
            used,
            resets_at: None,
        };
        let mut all = vec![];
        merge(&mut all, vec![w("5시간", 10.0)]);
        merge(&mut all, vec![w("주간", 40.0)]);
        merge(&mut all, vec![w("5시간", 12.0)]);
        assert_eq!(all.len(), 2);
        assert_eq!((all[0].used, all[1].used), (12.0, 40.0));
    }

    #[test]
    fn reads_claude_rate_limit_event() {
        // 2026-12-14 실계정(Claude Code 2.1.346) 출력 꼴 그대로
        let line = r#"{"type":"rate_limit_event","rate_limit_info":{"status":"allowed","resetsAt":1797243000,"rateLimitType":"five_hour","unifiedWindows":{"five_hour":{"utilization":0.57,"resetsAt":1797243000,"status":"allowed"},"seven_day":{"utilization":0.7,"resetsAt":1797447600,"status":"allowed"}}}}"#;
        let w = windows_in(ServiceId::Claude, line);
        assert_eq!(w.len(), 2);
        assert_eq!(w[0].name, "5시간");
        assert!((w[0].used - 57.0).abs() < 1e-9);
        assert_eq!(w[1].name, "주간");
        assert_eq!(w[1].resets_at, Some(1797447600));
        assert!(windows_in(ServiceId::Claude, r#"{"type":"result"}"#).is_empty());
        assert!(windows_in(ServiceId::Claude, "not json").is_empty());
    }

    #[test]
    fn reads_codex_rate_limits_anywhere() {
        let line = r#"{"type":"event_msg","payload":{"type":"token_count","rate_limits":{"primary":{"used_percent":12.5,"window_minutes":300,"resets_in_seconds":60},"secondary":{"used_percent":140,"window_minutes":10080,"resets_at":1797447600}}}}"#;
        let w = windows_in(ServiceId::Codex, line);
        assert_eq!(w.len(), 2);
        assert_eq!(w[0].name, "5시간");
        assert!(w[0].resets_at.is_some());
        assert_eq!(w[1].used, 100.0);
    }

    #[test]
    fn limits_are_kept_per_account() {
        let dir = std::env::temp_dir().join(format!("calcifer-limits-acc-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let w = |used: f64| {
            vec![Window {
                name: "five_hour".into(),
                used,
                resets_at: Some(4_000_000_000),
            }]
        };
        save_limits(&dir, ServiceId::Claude, None, &w(10.0));
        save_limits(&dir, ServiceId::Claude, Some("0123456789ab"), &w(100.0));
        let all = limits(&dir);
        assert_eq!(all.len(), 2);
        assert!(
            all.iter()
                .any(|l| l.service == "claude" && l.windows[0].used == 10.0)
        );
        assert!(all.iter().any(|l| l.service == "claude@0123456789ab"));
        // 다 쓴 것은 그 계정만
        assert_eq!(
            reset_time(&dir, ServiceId::Claude, None, "rate limit", 0),
            None
        );
        assert_eq!(
            reset_time(
                &dir,
                ServiceId::Claude,
                Some("0123456789ab"),
                "rate limit",
                0
            ),
            Some(4_000_000_000)
        );
        // 지운 계정의 값만 빠진다
        forget_limits(&dir, ServiceId::Claude, "0123456789ab");
        let all = limits(&dir);
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].service, "claude");
    }

    /// 이슈 303 리뷰: 한 창만 온 단계가 끝나도 앞에 남긴 다른 창은 남고, 초기화가 지난 창은 빠진다
    #[test]
    fn saved_windows_survive_a_partial_update() {
        let dir = std::env::temp_dir().join(format!("calcifer-limits-part-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let now = chrono::Utc::now().timestamp();
        let w = |name: &str, used, at| Window {
            name: name.into(),
            used,
            resets_at: Some(at),
        };
        let first = [
            w("5시간", 10.0, now + 100),
            w("주간", 99.9, now + 900),
            w("옛것", 1.0, now - 1),
        ];
        save_limits(&dir, ServiceId::Claude, None, &first);
        save_limits(
            &dir,
            ServiceId::Claude,
            None,
            &[w("5시간", 20.0, now + 200)],
        );
        let got = &limits(&dir)[0].windows;
        assert_eq!(got.len(), 2, "{got:?}");
        assert!(got.iter().any(|x| x.name == "5시간" && x.used == 20.0));
        assert_eq!(
            reset_time(&dir, ServiceId::Claude, None, "rate limit", now),
            Some(now + 900)
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn keeps_last_limits_per_service() {
        let dir = std::env::temp_dir().join(format!("calcifer-limits-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let w = vec![Window {
            name: "5시간".into(),
            used: 10.0,
            resets_at: None,
        }];
        save_limits(&dir, ServiceId::Claude, None, &w);
        save_limits(
            &dir,
            ServiceId::Claude,
            None,
            &[Window {
                used: 20.0,
                ..w[0].clone()
            }],
        );
        save_limits(&dir, ServiceId::Codex, None, &w);
        let all = limits(&dir);
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].service, "claude");
        assert_eq!(all[0].windows[0].used, 20.0);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn usage_limits_broken() {
        // 깨진 줄·모양이 다른 값은 빈칸으로(앱은 그 칸에 "아직 받지 못했어요" 안내)
        for line in [
            "",
            "not json",
            r#"{"type":"rate_limit_event"}"#,
            r#"{"type":"rate_limit_event","rate_limit_info":{"unifiedWindows":{"five_hour":{"utilization":"많이"}}}}"#,
            r#"{"type":"rate_limit_event","rate_limit_info":[1,2]}"#,
        ] {
            assert!(windows_in(ServiceId::Claude, line).is_empty(), "{line}");
        }
        assert!(
            windows_in(
                ServiceId::Codex,
                r#"{"rate_limits":{"primary":{"used_percent":null}}}"#
            )
            .is_empty()
        );
        // 저장 파일이 깨졌거나 한 서비스 칸만 깨져도 나머지는 읽고, 다음 저장이 파일을 되살린다
        let dir =
            std::env::temp_dir().join(format!("calcifer-limits-broken-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("limits.json"), "{깨짐").unwrap();
        assert!(limits(&dir).is_empty());
        std::fs::write(
            dir.join("limits.json"),
            r#"{"codex":"이상한 값","claude":{"service":"claude","at":1,"windows":[]}}"#,
        )
        .unwrap();
        assert_eq!(limits(&dir).len(), 1);
        let w = Window {
            name: "5시간".into(),
            used: 1.0,
            resets_at: None,
        };
        std::fs::write(dir.join("limits.json"), "{깨짐").unwrap();
        save_limits(&dir, ServiceId::Claude, None, &[w]);
        assert_eq!(limits(&dir)[0].windows[0].used, 1.0);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn usage_no_token_leak() {
        // 한도 줄에 계정·토큰 같은 칸이 섞여 와도 남기는 것은 창 이름·사용률·초기화 시각뿐이다
        let line = r#"{"type":"rate_limit_event","session_id":"s-secret","rate_limit_info":{"accountUuid":"acc-secret","oauthToken":"sk-ant-oat01-secret","email":"a@b.c","unifiedWindows":{"five_hour":{"utilization":0.4,"resetsAt":100,"token":"tok-secret"}}}}"#;
        let w = windows_in(ServiceId::Claude, line);
        assert_eq!(w.len(), 1);
        let dir = std::env::temp_dir().join(format!("calcifer-limits-leak-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        save_limits(&dir, ServiceId::Claude, None, &w);
        let saved = std::fs::read_to_string(dir.join("limits.json")).unwrap();
        for bad in ["secret", "sk-ant", "a@b.c", "accountUuid", "token"] {
            assert!(!saved.contains(bad), "{bad} 가 남았어요: {saved}");
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn adds_by_day_and_sums_week() {
        let dir = std::env::temp_dir().join(format!("calcifer-usage-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let u = Usage {
            input: 10,
            output: 5,
            cost: 0.5,
            ..Default::default()
        };
        record_on(&dir, "2026-12-14", ServiceId::Claude, &u);
        record_on(&dir, "2026-12-14", ServiceId::Claude, &u);
        record_on(&dir, "2026-12-10", ServiceId::Codex, &u);
        record_on(&dir, "2026-11-01", ServiceId::Codex, &u);
        let s = summary_on(&dir, chrono::NaiveDate::from_ymd_opt(2026, 12, 14).unwrap());
        assert_eq!(s.today, 30);
        assert_eq!(s.week, 45);
        assert!((s.week_cost - 1.5).abs() < 1e-9);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn broken_usage_file_starts_from_zero() {
        // 사용량 기록이 깨져도 앱이 멈추지 않고 0부터 다시 센다(#97)
        let dir =
            std::env::temp_dir().join(format!("calcifer-usage-broken-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("usage.json"), "{깨짐").unwrap();
        let today = chrono::NaiveDate::from_ymd_opt(2026, 12, 14).unwrap();
        assert_eq!(summary_on(&dir, today).today, 0);
        let u = Usage {
            input: 7,
            output: 3,
            ..Default::default()
        };
        record_on(&dir, "2026-12-14", ServiceId::Claude, &u);
        assert_eq!(
            summary_on(&dir, today).today,
            10,
            "다음 기록부터 다시 쌓여요"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
}
