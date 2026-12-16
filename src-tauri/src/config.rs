//! 配置的写入与应用：任何一处修改都从这里走，
//! 保证磁盘文件、内存副本、热键、开机自启、窗口属性同步一致。

use std::sync::Arc;

use tauri::{AppHandle, Emitter};

use crate::settings::{HideMode, Settings};
use crate::state::{lock, read, state, write, App, Cfg};
use crate::{autostart, hotkeys, i18n, log_error, log_warn, ticker, tray, windows};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// 完整应用：同步热键、开机自启、窗口属性，并通知所有窗口
    Full,
    /// 只落盘并替换内存副本（位置记忆这类不影响计算、也无需通知界面的细节）
    Quiet,
}

pub fn update(
    app: &AppHandle,
    mode: Mode,
    change: impl FnOnce(&mut Settings),
) -> Result<(), String> {
    let st = state(app);
    let mut next = read(&st.cfg).settings.clone();
    change(&mut next);
    apply(app, &st, next, mode)
}

/// 前端提交整份配置时调用。
/// 位置记忆、账单已读日期由后端维护，不接受前端覆盖。
pub fn apply_frontend(app: &AppHandle, mut incoming: Settings) -> Result<(), String> {
    let st = state(app);
    let current = read(&st.cfg).settings.clone();
    incoming.display.positions = current.display.positions;
    incoming.system.last_brief_date = current.system.last_brief_date;
    incoming.system.last_week_brief = current.system.last_week_brief;
    incoming.system.last_month_brief = current.system.last_month_brief;
    apply(app, &st, incoming, Mode::Full)
}

fn apply(app: &AppHandle, st: &Arc<App>, mut next: Settings, mode: Mode) -> Result<(), String> {
    let prev = read(&st.cfg).settings.clone();
    next.normalize();

    let lang_changed = prev.system.language != next.system.language;
    if lang_changed {
        i18n::set_lang(i18n::resolve(&next.system.language));
        // 托盘菜单上的文字是创建时定下的：回到主线程把托盘重建一遍
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || {
            if let Err(e) = tray::rebuild(&handle) {
                log_warn!("config", "重建托盘菜单失败: {e}");
            }
        });
    }

    next.save(&st.paths.settings)?;

    *write(&st.cfg) = Arc::new(Cfg::new(next.clone()));

    if mode == Mode::Quiet {
        return Ok(());
    }

    // 改配置立即全量重算：未封口的历史按新配置对齐，手动标记过的日期即使已封口也跟着改
    let changed_days: Vec<String> = next
        .schedule
        .day_overrides
        .iter()
        .filter(|(k, v)| prev.schedule.day_overrides.get(*k) != Some(*v))
        .map(|(k, _)| k.clone())
        .collect();
    if let Err(e) = ticker::reconcile_history(st, &changed_days) {
        log_error!("config", "按新配置重算历史失败: {e}");
    }
    if let Err(e) = ticker::write_today(st) {
        log_error!("config", "更新今日记录失败: {e}");
    }

    if prev.hotkeys != next.hotkeys {
        if let Err(e) = hotkeys::apply(app) {
            windows::toast(app, i18n::tr("setup.hotkeysFailed"), e);
        }
    }
    if prev.system.autostart != next.system.autostart {
        if let Err(e) = autostart::apply(next.system.autostart) {
            log_error!("config", "{e}");
            windows::toast(app, i18n::tr("setup.autostartFailed"), e);
        }
    }
    if prev.privacy != next.privacy || prev.display.always_on_top != next.display.always_on_top {
        if let Err(e) = windows::apply_window_props(app) {
            log_warn!("config", "同步窗口属性失败: {e}");
        }
    }
    if prev.display.pet_enabled != next.display.pet_enabled {
        if let Err(e) = windows::set_pet_visible(app, next.display.pet_enabled) {
            log_warn!("config", "切换桌宠失败: {e}");
        }
    }
    if !next.system.time_sync && st.time_offset_ms.load(std::sync::atomic::Ordering::Relaxed) != 0 {
        st.time_offset_ms
            .store(0, std::sync::atomic::Ordering::Relaxed);
    }

    lock(&st.inner).force_tick = true;
    if lang_changed {
        // "跟随系统"到底是哪门语言由后端定：各窗口先对齐它，再收配置（读配置的窗口会把语言再设一遍）
        app.emit("ui-language", i18n::lang().code())
            .map_err(|e| e.to_string())?;
    }
    app.emit("settings-changed", &next)
        .map_err(|e| e.to_string())?;
    tray::sync(app);
    Ok(())
}

/// 防窥模式四选一循环：无 → **** → Emoji → 模糊
pub fn cycle_hide_mode(app: &AppHandle) -> Result<HideMode, String> {
    let st = state(app);
    let next = match read(&st.cfg).settings.privacy.hide_mode {
        HideMode::None => HideMode::Mask,
        HideMode::Mask => HideMode::Emoji,
        HideMode::Emoji => HideMode::Blur,
        HideMode::Blur => HideMode::None,
    };
    let target = next;
    update(app, Mode::Full, |s| s.privacy.hide_mode = target)?;
    Ok(next)
}

pub fn set_hide_mode(app: &AppHandle, mode: HideMode) -> Result<(), String> {
    update(app, Mode::Full, |s| s.privacy.hide_mode = mode)
}

pub fn toggle_click_through(app: &AppHandle) -> Result<bool, String> {
    let next = !read(&state(app).cfg).settings.privacy.click_through;
    update(app, Mode::Full, |s| s.privacy.click_through = next)?;
    Ok(next)
}
