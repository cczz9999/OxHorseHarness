//! 全局热键：显隐悬浮窗、切换防窥、切换鼠标穿透。

use tauri::AppHandle;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutEvent, ShortcutState};

use crate::state::{read, state};
use crate::{config, log_error, log_warn, windows};

/// 让已注册的热键与配置保持一致
pub fn apply(app: &AppHandle) -> Result<(), String> {
    let st = state(app);
    let hk = read(&st.cfg).settings.hotkeys.clone();
    let shortcuts = app.global_shortcut();
    if let Err(e) = shortcuts.unregister_all() {
        log_warn!("hotkey", "清理旧热键失败: {e}");
    }
    if !hk.enabled {
        return Ok(());
    }
    for text in [&hk.toggle_window, &hk.toggle_hide, &hk.toggle_click_through] {
        let shortcut: Shortcut = text
            .parse()
            .map_err(|_| format!("热键 {text} 的写法无法识别"))?;
        shortcuts
            .register(shortcut)
            .map_err(|e| format!("注册热键 {text} 失败，可能已被其他软件占用（{e}）"))?;
    }
    Ok(())
}

pub fn on_shortcut(app: &AppHandle, shortcut: &Shortcut, event: ShortcutEvent) {
    if event.state() != ShortcutState::Pressed {
        return;
    }
    let hk = read(&state(app).cfg).settings.hotkeys.clone();
    let matches = |text: &str| text.parse::<Shortcut>().is_ok_and(|s| s == *shortcut);
    let result = if matches(&hk.toggle_window) {
        windows::toggle_float(app).map(|_| ())
    } else if matches(&hk.toggle_hide) {
        config::cycle_hide_mode(app).map(|_| ())
    } else if matches(&hk.toggle_click_through) {
        config::toggle_click_through(app).map(|_| ())
    } else {
        Ok(())
    };
    if let Err(e) = result {
        log_error!("hotkey", "处理热键失败: {e}");
    }
}
