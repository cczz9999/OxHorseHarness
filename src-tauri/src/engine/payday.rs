//! 发薪日与周期。
//!
//! - 发薪日为每月 N 号（1–28）；
//! - 撞周末时自动提前到最近的工作日（`auto`）；
//! - 本期累计从最近一个（已修正的）发薪日起算。

use chrono::{Datelike, Duration, NaiveDate, Weekday};

/// 本月原始发薪日
pub fn raw_payday(year: i32, month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, day.clamp(1, 28)).expect("1–28 号一定存在")
}

/// 撞周末时向前挪到最近的工作日
pub fn adjusted(year: i32, month: u32, day: u32, auto: bool) -> NaiveDate {
    let mut d = raw_payday(year, month, day);
    if auto {
        while matches!(d.weekday(), Weekday::Sat | Weekday::Sun) {
            d -= Duration::days(1);
        }
    }
    d
}

fn next_month(year: i32, month: u32) -> (i32, u32) {
    if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    }
}

fn prev_month(year: i32, month: u32) -> (i32, u32) {
    if month == 1 {
        (year - 1, 12)
    } else {
        (year, month - 1)
    }
}

/// 下一个发薪日（含今天）
pub fn next(today: NaiveDate, day: u32, auto: bool) -> NaiveDate {
    let this = adjusted(today.year(), today.month(), day, auto);
    if this >= today {
        return this;
    }
    let (y, m) = next_month(today.year(), today.month());
    adjusted(y, m, day, auto)
}

/// 本期起点：最近一个不晚于今天的发薪日
pub fn start(today: NaiveDate, day: u32, auto: bool) -> NaiveDate {
    let this = adjusted(today.year(), today.month(), day, auto);
    if this <= today {
        return this;
    }
    let (y, m) = prev_month(today.year(), today.month());
    adjusted(y, m, day, auto)
}

/// 发薪周期信息
#[derive(Debug, Clone, Copy)]
pub struct Info {
    pub next: NaiveDate,
    pub start: NaiveDate,
    pub days_to: i64,
    pub is_payday: bool,
    /// 本期第几天（从 1 起）
    pub day_index: u32,
    /// 本期总天数
    pub length: u32,
}

impl Info {
    pub fn new(today: NaiveDate, day: u32, auto: bool) -> Info {
        let next = next(today, day, auto);
        let start = start(today, day, auto);
        let days_to = (next - today).num_days();
        Info {
            next,
            start,
            days_to,
            is_payday: days_to == 0,
            day_index: (today - start).num_days() as u32 + 1,
            length: (next - start).num_days().max(1) as u32,
        }
    }

    /// 本期覆盖的日期区间 [start, next)
    pub fn dates(&self) -> impl Iterator<Item = NaiveDate> {
        let mut d = self.start;
        let end = self.next;
        std::iter::from_fn(move || {
            if d < end {
                let cur = d;
                d += Duration::days(1);
                Some(cur)
            } else {
                None
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, dd: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, dd).unwrap()
    }

    #[test]
    fn payday_today() {
        let i = Info::new(d(2026, 12, 10), 10, true);
        assert!(i.is_payday);
        assert_eq!(i.days_to, 0);
        assert_eq!(i.start, d(2026, 12, 10));
        assert_eq!(i.day_index, 1);
    }

    #[test]
    fn payday_tomorrow() {
        let i = Info::new(d(2026, 12, 9), 10, true);
        assert_eq!(i.next, d(2026, 12, 10));
        assert_eq!(i.days_to, 1);
        // 上一个发薪日 11 月 10 日（周二）
        assert_eq!(i.start, d(2026, 11, 10));
        assert_eq!(i.day_index, 30);
        assert_eq!(i.dates().count(), 30);
    }

    #[test]
    fn weekend_payday_moves_earlier() {
        // 2027-01-10 是周日 → 提前到周五 01-08
        let i = Info::new(d(2027, 1, 9), 10, true);
        assert_eq!(i.start, d(2027, 1, 8));
        assert_eq!(i.next, d(2027, 2, 10));
        assert_eq!(i.days_to, 32);
        // 关闭自动提前则保持 10 号
        let j = Info::new(d(2027, 1, 9), 10, false);
        assert_eq!(j.start, d(2026, 12, 10));
        assert_eq!(j.next, d(2027, 1, 10));
    }

    #[test]
    fn weekend_payday_is_the_adjusted_day() {
        // 2026-08-09 是周日，发薪日 9 号 → 周六 08-08 提前到周五 08-07
        let i = Info::new(d(2026, 8, 7), 9, true);
        assert!(i.is_payday);
        let j = Info::new(d(2026, 8, 9), 9, true);
        assert!(!j.is_payday);
        assert_eq!(j.day_index, 3);
    }

    #[test]
    fn month_boundary() {
        // 1 号发薪，2026-12-01 是周二
        let i = Info::new(d(2026, 12, 15), 1, true);
        assert_eq!(i.start, d(2026, 12, 1));
        assert_eq!(i.next, d(2027, 1, 1));
        assert_eq!(i.length, 31);
    }
}
