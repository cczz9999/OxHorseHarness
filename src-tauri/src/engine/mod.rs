//! 计薪引擎：所有数字都是 (配置, 当前时刻) 的纯函数，绝不逐秒累加。
//!
//! 这样休眠唤醒、修改配置后都不会产生累计误差——这是本产品的铁律。

pub mod payday;

use chrono::{Datelike, Duration, NaiveDate, Timelike};
use serde::Serialize;

use crate::resources;
use crate::settings::{
    CalcMode, DayOverride, PaidDaysMode, RestSystem, SalaryKind, Settings, WishBasis,
};
use crate::timeutil::{fmt_date, fmt_hm, midnight, parse_date, parse_hm, Dt};

pub const ST_REST: &str = "rest";
pub const ST_LEAVE: &str = "leave";
pub const ST_BEFORE: &str = "before";
pub const ST_WORKING: &str = "working";
pub const ST_LUNCH: &str = "lunch";
pub const ST_OVERTIME: &str = "overtime";
pub const ST_OFF: &str = "off";
pub const ST_ALLDAY: &str = "allday";

const DAY: Duration = Duration::days(1);

/// 日期的排班性质
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DayKind {
    /// 需要上班
    Work,
    /// 休息日
    Rest,
    /// 请假：排班日不上班，当日 0 计薪，但不改变计薪天数
    Leave,
}

/// 历史已落库的金额，由 ticker 汇总后传入；引擎自身不碰任何存储
#[derive(Debug, Clone, Copy, Default)]
pub struct PastEarns {
    /// 本月今天之前各天的合计
    pub month: f64,
    /// 本期（发薪周期）今天之前各天的合计
    pub period: f64,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Countdown {
    /// work_start | work_end | overtime_end | day_end
    pub kind: &'static str,
    pub seconds: i64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleText {
    pub start: String,
    pub end: String,
    pub lunch: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EquivalentCount {
    pub name: String,
    pub unit: String,
    pub count: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WishProgress {
    pub id: String,
    pub name: String,
    pub price: f64,
    pub basis: String,
    pub earned: f64,
    pub progress: f64,
    /// 预计达成日
    pub eta: Option<String>,
}

/// 今日收入按"当时在干什么"拆成的几条线（由摸鱼统计填充）
#[derive(Debug, Clone, Copy, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct IncomeSplit {
    /// 搬砖时赚的
    pub work: f64,
    /// 摸鱼时赚的
    pub fish: f64,
    /// 加班时赚的
    pub overtime: f64,
    /// 用的是未归类应用时赚的
    pub neutral: f64,
}

/// 每秒推送给界面的全部显示数据
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub now: i64,
    /// 日历上的今天
    pub date: String,
    /// 金额归属日（夜班跨零点时是明天）
    pub focus_date: String,
    /// rest | leave | before | working | lunch | overtime | off | allday
    pub state: String,
    pub night_shift: bool,
    pub lunch_paid: bool,
    /// 归属日已赚（悬浮窗显示的数字）
    pub earned: f64,
    /// 日历日已赚（用于累计与落库）
    pub today_earned: f64,
    /// 日历日的已计薪 / 加班秒数（用于落库）
    pub today_work_seconds: i64,
    pub today_overtime_seconds: i64,
    /// 应得（不含加班）
    pub day_target: f64,
    /// 封顶（含加班上限）
    pub day_cap: f64,
    pub per_second: f64,
    pub per_minute: f64,
    pub hourly: f64,
    pub daily: f64,
    pub work_seconds: i64,
    pub planned_seconds: i64,
    pub overtime_seconds: i64,
    pub overtime_max_seconds: i64,
    pub overtime_multiplier: Option<f64>,
    pub progress: f64,
    pub countdown: Option<Countdown>,
    pub schedule: ScheduleText,
    pub month_earned: f64,
    pub month_expected: f64,
    pub period_earned: f64,
    pub period_expected: f64,
    pub period_start: String,
    pub period_day: u32,
    pub period_len: u32,
    pub next_payday: String,
    pub days_to_payday: i64,
    pub is_payday: bool,
    pub quote: Option<String>,
    pub equivalents: Vec<EquivalentCount>,
    pub wishes: Vec<WishProgress>,
    pub income: IncomeSplit,
}

/// 三种计薪口径的互相折算，供设置页展示
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SalarySummary {
    pub monthly: f64,
    pub daily: f64,
    pub hourly: f64,
    pub per_second: f64,
    pub paid_days: f64,
    pub daily_hours: f64,
}

/// 一个完整班次的各种量
#[derive(Debug, Clone, Copy, Default)]
pub struct Amounts {
    pub earned: f64,
    pub work: i64,
    pub overtime: i64,
    pub target: f64,
    pub cap: f64,
    pub planned: i64,
    pub ot_max: i64,
}

/// 一个班次
#[derive(Debug, Clone)]
struct Shift {
    /// 金额归属日 = 下班所在日
    owner: NaiveDate,
    start: Dt,
    end: Dt,
    rate: f64,
    /// (加班截止时刻, 倍率)
    ot: Option<(Dt, f64)>,
}

pub struct Engine {
    pub settings: Settings,
    start: i64,
    end: i64,
    per_day: [Option<(i64, i64)>; 7],
    lunch: Option<(i64, i64)>,
    lunch_paid: bool,
    /// Some((加班上限秒数, 倍率))，上限为 None 表示不封顶
    overtime: Option<(Option<i64>, f64)>,
}

impl Engine {
    /// 调用前请先 `Settings::normalize()`
    pub fn new(settings: Settings) -> Engine {
        let sch = &settings.schedule;
        let mins = |s: &str| parse_hm(s).unwrap_or(0) as i64;
        let (start, end) = (mins(&sch.start), mins(&sch.end));
        let mut per_day = [None; 7];
        if sch.per_day_enabled {
            for (slot, t) in per_day.iter_mut().zip(sch.per_day.iter()).take(7) {
                *slot = t.as_ref().map(|t| (mins(&t.start), mins(&t.end)));
            }
        }
        let lunch = sch
            .lunch
            .enabled
            .then(|| (mins(&sch.lunch.start), mins(&sch.lunch.end)));
        let lunch_paid = sch.lunch.paid;
        let overtime = sch.overtime.enabled.then(|| {
            (
                sch.overtime.cap_hours.map(|h| (h * 3600.0) as i64),
                sch.overtime.multiplier,
            )
        });
        Engine {
            settings,
            start,
            end,
            per_day,
            lunch,
            lunch_paid,
            overtime,
        }
    }

    // ─────────────── 排班 ───────────────

    fn weekday_index(date: NaiveDate) -> usize {
        date.weekday().num_days_from_monday() as usize
    }

    /// 大小周：以参考日所在周为"单休周"，周六隔周上班；未设参考日时按 ISO 偶数周上班
    fn saturday_is_work(&self, date: NaiveDate) -> bool {
        let sch = &self.settings.schedule;
        let monday_of =
            |d: NaiveDate| d - Duration::days(d.weekday().num_days_from_monday() as i64);
        let base = sch
            .alternate_anchor
            .as_deref()
            .and_then(parse_date)
            .map(monday_of);
        match base {
            Some(base) => (monday_of(date) - base).num_weeks() % 2 == 0,
            None => date.iso_week().week() % 2 == 0,
        }
    }

    /// 按休息制度，这一天是否排了班（不看"请假"标记）
    pub fn is_scheduled(&self, date: NaiveDate) -> bool {
        match self.settings.schedule.day_overrides.get(&fmt_date(date)) {
            Some(DayOverride::Work) => return true,
            Some(DayOverride::Rest) => return false,
            _ => {}
        }
        self.pattern_works(date)
    }

    fn pattern_works(&self, date: NaiveDate) -> bool {
        let sch = &self.settings.schedule;
        let wd = Self::weekday_index(date) + 1;
        match sch.rest_system {
            RestSystem::Custom => true,
            RestSystem::Alternate => {
                sch.workdays.contains(&(wd as u8)) && (wd != 6 || self.saturday_is_work(date))
            }
            RestSystem::Double | RestSystem::Single => sch.workdays.contains(&(wd as u8)),
        }
    }

    pub fn day_kind(&self, date: NaiveDate) -> DayKind {
        match self.settings.schedule.day_overrides.get(&fmt_date(date)) {
            Some(DayOverride::Work) => DayKind::Work,
            Some(DayOverride::Rest) => DayKind::Rest,
            Some(DayOverride::Leave) => DayKind::Leave,
            None => {
                if self.pattern_works(date) {
                    DayKind::Work
                } else {
                    DayKind::Rest
                }
            }
        }
    }

    /// 当月排班天数（不计请假）
    pub fn scheduled_days(&self, year: i32, month: u32) -> u32 {
        let first = NaiveDate::from_ymd_opt(year, month, 1).expect("月份合法");
        (0..first.num_days_in_month())
            .filter(|i| self.is_scheduled(first + Duration::days(*i as i64)))
            .count() as u32
    }

    pub fn paid_days(&self, date: NaiveDate) -> f64 {
        let sal = &self.settings.salary;
        match sal.paid_days_mode {
            PaidDaysMode::Fixed => sal.fixed_paid_days,
            PaidDaysMode::Schedule => {
                let n = self.scheduled_days(date.year(), date.month());
                if n > 0 {
                    n as f64
                } else {
                    sal.fixed_paid_days.max(1.0)
                }
            }
        }
    }

    // ─────────────── 班次 ───────────────

    fn times_for(&self, date: NaiveDate) -> (i64, i64) {
        if self.settings.schedule.per_day_enabled {
            if let Some(times) = self.per_day[Self::weekday_index(date)] {
                return times;
            }
        }
        (self.start, self.end)
    }

    /// 构造从 `date` 这天开始的班次（不含加班）。
    /// 下班时间 ≤ 上班时间 → 跨零点夜班，金额归属下班所在日。
    fn build_shift(&self, date: NaiveDate) -> Shift {
        let (start, end) = self.times_for(date);
        let base = if end > start { date } else { date + DAY };
        Shift {
            owner: base,
            start: midnight(date) + Duration::minutes(start),
            end: midnight(base) + Duration::minutes(end),
            rate: 0.0,
            ot: None,
        }
    }

    /// 班次在 [from, to] 内的计薪秒数（扣除不计薪的午休）
    fn paid_secs(&self, s: &Shift, from: Dt, to: Dt) -> i64 {
        let a = from.max(s.start);
        let b = to.min(s.end);
        if b <= a {
            return 0;
        }
        let mut secs = (b - a).num_seconds();
        if let Some((ls, le)) = self.lunch {
            if !self.lunch_paid {
                let mut day = a.date_naive();
                loop {
                    let ws = midnight(day) + Duration::minutes(ls);
                    let we = midnight(day) + Duration::minutes(le);
                    let oa = a.max(ws);
                    let ob = b.min(we);
                    if ob > oa {
                        secs -= (ob - oa).num_seconds();
                    }
                    if day >= b.date_naive() {
                        break;
                    }
                    day += DAY;
                }
            }
        }
        secs.max(0)
    }

    fn planned_secs(&self, s: &Shift) -> i64 {
        self.paid_secs(s, s.start, s.end)
    }

    fn in_lunch(&self, s: &Shift, now: Dt) -> bool {
        let Some((ls, le)) = self.lunch else {
            return false;
        };
        let day = now.date_naive();
        [day - DAY, day].into_iter().any(|d| {
            let ws = midnight(d) + Duration::minutes(ls);
            let we = midnight(d) + Duration::minutes(le);
            now >= ws && now < we && ws < s.end && we > s.start
        })
    }

    /// 每秒薪：日薪 ÷ 每日计薪小时 ÷ 3600
    pub fn rate_for(&self, start_date: NaiveDate) -> f64 {
        if self.settings.schedule.mode == CalcMode::Allday {
            return self.allday_rate(start_date);
        }
        let sal = &self.settings.salary;
        let shift = self.build_shift(start_date);
        let secs = self.planned_secs(&shift) as f64;
        if secs <= 0.0 {
            return 0.0;
        }
        match sal.kind {
            SalaryKind::Hourly => sal.amount / 3600.0,
            SalaryKind::Daily => sal.amount / secs,
            SalaryKind::Monthly => sal.amount / self.paid_days(start_date) / secs,
        }
    }

    /// 构造起始日落在 [lo, hi] 的全部班次，并算出加班窗口
    fn shifts_between(&self, lo: NaiveDate, hi: NaiveDate) -> Vec<Shift> {
        let mut v = Vec::new();
        let mut d = lo;
        while d <= hi {
            if self.day_kind(d) == DayKind::Work {
                let mut shift = self.build_shift(d);
                shift.rate = self.rate_for(d);
                if let Some((cap, mult)) = self.overtime {
                    let mut limit = midnight(shift.end.date_naive() + DAY);
                    if let Some(cap) = cap {
                        limit = limit.min(shift.end + Duration::seconds(cap));
                    }
                    shift.ot = (limit > shift.end).then_some((limit, mult));
                }
                v.push(shift);
            }
            d += DAY;
        }
        v.sort_by_key(|s| s.start);
        // 加班窗口不能越过下一个班次的开始
        for i in 0..v.len() {
            let Some((limit, mult)) = v[i].ot else {
                continue;
            };
            let limit = match v.get(i + 1) {
                Some(next) => limit.min(next.start),
                None => limit,
            };
            v[i].ot = (limit > v[i].end).then_some((limit, mult));
        }
        v
    }

    /// 截至 `now`，归属日为 `owner` 的班次已产生的全部金额
    fn amounts(&self, shifts: &[Shift], owner: NaiveDate, now: Dt) -> Amounts {
        let mut a = Amounts::default();
        let mut cap_extra = 0.0;
        for s in shifts.iter().filter(|s| s.owner == owner) {
            let planned = self.planned_secs(s);
            a.planned += planned;
            a.target += planned as f64 * s.rate;
            if let Some((limit, mult)) = s.ot {
                let max = (limit - s.end).num_seconds().max(0);
                a.ot_max += max;
                cap_extra += max as f64 * s.rate * mult;
            }
            if now > s.start {
                let work = self.paid_secs(s, s.start, now);
                a.work += work;
                a.earned += work as f64 * s.rate;
                if let Some((limit, mult)) = s.ot {
                    if now > s.end {
                        let ot = (now.min(limit) - s.end).num_seconds().max(0);
                        a.overtime += ot;
                        a.earned += ot as f64 * s.rate * mult;
                    }
                }
            }
        }
        a.cap = a.target + cap_extra;
        a
    }

    /// 一个完整归属日的各种量（用于补全历史、算月度/本期预计）
    pub fn day_amounts(&self, owner: NaiveDate) -> Amounts {
        if self.settings.schedule.mode == CalcMode::Allday {
            let secs = 86_400;
            let money = self.allday_rate(owner) * secs as f64;
            return Amounts {
                earned: money,
                work: secs,
                overtime: 0,
                target: money,
                cap: money,
                planned: secs,
                ot_max: 0,
            };
        }
        let shifts = self.shifts_between(owner - DAY, owner + DAY);
        self.amounts(&shifts, owner, midnight(owner + DAY))
    }

    pub fn month_expected(&self, year: i32, month: u32) -> f64 {
        let first = NaiveDate::from_ymd_opt(year, month, 1).expect("月份合法");
        let days = first.num_days_in_month();
        if self.settings.schedule.mode == CalcMode::Allday {
            return self.day_amounts(first).cap * days as f64;
        }
        (0..days)
            .map(|i| first + Duration::days(i as i64))
            .filter(|d| self.day_kind(*d) == DayKind::Work)
            .map(|d| self.day_amounts(d).cap)
            .sum()
    }

    // ─────────────── 全天候模式 ───────────────

    /// 全天候下的"月薪等价物"
    fn monthly_equivalent(&self, year: i32, month: u32) -> f64 {
        let sal = &self.settings.salary;
        let anchor = NaiveDate::from_ymd_opt(year, month, 15).expect("日期合法");
        let paid_days = self.paid_days(anchor);
        match sal.kind {
            SalaryKind::Monthly => sal.amount,
            SalaryKind::Daily => sal.amount * paid_days,
            SalaryKind::Hourly => sal.amount * paid_days * (self.nominal_hours(anchor)),
        }
    }

    fn nominal_hours(&self, date: NaiveDate) -> f64 {
        self.planned_secs(&self.build_shift(date)) as f64 / 3600.0
    }

    /// 月薪 ÷ 当月总秒数
    fn allday_rate(&self, date: NaiveDate) -> f64 {
        let days = NaiveDate::from_ymd_opt(date.year(), date.month(), 1)
            .expect("月份合法")
            .num_days_in_month();
        self.monthly_equivalent(date.year(), date.month()) / (days as f64 * 86_400.0)
    }

    // ─────────────── 快照 ───────────────

    fn quote(&self, now: Dt) -> Option<String> {
        let q = &self.settings.display.quotes;
        if !q.enabled {
            return None;
        }
        let mut list: Vec<&str> = Vec::new();
        if q.include_builtin {
            list.extend(
                resources::builtin_quotes(crate::i18n::lang())
                    .iter()
                    .map(String::as_str),
            );
        }
        list.extend(q.custom.iter().map(String::as_str));
        if list.is_empty() {
            return None;
        }
        let minutes = now.hour() * 60 + now.minute();
        Some(list[(minutes as usize / q.interval_minutes as usize) % list.len()].to_string())
    }

    /// 还差 `remaining` 时，按每天满勤预计哪天达成
    fn eta(&self, today: NaiveDate, remaining: f64) -> Option<NaiveDate> {
        if remaining <= 0.0 {
            return Some(today);
        }
        let per_day = self.day_amounts(today).target;
        if per_day <= 0.0 {
            return None;
        }
        let mut n = (remaining / per_day).ceil() as i64;
        let mut d = today;
        loop {
            if self.day_kind(d) == DayKind::Work || self.settings.schedule.mode == CalcMode::Allday
            {
                n -= 1;
                if n <= 0 {
                    return Some(d);
                }
            }
            d += DAY;
            if (d - today).num_days() > 3660 {
                return None;
            }
        }
    }

    fn progress_items(
        &self,
        today: NaiveDate,
        earned: f64,
        month_earned: f64,
    ) -> (Vec<EquivalentCount>, Vec<WishProgress>) {
        let wish = &self.settings.wish;
        let equivalents = wish
            .equivalents
            .iter()
            .filter(|e| e.price > 0.0)
            .map(|e| EquivalentCount {
                name: e.name.clone(),
                unit: e.unit.clone(),
                count: earned / e.price,
            })
            .collect();
        let wishes = wish
            .items
            .iter()
            .map(|w| {
                let basis = match w.basis {
                    WishBasis::Today => earned,
                    WishBasis::Month => month_earned,
                };
                let progress = if w.price > 0.0 {
                    (basis / w.price).min(1.0)
                } else {
                    1.0
                };
                WishProgress {
                    id: w.id.clone(),
                    name: w.name.clone(),
                    price: w.price,
                    basis: match w.basis {
                        WishBasis::Today => "today".to_string(),
                        WishBasis::Month => "month".to_string(),
                    },
                    earned: basis,
                    progress,
                    eta: self.eta(today, w.price - basis).map(fmt_date),
                }
            })
            .collect();
        (equivalents, wishes)
    }

    fn payday_fields(&self, snap: &mut Snapshot, pay: payday::Info) {
        snap.period_start = fmt_date(pay.start);
        snap.period_day = pay.day_index;
        snap.period_len = pay.length;
        snap.next_payday = fmt_date(pay.next);
        snap.days_to_payday = pay.days_to;
        snap.is_payday = pay.is_payday;
        snap.period_expected = pay.dates().map(|d| self.day_amounts(d).cap).sum();
    }

    /// 计算某一时刻的全部显示数据
    pub fn snapshot(&self, now: Dt, past: &PastEarns) -> Snapshot {
        let today = now.date_naive();
        let pay = payday::Info::new(
            today,
            self.settings.payday.day,
            self.settings.payday.auto_advance,
        );
        let quote = self.quote(now);

        if self.settings.schedule.mode == CalcMode::Allday {
            return self.allday_snapshot(now, past, pay, quote);
        }

        let shifts = self.shifts_between(today - Duration::days(2), today + DAY);

        // 状态判定：进行中的班次 → 加班窗口 → 今天已结束的班次 → 今天稍后的班次 → 休息/请假
        let active = shifts.iter().find(|s| s.start <= now && now < s.end);
        let ot_active = shifts
            .iter()
            .find(|s| matches!(s.ot, Some((limit, _)) if s.end <= now && now < limit));
        let prev = shifts.iter().filter(|s| s.end <= now).max_by_key(|s| s.end);
        let next = shifts
            .iter()
            .filter(|s| s.start > now)
            .min_by_key(|s| s.start);

        let mut countdown = None;
        let (state, focus, relevant): (&'static str, NaiveDate, Option<&Shift>) =
            if let Some(s) = active {
                countdown = Some(Countdown {
                    kind: "work_end",
                    seconds: (s.end - now).num_seconds().max(0),
                });
                let st = if self.in_lunch(s, now) {
                    ST_LUNCH
                } else {
                    ST_WORKING
                };
                (st, s.owner, Some(s))
            } else if let Some(s) = ot_active {
                let limit = s.ot.map(|(l, _)| l).unwrap_or(s.end);
                countdown = Some(Countdown {
                    kind: "overtime_end",
                    seconds: (limit - now).num_seconds().max(0),
                });
                (ST_OVERTIME, s.owner, Some(s))
            } else if let Some(s) = prev.filter(|s| s.owner == today) {
                (ST_OFF, today, Some(s))
            } else if let Some(s) = next.filter(|s| s.start.date_naive() == today) {
                countdown = Some(Countdown {
                    kind: "work_start",
                    seconds: (s.start - now).num_seconds().max(0),
                });
                (ST_BEFORE, s.owner, Some(s))
            } else {
                let st = if self.day_kind(today) == DayKind::Leave {
                    ST_LEAVE
                } else {
                    ST_REST
                };
                (st, today, None)
            };

        let a = self.amounts(&shifts, focus, now);
        let today_a = if focus == today {
            a
        } else {
            self.amounts(&shifts, today, now)
        };

        let nominal = self.build_shift(today);
        let nominal_rate = self.rate_for(today);
        let (rate, planned, night) = match relevant {
            Some(s) => (s.rate, a.planned, s.end.date_naive() > s.start.date_naive()),
            None => (nominal_rate, self.planned_secs(&nominal), false),
        };

        let progress = match state {
            ST_OFF => 1.0,
            ST_WORKING | ST_LUNCH | ST_OVERTIME if planned > 0 => {
                (a.work as f64 / planned as f64).min(1.0)
            }
            _ => 0.0,
        };

        let schedule = ScheduleText {
            start: relevant
                .map(|s| s.start)
                .unwrap_or(nominal.start)
                .format("%H:%M")
                .to_string(),
            end: relevant
                .map(|s| s.end)
                .unwrap_or(nominal.end)
                .format("%H:%M")
                .to_string(),
            lunch: self
                .lunch
                .map(|(ls, le)| format!("{}-{}", fmt_hm(ls), fmt_hm(le))),
        };

        let month_earned = past.month + today_a.earned;
        let period_earned = past.period + today_a.earned;
        let (equivalents, wishes) = self.progress_items(today, a.earned, month_earned);

        let mut snap = Snapshot {
            now: now.timestamp_millis(),
            date: fmt_date(today),
            focus_date: fmt_date(focus),
            state: state.to_string(),
            night_shift: night,
            lunch_paid: self.lunch_paid,
            earned: a.earned,
            today_earned: today_a.earned,
            today_work_seconds: today_a.work,
            today_overtime_seconds: today_a.overtime,
            day_target: a.target,
            day_cap: a.cap,
            per_second: rate,
            per_minute: rate * 60.0,
            hourly: rate * 3600.0,
            daily: match state {
                ST_REST | ST_LEAVE => nominal_rate * self.planned_secs(&nominal) as f64,
                _ => a.target,
            },
            work_seconds: a.work,
            planned_seconds: planned,
            overtime_seconds: a.overtime,
            overtime_max_seconds: a.ot_max,
            overtime_multiplier: if state == ST_OVERTIME {
                self.overtime.map(|(_, m)| m)
            } else {
                None
            },
            progress,
            countdown,
            schedule,
            month_earned,
            month_expected: self.month_expected(today.year(), today.month()),
            period_earned,
            period_expected: 0.0,
            period_start: String::new(),
            period_day: 0,
            period_len: 0,
            next_payday: String::new(),
            days_to_payday: 0,
            is_payday: false,
            quote,
            equivalents,
            wishes,
            income: IncomeSplit::default(),
        };
        self.payday_fields(&mut snap, pay);
        snap
    }

    fn allday_snapshot(
        &self,
        now: Dt,
        past: &PastEarns,
        pay: payday::Info,
        quote: Option<String>,
    ) -> Snapshot {
        let today = now.date_naive();
        let day_secs: i64 = 86_400;
        let elapsed = (now - midnight(today)).num_seconds().clamp(0, day_secs);
        let rate = self.allday_rate(today);
        let earned = elapsed as f64 * rate;
        let money = day_secs as f64 * rate;
        let month_earned = past.month + earned;
        let (equivalents, wishes) = self.progress_items(today, earned, month_earned);
        let mut snap = Snapshot {
            now: now.timestamp_millis(),
            date: fmt_date(today),
            focus_date: fmt_date(today),
            state: ST_ALLDAY.to_string(),
            night_shift: false,
            lunch_paid: false,
            earned,
            today_earned: earned,
            today_work_seconds: elapsed,
            today_overtime_seconds: 0,
            day_target: money,
            day_cap: money,
            per_second: rate,
            per_minute: rate * 60.0,
            hourly: rate * 3600.0,
            daily: money,
            work_seconds: elapsed,
            planned_seconds: day_secs,
            overtime_seconds: 0,
            overtime_max_seconds: 0,
            overtime_multiplier: None,
            progress: elapsed as f64 / day_secs as f64,
            countdown: Some(Countdown {
                kind: "day_end",
                seconds: day_secs - elapsed,
            }),
            schedule: ScheduleText {
                start: "00:00".into(),
                end: "24:00".into(),
                lunch: None,
            },
            month_earned,
            month_expected: self.month_expected(today.year(), today.month()),
            period_earned: past.period + earned,
            period_expected: 0.0,
            period_start: String::new(),
            period_day: 0,
            period_len: 0,
            next_payday: String::new(),
            days_to_payday: 0,
            is_payday: false,
            quote,
            equivalents,
            wishes,
            income: IncomeSplit::default(),
        };
        self.payday_fields(&mut snap, pay);
        snap
    }

    /// 设置页展示的折算结果
    pub fn summary(&self, today: NaiveDate) -> SalarySummary {
        let sal = &self.settings.salary;
        let hours = self.nominal_hours(today);
        let paid_days = self.paid_days(today);
        let daily = match sal.kind {
            SalaryKind::Monthly => sal.amount / paid_days,
            SalaryKind::Daily => sal.amount,
            SalaryKind::Hourly => sal.amount * hours,
        };
        let hourly = if hours > 0.0 { daily / hours } else { 0.0 };
        SalarySummary {
            monthly: daily * paid_days,
            daily,
            hourly,
            per_second: hourly / 3600.0,
            paid_days,
            daily_hours: hours,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn engine(f: impl FnOnce(&mut Settings)) -> Engine {
        let mut s = Settings::default();
        f(&mut s);
        Engine::new(s.normalized())
    }

    fn at(y: i32, m: u32, d: u32, h: u32, mi: u32) -> Dt {
        let naive = NaiveDate::from_ymd_opt(y, m, d)
            .unwrap()
            .and_hms_opt(h, mi, 0)
            .unwrap();
        chrono::Local.from_local_datetime(&naive).unwrap()
    }

    fn day(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    fn snap(e: &Engine, dt: Dt) -> Snapshot {
        e.snapshot(dt, &PastEarns::default())
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    // 2026-12 共 23 个工作日，09:00–18:00 扣 1 小时午休 = 8 计薪小时
    const RATE: f64 = 10000.0 / 23.0 / 28800.0;

    #[test]
    fn working_afternoon() {
        let e = engine(|_| {});
        let s = snap(&e, at(2026, 12, 9, 14, 30)); // 周三
        assert_eq!(s.state, ST_WORKING);
        assert_eq!(s.focus_date, "2026-12-09");
        assert_eq!(s.work_seconds, 16200);
        assert!(close(s.earned, 16200.0 * RATE));
        assert!(close(s.progress, 16200.0 / 28800.0));
        assert_eq!(
            s.countdown,
            Some(Countdown {
                kind: "work_end",
                seconds: 12600
            })
        );
        assert!(close(s.daily, 10000.0 / 23.0));
        assert!(close(s.hourly, 10000.0 / 23.0 / 8.0));
        assert!(close(s.day_cap, 10000.0 / 23.0));
        assert!(close(s.month_expected, 10000.0));
        assert!(close(s.month_earned, s.earned));
        assert_eq!(s.schedule.start, "09:00");
        assert_eq!(s.schedule.end, "18:00");
        assert_eq!(s.schedule.lunch.as_deref(), Some("12:00-13:00"));
    }

    #[test]
    fn lunch_pauses_earning() {
        let e = engine(|_| {});
        let s = snap(&e, at(2026, 12, 9, 12, 30));
        assert_eq!(s.state, ST_LUNCH);
        assert_eq!(s.work_seconds, 10800);
        // 下班倒计时包含未结束的午休
        assert_eq!(
            s.countdown,
            Some(Countdown {
                kind: "work_end",
                seconds: 19800
            })
        );
    }

    #[test]
    fn paid_lunch_keeps_earning() {
        let e = engine(|s| s.schedule.lunch.paid = true);
        let s = snap(&e, at(2026, 12, 9, 12, 30));
        assert_eq!(s.state, ST_LUNCH);
        assert!(s.lunch_paid);
        assert_eq!(s.work_seconds, 12600);
        assert_eq!(s.planned_seconds, 32400);
    }

    #[test]
    fn before_work() {
        let e = engine(|_| {});
        let s = snap(&e, at(2026, 12, 9, 8, 0));
        assert_eq!(s.state, ST_BEFORE);
        assert_eq!(s.earned, 0.0);
        assert_eq!(
            s.countdown,
            Some(Countdown {
                kind: "work_start",
                seconds: 3600
            })
        );
        // 凌晨同样是在"上班前"
        assert_eq!(snap(&e, at(2026, 12, 9, 2, 0)).state, ST_BEFORE);
    }

    #[test]
    fn off_work_caps_at_full_day() {
        let e = engine(|_| {});
        let s = snap(&e, at(2026, 12, 9, 19, 0));
        assert_eq!(s.state, ST_OFF);
        assert!(close(s.earned, 10000.0 / 23.0));
        assert_eq!(s.progress, 1.0);
        assert!(s.countdown.is_none());
    }

    #[test]
    fn rest_day_is_zero() {
        let e = engine(|_| {});
        for (h, mi) in [(8, 0), (14, 30), (20, 0)] {
            let s = snap(&e, at(2026, 12, 12, h, mi)); // 周六
            assert_eq!(s.state, ST_REST, "{h}:{mi}");
            assert_eq!(s.earned, 0.0);
        }
        assert_eq!(snap(&e, at(2026, 12, 13, 14, 0)).state, ST_REST); // 周日
    }

    #[test]
    fn overtime_with_cap() {
        let e = engine(|s| {
            s.schedule.overtime.enabled = true;
            s.schedule.overtime.cap_hours = Some(2.0);
        });
        let daily = 10000.0 / 23.0;
        let s = snap(&e, at(2026, 12, 9, 19, 30));
        assert_eq!(s.state, ST_OVERTIME);
        assert_eq!(s.overtime_seconds, 5400);
        assert_eq!(s.overtime_max_seconds, 7200);
        assert_eq!(s.overtime_multiplier, Some(1.5));
        assert!(close(s.earned, daily + 5400.0 * RATE * 1.5));
        assert!(close(s.day_cap, daily + 7200.0 * RATE * 1.5));
        assert_eq!(
            s.countdown,
            Some(Countdown {
                kind: "overtime_end",
                seconds: 1800
            })
        );

        let s = snap(&e, at(2026, 12, 9, 20, 30));
        assert_eq!(s.state, ST_OFF);
        assert!(close(s.earned, s.day_cap));
        assert!(close(s.month_expected, 23.0 * s.day_cap));
    }

    #[test]
    fn overtime_uncapped_stops_at_midnight() {
        let e = engine(|s| {
            s.schedule.overtime.enabled = true;
            s.schedule.overtime.multiplier = 2.0;
        });
        let s = snap(&e, at(2026, 12, 9, 23, 0));
        assert_eq!(s.state, ST_OVERTIME);
        assert_eq!(s.overtime_seconds, 5 * 3600);
        assert!(close(s.day_cap, 10000.0 / 23.0 + 6.0 * 3600.0 * RATE * 2.0));
    }

    #[test]
    fn night_shift_belongs_to_end_day() {
        let e = engine(|s| {
            s.schedule.start = "22:00".into();
            s.schedule.end = "06:00".into();
            s.schedule.lunch.enabled = false;
        });
        let rate = 10000.0 / 23.0 / 28800.0;
        // 周三 23:00：正在上的夜班归属周四
        let s = snap(&e, at(2026, 12, 9, 23, 0));
        assert_eq!(s.state, ST_WORKING);
        assert_eq!(s.focus_date, "2026-12-10");
        assert!(s.night_shift);
        assert_eq!(s.work_seconds, 3600);
        assert!(close(s.earned, 3600.0 * rate));
        // 跨零点后数字连续，不归零
        let s = snap(&e, at(2026, 12, 10, 3, 0));
        assert_eq!(s.state, ST_WORKING);
        assert_eq!(s.focus_date, "2026-12-10");
        assert_eq!(s.work_seconds, 5 * 3600);
        assert!(close(s.today_earned, s.earned));
        // 下班后封顶
        let s = snap(&e, at(2026, 12, 10, 7, 0));
        assert_eq!(s.state, ST_OFF);
        assert!(close(s.earned, 8.0 * 3600.0 * rate));
        // 周五晚的夜班归属周六
        let s = snap(&e, at(2026, 12, 11, 23, 0));
        assert_eq!(s.state, ST_WORKING);
        assert_eq!(s.focus_date, "2026-12-12");
        let s = snap(&e, at(2026, 12, 12, 7, 0));
        assert_eq!(s.state, ST_OFF);
        // 周六一整天都是"已下班"（相当于白班族的周五晚上），周日才是休息日
        assert_eq!(snap(&e, at(2026, 12, 12, 23, 0)).state, ST_OFF);
        assert_eq!(snap(&e, at(2026, 12, 13, 10, 0)).state, ST_REST);
        // 周一白天等待晚上的班
        let s = snap(&e, at(2026, 12, 14, 10, 0));
        assert_eq!(s.state, ST_BEFORE);
        assert_eq!(
            s.countdown,
            Some(Countdown {
                kind: "work_start",
                seconds: 12 * 3600
            })
        );
    }

    #[test]
    fn alternate_saturday() {
        let e = engine(|s| {
            s.schedule.workdays = vec![1, 2, 3, 4, 5, 6];
            s.schedule.rest_system = RestSystem::Alternate;
            s.schedule.alternate_anchor = Some("2026-12-12".into());
            s.schedule.lunch.enabled = false;
        });
        assert_eq!(e.day_kind(day(2026, 12, 12)), DayKind::Work);
        assert_eq!(e.day_kind(day(2026, 12, 19)), DayKind::Rest);
        assert_eq!(e.day_kind(day(2026, 12, 26)), DayKind::Work);
        assert_eq!(e.day_kind(day(2026, 12, 5)), DayKind::Rest);
        assert_eq!(e.day_kind(day(2026, 12, 13)), DayKind::Rest); // 周日
        assert_eq!(snap(&e, at(2026, 12, 12, 10, 0)).state, ST_WORKING);
        assert_eq!(snap(&e, at(2026, 12, 19, 10, 0)).state, ST_REST);
        // 12 月周六：5/12/19/26，其中 12、26 上班 → 23 + 2 = 25 天
        assert_eq!(e.scheduled_days(2026, 12), 25);
    }

    #[test]
    fn custom_rest_system_and_overrides() {
        let e = engine(|s| {
            s.schedule.rest_system = RestSystem::Custom;
            s.schedule
                .day_overrides
                .insert("2026-12-10".into(), DayOverride::Rest);
            s.schedule
                .day_overrides
                .insert("2026-12-09".into(), DayOverride::Leave);
            s.schedule
                .day_overrides
                .insert("2026-12-12".into(), DayOverride::Work);
        });
        assert_eq!(e.day_kind(day(2026, 12, 8)), DayKind::Work);
        assert_eq!(e.day_kind(day(2026, 12, 10)), DayKind::Rest);
        assert_eq!(e.day_kind(day(2026, 12, 9)), DayKind::Leave);
        assert_eq!(e.day_kind(day(2026, 12, 12)), DayKind::Work);
        // 31 天，休 1 天，请假不改变排班天数
        assert_eq!(e.scheduled_days(2026, 12), 30);
    }

    #[test]
    fn leave_is_zero_but_keeps_paid_days() {
        let e = engine(|s| {
            s.schedule
                .day_overrides
                .insert("2026-12-09".into(), DayOverride::Leave);
        });
        let s = snap(&e, at(2026, 12, 9, 14, 30));
        assert_eq!(s.state, ST_LEAVE);
        assert_eq!(s.earned, 0.0);
        // 请假那天不计入预计，但日薪不变
        assert!(close(s.month_expected, 22.0 * 10000.0 / 23.0));
        assert!(close(s.daily, 10000.0 / 23.0));
    }

    #[test]
    fn fixed_paid_days() {
        let e = engine(|s| s.salary.paid_days_mode = PaidDaysMode::Fixed);
        let s = snap(&e, at(2026, 12, 9, 19, 0));
        assert!(close(s.earned, 10000.0 / 21.75));
    }

    #[test]
    fn daily_and_hourly_salary() {
        let d = snap(
            &engine(|s| {
                s.salary.kind = SalaryKind::Daily;
                s.salary.amount = 400.0;
            }),
            at(2026, 12, 9, 14, 30),
        );
        let h = snap(
            &engine(|s| s.salary.kind = SalaryKind::Hourly),
            at(2026, 12, 9, 14, 30),
        );
        assert!(close(d.earned, 400.0 / 28800.0 * 16200.0));
        assert!(close(h.earned, 10000.0 / 3600.0 * 16200.0));
        assert!(close(h.daily, 10000.0 * 8.0));
        assert!(close(h.month_expected, 23.0 * 10000.0 * 8.0));
        assert!(close(d.per_second, 400.0 / 28800.0));
    }

    #[test]
    fn per_day_schedule() {
        let e = engine(|s| {
            s.schedule.per_day_enabled = true;
            s.schedule.per_day[4] = Some(crate::settings::DayTimes {
                start: "09:00".into(),
                end: "17:00".into(),
            });
        });
        // 周五 16:30 还在上班，18:00 已下班
        assert_eq!(snap(&e, at(2026, 12, 11, 16, 30)).state, ST_WORKING);
        assert_eq!(
            snap(&e, at(2026, 12, 11, 16, 30)).countdown,
            Some(Countdown {
                kind: "work_end",
                seconds: 1800
            })
        );
        assert_eq!(snap(&e, at(2026, 12, 11, 18, 0)).state, ST_OFF);
    }

    #[test]
    fn allday_mode_earns_while_sleeping() {
        let e = engine(|s| s.schedule.mode = CalcMode::Allday);
        let s = snap(&e, at(2026, 12, 9, 12, 0));
        assert_eq!(s.state, ST_ALLDAY);
        assert!(close(s.earned, 10000.0 / 31.0 * 0.5));
        assert!(close(s.progress, 0.5));
        assert!(close(s.month_expected, 10000.0));
        // 周末也在赚
        assert_eq!(snap(&e, at(2026, 12, 12, 12, 0)).state, ST_ALLDAY);
    }

    #[test]
    fn recomputation_has_no_drift() {
        // 休眠唤醒等价于直接算终点时刻：中途算多少次都不影响结果。
        // 每 8 分钟刷新一次走过整个工作日，结果必须等于直接算 21:00。
        let e = engine(|s| s.schedule.overtime.enabled = true);
        let start = at(2026, 12, 9, 9, 0);
        let end = at(2026, 12, 9, 21, 0);
        let mut t = start;
        while t < end {
            t += Duration::minutes(8);
            let _ = e.snapshot(t, &PastEarns::default());
        }
        assert_eq!(t, end);
        let direct = e.snapshot(end, &PastEarns::default()).earned;
        let after_resume = e.snapshot(end, &PastEarns::default()).earned;
        assert!(close(direct, after_resume));
        assert!(direct > 0.0);
        // 中途的值必然单调不减
        let midday = e
            .snapshot(at(2026, 12, 9, 12, 0), &PastEarns::default())
            .earned;
        let morning = e
            .snapshot(at(2026, 12, 9, 10, 0), &PastEarns::default())
            .earned;
        assert!(morning < midday && midday < direct);
    }

    #[test]
    fn payday_fields() {
        let e = engine(|_| {});
        let s = snap(&e, at(2026, 12, 9, 14, 30));
        assert_eq!(s.next_payday, "2026-12-10");
        assert_eq!(s.days_to_payday, 1);
        assert!(!s.is_payday);
        assert_eq!(s.period_start, "2026-11-10");
        assert_eq!(s.period_day, 30);
        assert!(close(s.period_earned, s.earned));
        // 11-10 → 12-09：11 月 15 个工作日按 11 月的计薪天数（21 天）折算，
        // 12 月 7 个工作日按 12 月的计薪天数（23 天）折算
        assert!(close(
            s.period_expected,
            15.0 * 10000.0 / 21.0 + 7.0 * 10000.0 / 23.0
        ));
        let s = snap(&e, at(2026, 12, 10, 9, 0));
        assert!(s.is_payday);
        assert_eq!(s.period_day, 1);
    }

    #[test]
    fn history_is_added_to_totals() {
        let e = engine(|_| {});
        let s = e.snapshot(
            at(2026, 12, 9, 14, 30),
            &PastEarns {
                month: 4000.0,
                period: 5000.0,
            },
        );
        assert!(close(s.month_earned, 4000.0 + s.earned));
        assert!(close(s.period_earned, 5000.0 + s.earned));
    }

    #[test]
    fn wishes_and_equivalents() {
        let e = engine(|s| {
            s.wish.items.push(crate::settings::Wish {
                id: "w1".into(),
                name: "Switch".into(),
                price: 2000.0,
                basis: WishBasis::Today,
            });
            s.wish.items.push(crate::settings::Wish {
                id: "w2".into(),
                name: "奶茶".into(),
                price: 60.0,
                basis: WishBasis::Today,
            });
        });
        let s = snap(&e, at(2026, 12, 9, 14, 30));
        let w1 = s.wishes.iter().find(|w| w.id == "w1").unwrap();
        let w2 = s.wishes.iter().find(|w| w.id == "w2").unwrap();
        assert!(close(w1.progress, s.earned / 2000.0));
        assert_eq!(w2.progress, 1.0);
        assert_eq!(w2.eta.as_deref(), Some("2026-12-09"));
        // 每天 10000/23 ≈ 434.78，还差约 1810 → 需要 5 个工作日：9/10/11/14/15
        assert_eq!(w1.eta.as_deref(), Some("2026-12-15"));
        let coffee = s.equivalents.iter().find(|e| e.name == "咖啡").unwrap();
        assert!(close(coffee.count, s.earned / 30.0));
        assert!(s.quote.is_some());
    }

    #[test]
    fn day_amounts_matches_end_of_day_snapshot() {
        let e = engine(|s| {
            s.schedule.overtime.enabled = true;
            s.schedule.overtime.cap_hours = Some(1.0);
        });
        let d = day(2026, 12, 9);
        let a = e.day_amounts(d);
        let s = snap(&e, at(2026, 12, 9, 23, 59));
        assert!(close(a.earned, s.earned));
        assert!(close(a.cap, s.day_cap));
        assert_eq!(a.work, s.work_seconds);
        assert_eq!(a.overtime, s.overtime_seconds);
    }

    #[test]
    fn summary_converts_between_salary_kinds() {
        let m = engine(|_| {}).summary(day(2026, 12, 9));
        assert!(close(m.monthly, 10000.0));
        assert!(close(m.daily, 10000.0 / 23.0));
        assert_eq!(m.paid_days, 23.0);
        assert!(close(m.daily_hours, 8.0));
        let h = engine(|s| s.salary.kind = SalaryKind::Hourly).summary(day(2026, 12, 9));
        assert!(close(h.daily, 80000.0));
        assert!(close(h.monthly, 80000.0 * 23.0));
    }
}
