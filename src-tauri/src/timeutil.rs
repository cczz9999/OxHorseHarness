//! 时间工具：统一使用本地时区。所有金额都由"当前时刻"重算得出。

use chrono::{DateTime, Datelike, Days, Local, NaiveDate, TimeZone};
use std::time::{SystemTime, UNIX_EPOCH};

pub type Dt = DateTime<Local>;

/// 把 "HH:MM" 解析成当天第几分钟，非法输入返回 None
pub fn parse_hm(s: &str) -> Option<u32> {
    let (h, m) = s.split_once(':')?;
    let h: u32 = h.trim().parse().ok()?;
    let m: u32 = m.trim().parse().ok()?;
    if h > 24 || m > 59 {
        return None;
    }
    Some(h * 60 + m)
}

/// 当天第几分钟 → "HH:MM"
pub fn fmt_hm(mins: i64) -> String {
    let mins = mins.clamp(0, 24 * 60) % (24 * 60);
    format!("{:02}:{:02}", mins / 60, mins % 60)
}

/// 本地时区某天 00:00
pub fn midnight(date: NaiveDate) -> Dt {
    let naive = date.and_hms_opt(0, 0, 0).expect("00:00 一定合法");
    Local
        .from_local_datetime(&naive)
        .earliest()
        .unwrap_or_else(|| Local.from_utc_datetime(&naive))
}

pub fn fmt_date(d: NaiveDate) -> String {
    d.format("%Y-%m-%d").to_string()
}

pub fn parse_date(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").ok()
}

/// 上一个完整星期的第一天。周一是一周的第一天：不管今天星期几，上周一都是"本周一再往前七天"
pub fn last_week_start(today: NaiveDate) -> NaiveDate {
    today - Days::new(today.weekday().num_days_from_monday() as u64 + 7)
}

/// 上一个完整的月份，写成 "YYYY-MM"
pub fn last_month_key(today: NaiveDate) -> String {
    let (year, month) = if today.month() == 1 {
        (today.year() - 1, 12)
    } else {
        (today.year(), today.month() - 1)
    };
    format!("{year:04}-{month:02}")
}

/// 当前 Unix 毫秒
pub fn epoch_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_and_format() {
        assert_eq!(parse_hm("09:00"), Some(540));
        assert_eq!(parse_hm("18:30"), Some(1110));
        assert_eq!(parse_hm("24:00"), Some(1440));
        assert_eq!(parse_hm("25:00"), None);
        assert_eq!(parse_hm("12:60"), None);
        assert_eq!(parse_hm("abc"), None);
        assert_eq!(fmt_hm(540), "09:00");
        assert_eq!(fmt_hm(1110), "18:30");
    }

    #[test]
    fn previous_week_and_month_keys() {
        let day = |y, m, d| NaiveDate::from_ymd_opt(y, m, d).unwrap();
        // 周一和周日：上周一都是同一个日子
        assert_eq!(last_week_start(day(2026, 12, 14)), day(2026, 12, 7));
        assert_eq!(last_week_start(day(2026, 12, 20)), day(2026, 12, 7));
        // 跨年也不含糊
        assert_eq!(last_week_start(day(2027, 1, 1)), day(2026, 12, 21));
        assert_eq!(last_month_key(day(2026, 12, 15)), "2026-11");
        assert_eq!(last_month_key(day(2027, 1, 1)), "2026-12");
    }
}
