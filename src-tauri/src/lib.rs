//! 牛马搭子 OxHorseHarness —— 实时工资挂件。
//!
//! 模块职责：
//! - `engine`   计薪引擎：所有数字都是 (配置, 当前时刻) 的纯函数
//! - `ticker`   心跳线程：每秒重算，并驱动提醒、落库、采样、界面推送
//! - `state`    运行时共享状态
//! - `config`   配置的写入与应用
//! - `windows`  悬浮窗 / 主面板 / Flex 全屏 / 气泡 / 庆祝动画
//! - `monitor`  摸鱼统计（前台应用采样）
//! - `health`   健康提醒的计时（久坐、护眼、喝水）
//! - 其余为平台能力与基础设施

mod autostart;
mod backup;
mod commands;
mod config;
mod cursor;
mod db;
mod engine;
mod health;
mod hotkeys;
mod i18n;
mod logging;
mod monitor;
mod net;
mod platform;
mod resources;
mod settings;
mod state;
mod ticker;
mod timeutil;
mod tray;
mod update;
mod windows;

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicI64;
use std::sync::{Arc, Mutex, RwLock};

use tauri::{AppHandle, Manager};

use crate::db::Db;
use crate::i18n::tr;
use crate::settings::Settings;
use crate::state::{App, Cfg, Inner, Paths};

/// exe 旁边存在这个文件就进入便携模式：数据跟着 exe 走
const PORTABLE_MARKER: &str = "portable.txt";

pub fn run() {
    handle_update_restart();

    let app = tauri::Builder::default()
        // 必须是第一个插件：重复启动时把已经运行的实例叫到前台
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            let _ = windows::set_float_visible(app, true);
            let _ = windows::open_panel(app, None);
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(hotkeys::on_shortcut)
                .build(),
        )
        .invoke_handler(tauri::generate_handler![
            commands::get_settings,
            commands::save_settings,
            commands::reset_settings,
            commands::get_snapshot,
            commands::salary_summary,
            commands::set_form,
            commands::resize_float,
            commands::begin_float_drag,
            commands::begin_pet_drag,
            commands::open_pet_menu,
            commands::debug_toast,
            commands::debug_celebrate,
            commands::debug_log,
            commands::toggle_float_visible,
            commands::set_flex_visible,
            commands::open_panel,
            commands::hide_panel,
            commands::window_visible,
            commands::open_float_menu,
            commands::close_float_menu,
            commands::resize_menu,
            commands::set_hide_mode,
            commands::toggle_click_through,
            commands::set_manual_mode,
            commands::quit_app,
            commands::toast_ready,
            commands::next_toast,
            commands::close_toast,
            commands::celebrate_ready,
            commands::celebrate_done,
            commands::get_daily,
            commands::fetch_holidays,
            commands::get_app_usage,
            commands::get_app_usage_range,
            commands::paid_fish,
            commands::take_yesterday_brief,
            commands::take_period_briefs,
            commands::write_text_file,
            commands::write_binary_file,
            commands::open_external,
            commands::pick_background,
            commands::clear_background,
            commands::export_backup,
            commands::import_backup,
            commands::app_info,
            commands::ui_language,
            commands::check_update_now,
            commands::install_update_now,
            commands::sync_time_now,
            commands::read_log_tail,
            commands::open_log_dir,
        ])
        .setup(|app| setup(app.handle().clone()).map_err(|e| e.into()))
        .on_menu_event(|app, event| tray::on_menu(app, event.id().as_ref()))
        .on_window_event(on_window_event)
        .build(tauri::generate_context!())
        .expect("Tauri 应用初始化失败");

    // setup 钩子和 Ready 事件都在 run() 里才会执行，所以托盘必须等到 Ready 再创建
    app.run(|handle, event| match event {
        tauri::RunEvent::Ready => {
            if let Err(e) = tray::create(handle) {
                log_error!("tray", "创建托盘失败: {e}");
            }
        }
        // 最后一个窗口被关掉也别整个退出：托盘还常驻着，窗口随时能从
        // 托盘菜单或右键再唤回来（比如右键收起桌宠就是把窗口销毁掉的）。
        // `app.exit(0)` 带的是 Some(0)，不受影响，托盘"退出"照常生效。
        tauri::RunEvent::ExitRequested { code, api, .. } => {
            if code.is_none() {
                api.prevent_exit();
            }
        }
        tauri::RunEvent::Exit => ticker::flush_on_exit(handle),
        _ => {}
    });
}

/// 便携版自更新：新进程先等旧进程退出，再初始化。
///
/// 单实例插件在启动时就会抢互斥量，如果新进程不等，旧的实例会把"接替者"当成重复启动并退出。
fn handle_update_restart() {
    let args: Vec<String> = std::env::args().collect();
    let value = |flag: &str| {
        args.iter()
            .position(|arg| arg == flag)
            .and_then(|index| args.get(index + 1))
            .cloned()
    };

    if let Some(pid) = value("--wait-pid").and_then(|s| s.parse::<u32>().ok()) {
        wait_process_exit(pid, std::time::Duration::from_secs(30));
    }
    if let Some(old_exe) = value("--cleanup-old-exe") {
        let _ = std::fs::remove_file(old_exe);
    }
}

#[cfg(windows)]
fn wait_process_exit(pid: u32, timeout: std::time::Duration) {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::Storage::FileSystem::SYNCHRONIZE;
    use windows_sys::Win32::System::Threading::{OpenProcess, WaitForSingleObject};

    unsafe {
        let handle = OpenProcess(SYNCHRONIZE, 0, pid);
        if handle.is_null() {
            return;
        }
        let millis = timeout.as_millis().min(i32::MAX as u128) as u32;
        let _ = WaitForSingleObject(handle, millis);
        let _ = CloseHandle(handle);
    }
}

/// 数据放哪里：
/// - 便携模式（exe 旁有 `portable.txt`）：`<exe 所在目录>/data/`
/// - 普通模式：配置在漫游目录、数据库在本地目录
fn resolve_paths(app: &AppHandle) -> Result<(Paths, bool, PathBuf), String> {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            if dir.join(PORTABLE_MARKER).exists() {
                let data = dir.join("data");
                let paths = Paths {
                    settings: data.join("settings.json"),
                    bg_dir: data.join("bg"),
                    db: data.join("oxhorse.db"),
                };
                return Ok((paths, true, data.join("logs")));
            }
        }
    }
    let base = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let local = app.path().app_local_data_dir().map_err(|e| e.to_string())?;
    let logs = app.path().app_log_dir().map_err(|e| e.to_string())?;
    let paths = Paths {
        settings: base.join("settings.json"),
        bg_dir: base.join("bg"),
        db: local.join("oxhorse.db"),
    };
    Ok((paths, false, logs))
}

fn ensure_dir(dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("创建目录 {} 失败: {e}", dir.display()))
}

fn setup(app: AppHandle) -> Result<(), String> {
    let (paths, portable, log_dir) = resolve_paths(&app)?;
    ensure_dir(&log_dir)?;
    ensure_dir(&paths.bg_dir)?;
    if let Some(dir) = paths.settings.parent() {
        ensure_dir(dir)?;
    }
    if let Some(dir) = paths.db.parent() {
        ensure_dir(dir)?;
    }

    logging::init(&log_dir);

    let first_run = !paths.settings.exists();
    // 先按系统显示语言定一次：第一次运行时的默认配置（比如默认的等价换算物品）跟着它走
    i18n::set_lang(i18n::system_lang());
    let settings = Settings::load(&paths.settings).normalized();
    i18n::set_lang(i18n::resolve(&settings.system.language));
    let db = Db::open(&paths.db)?;

    let st = Arc::new(App {
        cfg: RwLock::new(Arc::new(Cfg::new(settings.clone()))),
        db,
        paths,
        time_offset_ms: AtomicI64::new(0),
        inner: Mutex::new(Inner::default()),
        tray: Mutex::new(None),
        portable,
    });
    app.manage(st.clone());
    log_info!(
        "app",
        "启动 v{}{}",
        env!("CARGO_PKG_VERSION"),
        if portable { "（便携模式）" } else { "" }
    );

    // 窗口必须等状态就绪之后再创建。如果写进 tauri.conf.json，窗口会在 setup 之前就出现，
    // 页面一加载就发来的命令会取不到状态而崩溃（正式版页面加载极快，一定会撞上）。
    windows::create_main_windows(&app)?;

    // 自定义背景目录放开给资源协议读取
    if let Err(e) = app
        .asset_protocol_scope()
        .allow_directory(&st.paths.bg_dir, true)
    {
        log_warn!("app", "放开背景目录失败: {e}");
    }

    ticker::refresh_history(&st)?;
    ticker::load_today_usage(&st)?;

    if let Err(e) = hotkeys::apply(&app) {
        windows::toast(&app, tr("setup.hotkeysFailed"), e);
    }
    if let Err(e) = autostart::apply(settings.system.autostart) {
        log_error!("app", "{e}");
    }

    windows::setup_float(&app)?;
    // 桌宠：配置里开了才放出来，关着时连窗口都不建
    if let Err(e) = windows::setup_pet(&app) {
        log_warn!("app", "创建桌宠窗口失败: {e}");
    }
    // 光标跟踪：桌宠的眼睛要跟着鼠标转，所以一直开着（桌宠不在时线程自己歇着）
    if let Err(e) = cursor::spawn(app.clone()) {
        log_warn!("app", "启动光标跟踪失败: {e}");
    }
    // 第一次使用：直接打开设置，先把工资填了
    if first_run {
        windows::open_panel(&app, Some("settings"))?;
    }
    ticker::spawn(app)?;
    Ok(())
}

fn on_window_event(window: &tauri::Window, event: &tauri::WindowEvent) {
    use tauri::WindowEvent;
    // 配置里的窗口在 setup 之前就已创建，早期的事件到达时状态还没就绪——直接忽略
    if window.app_handle().try_state::<Arc<App>>().is_none() {
        return;
    }
    let label = window.label();
    match event {
        WindowEvent::CloseRequested { api, .. } => match label {
            // 悬浮窗和主面板"关闭"都只是收起来，应用继续驻留托盘
            windows::FLOAT => {
                api.prevent_close();
                let _ = windows::set_float_visible(window.app_handle(), false);
            }
            windows::PANEL => {
                api.prevent_close();
                if let Some(w) = window.app_handle().get_webview_window(windows::PANEL) {
                    windows::on_panel_close_requested(window.app_handle(), &w);
                }
            }
            _ => {}
        },
        WindowEvent::Moved(pos) if label == windows::FLOAT => {
            windows::note_float_moved(window.app_handle(), pos.x, pos.y);
        }
        WindowEvent::Moved(pos) if label == windows::PET => {
            windows::note_pet_moved(window.app_handle(), pos.x, pos.y);
        }
        // 右键菜单失去焦点就收起，和系统菜单的行为一致
        WindowEvent::Focused(false) if label == windows::MENU => {
            if let Err(e) = windows::close_menu(window.app_handle()) {
                log_warn!("menu", "关闭菜单失败: {e}");
            }
        }
        _ => {}
    }
}
