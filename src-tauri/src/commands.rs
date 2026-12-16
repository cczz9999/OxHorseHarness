//! 暴露给前端的命令。应用自己的命令默认对所有窗口开放，不需要额外授权配置。

use std::path::Path;
use std::sync::Arc;

use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::backup;
use crate::db::{AppUsage, DayRecord};
use crate::engine::{SalarySummary, Snapshot};
use crate::i18n::{self, tr, tr_err};
use crate::net::{self, ReleaseInfo, SyncResult};
use crate::settings::{BackgroundKind, Form, ManualMode, Settings};
use crate::state::{read, state, App};
use crate::timeutil::fmt_date;
use crate::{config, logging, platform, ticker, update, windows};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub version: String,
    pub portable: bool,
    pub dev: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportSummary {
    pub days: usize,
    pub apps: usize,
    pub exported_at: String,
}

// ─────────────── 配置与实时数据 ───────────────

#[tauri::command]
pub fn get_settings(app: AppHandle) -> Settings {
    read(&state(&app).cfg).settings.clone()
}

/// 保存要写文件、重算历史、重新注册热键，所以做成异步命令：不占用界面线程
#[tauri::command]
pub async fn save_settings(app: AppHandle, settings: Settings) -> Result<Settings, String> {
    config::apply_frontend(&app, settings)?;
    Ok(read(&state(&app).cfg).settings.clone())
}

#[tauri::command]
pub async fn reset_settings(app: AppHandle) -> Result<Settings, String> {
    config::apply_frontend(&app, Settings::default())?;
    Ok(read(&state(&app).cfg).settings.clone())
}

#[tauri::command]
pub fn get_snapshot(app: AppHandle) -> Snapshot {
    let st = state(&app);
    let cfg = read(&st.cfg).clone();
    st.snapshot(&cfg, st.now())
}

/// 三种计薪口径的互相折算
#[tauri::command]
pub fn salary_summary(app: AppHandle) -> SalarySummary {
    let st = state(&app);
    let cfg = read(&st.cfg).clone();
    cfg.engine.summary(st.now().date_naive())
}

// ─────────────── 窗口 ───────────────

#[tauri::command]
pub fn set_form(app: AppHandle, form: Form) -> Result<(), String> {
    windows::set_form(&app, form)
}

#[tauri::command]
pub fn resize_float(app: AppHandle, width: f64, height: f64) -> Result<(), String> {
    windows::resize_float(&app, width, height)
}

#[tauri::command]
pub fn begin_float_drag(app: AppHandle) {
    windows::begin_float_drag(&app);
}

/// 开始原生窗口拖动，位置在松手后写进配置。
#[tauri::command]
pub fn begin_pet_drag(app: AppHandle) -> Result<bool, String> {
    windows::begin_pet_drag(&app)
}

#[tauri::command]
pub fn open_pet_menu(app: AppHandle, x: f64, y: f64) -> Result<(), String> {
    crate::tray::open_pet_menu(&app, x, y)
}

/// 调试用：手动弹一条气泡，验证气泡窗口。正式版里什么都不做
#[tauri::command]
pub fn debug_toast(app: AppHandle, title: String, body: String) {
    if cfg!(debug_assertions) {
        windows::toast(&app, title, body);
    }
}

/// 调试用：手动播放一次庆祝动画。正式版里什么都不做
#[tauri::command]
pub fn debug_celebrate(app: AppHandle, kind: String) {
    if cfg!(debug_assertions) {
        windows::celebrate(&app, &kind);
    }
}

/// 调试用：把一段文字写进应用日志。正式版里什么都不做
#[tauri::command]
pub fn debug_log(message: String) {
    if cfg!(debug_assertions) {
        crate::log_info!("debug", "{message}");
    }
}

#[tauri::command]
pub fn toggle_float_visible(app: AppHandle) -> Result<bool, String> {
    windows::toggle_float(&app)
}

#[tauri::command]
pub fn set_flex_visible(app: AppHandle, visible: bool) -> Result<(), String> {
    windows::set_flex_visible(&app, visible)
}

#[tauri::command]
pub fn open_panel(app: AppHandle, page: Option<String>) -> Result<(), String> {
    windows::open_panel(&app, page.as_deref())
}

#[tauri::command]
pub fn set_hide_mode(app: AppHandle, mode: crate::settings::HideMode) -> Result<(), String> {
    config::set_hide_mode(&app, mode)
}

#[tauri::command]
pub fn toggle_click_through(app: AppHandle) -> Result<bool, String> {
    config::toggle_click_through(&app)
}

/// 在鼠标位置弹出悬浮窗的右键菜单
#[tauri::command]
pub fn open_float_menu(app: AppHandle, x: f64, y: f64) -> Result<(), String> {
    windows::open_menu(&app, x, y)
}

#[tauri::command]
pub fn close_float_menu(app: AppHandle) -> Result<(), String> {
    windows::close_menu(&app)
}

/// 菜单窗口量好自己的内容后收缩
#[tauri::command]
pub fn resize_menu(app: AppHandle, width: f64, height: f64) -> Result<(), String> {
    windows::resize_menu(&app, width, height)
}

#[tauri::command]
pub fn quit_app(app: AppHandle) {
    app.exit(0);
}

/// 一键切摸鱼 / 搬砖（不依赖名单）
#[tauri::command]
pub fn set_manual_mode(app: AppHandle, mode: ManualMode) -> Result<(), String> {
    config::update(&app, config::Mode::Full, |s| {
        s.monitor.manual = mode;
        if mode != ManualMode::Auto {
            s.monitor.enabled = true;
        }
    })
}

// ─────────────── 气泡与庆祝 ───────────────

#[tauri::command]
pub fn toast_ready(app: AppHandle) -> bool {
    windows::toast_ready(&app)
}

/// 返回队列里是否还有下一条
#[tauri::command]
pub fn next_toast(app: AppHandle) -> bool {
    windows::toast_ready(&app)
}

#[tauri::command]
pub fn close_toast(app: AppHandle) {
    windows::close_toast(&app);
}

#[tauri::command]
pub fn celebrate_ready(app: AppHandle) {
    windows::celebrate_ready(&app);
}

#[tauri::command]
pub fn celebrate_done(app: AppHandle) {
    windows::close_celebrate(&app);
}

// ─────────────── 历史与摸鱼 ───────────────

#[tauri::command]
pub fn get_daily(app: AppHandle, from: String, to: String) -> Result<Vec<DayRecord>, String> {
    state(&app).db.daily_range(&from, &to)
}

#[tauri::command]
pub async fn fetch_holidays(
    year: i32,
) -> Result<std::collections::BTreeMap<String, crate::settings::DayOverride>, String> {
    tauri::async_runtime::spawn_blocking(move || net::fetch_holidays(year))
        .await
        .map_err(|e| e.to_string())?
}

fn today_text(st: &Arc<App>) -> String {
    fmt_date(st.now().date_naive())
}

/// 某天的应用使用记录。今天的数据直接取内存里的实时累计，不用等落库（每 30 秒才落一次）
#[tauri::command]
pub fn get_app_usage(app: AppHandle, date: String) -> Result<Vec<AppUsage>, String> {
    let st = state(&app);
    if date == today_text(&st) {
        Ok(crate::monitor::live_usage(&st, &date))
    } else {
        st.db.usage(&date)
    }
}

/// [from, to] 内按应用聚合的使用时长，按时长降序；今天的那部分用实时数据
#[tauri::command]
pub fn get_app_usage_range(
    app: AppHandle,
    from: String,
    to: String,
) -> Result<Vec<AppUsage>, String> {
    let st = state(&app);
    let today = today_text(&st);
    // 库里的聚合结果分不出"今天已落库的那一部分"，所以今天整天都以实时数据为准
    let yesterday = fmt_date(
        st.now()
            .date_naive()
            .checked_sub_days(chrono::Days::new(1))
            .unwrap_or_else(|| st.now().date_naive()),
    );
    let db_to = if to < yesterday {
        to.clone()
    } else {
        yesterday.clone()
    };
    let mut rows: Vec<AppUsage> = Vec::new();
    if from <= db_to {
        rows = st.db.usage_range(&from, &db_to)?;
    }
    if to >= today {
        for live in crate::monitor::live_usage(&st, &today) {
            match rows.iter_mut().find(|row| row.process == live.process) {
                Some(row) => *row = live,
                None => rows.push(live),
            }
        }
    }
    rows.sort_by_key(|row| std::cmp::Reverse(row.seconds + row.ot_seconds));
    Ok(rows)
}

/// 一天里带薪摸鱼的时长与收入
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PaidFish {
    /// 摸鱼类应用在正常计薪时段里的秒数
    pub seconds: i64,
    pub income: f64,
}

/// 某一天带薪摸鱼了多久、换来多少钱。今天的数据以实时快照为准，这里只对过去的日子有意义
#[tauri::command]
pub fn paid_fish(app: AppHandle, date: String) -> Result<PaidFish, String> {
    let Some(day) = crate::timeutil::parse_date(&date) else {
        return Ok(PaidFish {
            seconds: 0,
            income: 0.0,
        });
    };
    let st = state(&app);
    let cfg = read(&st.cfg).clone();
    let (seconds, income) = crate::monitor::paid_fish(&st, &cfg.engine, day);
    Ok(PaidFish { seconds, income })
}

/// 把主面板收进托盘（等同于点主面板的关闭按钮）
#[tauri::command]
pub fn hide_panel(app: AppHandle) {
    if let Some(w) = app.get_webview_window(windows::PANEL) {
        windows::on_panel_close_requested(&app, &w);
    }
}

/// 发起调用的那个窗口此刻显示着没有。页面自己是看不出来的：
/// 窗口被 hide() 之后页面的 visibilityState 并不会变，所以页面启动时得来问一次
#[tauri::command]
pub fn window_visible(window: tauri::WebviewWindow) -> bool {
    window.is_visible().unwrap_or(false)
}

/// 某一期（某一天、某个星期、某个月份）的自动弹窗该不该弹：记下的不是这一期才弹。
///
/// `recorded` 是上一次弹出的是哪一期。从没记过也算不弹——那是第一次运行，
/// 或者刚从没有这个功能的版本升级上来：之前那些日子不是在这里过完的，数字是按默认工资补出来的。
fn period_due(recorded: Option<&str>, current: &str) -> bool {
    recorded.is_some_and(|key| key != current)
}

/// 零点后第一次打开主面板时弹"昨日账单"；同一天只弹一次
#[tauri::command]
pub fn take_yesterday_brief(app: AppHandle) -> Result<Option<DayRecord>, String> {
    let st = state(&app);
    let today = fmt_date(st.now().date_naive());
    let recorded = read(&st.cfg).settings.system.last_brief_date.clone();
    if recorded.as_deref() == Some(today.as_str()) {
        return Ok(None);
    }
    let yesterday = st
        .now()
        .date_naive()
        .checked_sub_days(chrono::Days::new(1))
        .map(fmt_date)
        .unwrap_or_default();
    let record = st.db.get_daily(&yesterday)?;
    config::update(&app, config::Mode::Quiet, |s| {
        s.system.last_brief_date = Some(today.clone())
    })?;
    // 第一次运行只记账不弹，从明天开始
    Ok(if recorded.is_none() {
        None
    } else {
        record.filter(|r| matches!(r.status.as_str(), "full" | "partial"))
    })
}

/// 这次该弹的战报：周报（上一个完整的星期）、月报（上一个完整的月份）。同一期只弹一次
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PeriodBriefs {
    pub week: bool,
    pub month: bool,
}

/// 面板获得焦点时调用：取走待弹的周报 / 月报，同时记下"这一期弹过了"。数字由前端按日期范围自己汇总
#[tauri::command]
pub fn take_period_briefs(app: AppHandle) -> Result<PeriodBriefs, String> {
    let st = state(&app);
    let today = st.now().date_naive();
    let week_key = fmt_date(crate::timeutil::last_week_start(today));
    let month_key = crate::timeutil::last_month_key(today);
    let (recorded_week, recorded_month) = {
        let sys = &read(&st.cfg).settings.system;
        (sys.last_week_brief.clone(), sys.last_month_brief.clone())
    };
    let briefs = PeriodBriefs {
        week: period_due(recorded_week.as_deref(), &week_key),
        month: period_due(recorded_month.as_deref(), &month_key),
    };
    // 从没记过时也把这一期记下来，否则以后每一期都会被当成"第一次"
    if briefs.week || briefs.month || recorded_week.is_none() || recorded_month.is_none() {
        config::update(&app, config::Mode::Quiet, |s| {
            s.system.last_week_brief = Some(week_key.clone());
            s.system.last_month_brief = Some(month_key.clone());
        })?;
    }
    Ok(briefs)
}

// ─────────────── 文件 ───────────────

#[tauri::command]
pub fn write_text_file(path: String, content: String) -> Result<(), String> {
    std::fs::write(&path, content).map_err(|e| tr_err("error.writeFile", e))
}

#[tauri::command]
pub fn write_binary_file(path: String, bytes: Vec<u8>) -> Result<(), String> {
    std::fs::write(&path, bytes).map_err(|e| tr_err("error.writeFile", e))
}

#[tauri::command]
pub fn open_external(target: String) -> Result<(), String> {
    // 只允许打开网页和本地路径，防止被拿来执行任意命令
    let is_url = target.starts_with("https://") || target.starts_with("http://");
    let is_path = Path::new(&target).exists();
    if !(is_url || is_path) {
        return Err(tr("error.openExternal"));
    }
    if platform::open_external(&target) {
        Ok(())
    } else {
        Err(tr("error.openFailed"))
    }
}

/// 把选中的图片/视频复制进数据目录，作为悬浮窗背景；返回可用的本地路径
#[tauri::command]
pub fn pick_background(app: AppHandle, source: String) -> Result<String, String> {
    let src = Path::new(&source);
    let ext = src
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_lowercase())
        .unwrap_or_default();
    let kind = match ext.as_str() {
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "avif" | "bmp" => BackgroundKind::Image,
        "mp4" | "webm" | "m4v" => BackgroundKind::Video,
        _ => return Err(tr("error.backgroundType")),
    };
    let st = state(&app);
    clear_background_files(&st)?;
    let dir = &st.paths.bg_dir;
    std::fs::create_dir_all(dir).map_err(|e| tr_err("error.bgDirCreate", e))?;
    let dest = dir.join(format!("bg.{ext}"));
    std::fs::copy(src, &dest).map_err(|e| tr_err("error.bgCopy", e))?;
    let path = dest.to_string_lossy().to_string();
    let saved = path.clone();
    config::update(&app, config::Mode::Full, |s| {
        s.display.background.kind = kind;
        s.display.background.file = saved.clone();
    })?;
    Ok(path)
}

fn clear_background_files(st: &Arc<App>) -> Result<(), String> {
    let dir = &st.paths.bg_dir;
    match std::fs::read_dir(dir) {
        Ok(entries) => {
            for entry in entries.flatten() {
                std::fs::remove_file(entry.path()).map_err(|e| tr_err("error.bgClean", e))?;
            }
            Ok(())
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(tr_err("error.bgReadDir", e)),
    }
}

#[tauri::command]
pub fn clear_background(app: AppHandle) -> Result<(), String> {
    let st = state(&app);
    clear_background_files(&st)?;
    config::update(&app, config::Mode::Full, |s| {
        s.display.background.kind = BackgroundKind::None;
        s.display.background.file = String::new();
    })
}

// ─────────────── 备份 ───────────────

/// 导出加密备份，返回写入的字节数
#[tauri::command]
pub async fn export_backup(
    app: AppHandle,
    path: String,
    password: String,
) -> Result<usize, String> {
    let st = state(&app);
    tauri::async_runtime::spawn_blocking(move || {
        let settings = read(&st.cfg).settings.clone();
        let (daily, usage) = st.db.export_all()?;
        let data = backup::export(&settings, daily, usage, &password)?;
        std::fs::write(&path, &data).map_err(|e| tr_err("error.backupWrite", e))?;
        Ok(data.len())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn import_backup(
    app: AppHandle,
    path: String,
    password: String,
) -> Result<ImportSummary, String> {
    let backup = tauri::async_runtime::spawn_blocking(move || -> Result<backup::Backup, String> {
        let data = std::fs::read(&path).map_err(|e| tr_err("error.backupRead", e))?;
        backup::import(&data, &password)
    })
    .await
    .map_err(|e| e.to_string())??;

    let st = state(&app);
    st.db.replace_all(&backup.daily, &backup.app_usage)?;
    config::apply_frontend(&app, backup.settings.clone())?;
    Ok(ImportSummary {
        days: backup.daily.len(),
        apps: backup.app_usage.len(),
        exported_at: backup.exported_at,
    })
}

// ─────────────── 系统 ───────────────

/// 界面实际用的语言（"跟随系统"已经换算成具体的一门）。每个窗口启动时先问一次。
#[tauri::command]
pub fn ui_language() -> &'static str {
    i18n::lang().code()
}

#[tauri::command]
pub fn app_info(app: AppHandle) -> AppInfo {
    AppInfo {
        version: net::APP_VERSION.to_string(),
        portable: state(&app).portable,
        dev: cfg!(debug_assertions),
    }
}

#[tauri::command]
pub async fn check_update_now(app: AppHandle) -> Result<ReleaseInfo, String> {
    let repo = read(&state(&app).cfg).settings.system.update_repo.clone();
    if repo.is_empty() {
        return Err(tr("error.noUpdateRepo"));
    }
    tauri::async_runtime::spawn_blocking(move || net::latest_release(&repo))
        .await
        .map_err(|e| e.to_string())?
}

/// 下载并安装新版本。返回是否已启动安装并准备重启。
#[tauri::command]
pub async fn install_update_now(app: AppHandle) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || update::install(&app))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn sync_time_now(app: AppHandle) -> Result<SyncResult, String> {
    let st = state(&app);
    tauri::async_runtime::spawn_blocking(move || ticker::sync_time_now(&st))
        .await
        .map_err(|e| e.to_string())?
}

/// 诊断日志的最近一段（已脱敏）
#[tauri::command]
pub fn read_log_tail() -> String {
    logging::tail(32 * 1024)
}

#[tauri::command]
pub fn open_log_dir() -> Result<(), String> {
    match logging::log_dir() {
        Some(dir) if platform::open_external(&dir.to_string_lossy()) => Ok(()),
        Some(_) => Err(tr("error.openLogDir")),
        None => Err(tr("error.noLogDir")),
    }
}

#[cfg(test)]
mod tests {
    use super::period_due;

    #[test]
    fn briefs_wait_for_a_period_that_ended_here() {
        // 从没记过：第一次运行，或者刚升级上来，之前那些日子不补弹
        assert!(!period_due(None, "2026-12-07"));
        // 这一期已经弹过
        assert!(!period_due(Some("2026-12-07"), "2026-12-07"));
        // 过完了一个新的星期 / 月份
        assert!(period_due(Some("2026-12-07"), "2026-12-14"));
        // 同一条规则也管着"昨日账单"：今天弹过了就不再弹，明天再弹
        assert!(!period_due(Some("2026-12-15"), "2026-12-15"));
        assert!(period_due(Some("2026-12-15"), "2026-12-16"));
    }
}
