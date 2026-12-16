//! 정해진 시간마다 같은 요청 돌리기(이슈 159). 언제 돌릴지(`next_after`·`due`)는 순수 함수이고,
//! 저장은 앱 데이터 폴더 `schedules.json` 에 한다. 실제로 보내는 일은 앱이 한다(Calcifer 가 켜져 있을 때만 돈다).
//!
//! - 자동으로 도는 요청은 늘 읽기만 한다(파일을 바꾸지 않음). 사람이 확인하지 않는 동안 폴더가 바뀌지 않게.
//! - 컴퓨터가 꺼져 있던 동안 놓친 차례는 한 번만 돌린다(밀린 횟수만큼 몰아서 돌리지 않는다).

use chrono::{DateTime, Datelike, Duration, Local, NaiveTime, TimeZone, Weekday};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const FILE: &str = "schedules.json";
/// 대화 하나에 둘 수 있는 예약 수
pub const MAX_PER_CHAT: usize = 5;
pub const TEXT_CHARS: usize = 2000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Repeat {
    /// 매일
    Daily,
    /// 평일(월~금)
    Weekdays,
    /// 매주 `weekday` 요일
    Weekly,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Job {
    pub id: String,
    /// 돌릴 대화
    pub chat: String,
    pub text: String,
    pub repeat: Repeat,
    /// 0~23
    pub hour: u32,
    /// 0~59
    pub minute: u32,
    /// Weekly 일 때 요일(0=월 … 6=일)
    #[serde(default)]
    pub weekday: u32,
    #[serde(default = "yes")]
    pub on: bool,
    /// 만든 때(초). 처음 차례는 이 뒤부터 센다
    pub created: i64,
    /// 마지막으로 돌린 때(초)
    #[serde(default)]
    pub last: Option<i64>,
}

fn yes() -> bool {
    true
}

impl Job {
    /// 화면에 보일 한 줄: "평일 오전 9:00"
    pub fn when(&self) -> String {
        let (pm, h) = match self.hour {
            0 => (false, 12),
            1..=11 => (false, self.hour),
            12 => (true, 12),
            _ => (true, self.hour - 12),
        };
        let m = format!("{:02}", self.minute);
        // 영어는 어순이 달라 경우마다 완성된 문장으로 둔다
        match (self.repeat, pm) {
            (Repeat::Daily, false) => crate::tr!("매일 오전 {h}:{m}", h, m),
            (Repeat::Daily, true) => crate::tr!("매일 오후 {h}:{m}", h, m),
            (Repeat::Weekdays, false) => crate::tr!("평일 오전 {h}:{m}", h, m),
            (Repeat::Weekdays, true) => crate::tr!("평일 오후 {h}:{m}", h, m),
            (Repeat::Weekly, _) => {
                let day = [
                    crate::tr!("월요일"),
                    crate::tr!("화요일"),
                    crate::tr!("수요일"),
                    crate::tr!("목요일"),
                    crate::tr!("금요일"),
                    crate::tr!("토요일"),
                    crate::tr!("일요일"),
                ][self.weekday.min(6) as usize];
                if pm {
                    crate::tr!("매주 {day} 오후 {h}:{m}", day, h, m)
                } else {
                    crate::tr!("매주 {day} 오전 {h}:{m}", day, h, m)
                }
            }
        }
    }

    fn fits(&self, day: Weekday) -> bool {
        match self.repeat {
            Repeat::Daily => true,
            Repeat::Weekdays => !matches!(day, Weekday::Sat | Weekday::Sun),
            Repeat::Weekly => day.num_days_from_monday() == self.weekday,
        }
    }

    /// `after`(초) 뒤에 오는 첫 차례(지역 시간). 8일 안에 없으면 None(값이 이상할 때)
    pub fn next_after<Tz: TimeZone>(&self, tz: &Tz, after: i64) -> Option<DateTime<Tz>> {
        let start = tz.timestamp_opt(after, 0).single()?;
        let at = NaiveTime::from_hms_opt(self.hour, self.minute, 0)?;
        for d in 0..=8 {
            let day = start.date_naive() + Duration::days(d);
            if !self.fits(day.weekday()) {
                continue;
            }
            // 서머타임으로 없는 시각이면 그날은 건너뛴다
            let Some(t) = tz.from_local_datetime(&day.and_time(at)).earliest() else {
                continue;
            };
            if t.timestamp() > after {
                return Some(t);
            }
        }
        None
    }

    /// 지금(초) 돌릴 차례인지. 마지막으로 돌린 때(없으면 만든 때) 뒤의 첫 차례가 지났으면 참
    pub fn due<Tz: TimeZone>(&self, tz: &Tz, now: i64) -> bool {
        self.on
            && self
                .next_after(tz, self.last.unwrap_or(self.created))
                .is_some_and(|t| t.timestamp() <= now)
    }

    /// 이 컴퓨터 시간대로 지금 돌릴 차례인지
    pub fn due_now(&self, now: i64) -> bool {
        self.due(&Local, now)
    }

    /// 다음 차례(지역, 화면용 초)
    pub fn next(&self, now: i64) -> Option<i64> {
        self.next_after(&Local, self.last.unwrap_or(self.created).max(now))
            .map(|t| t.timestamp())
    }
}

/// 값 다듬기·검사. 문제가 있으면 사용자에게 보일 글
pub fn clean(mut j: Job) -> Result<Job, String> {
    j.text = j.text.trim().to_string();
    if j.text.is_empty() {
        return Err(crate::tr!("돌릴 요청을 적어 주세요.").into());
    }
    if j.text.chars().count() > TEXT_CHARS {
        return Err(crate::tr!(
            "요청은 {TEXT_CHARS}자까지 적을 수 있어요.",
            TEXT_CHARS
        ));
    }
    if j.hour > 23 || j.minute > 59 || j.weekday > 6 {
        return Err(crate::tr!("시간을 다시 골라 주세요.").into());
    }
    Ok(j)
}

pub struct Book {
    path: PathBuf,
    pub jobs: Vec<Job>,
}

impl Book {
    pub fn open(base: &Path) -> Book {
        let path = base.join(FILE);
        let jobs = std::fs::read_to_string(&path)
            .ok()
            .and_then(|t| serde_json::from_str::<Vec<serde_json::Value>>(&t).ok())
            .map(|list| {
                list.into_iter()
                    .filter_map(|v| serde_json::from_value(v).ok())
                    .collect()
            })
            .unwrap_or_default();
        Book { path, jobs }
    }

    pub fn save(&self) -> Result<(), String> {
        let text = serde_json::to_string_pretty(&self.jobs).map_err(|e| e.to_string())?;
        crate::store::write_atomic(&self.path, &text, true)
            .map_err(|_| crate::tr!("예약을 저장하지 못했어요. 다시 눌러 주세요.").to_string())
    }

    /// 더하거나(같은 id 가 없으면) 고친다. 고칠 때 `j.created` 에는 지금 시각을 넣는다
    pub fn put(&mut self, j: Job) -> Result<(), String> {
        let j = clean(j)?;
        if let Some(old) = self.jobs.iter_mut().find(|o| o.id == j.id) {
            // 고치거나 다시 켜면 지금부터 센다: 꺼 둔 동안 놓친 차례가 켜는 순간 돌지 않게.
            // 넘어온 j.created 가 지금이다. 만든 때는 그대로 둔다
            let created = old.created;
            let last = Some(old.last.unwrap_or(0).max(j.created));
            *old = Job { created, last, ..j };
        } else {
            if self.jobs.iter().filter(|o| o.chat == j.chat).count() >= MAX_PER_CHAT {
                return Err(crate::tr!(
                    "대화 하나에 예약은 {MAX_PER_CHAT}개까지 둘 수 있어요.",
                    MAX_PER_CHAT
                ));
            }
            self.jobs.push(j);
        }
        self.save()
    }

    pub fn remove(&mut self, id: &str) -> Result<(), String> {
        self.jobs.retain(|j| j.id != id);
        self.save()
    }

    /// 지운 대화의 예약도 지운다
    pub fn forget_chat(&mut self, chat: &str) {
        let before = self.jobs.len();
        self.jobs.retain(|j| j.chat != chat);
        if before != self.jobs.len() {
            let _ = self.save();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::FixedOffset;

    fn kst() -> FixedOffset {
        FixedOffset::east_opt(9 * 3600).unwrap()
    }

    fn at(y: i32, m: u32, d: u32, h: u32, mi: u32) -> i64 {
        kst()
            .with_ymd_and_hms(y, m, d, h, mi, 0)
            .unwrap()
            .timestamp()
    }

    fn job(repeat: Repeat, weekday: u32, created: i64) -> Job {
        Job {
            id: "j".into(),
            chat: "c".into(),
            text: "오늘 메일 정리".into(),
            repeat,
            hour: 9,
            minute: 0,
            weekday,
            on: true,
            created,
            last: None,
        }
    }

    #[test]
    fn weekdays_skip_weekend_and_run_once_after_a_gap() {
        // 2026-12-18 은 금요일
        let fri_10 = at(2026, 12, 18, 10, 0);
        let mut j = job(Repeat::Weekdays, 0, fri_10);
        let next = j.next_after(&kst(), fri_10).unwrap();
        assert_eq!(
            next.timestamp(),
            at(2026, 12, 21, 9, 0),
            "다음 평일은 월요일 9시"
        );
        assert!(!j.due(&kst(), at(2026, 12, 21, 8, 59)));
        assert!(j.due(&kst(), at(2026, 12, 21, 9, 0)));
        // 수요일까지 꺼져 있었어도 한 번 돌고 나면 다음 차례는 목요일
        j.last = Some(at(2026, 12, 23, 14, 0));
        assert!(!j.due(&kst(), at(2026, 12, 23, 14, 1)));
        assert_eq!(
            j.next_after(&kst(), j.last.unwrap()).unwrap().timestamp(),
            at(2026, 12, 24, 9, 0)
        );
    }

    #[test]
    fn weekly_and_daily_and_labels() {
        let mon = at(2026, 12, 21, 9, 30);
        let j = job(Repeat::Weekly, 2, mon); // 수요일
        assert_eq!(
            j.next_after(&kst(), mon).unwrap().timestamp(),
            at(2026, 12, 23, 9, 0)
        );
        assert_eq!(j.when(), "매주 수요일 오전 9:00");
        let d = job(Repeat::Daily, 0, mon);
        assert_eq!(
            d.next_after(&kst(), mon).unwrap().timestamp(),
            at(2026, 12, 22, 9, 0)
        );
        let mut late = d.clone();
        late.hour = 21;
        late.minute = 5;
        assert_eq!(late.when(), "매일 오후 9:05");
        let mut off = d;
        off.on = false;
        assert!(!off.due(&kst(), at(2027, 1, 1, 0, 0)));
    }

    #[test]
    fn book_checks_and_keeps_times_on_edit() {
        let base = std::env::temp_dir().join(format!("calcifer-sched-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let mut b = Book::open(&base);
        assert!(
            b.put(Job {
                text: "  ".into(),
                ..job(Repeat::Daily, 0, 1)
            })
            .is_err()
        );
        assert!(
            b.put(Job {
                hour: 24,
                ..job(Repeat::Daily, 0, 1)
            })
            .is_err()
        );
        b.put(Job {
            last: Some(50),
            ..job(Repeat::Daily, 0, 1)
        })
        .unwrap();
        b.put(Job {
            text: "바꾼 요청".into(),
            created: 999,
            last: None,
            ..job(Repeat::Daily, 0, 1)
        })
        .unwrap();
        let again = Book::open(&base);
        assert_eq!(again.jobs.len(), 1);
        assert_eq!(again.jobs[0].text, "바꾼 요청");
        assert_eq!((again.jobs[0].created, again.jobs[0].last), (1, Some(999)));
        for i in 0..MAX_PER_CHAT {
            let _ = b.put(Job {
                id: format!("x{i}"),
                ..job(Repeat::Daily, 0, 1)
            });
        }
        assert_eq!(b.jobs.len(), MAX_PER_CHAT);
        b.forget_chat("c");
        assert!(Book::open(&base).jobs.is_empty());
        let _ = std::fs::remove_dir_all(&base);
    }
}
