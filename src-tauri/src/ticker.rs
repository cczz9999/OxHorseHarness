//! 心跳线程：每秒按当前时刻重算一次，并驱动提醒、落库、摸鱼采样与界面推送。
//!
//! 这是全应用唯一的"钟"：纯本地计算，空闲时 CPU 占用可以忽略。

use std::collections::HashMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::{Datelike, Days, NaiveDate, Timelike};
use tauri::{AppHandle, Emitter, Manager};

use crate::db::{AppUsage, DayRecord};
use crate::engine::{
    payday, DayKind, Engine, PastEarns, Snapshot, ST_ALLDAY, ST_BEFORE, ST_LEAVE, ST_LUNCH, ST_OFF,
    ST_OVERTIME, ST_REST, ST_WORKING,
};
use crate::net::{self, SyncResult};
use crate::settings::{Dnd, Settings};
use crate::state::{lock, read, state, App, Cfg, UsageAcc, HISTORY_DAYS};
use crate::timeutil::{epoch_ms, fmt_date, parse_date, parse_hm, Dt};
use crate::{
    health,
    i18n::{tr, trf},
    log_error, log_info, log_warn, monitor, platform, windows,
};

const DAY: Days = Days::new(1);
/// 每隔多少秒把今日数据落一次库
const FLUSH_SECS: u64 = 30;
/// 网络校时的间隔
const SYNC_EVERY: Duration = Duration::from_secs(6 * 3600);

pub fn spawn(app: AppHandle) -> Result<(), String> {
    let st = state(&app);
    std::thread::Builder::new()
        .name("oxhorse-ticker".into())
        .spawn(move || run(app, st))
        .map_err(|e| format!("无法启动心跳线程: {e}"))?;
    Ok(())
}

struct Mem {
    /// 上一次推送界面时的 Unix 秒。按墙上的钟比，不看"过了多久"：每秒一次的 tick 实际间隔是 999–1001 毫秒
    last_emit_sec: Option<i64>,
    last_flush: Instant,
    last_sync: Instant,
    last_health: Instant,
    /// 健康提醒计时的零头（毫秒）
    health_carry: i64,
}

enum Step {
    Same,
    First,
    /// 从 `NaiveDate` 这一天跨到了新的一天
    Rolled(NaiveDate),
}

fn run(app: AppHandle, st: Arc<App>) {
    let mut mem = Mem {
        last_emit_sec: None,
        last_flush: Instant::now(),
        last_sync: Instant::now(),
        last_health: Instant::now(),
        health_carry: 0,
    };
    maybe_check_update(&app, &st);
    maybe_sync_time(&app, &st);

    loop {
        let outcome = catch_unwind(AssertUnwindSafe(|| tick(&app, &st, &mut mem)));
        match outcome {
            Ok(Ok(())) => {}
            Ok(Err(e)) => log_error!("ticker", "{e}"),
            Err(e) => log_error!("ticker", "tick 发生 panic: {e:?}"),
        }
        // 对齐到下一个整秒稍后一点：数字一刷新就是"刚跨过那一秒"的值
        let now_ms = epoch_ms();
        let sleep_ms = (1050 - now_ms % 1000).clamp(50, 1100) as u64;
        std::thread::sleep(Duration::from_millis(sleep_ms));
    }
}

fn tick(app: &AppHandle, st: &Arc<App>, mem: &mut Mem) -> Result<(), String> {
    let now = st.now();
    let today = now.date_naive();

    let step = {
        let mut inner = lock(&st.inner);
        match inner.date {
            Some(d) if d == today => Step::Same,
            slot => {
                inner.date = Some(today);
                match slot {
                    None => Step::First,
                    Some(d) => Step::Rolled(d),
                }
            }
        }
    };
    if let Step::Rolled(yesterday) = step {
        on_new_day(st, yesterday, today)?;
    }

    let cfg: Arc<Cfg> = read(&st.cfg).clone();
    let mut snap = st.snapshot(&cfg, now);
    monitor::sample(st, &snap);
    snap.income = monitor::income_split(st, &snap);

    if let Err(e) = reminders(app, st, &cfg.settings, &snap) {
        log_warn!("ticker", "提醒检查失败: {e}");
    }
    health_reminders(
        app,
        st,
        &cfg.settings,
        &snap,
        &mut mem.last_health,
        &mut mem.health_carry,
    );
    if let Err(e) = windows::settle_float_if_idle(app) {
        log_warn!("ticker", "悬浮窗吸附失败: {e}");
    }
    if let Err(e) = windows::settle_pet_if_idle(app) {
        log_warn!("ticker", "桌宠位置记忆失败: {e}");
    }
    if mem.last_flush.elapsed().as_secs() >= FLUSH_SECS {
        if let Err(e) = write_today_record(st, &snap).and_then(|_| flush_usage(st, &snap.date)) {
            log_warn!("ticker", "落库失败: {e}");
        }
        mem.last_flush = Instant::now();
    }
    if mem.last_sync.elapsed() >= SYNC_EVERY {
        maybe_sync_time(app, st);
        mem.last_sync = Instant::now();
    }

    let forced = std::mem::take(&mut lock(&st.inner).force_tick);
    if forced
        || emit_due(
            mem.last_emit_sec,
            now.timestamp(),
            cfg.settings.display.refresh_seconds as i64,
        )
    {
        emit_tick(app, st, &snap);
        mem.last_emit_sec = Some(now.timestamp());
    }
    Ok(())
}

/// 这一步要不要推给界面。
///
/// 按墙上的钟算（`now` 是这一刻的 Unix 秒），不看"距上次推送过了多久"：每秒一次的 tick 实际间隔是
/// 999–1001 毫秒，用经过的秒数（截掉零头）去比的话，隔一次才够一秒，界面就成了两秒一刷。
fn emit_due(last: Option<i64>, now: i64, refresh_secs: i64) -> bool {
    last.is_none_or(|last| now - last >= refresh_secs.max(1))
}

/// 把"这一步过了多少毫秒"并进健康提醒的计时，返回攒够的整秒数，零头留在 `carry` 里。
/// 同样不能直接截整秒：每秒丢一点，计时会慢一半。
fn take_seconds(carry: &mut i64, elapsed_ms: i64) -> i64 {
    *carry += elapsed_ms.max(0);
    let seconds = *carry / 1000;
    *carry -= seconds * 1000;
    seconds
}

/// 健康提醒（久坐、护眼、喝水）。免打扰时段照常计时，只是到点的提醒不弹出来
fn health_reminders(
    app: &AppHandle,
    st: &Arc<App>,
    s: &Settings,
    snap: &Snapshot,
    last: &mut Instant,
    carry: &mut i64,
) {
    let step = take_seconds(carry, last.elapsed().as_millis() as i64);
    *last = Instant::now();
    let r = &s.reminder;
    let plan = health::HealthPlan::from(&r.health);
    if plan.sit.is_none() && plan.eye.is_none() && plan.water.is_none() {
        return;
    }
    // 上班、午休、加班都算坐在工位上；tick 偶尔迟到（或者电脑睡了一觉）时最多只补 5 秒
    let at_desk = matches!(snap.state.as_str(), ST_WORKING | ST_LUNCH | ST_OVERTIME);
    let idle = platform::idle_seconds() as i64;
    let due = health::advance(
        &mut lock(&st.inner).health,
        &plan,
        at_desk,
        idle,
        step.min(5),
    );
    if dnd_active(st.now(), &r.dnd) {
        return;
    }
    for kind in due {
        let (title, body) = health::message(kind, health::minutes_of(kind, &plan));
        windows::toast(app, title, body);
    }
}

/// 只推给看得见的窗口：隐藏着的窗口没必要每秒重排一遍界面
fn emit_tick(app: &AppHandle, st: &Arc<App>, snap: &Snapshot) {
    let float_visible = lock(&st.inner).float_visible;
    for label in [windows::FLOAT, windows::FLEX, windows::PANEL, windows::PET] {
        let Some(w) = app.get_webview_window(label) else {
            continue;
        };
        let visible = if label == windows::FLOAT {
            float_visible
        } else {
            w.is_visible().unwrap_or(false)
        };
        if visible {
            if let Err(e) = w.emit("tick", snap) {
                log_warn!("ticker", "推送界面数据失败: {e}");
            }
        }
    }
}

fn on_new_day(st: &Arc<App>, yesterday: NaiveDate, today: NaiveDate) -> Result<(), String> {
    let cfg = read(&st.cfg).clone();
    // 昨天的最终值：按配置重算（时间制下它就等于昨天最后一刻的数字），并带上昨天的摸鱼时长
    flush_usage(st, &fmt_date(yesterday))?;
    let mut rec = theoretical(&cfg.engine, yesterday);
    {
        let mut inner = lock(&st.inner);
        let totals = inner.usage_totals();
        rec.fish_seconds = totals.fish;
        rec.workapp_seconds = totals.work;
        rec.neutral_seconds = totals.neutral;
        inner.usage.clear();
        inner.last_sample = None;
        inner.rem.before_off_fired = false;
        inner.rem.rest_fired = false;
        inner.rem.milestone_n = 0;
    }
    rec.sealed = true;
    st.db.upsert_daily(&rec)?;
    load_today_usage(st)?;
    refresh_history(st)?;
    log_info!("ticker", "进入新的一天 {}", fmt_date(today));
    Ok(())
}

// ─────────────── 历史记录 ───────────────

/// 一个完整的日子按配置"应该"是多少：休息日 0，工作日 = 封顶金额
pub fn theoretical(engine: &Engine, date: NaiveDate) -> DayRecord {
    let mut rec = DayRecord::empty(&fmt_date(date));
    let status = match engine.day_kind(date) {
        DayKind::Work => {
            let a = engine.day_amounts(date);
            rec.earned = a.earned;
            rec.work_seconds = a.work;
            rec.overtime_seconds = a.overtime;
            "full"
        }
        DayKind::Rest => "rest",
        DayKind::Leave => "leave",
    };
    rec.status = status.to_string();
    rec
}

fn recompute_past(inner: &mut crate::state::Inner, engine: &Engine, today: NaiveDate) {
    let today_text = fmt_date(today);
    let year_month = (today.year(), today.month());
    let payday = &engine.settings.payday;
    let start = fmt_date(payday::start(today, payday.day, payday.auto_advance));
    let mut month = 0.0;
    let mut period = 0.0;
    for r in &inner.history {
        if r.date >= today_text {
            continue;
        }
        if parse_year_month(&r.date) == Some(year_month.0 * 100 + year_month.1 as i32) {
            month += r.earned;
        }
        if r.date >= start {
            period += r.earned;
        }
    }
    inner.past = PastEarns { month, period };
}

fn parse_year_month(text: &str) -> Option<i32> {
    let year: i32 = text.get(..4)?.parse().ok()?;
    let month: i32 = text.get(5..7)?.parse().ok()?;
    Some(year * 100 + month)
}

/// 让最近 HISTORY_DAYS 天的记录与当前配置对齐：
/// 应用没"亲眼"看着过完的日子（未封口）一律按现在的配置重算。
pub fn refresh_history(st: &Arc<App>) -> Result<(), String> {
    let today = st.now().date_naive();
    let lo = today - Days::new(HISTORY_DAYS as u64);
    let cfg = read(&st.cfg).clone();

    let existing: HashMap<String, DayRecord> = st
        .db
        .daily_range(&fmt_date(lo), &fmt_date(today - DAY))?
        .into_iter()
        .map(|r| (r.date.clone(), r))
        .collect();

    let mut history = Vec::new();
    let mut dirty = Vec::new();
    let mut d = lo;
    while d < today {
        let key = fmt_date(d);
        let rec = match existing.get(&key) {
            Some(r) if r.sealed => r.clone(),
            previous => {
                let mut r = theoretical(&cfg.engine, d);
                if let Some(p) = previous {
                    r.fish_seconds = p.fish_seconds;
                    r.workapp_seconds = p.workapp_seconds;
                    r.neutral_seconds = p.neutral_seconds;
                }
                // 数值没变就不写库，避免每次保存配置都产生几十次磁盘写入
                let unchanged = previous.is_some_and(|p| {
                    p.earned == r.earned
                        && p.work_seconds == r.work_seconds
                        && p.overtime_seconds == r.overtime_seconds
                        && p.status == r.status
                });
                if !unchanged {
                    dirty.push(r.clone());
                }
                r
            }
        };
        history.push(rec);
        d = d.checked_add_days(DAY).expect("日期加法不会溢出");
    }
    for r in &dirty {
        st.db.upsert_daily(r)?;
    }

    let mut inner = lock(&st.inner);
    inner.history = history;
    recompute_past(&mut inner, &cfg.engine, today);
    Ok(())
}

/// 配置变化后调用：手动标记发生变化的日期即使已封口也跟着改，其余交给 `refresh_history`
pub fn reconcile_history(st: &Arc<App>, changed_days: &[String]) -> Result<(), String> {
    let cfg = read(&st.cfg).clone();
    let today = st.now().date_naive();
    for key in changed_days {
        let Some(date) = parse_date(key) else {
            continue;
        };
        if date >= today {
            continue;
        }
        let Some(mut rec) = st.db.get_daily(key)? else {
            continue;
        };
        let mut fresh = theoretical(&cfg.engine, date);
        fresh.sealed = rec.sealed;
        fresh.fish_seconds = rec.fish_seconds;
        fresh.workapp_seconds = rec.workapp_seconds;
        fresh.neutral_seconds = rec.neutral_seconds;
        let differs = rec.earned != fresh.earned
            || rec.work_seconds != fresh.work_seconds
            || rec.overtime_seconds != fresh.overtime_seconds
            || rec.status != fresh.status;
        if differs {
            rec = fresh;
            st.db.upsert_daily(&rec)?;
        }
    }
    refresh_history(st)
}

/// 从库里读回今天已经记录的应用时长（同一天内重启应用时接着算）
pub fn load_today_usage(st: &Arc<App>) -> Result<(), String> {
    let today = fmt_date(st.now().date_naive());
    let rows = st.db.usage(&today)?;
    lock(&st.inner).usage = rows
        .into_iter()
        .map(|u| {
            (
                u.process,
                UsageAcc {
                    normal: u.seconds,
                    overtime: u.ot_seconds,
                    category: u.category,
                },
            )
        })
        .collect();
    Ok(())
}

fn write_today_record(st: &Arc<App>, snap: &Snapshot) -> Result<(), String> {
    let mut rec = DayRecord::empty(&snap.date);
    rec.earned = snap.today_earned;
    rec.work_seconds = snap.today_work_seconds;
    rec.overtime_seconds = snap.today_overtime_seconds;
    rec.status = match snap.state.as_str() {
        ST_REST => "rest",
        ST_LEAVE => "leave",
        ST_OFF | ST_ALLDAY => "full",
        _ => "partial",
    }
    .to_string();
    let totals = lock(&st.inner).usage_totals();
    rec.fish_seconds = totals.fish;
    rec.workapp_seconds = totals.work;
    rec.neutral_seconds = totals.neutral;
    st.db.upsert_daily(&rec)
}

/// 配置变化时立即刷新今日记录（"当日历史同步修正"）
pub fn write_today(st: &Arc<App>) -> Result<(), String> {
    let cfg = read(&st.cfg).clone();
    let now = st.now();
    let snap = st.snapshot(&cfg, now);
    write_today_record(st, &snap)
}

fn flush_usage(st: &Arc<App>, date: &str) -> Result<(), String> {
    let rows: Vec<AppUsage> = {
        let inner = lock(&st.inner);
        inner
            .usage
            .iter()
            .map(|(name, acc)| AppUsage {
                date: date.to_string(),
                process: name.clone(),
                seconds: acc.normal,
                ot_seconds: acc.overtime,
                category: acc.category.clone(),
            })
            .collect()
    };
    if rows.is_empty() {
        Ok(())
    } else {
        st.db.upsert_usage(&rows)
    }
}

/// 退出前把今天的实时值写盘
pub fn flush_on_exit(app: &AppHandle) {
    let st = state(app);
    let cfg = read(&st.cfg).clone();
    let now = st.now();
    let snap = st.snapshot(&cfg, now);
    let date = snap.date.clone();
    let _ = write_today_record(&st, &snap);
    let _ = flush_usage(&st, &date);
}

// ─────────────── 提醒 ───────────────

/// 带千分位的金额文本
pub fn money(amount: f64, currency: &str, decimals: u32) -> String {
    let text = format!("{:.*}", decimals as usize, amount);
    let (int, frac) = text.split_once('.').unwrap_or((&text, ""));
    let negative = int.starts_with('-');
    let digits = int.trim_start_matches('-');
    let mut grouped = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(c);
    }
    let sign = if negative { "-" } else { "" };
    let fraction = if frac.is_empty() {
        String::new()
    } else {
        format!(".{frac}")
    };
    format!("{currency}{sign}{grouped}{fraction}")
}

fn dnd_active(now: Dt, dnd: &Dnd) -> bool {
    if !dnd.enabled {
        return false;
    }
    let (Some(start), Some(end)) = (parse_hm(&dnd.start), parse_hm(&dnd.end)) else {
        return false;
    };
    let minute = now.hour() * 60 + now.minute();
    if start <= end {
        (start..end).contains(&minute)
    } else {
        // 跨零点的时段，如 22:00–08:00
        minute >= start || minute < end
    }
}

fn milestone_index(snap: &Snapshot, s: &Settings) -> i64 {
    let step = s.reminder.milestone_step;
    if step > 0.0 {
        (snap.earned / step).floor() as i64
    } else {
        0
    }
}

fn reminders(app: &AppHandle, st: &Arc<App>, s: &Settings, snap: &Snapshot) -> Result<(), String> {
    let r = &s.reminder;
    let now = st.now();
    let quiet = dnd_active(now, &r.dnd);

    let (notes, celebrate): (Vec<(String, String)>, Option<&str>) = {
        let mut inner = lock(&st.inner);
        let rem = &mut inner.rem;

        // 首次快照只用来对齐状态，不触发任何"进入某某状态"的提醒
        if !rem.initialized {
            rem.initialized = true;
            rem.last_state = snap.state.clone();
            rem.milestone_n = milestone_index(snap, s);
            return Ok(());
        }

        let previous = std::mem::replace(&mut rem.last_state, snap.state.clone());
        let state = snap.state.as_str();
        let mut notes = Vec::new();
        let mut celebrate = None;

        if state == ST_WORKING && previous == ST_BEFORE && r.work_start {
            notes.push((
                tr("reminder.workStart.title"),
                tr("reminder.workStart.body"),
            ));
        }

        if r.before_off
            && !rem.before_off_fired
            && matches!(state, ST_WORKING | ST_LUNCH)
            && snap.countdown.as_ref().is_some_and(|c| {
                c.kind == "work_end" && c.seconds <= r.before_off_minutes as i64 * 60
            })
        {
            rem.before_off_fired = true;
            notes.push((
                trf(
                    "reminder.beforeOff.title",
                    &[("minutes", &r.before_off_minutes.to_string())],
                ),
                tr("reminder.beforeOff.body"),
            ));
        }

        if state == ST_OVERTIME && previous != ST_OVERTIME && r.overtime_warn {
            notes.push((tr("reminder.overtime.title"), tr("reminder.overtime.body")));
        }
        if state == ST_OFF
            && matches!(
                previous.as_str(),
                ST_BEFORE | ST_WORKING | ST_LUNCH | ST_OVERTIME
            )
        {
            if r.off_work {
                notes.push((
                    tr("reminder.offWork.title"),
                    trf(
                        "reminder.offWork.body",
                        &[(
                            "amount",
                            &money(snap.earned, &s.salary.currency, s.salary.decimals),
                        )],
                    ),
                ));
            }
            if r.celebrate.off_work {
                celebrate = Some("offwork");
            }
        }

        let reached = milestone_index(snap, s);
        if reached > rem.milestone_n {
            if r.milestone {
                notes.push((
                    tr("reminder.milestone.title"),
                    trf(
                        "reminder.milestone.body",
                        &[(
                            "amount",
                            &money(
                                reached as f64 * r.milestone_step,
                                &s.salary.currency,
                                s.salary.decimals,
                            ),
                        )],
                    ),
                ));
            }
            if r.celebrate.milestone {
                celebrate = Some("milestone");
            }
        }
        rem.milestone_n = reached;

        if r.rest_day && state == ST_REST && !rem.rest_fired {
            let usual_start = parse_hm(&s.schedule.start).unwrap_or(540);
            if now.hour() * 60 + now.minute() >= usual_start {
                rem.rest_fired = true;
                notes.push((tr("reminder.restDay.title"), tr("reminder.restDay.body")));
            }
        }

        let today = now.date_naive();
        if snap.is_payday && rem.payday_fired != Some(today) {
            rem.payday_fired = Some(today);
            notes.push((tr("reminder.payday.title"), tr("reminder.payday.body")));
            if r.celebrate.payday {
                celebrate = Some("payday");
            }
        }

        (notes, celebrate)
    };

    if !quiet {
        for (title, body) in notes {
            windows::toast(app, title, body);
        }
        if let Some(kind) = celebrate {
            windows::celebrate(app, kind);
        }
    }
    Ok(())
}

// ─────────────── 联网的两件小事 ───────────────

/// 启动时查一次更新，每天最多一次；没有配置仓库就不查
fn maybe_check_update(app: &AppHandle, st: &Arc<App>) {
    let (enabled, repo) = {
        let s = &read(&st.cfg).settings.system;
        (s.check_update, s.update_repo.clone())
    };
    if !enabled || repo.is_empty() {
        return;
    }
    let Some(dir) = crate::logging::log_dir() else {
        return;
    };
    let flag = dir.join("update-checked.txt");
    let today = fmt_date(st.now().date_naive());
    if std::fs::read_to_string(&flag)
        .map(|c| c.trim() == today)
        .unwrap_or(false)
    {
        return;
    }
    let _ = std::fs::write(&flag, &today);

    let handle = app.clone();
    std::thread::spawn(move || match net::latest_release(&repo) {
        Ok(release) if release.newer => windows::toast_update(&handle, &release.tag),
        Ok(_) => {}
        Err(e) => log_warn!("update", "检查更新失败: {e}"),
    });
}

fn maybe_sync_time(app: &AppHandle, st: &Arc<App>) {
    if !read(&st.cfg).settings.system.time_sync {
        st.time_offset_ms.store(0, Ordering::Relaxed);
        return;
    }
    let st = st.clone();
    let handle = app.clone();
    std::thread::spawn(move || match net::network_offset_ms() {
        Ok(offset) => {
            let applied = offset.abs() >= net::OFFSET_APPLY_THRESHOLD_MS;
            st.time_offset_ms
                .store(if applied { offset } else { 0 }, Ordering::Relaxed);
            lock(&st.inner).force_tick = true;
            if offset.abs() >= net::OFFSET_WARN_THRESHOLD_MS {
                windows::toast(
                    &handle,
                    tr("reminder.clockOff.title"),
                    trf(
                        "reminder.clockOff.body",
                        &[("seconds", &(offset / 1000).to_string())],
                    ),
                );
            }
        }
        Err(e) => log_warn!("time", "网络校时失败: {e}"),
    });
}

/// 设置页"立即校时"：同步执行并返回结果
pub fn sync_time_now(st: &Arc<App>) -> Result<SyncResult, String> {
    let offset = net::network_offset_ms()?;
    let applied = offset.abs() >= net::OFFSET_APPLY_THRESHOLD_MS;
    st.time_offset_ms
        .store(if applied { offset } else { 0 }, Ordering::Relaxed);
    lock(&st.inner).force_tick = true;
    Ok(SyncResult {
        offset_ms: offset,
        applied,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn at(h: u32, m: u32) -> Dt {
        chrono::Local
            .from_local_datetime(
                &NaiveDate::from_ymd_opt(2026, 12, 9)
                    .unwrap()
                    .and_hms_opt(h, m, 0)
                    .unwrap(),
            )
            .unwrap()
    }

    fn dnd(start: &str, end: &str) -> Dnd {
        Dnd {
            enabled: true,
            start: start.into(),
            end: end.into(),
        }
    }

    #[test]
    fn money_is_grouped() {
        assert_eq!(money(12853.5, "¥", 2), "¥12,853.50");
        assert_eq!(money(999.999, "¥", 2), "¥1,000.00");
        assert_eq!(money(434.7826, "¥", 0), "¥435");
        assert_eq!(money(0.0, "$", 3), "$0.000");
        assert_eq!(money(-12.5, "¥", 2), "¥-12.50");
    }

    #[test]
    fn dnd_windows() {
        assert!(!dnd_active(at(12, 0), &dnd("22:00", "08:00")));
        assert!(dnd_active(at(23, 0), &dnd("22:00", "08:00")));
        assert!(dnd_active(at(3, 0), &dnd("22:00", "08:00")));
        assert!(!dnd_active(at(8, 0), &dnd("22:00", "08:00")));
        assert!(dnd_active(at(14, 0), &dnd("13:00", "15:00")));
        assert!(!dnd_active(at(14, 0), &Dnd::default()));
    }

    #[test]
    fn the_display_refreshes_by_the_clock_not_by_elapsed_seconds() {
        // 每秒一次：下一秒就该推
        assert!(emit_due(Some(1_000), 1_001, 1));
        assert!(!emit_due(Some(1_000), 1_000, 1));
        // 刷新间隔设成 10 秒
        assert!(!emit_due(Some(1_000), 1_009, 10));
        assert!(emit_due(Some(1_000), 1_010, 10));
        // 还没推过；间隔填了 0 也按每秒算
        assert!(emit_due(None, 1_000, 1));
        assert!(emit_due(Some(1_000), 1_001, 0));
    }

    #[test]
    fn sub_second_ticks_still_add_up_to_whole_seconds() {
        let mut carry = 0;
        let mut seconds = 0;
        // 每秒一次的 tick 实际是 999 / 1001 毫秒交替：直接截整秒会每两次丢一秒
        for i in 0..120 {
            seconds += take_seconds(&mut carry, if i % 2 == 0 { 999 } else { 1001 });
        }
        assert_eq!(seconds, 120);
        assert_eq!(carry, 0);
        // 电脑睡了一觉：一次过来一个多小时，零头照样算清楚
        assert_eq!(take_seconds(&mut carry, 3_600_500), 3600);
        assert_eq!(carry, 500);
        // 时间倒退（校时）不会把计时带成负数
        assert_eq!(take_seconds(&mut carry, -4000), 0);
        assert_eq!(carry, 500);
    }
}
