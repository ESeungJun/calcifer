//! Moru 로 쓴 양(#97). 단계마다 CLI 결과의 토큰·추정 비용을 날짜별로 usage.json 에 쌓는다.
//! 요금제 한도(5시간·주간 %)는 CLI 가 단계 중에 알려 주는 값(Claude Code `rate_limit_event`,
//! Codex `rate_limits`)을 limits.json 에 마지막 값으로 남긴다. 열쇠·토큰은 읽지 않는다(설계서 「사용량」).

use crate::engine::{ServiceId, Usage};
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
    }
}

fn read(base: &Path) -> Map<String, Value> {
    std::fs::read_to_string(base.join("usage.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default()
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
        "five_hour" => "5시간".into(),
        "seven_day" => "주간".into(),
        "seven_day_opus" => "주간 (Opus)".into(),
        "seven_day_sonnet" => "주간 (Sonnet)".into(),
        other => other.replace('_', " "),
    }
}

fn minutes_name(m: u64) -> String {
    match m {
        300 => "5시간".into(),
        10080 => "주간".into(),
        m if m % 1440 == 0 => format!("{}일", m / 1440),
        m if m % 60 == 0 => format!("{}시간", m / 60),
        m => format!("{m}분"),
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

/// 마지막 한도 값을 남긴다(limits.json).
pub fn save_limits(base: &Path, service: ServiceId, windows: &[Window]) {
    let _g = WRITE.lock().unwrap();
    let path = base.join("limits.json");
    let mut all: Map<String, Value> = std::fs::read_to_string(&path)
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default();
    let item = Limits {
        service: key(service).into(),
        at: chrono::Utc::now().timestamp(),
        windows: windows.to_vec(),
    };
    all.insert(
        key(service).into(),
        serde_json::to_value(item).unwrap_or_default(),
    );
    let _ = crate::store::write_atomic(&path, &Value::Object(all).to_string(), false);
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
    fn keeps_last_limits_per_service() {
        let dir = std::env::temp_dir().join(format!("moru-limits-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let w = vec![Window {
            name: "5시간".into(),
            used: 10.0,
            resets_at: None,
        }];
        save_limits(&dir, ServiceId::Claude, &w);
        save_limits(
            &dir,
            ServiceId::Claude,
            &[Window {
                used: 20.0,
                ..w[0].clone()
            }],
        );
        save_limits(&dir, ServiceId::Codex, &w);
        let all = limits(&dir);
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].service, "claude");
        assert_eq!(all[0].windows[0].used, 20.0);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn adds_by_day_and_sums_week() {
        let dir = std::env::temp_dir().join(format!("moru-usage-{}", std::process::id()));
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
}
