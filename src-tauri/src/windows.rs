//! 窗口管理：悬浮窗（卡片/迷你条）、主面板、Flex 全屏、气泡通知、庆祝动画。
//!
//! 悬浮窗的尺寸由前端量好内容后回报（`resize_float`），所以内容开关怎么变都能贴合。

use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, Size, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder,
};

use crate::platform::Area;
use crate::settings::Form;
use crate::state::{lock, read, state, App};
use crate::{
    config,
    i18n::{tr, tr_err, trf},
    log_error, log_info, log_warn, platform, tray,
};

pub const FLOAT: &str = "float";
pub const PANEL: &str = "panel";
pub const FLEX: &str = "flex";
pub const MENU: &str = "menu";
pub const TOAST: &str = "toast";
pub const CELEBRATE: &str = "celebrate";
pub const PET: &str = "pet";

/// 气泡通知内容
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToastMsg {
    pub title: String,
    pub body: String,
    /// info | update
    pub kind: String,
}

const MARGIN: f64 = 16.0;
/// 拖动停下多久之后算"放好了"
const SETTLE_DELAY: Duration = Duration::from_millis(400);

/// 桌宠窗口尺寸（逻辑像素）：贴着精灵图 224×278 的比例
const PET_WIDTH: f64 = 152.0;
const PET_HEIGHT: f64 = 188.0;

fn hwnd_of(w: &WebviewWindow) -> Option<isize> {
    w.hwnd().ok().map(|h| h.0 as isize)
}

/// 在后台线程里新建窗口。
///
/// 不能在主线程上直接建窗口（命令回调、托盘菜单回调都跑在主线程）：创建 WebView 的过程中
/// 会嵌套处理 Windows 消息，和 WebView 自己的消息回调互相等待，整个界面会卡死。
/// 放到别的线程去发起，由事件循环正常完成创建。
fn create_in_background<F>(app: &AppHandle, build: F)
where
    F: FnOnce(&AppHandle) -> Result<(), String> + Send + 'static,
{
    let handle = app.clone();
    std::thread::spawn(move || {
        if let Err(e) = build(&handle) {
            log_error!("window", "{e}");
        }
    });
}

// ─────────────── 悬浮窗 ───────────────

/// 创建悬浮窗和主面板（先都不显示，之后由 `setup_float` 决定何时显示悬浮窗）。
///
/// 窗口在这里创建而不是写在 tauri.conf.json 里：配置里的窗口会在 setup 之前就建好，
/// 页面一加载就发来的命令会取不到状态。在 setup 里创建就能保证"先有状态，后有窗口"。
pub fn create_main_windows(app: &AppHandle) -> Result<(), String> {
    WebviewWindowBuilder::new(app, FLOAT, WebviewUrl::App("index.html".into()))
        .title("牛马搭子")
        .inner_size(300.0, 180.0)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .decorations(false)
        .shadow(false)
        .transparent(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .visible(false)
        .focused(false)
        .build()
        .map_err(|e| tr_err("error.floatCreate", e))?;

    WebviewWindowBuilder::new(app, PANEL, WebviewUrl::App("index.html".into()))
        .title("牛马搭子 OxHorseHarness")
        .inner_size(1000.0, 700.0)
        .min_inner_size(860.0, 600.0)
        .center()
        .visible(false)
        .build()
        .map_err(|e| tr_err("error.panelCreate", e))?;

    Ok(())
}

/// 启动时调用：恢复位置、应用隐私属性、显示
pub fn setup_float(app: &AppHandle) -> Result<(), String> {
    let Some(w) = app.get_webview_window(FLOAT) else {
        return Err(tr("error.noFloat"));
    };
    // 悬浮窗从不抢焦点：点击、拖动都不会把键盘焦点从当前应用夺走
    w.set_focusable(false)
        .map_err(|e| tr_err("error.focusable", e))?;
    restore_float_position(app, &w)?;
    apply_window_props(app)?;
    w.show().map_err(|e| e.to_string())?;
    lock(&state(app).inner).float_visible = true;
    Ok(())
}

fn saved_position(st: &Arc<App>) -> Option<[i32; 2]> {
    let cfg = read(&st.cfg);
    match cfg.settings.display.form {
        Form::Card => cfg.settings.display.positions.card,
        Form::Mini => cfg.settings.display.positions.mini,
    }
}

/// 记忆的位置如果已经不在任何显示器上（比如拔掉了外接屏），就回到默认角落
fn valid_saved_position(st: &Arc<App>) -> Option<[i32; 2]> {
    saved_position(st).filter(|[x, y]| platform::monitor_of_point(*x, *y).is_some())
}

fn restore_float_position(app: &AppHandle, w: &WebviewWindow) -> Result<(), String> {
    match valid_saved_position(&state(app)) {
        Some([x, y]) => w
            .set_position(PhysicalPosition { x, y })
            .map_err(|e| e.to_string()),
        None => place_float_default(w),
    }
}

/// 默认停在主屏右上角
fn place_float_default(w: &WebviewWindow) -> Result<(), String> {
    let Some((_, work, scale)) = platform::primary_monitor() else {
        return Ok(());
    };
    let size = w.outer_size().map_err(|e| e.to_string())?;
    let margin = (MARGIN * scale).round() as i32;
    w.set_position(PhysicalPosition {
        x: work.x + work.w - size.width as i32 - margin,
        y: work.y + margin,
    })
    .map_err(|e| e.to_string())
}

fn remember_position(app: &AppHandle, form: Form, x: i32, y: i32) -> Result<(), String> {
    config::update(app, config::Mode::Quiet, move |s| match form {
        Form::Card => s.display.positions.card = Some([x, y]),
        Form::Mini => s.display.positions.mini = Some([x, y]),
    })
}

/// 前端量好内容尺寸后调用：让窗口贴合内容（单位是逻辑像素）
pub fn resize_float(app: &AppHandle, width: f64, height: f64) -> Result<(), String> {
    let Some(w) = app.get_webview_window(FLOAT) else {
        return Ok(());
    };
    let st = state(app);
    let scale = w.scale_factor().map_err(|e| e.to_string())?;
    let target = PhysicalSize {
        width: (width * scale).round() as u32,
        height: (height * scale).round() as u32,
    };
    let restore = { lock(&st.inner).pending_restore };
    let current = w.outer_size().unwrap_or(target);
    let unchanged =
        current.width.abs_diff(target.width) <= 1 && current.height.abs_diff(target.height) <= 1;
    if unchanged && !restore {
        return Ok(());
    }
    if !unchanged {
        w.set_size(Size::Physical(target))
            .map_err(|e| e.to_string())?;
    }
    {
        let mut inner = lock(&st.inner);
        inner.pending_restore = false;
    }
    if restore {
        return restore_float_position(app, &w);
    }
    // 还没有记忆位置（首次运行）：保持贴着右上角
    if saved_position(&st).is_none() {
        let _ = place_float_default(&w);
    }
    Ok(())
}

/// 卡片 ↔ 迷你条
pub fn set_form(app: &AppHandle, form: Form) -> Result<(), String> {
    let st = state(app);
    let current = read(&st.cfg).settings.display.form;
    if current == form {
        return Ok(());
    }
    // 先记住旧形态的位置，等新内容量好尺寸后再落到新形态自己的位置
    if let Some(w) = app.get_webview_window(FLOAT) {
        if let Ok(p) = w.outer_position() {
            remember_position(app, current, p.x, p.y)?;
        }
    }
    lock(&st.inner).pending_restore = true;
    config::update(app, config::Mode::Full, |s| s.display.form = form)
}

pub fn set_float_visible(app: &AppHandle, visible: bool) -> Result<(), String> {
    let st = state(app);
    if let Some(w) = app.get_webview_window(FLOAT) {
        if visible {
            w.show().map_err(|e| e.to_string())?;
        } else {
            w.hide().map_err(|e| e.to_string())?;
        }
    }
    if !visible {
        set_flex_visible(app, false)?;
    }
    lock(&st.inner).float_visible = visible;
    // 告诉悬浮窗页面：窗口的 hide() 不会改变页面的 visibilityState，
    // 不通知的话它不知道自己已经看不见了，还在逐帧画背景
    if let Some(w) = app.get_webview_window(FLOAT) {
        let _ = w.emit("float-visibility", visible);
    }
    tray::sync(app);
    Ok(())
}

/// 告诉主面板页面它现在是显示着还是收起来了：收起来时页面里的定时刷新可以停掉
fn emit_panel_visibility(app: &AppHandle, visible: bool) {
    if let Some(w) = app.get_webview_window(PANEL) {
        let _ = w.emit("panel-visibility", visible);
    }
}

/// "显示/隐藏所有窗口"
pub fn toggle_float(app: &AppHandle) -> Result<bool, String> {
    let next = !lock(&state(app).inner).float_visible;
    set_float_visible(app, next)?;
    Ok(next)
}

/// 用户开始亲手拖动悬浮窗（前端在调用系统拖动之前告知）
pub fn begin_float_drag(app: &AppHandle) {
    lock(&state(app).inner).user_dragging = true;
}

/// 窗口事件回调：只是记一下，真正的处理在 ticker 里防抖后做。
/// 只有用户拖动引起的位置变化才处理——程序自己移动窗口（恢复位置、切换形态）不算，
/// 否则窗口刚放到默认位置就会被"贴边吸附"吸到屏幕边上。
pub fn note_float_moved(app: &AppHandle, x: i32, y: i32) {
    let st = state(app);
    let mut inner = lock(&st.inner);
    if inner.user_dragging {
        inner.pending_move = Some((x, y, Instant::now()));
    }
}

/// ticker 每秒调用：悬浮窗拖完之后贴边吸附并记住位置
pub fn settle_float_if_idle(app: &AppHandle) -> Result<(), String> {
    let st = state(app);
    let ready = {
        let mut inner = lock(&st.inner);
        match inner.pending_move {
            Some((_, _, at)) if at.elapsed() >= SETTLE_DELAY => {
                inner.pending_move = None;
                inner.user_dragging = false;
                true
            }
            _ => false,
        }
    };
    if !ready {
        return Ok(());
    }
    let Some(w) = app.get_webview_window(FLOAT) else {
        return Ok(());
    };
    let pos = w.outer_position().map_err(|e| e.to_string())?;
    let size = w.outer_size().map_err(|e| e.to_string())?;
    let (form, snap, scale) = {
        let cfg = read(&st.cfg);
        let d = &cfg.settings.display;
        (d.form, d.snap_to_edge, w.scale_factor().unwrap_or(1.0))
    };

    let (mut x, mut y) = (pos.x, pos.y);
    if snap {
        if let Some((_, work, _)) = hwnd_of(&w).and_then(platform::monitor_of_window) {
            let thr = (24.0 * scale).round() as i32;
            if x - work.x <= thr {
                x = work.x;
            }
            if work.x + work.w - (x + size.width as i32) <= thr {
                x = work.x + work.w - size.width as i32;
            }
            if y - work.y <= thr {
                y = work.y;
            }
            if work.y + work.h - (y + size.height as i32) <= thr {
                y = work.y + work.h - size.height as i32;
            }
        }
    }
    if (x, y) != (pos.x, pos.y) {
        w.set_position(PhysicalPosition { x, y })
            .map_err(|e| e.to_string())?;
    }
    remember_position(app, form, x, y)
}

/// 把置顶、鼠标穿透、截图隐藏等属性同步到悬浮窗
pub fn apply_window_props(app: &AppHandle) -> Result<(), String> {
    let Some(w) = app.get_webview_window(FLOAT) else {
        return Ok(());
    };
    let st = state(app);
    let (click_through, exclude, topmost) = {
        let cfg = read(&st.cfg);
        let s = &cfg.settings;
        (
            s.privacy.click_through,
            s.privacy.exclude_screenshot,
            s.display.always_on_top,
        )
    };
    w.set_always_on_top(topmost).map_err(|e| e.to_string())?;
    w.set_ignore_cursor_events(click_through)
        .map_err(|e| e.to_string())?;
    if let Some(hwnd) = hwnd_of(&w) {
        platform::set_exclude_capture(hwnd, exclude);
    }
    Ok(())
}

// ─────────────── 主面板 ───────────────

fn ensure_panel_position(app: &AppHandle, w: &WebviewWindow) {
    let st = state(app);
    let first = {
        let mut inner = lock(&st.inner);
        std::mem::replace(&mut inner.panel_placed, true)
    };
    if !first {
        return;
    }
    let saved = read(&st.cfg).settings.display.positions.panel;
    if let Some([x, y]) = saved.filter(|[x, y]| platform::monitor_of_point(*x, *y).is_some()) {
        let _ = w.set_position(PhysicalPosition { x, y });
    }
}

pub fn open_panel(app: &AppHandle, page: Option<&str>) -> Result<(), String> {
    let Some(w) = app.get_webview_window(PANEL) else {
        return Err(tr("error.noPanel"));
    };
    ensure_panel_position(app, &w);
    if !w.is_visible().unwrap_or(false) {
        w.show().map_err(|e| e.to_string())?;
    }
    let _ = w.unminimize();
    w.set_focus().map_err(|e| e.to_string())?;
    if let Some(p) = page {
        w.emit("navigate", p).map_err(|e| e.to_string())?;
    }
    emit_panel_visibility(app, true);
    Ok(())
}

/// 托盘左键：面板在最前就收起，否则叫到前面
pub fn toggle_panel(app: &AppHandle) -> Result<(), String> {
    let Some(w) = app.get_webview_window(PANEL) else {
        return Err(tr("error.noPanel"));
    };
    let active = w.is_visible().unwrap_or(false) && w.is_focused().unwrap_or(false);
    if active {
        w.hide().map_err(|e| e.to_string())?;
        on_panel_hidden(app, &w);
        emit_panel_visibility(app, false);
        Ok(())
    } else {
        open_panel(app, None)
    }
}

/// 主面板关闭 = 收进托盘；顺手记下位置
pub fn on_panel_close_requested(app: &AppHandle, w: &WebviewWindow) {
    on_panel_hidden(app, w);
    let _ = w.hide();
    emit_panel_visibility(app, false);
}

fn on_panel_hidden(app: &AppHandle, w: &WebviewWindow) {
    if w.is_maximized().unwrap_or(false) || w.is_minimized().unwrap_or(false) {
        return;
    }
    if let Ok(p) = w.outer_position() {
        let (x, y) = (p.x, p.y);
        if let Err(e) = config::update(app, config::Mode::Quiet, move |s| {
            s.display.positions.panel = Some([x, y])
        }) {
            log_warn!("window", "记忆主面板位置失败: {e}");
        }
    }
}

// ─────────────── Flex 全屏 ───────────────

/// 悬浮窗所在的显示器；悬浮窗不存在时退回主屏
fn float_monitor(app: &AppHandle) -> Option<(Area, Area, f64)> {
    if let Some(w) = app.get_webview_window(FLOAT) {
        if let Some(m) = hwnd_of(&w).and_then(platform::monitor_of_window) {
            return Some(m);
        }
    }
    platform::primary_monitor()
}

fn borderless_cover(
    app: &AppHandle,
    label: &str,
    monitor: (Area, Area, f64),
) -> Result<WebviewWindow, String> {
    let (full, _, scale) = monitor;
    WebviewWindowBuilder::new(app, label, WebviewUrl::App("index.html".into()))
        .title("牛马搭子")
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .focused(false)
        .position(full.x as f64 / scale, full.y as f64 / scale)
        .inner_size(full.w as f64 / scale, full.h as f64 / scale)
        .visible(true)
        .build()
        .map_err(|e| {
            trf(
                "error.windowCreate",
                &[("label", label), ("error", &e.to_string())],
            )
        })
}

pub fn is_flex_open(app: &AppHandle) -> bool {
    app.get_webview_window(FLEX).is_some()
}

pub fn set_flex_visible(app: &AppHandle, visible: bool) -> Result<(), String> {
    if !visible {
        if let Some(w) = app.get_webview_window(FLEX) {
            w.close().map_err(|e| e.to_string())?;
        }
        tray::sync(app);
        return Ok(());
    }
    if let Some(w) = app.get_webview_window(FLEX) {
        w.show().map_err(|e| e.to_string())?;
        let _ = w.set_focus();
        return Ok(());
    }
    let Some(monitor) = float_monitor(app) else {
        return Err(tr("error.noMonitor"));
    };
    create_in_background(app, move |app| {
        borderless_cover(app, FLEX, monitor)?;
        if let Some(w) = app.get_webview_window(FLEX) {
            let _ = w.set_focus();
        }
        tray::sync(app);
        Ok(())
    });
    Ok(())
}

pub fn toggle_flex(app: &AppHandle) -> Result<bool, String> {
    let next = !is_flex_open(app);
    set_flex_visible(app, next)?;
    Ok(next)
}

// ─────────────── 桌宠 ───────────────

/// 创建桌宠窗口：透明、无边框、置顶、不进任务栏、不抢焦点。
///
/// 桌宠是独立窗口而不是悬浮窗的一部分——它要能被单独拖到桌面任意角落，
/// 还要能在被隐藏时彻底停掉渲染，不给悬浮窗添负担。
fn create_pet_window(app: &AppHandle) -> Result<WebviewWindow, String> {
    let win = WebviewWindowBuilder::new(app, PET, WebviewUrl::App("index.html".into()))
        .title("牛马搭子")
        .inner_size(PET_WIDTH, PET_HEIGHT)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .decorations(false)
        .shadow(false)
        .transparent(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .visible(false)
        .focused(false)
        .build()
        .map_err(|e| tr_err("error.petCreate", e))?;
    // 桌宠从不抢焦点：点它不会把键盘焦点从当前应用夺走
    let _ = win.set_focusable(false);
    Ok(win)
}

/// 桌宠窗口该待在哪：优先用记住的位置，否则停在主屏右下角
fn place_pet(app: &AppHandle, w: &WebviewWindow) -> Result<(), String> {
    let st = state(app);
    let saved = read(&st.cfg).settings.display.positions.pet;
    match saved.filter(|[x, y]| platform::monitor_of_point(*x, *y).is_some()) {
        Some([x, y]) => w
            .set_position(PhysicalPosition { x, y })
            .map_err(|e| e.to_string()),
        None => place_pet_default(w),
    }
}

/// 默认停在主屏右下角（工作区内，避开任务栏）
fn place_pet_default(w: &WebviewWindow) -> Result<(), String> {
    let Some((_, work, scale)) = platform::primary_monitor() else {
        return Ok(());
    };
    let size = w.outer_size().map_err(|e| e.to_string())?;
    let margin = (MARGIN * scale).round() as i32;
    let x = work.x + work.w - size.width as i32 - margin;
    let y = work.y + work.h - size.height as i32 - margin;
    log_info!("pet", "桌宠默认位置 ({x},{y})，缩放 {scale}");
    w.set_position(PhysicalPosition { x, y })
        .map_err(|e| e.to_string())
}

pub fn reset_pet_position(app: &AppHandle) -> Result<(), String> {
    if let Some(window) = app.get_webview_window(PET) {
        place_pet_default(&window)?;
    }
    let st = state(app);
    let mut inner = lock(&st.inner);
    inner.pet_dragging = false;
    inner.pet_pending_move = None;
    drop(inner);
    config::update(app, config::Mode::Quiet, |s| s.display.positions.pet = None)
}

/// 记一笔桌宠窗口的位置、尺寸与可见性：排查"窗口建了却看不见"
fn log_pet_window(w: &WebviewWindow, tag: &str) {
    let pos = w.outer_position().map(|p| (p.x, p.y)).unwrap_or((-1, -1));
    let size = w
        .outer_size()
        .map(|s| (s.width, s.height))
        .unwrap_or((0, 0));
    let visible = w.is_visible().unwrap_or(false);
    log_info!(
        "pet",
        "{tag} 位置=({},{}) 尺寸={}x{} 可见={visible}",
        pos.0,
        pos.1,
        size.0,
        size.1
    );
}

/// 启动时调用：按配置决定要不要放出桌宠
pub fn setup_pet(app: &AppHandle) -> Result<(), String> {
    if !read(&state(app).cfg).settings.display.pet_enabled {
        return Ok(());
    }
    let win = create_pet_window(app)?;
    place_pet(app, &win)?;
    win.show().map_err(|e| e.to_string())?;
    log_pet_window(&win, "桌宠窗口已创建");
    Ok(())
}

/// 显示 / 隐藏桌宠。
///
/// 关掉时直接关窗而不是隐藏：窗口销毁后渲染循环随之停止，
/// 不占着 CPU 空转；重新打开时再新建一个。
pub fn set_pet_visible(app: &AppHandle, visible: bool) -> Result<(), String> {
    if !visible {
        if let Some(w) = app.get_webview_window(PET) {
            w.close().map_err(|e| e.to_string())?;
            log_info!("pet", "桌宠已收起");
        }
        return Ok(());
    }
    if let Some(w) = app.get_webview_window(PET) {
        w.show().map_err(|e| e.to_string())?;
        log_info!("pet", "桌宠已显示");
        return Ok(());
    }
    // 新建窗口不能在主线程上做（命令回调、托盘菜单回调都跑在主线程）
    create_in_background(app, |app| {
        let win = create_pet_window(app)?;
        place_pet(app, &win)?;
        win.show().map_err(|e| e.to_string())?;
        log_pet_window(&win, "桌宠窗口已创建");
        Ok(())
    });
    Ok(())
}

/// 用户开始亲手拖动桌宠
pub fn begin_pet_drag(app: &AppHandle) -> Result<bool, String> {
    let Some(win) = app.get_webview_window(PET) else {
        return Ok(false);
    };
    if !platform::primary_mouse_down() {
        return Ok(false);
    }
    let st = state(app);
    lock(&st.inner).pet_dragging = true;
    if let Err(error) = win.start_dragging() {
        lock(&st.inner).pet_dragging = false;
        return Err(error.to_string());
    }
    log_info!("pet", "开始拖动桌宠");
    Ok(true)
}

/// 桌宠被拖动了：记一下位置
pub fn note_pet_moved(app: &AppHandle, x: i32, y: i32) {
    let st = state(app);
    let mut inner = lock(&st.inner);
    if inner.pet_dragging {
        inner.pet_pending_move = Some((x, y, Instant::now()));
    }
}

/// ticker 每秒调用：桌宠拖完之后记住位置
pub fn settle_pet_if_idle(app: &AppHandle) -> Result<(), String> {
    let st = state(app);
    let pos = {
        let mut inner = lock(&st.inner);
        if inner.pet_dragging && platform::primary_mouse_down() {
            return Ok(());
        }
        match inner.pet_pending_move {
            Some((x, y, at)) if at.elapsed() >= SETTLE_DELAY => {
                inner.pet_pending_move = None;
                inner.pet_dragging = false;
                Some((x, y))
            }
            None => {
                inner.pet_dragging = false;
                None
            }
            Some(_) => None,
        }
    };
    let Some((x, y)) = pos else {
        return Ok(());
    };
    config::update(app, config::Mode::Quiet, move |s| {
        s.display.positions.pet = Some([x, y])
    })
}

// ─────────────── 悬浮窗右键菜单 ───────────────
//
// 菜单比悬浮窗大得多，画在悬浮窗窗口里会被裁掉，所以做成独立的小窗口：
// 出现在鼠标位置，失去焦点就关闭。

/// 把窗口收进它所在显示器的工作区
fn keep_on_screen(w: &WebviewWindow) {
    let (Ok(pos), Ok(size), Some(hwnd)) = (w.outer_position(), w.outer_size(), hwnd_of(w)) else {
        return;
    };
    let Some((_, work, _)) = platform::monitor_of_window(hwnd) else {
        return;
    };
    let mut x = pos.x;
    let mut y = pos.y;
    if x + size.width as i32 > work.x + work.w {
        x = work.x + work.w - size.width as i32;
    }
    if y + size.height as i32 > work.y + work.h {
        y = work.y + work.h - size.height as i32;
    }
    x = x.max(work.x);
    y = y.max(work.y);
    if (x, y) != (pos.x, pos.y) {
        let _ = w.set_position(PhysicalPosition { x, y });
    }
}

/// 在鼠标位置弹出悬浮窗的右键菜单。(x, y) 是页面上报的逻辑屏幕坐标
pub fn open_menu(app: &AppHandle, x: f64, y: f64) -> Result<(), String> {
    // 已经开着就先关，避免叠出两个（事件循环按顺序处理，一定是先关后开）
    close_menu(app)?;
    create_in_background(app, move |app| create_menu_window(app, x, y));
    Ok(())
}

fn create_menu_window(app: &AppHandle, x: f64, y: f64) -> Result<(), String> {
    if app.get_webview_window(MENU).is_some() {
        return Ok(());
    }
    // 先按最大尺寸创建，菜单量好自己的内容后再收缩
    let win = WebviewWindowBuilder::new(app, MENU, WebviewUrl::App("index.html".into()))
        .title("牛马搭子")
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .position(x, y)
        .inner_size(14.0, 24.0)
        .focused(true)
        .visible(true)
        .build()
        .map_err(|e| tr_err("error.menuCreate", e))?;
    keep_on_screen(&win);
    Ok(())
}

pub fn close_menu(app: &AppHandle) -> Result<(), String> {
    if let Some(w) = app.get_webview_window(MENU) {
        w.close().map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// 菜单窗口量好内容后收缩（逻辑像素）
pub fn resize_menu(app: &AppHandle, width: f64, height: f64) -> Result<(), String> {
    let Some(w) = app.get_webview_window(MENU) else {
        return Ok(());
    };
    let scale = w.scale_factor().map_err(|e| e.to_string())?;
    let target = PhysicalSize {
        width: (width * scale).round() as u32,
        height: (height * scale).round() as u32,
    };
    w.set_size(Size::Physical(target))
        .map_err(|e| e.to_string())?;
    keep_on_screen(&w);
    Ok(())
}

// ─────────────── 气泡通知 ───────────────

pub fn toast(app: &AppHandle, title: impl Into<String>, body: impl Into<String>) {
    push_toast(app, "info", title.into(), body.into());
}

pub fn toast_update(app: &AppHandle, version: &str) {
    push_toast(
        app,
        "update",
        trf("update.found.title", &[("version", version)]),
        tr("update.found.body"),
    );
}

fn push_toast(app: &AppHandle, kind: &str, title: String, body: String) {
    let st = state(app);
    {
        let mut inner = lock(&st.inner);
        // 连续两条完全一样的提醒只留一条
        if inner
            .toasts
            .back()
            .is_some_and(|t| t.title == title && t.body == body)
        {
            return;
        }
        inner.toasts.push_back(ToastMsg {
            title,
            body,
            kind: kind.to_string(),
        });
        while inner.toasts.len() > 4 {
            inner.toasts.pop_front();
        }
    }
    if app.get_webview_window(TOAST).is_some() {
        flush_toasts(app, false);
        return;
    }
    // 建不出来就清空队列，免得提醒一直积压
    create_in_background(app, |app| {
        create_toast_window(app).inspect_err(|_| lock(&state(app).inner).toasts.clear())
    });
}

/// 停在主屏右下角、任务栏上方
fn create_toast_window(app: &AppHandle) -> Result<(), String> {
    if app.get_webview_window(TOAST).is_some() {
        return Ok(());
    }
    let Some((_, work, scale)) = platform::primary_monitor() else {
        return Err(tr("error.noMonitor"));
    };
    let (w, h) = (340.0, 92.0);
    let win = WebviewWindowBuilder::new(app, TOAST, WebviewUrl::App("index.html".into()))
        .title("牛马搭子")
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .focused(false)
        .position(
            (work.x + work.w) as f64 / scale - w - MARGIN,
            (work.y + work.h) as f64 / scale - h - MARGIN,
        )
        .inner_size(w, h)
        .visible(true)
        .build()
        .map_err(|e| tr_err("error.toastCreate", e))?;
    let _ = win.set_focusable(false);
    Ok(())
}

/// 气泡窗口首次就绪或播完一条后调用。
pub fn toast_ready(app: &AppHandle) -> bool {
    flush_toasts(app, true)
}

/// 仅在窗口可接收时推送，返回这次是否发出了气泡。
fn flush_toasts(app: &AppHandle, requested: bool) -> bool {
    let Some(w) = app.get_webview_window(TOAST) else {
        return false;
    };
    let st = state(app);
    let next = {
        let mut inner = lock(&st.inner);
        if !requested && !inner.toast_ready {
            return false;
        }
        // 当前气泡播完前暂停推送，下载期间的提醒也留在队列中。
        let msg = inner.toasts.pop_front();
        inner.toast_ready = msg.is_none();
        msg
    };
    match next {
        Some(msg) => {
            if let Err(e) = w.emit("toast", &msg) {
                log_warn!("toast", "推送气泡失败: {e}");
                lock(&st.inner).toast_ready = true;
                return false;
            }
            true
        }
        None => false,
    }
}

pub fn close_toast(app: &AppHandle) {
    let st = state(app);
    {
        let mut inner = lock(&st.inner);
        // 若前端请求关闭前已推送了新气泡，继续显示它。
        if !inner.toast_ready {
            return;
        }
        inner.toast_ready = false;
    }
    if let Some(w) = app.get_webview_window(TOAST) {
        let _ = w.close();
    }
}

// ─────────────── 庆祝动画 ───────────────

pub fn celebrate(app: &AppHandle, kind: &str) {
    let st = state(app);
    {
        let mut inner = lock(&st.inner);
        if inner.celebration.as_deref() == Some(kind) {
            return;
        }
        inner.celebration = Some(kind.to_string());
    }
    if app.get_webview_window(CELEBRATE).is_some() {
        flush_celebrate(app);
        return;
    }
    create_in_background(app, |app| {
        create_celebrate_window(app).inspect_err(|_| lock(&state(app).inner).celebration = None)
    });
}

fn create_celebrate_window(app: &AppHandle) -> Result<(), String> {
    if app.get_webview_window(CELEBRATE).is_some() {
        return Ok(());
    }
    let Some(monitor) = float_monitor(app) else {
        return Err(tr("error.noScreen"));
    };
    let win = borderless_cover(app, CELEBRATE, monitor)?;
    // 全屏动画不挡操作：点击穿透、不抢焦点
    let _ = win.set_ignore_cursor_events(true);
    let _ = win.set_focusable(false);
    // WebView 若在窗口登记前已发出就绪信号，登记完成后补推一次。
    flush_celebrate(app);
    // 兜底：动画万一没结束时 15 秒后自动关闭
    let handle = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(15));
        close_celebrate(&handle);
    });
    Ok(())
}

pub fn celebrate_ready(app: &AppHandle) {
    lock(&state(app).inner).celebrate_ready = true;
    flush_celebrate(app);
}

fn flush_celebrate(app: &AppHandle) {
    let Some(w) = app.get_webview_window(CELEBRATE) else {
        return;
    };
    let st = state(app);
    let pending = {
        let mut inner = lock(&st.inner);
        if !inner.celebrate_ready {
            return;
        }
        inner.celebration.take()
    };
    if let Some(kind) = pending {
        match w.emit("celebrate", &kind) {
            Ok(()) => log_info!("celebrate", "播放金币雨 ({kind})"),
            Err(e) => log_warn!("celebrate", "推送庆祝事件失败: {e}"),
        }
    }
}

pub fn close_celebrate(app: &AppHandle) {
    {
        let st = state(app);
        let mut inner = lock(&st.inner);
        inner.celebrate_ready = false;
        inner.celebration = None;
    }
    if let Some(w) = app.get_webview_window(CELEBRATE) {
        let _ = w.close();
    }
}
