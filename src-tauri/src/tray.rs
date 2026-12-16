//! 托盘：左键呼出主面板，右键菜单提供常用开关。

use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent, TrayIconId};
use tauri::{AppHandle, LogicalPosition, Manager, Wry};

use crate::i18n::tr_err;
use crate::settings::{Form, HideMode, ManualMode};
use crate::state::{lock, read, state};
use crate::{config, i18n::tr, log_error, windows};

/// 托盘菜单里需要动态改状态的项
#[derive(Clone)]
pub struct Tray {
    float_visible: CheckMenuItem<Wry>,
    card: CheckMenuItem<Wry>,
    mini: CheckMenuItem<Wry>,
    flex: CheckMenuItem<Wry>,
    hide_none: CheckMenuItem<Wry>,
    hide_mask: CheckMenuItem<Wry>,
    hide_emoji: CheckMenuItem<Wry>,
    hide_blur: CheckMenuItem<Wry>,
    click_through: CheckMenuItem<Wry>,
    topmost: CheckMenuItem<Wry>,
    monitor: CheckMenuItem<Wry>,
    pet: CheckMenuItem<Wry>,
    manual_auto: CheckMenuItem<Wry>,
    manual_work: CheckMenuItem<Wry>,
    manual_fish: CheckMenuItem<Wry>,
}

fn check(app: &AppHandle, id: &str, text: &str, on: bool) -> Result<CheckMenuItem<Wry>, String> {
    CheckMenuItem::with_id(app, id, text, true, on, None::<&str>).map_err(|e| e.to_string())
}

pub fn create(app: &AppHandle) -> Result<(), String> {
    let float_visible = check(app, "float_visible", &tr("tray.showFloat"), true)?;
    let card = check(app, "form_card", &tr("tray.floatCard"), true)?;
    let mini = check(app, "form_mini", &tr("tray.floatMini"), false)?;
    let flex = check(app, "form_flex", &tr("tray.flex"), false)?;
    let hide_none = check(app, "hide_none", &tr("tray.hideNone"), true)?;
    let hide_mask = check(app, "hide_mask", "****", false)?;
    let hide_emoji = check(app, "hide_emoji", &tr("tray.hideEmoji"), false)?;
    let hide_blur = check(app, "hide_blur", &tr("tray.hideBlur"), false)?;
    let click_through = check(app, "click_through", &tr("tray.clickThrough"), false)?;
    let topmost = check(app, "topmost", &tr("tray.alwaysOnTop"), true)?;
    let monitor = check(app, "monitor", &tr("tray.monitor"), false)?;
    let pet = check(app, "pet", &tr("tray.pet"), false)?;
    let manual_auto = check(app, "manual_auto", &tr("tray.manualAuto"), true)?;
    let manual_work = check(app, "manual_work", &tr("tray.manualWork"), false)?;
    let manual_fish = check(app, "manual_fish", &tr("tray.manualFish"), false)?;

    let panel = MenuItem::with_id(app, "panel", tr("tray.panel"), true, None::<&str>)
        .map_err(|e| e.to_string())?;
    let settings = MenuItem::with_id(app, "settings", tr("tray.settings"), true, None::<&str>)
        .map_err(|e| e.to_string())?;
    let quit = MenuItem::with_id(app, "quit", tr("tray.quit"), true, None::<&str>)
        .map_err(|e| e.to_string())?;

    let form_menu =
        Submenu::with_id(app, "form", tr("tray.form"), true).map_err(|e| e.to_string())?;
    for item in [&card, &mini, &flex] {
        form_menu.append(item).map_err(|e| e.to_string())?;
    }
    let hide_menu =
        Submenu::with_id(app, "hide", tr("tray.privacy"), true).map_err(|e| e.to_string())?;
    for item in [&hide_none, &hide_mask, &hide_emoji, &hide_blur] {
        hide_menu.append(item).map_err(|e| e.to_string())?;
    }
    let manual_menu =
        Submenu::with_id(app, "manual", tr("tray.manual"), true).map_err(|e| e.to_string())?;
    for item in [&manual_auto, &manual_work, &manual_fish] {
        manual_menu.append(item).map_err(|e| e.to_string())?;
    }

    let sep1 = PredefinedMenuItem::separator(app).map_err(|e| e.to_string())?;
    let sep2 = PredefinedMenuItem::separator(app).map_err(|e| e.to_string())?;
    let sep3 = PredefinedMenuItem::separator(app).map_err(|e| e.to_string())?;
    let menu = Menu::with_items(
        app,
        &[
            &panel,
            &sep1,
            &float_visible,
            &form_menu,
            &hide_menu,
            &click_through,
            &topmost,
            &monitor,
            &pet,
            &manual_menu,
            &sep2,
            &settings,
            &sep3,
            &quit,
        ],
    )
    .map_err(|e| e.to_string())?;

    let icon = app
        .default_window_icon()
        .cloned()
        .ok_or_else(|| tr("error.noIcon"))?;
    let tray = TrayIconBuilder::with_id("main")
        .icon(icon)
        .tooltip("牛马搭子 OxHorseHarness")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                if let Err(e) = windows::toggle_panel(tray.app_handle()) {
                    log_error!("tray", "切换主面板失败: {e}");
                }
            }
        })
        .build(app)
        .map_err(|e| tr_err("error.trayCreate", e))?;
    // Windows 上需要显式设一次可见，否则开机自启时偶尔不显示
    let _ = tray.set_visible(true);

    *lock(&state(app).tray) = Some(Tray {
        float_visible,
        card,
        mini,
        flex,
        hide_none,
        hide_mask,
        hide_emoji,
        hide_blur,
        click_through,
        topmost,
        monitor,
        pet,
        manual_auto,
        manual_work,
        manual_fish,
    });
    sync(app);
    Ok(())
}

/// 换了界面语言：菜单上的文字是创建时定下的，把托盘整个重建一遍
pub fn rebuild(app: &AppHandle) -> Result<(), String> {
    *lock(&state(app).tray) = None;
    let _ = app.remove_tray_by_id(&TrayIconId::new("main"));
    create(app)
}

/// 让菜单的勾选状态与当前配置保持一致
pub fn sync(app: &AppHandle) {
    let st = state(app);
    let Some(t) = lock(&st.tray).clone() else {
        return;
    };
    let (settings, float_visible, flex_open) = {
        let cfg = read(&st.cfg);
        let float_visible = lock(&st.inner).float_visible;
        let flex_open = app.get_webview_window(windows::FLEX).is_some();
        (cfg.settings.clone(), float_visible, flex_open)
    };
    let set = |item: &CheckMenuItem<Wry>, on: bool| {
        let _ = item.set_checked(on);
    };

    set(&t.float_visible, float_visible);
    set(&t.card, settings.display.form == Form::Card);
    set(&t.mini, settings.display.form == Form::Mini);
    set(&t.flex, flex_open);
    set(&t.hide_none, settings.privacy.hide_mode == HideMode::None);
    set(&t.hide_mask, settings.privacy.hide_mode == HideMode::Mask);
    set(&t.hide_emoji, settings.privacy.hide_mode == HideMode::Emoji);
    set(&t.hide_blur, settings.privacy.hide_mode == HideMode::Blur);
    set(&t.click_through, settings.privacy.click_through);
    set(&t.topmost, settings.display.always_on_top);
    set(&t.monitor, settings.monitor.enabled);
    set(&t.pet, settings.display.pet_enabled);
    set(&t.manual_auto, settings.monitor.manual == ManualMode::Auto);
    set(&t.manual_work, settings.monitor.manual == ManualMode::Work);
    set(&t.manual_fish, settings.monitor.manual == ManualMode::Fish);
    for item in [&t.manual_auto, &t.manual_work, &t.manual_fish] {
        let _ = item.set_enabled(settings.monitor.enabled);
    }
}

pub fn open_pet_menu(app: &AppHandle, x: f64, y: f64) -> Result<(), String> {
    let Some(window) = app.get_webview_window(windows::PET) else {
        return Ok(());
    };
    let enabled = read(&state(app).cfg).settings.display.pet_enabled;
    let visibility = check(app, "pet", &tr("tray.showPet"), enabled)?;
    let reset = MenuItem::with_id(
        app,
        "pet_reset_position",
        tr("tray.petReset"),
        true,
        None::<&str>,
    )
    .map_err(|e| e.to_string())?;
    let settings = MenuItem::with_id(
        app,
        "pet_settings",
        tr("tray.petSettings"),
        true,
        None::<&str>,
    )
    .map_err(|e| e.to_string())?;
    let menu =
        Menu::with_items(app, &[&visibility, &reset, &settings]).map_err(|e| e.to_string())?;
    window
        .popup_menu_at(&menu, LogicalPosition::new(x, y))
        .map_err(|e| e.to_string())
}

pub fn on_menu(app: &AppHandle, id: &str) {
    let result = match id {
        "panel" => windows::open_panel(app, None),
        "settings" => windows::open_panel(app, Some("settings")),
        "float_visible" => windows::toggle_float(app).map(|_| ()),
        "form_card" => windows::set_form(app, Form::Card),
        "form_mini" => windows::set_form(app, Form::Mini),
        "form_flex" => windows::toggle_flex(app).map(|_| ()),
        "hide_none" => config::set_hide_mode(app, HideMode::None),
        "hide_mask" => config::set_hide_mode(app, HideMode::Mask),
        "hide_emoji" => config::set_hide_mode(app, HideMode::Emoji),
        "hide_blur" => config::set_hide_mode(app, HideMode::Blur),
        "click_through" => config::toggle_click_through(app).map(|_| ()),
        "topmost" => config::update(app, config::Mode::Full, |s| {
            s.display.always_on_top = !s.display.always_on_top
        }),
        "monitor" => config::update(app, config::Mode::Full, |s| {
            s.monitor.enabled = !s.monitor.enabled
        }),
        "pet" => config::update(app, config::Mode::Full, |s| {
            s.display.pet_enabled = !s.display.pet_enabled
        }),
        "pet_reset_position" => windows::reset_pet_position(app),
        "pet_settings" => windows::open_panel(app, Some("settings/pet")),
        "manual_auto" => config::update(app, config::Mode::Full, |s| {
            s.monitor.manual = ManualMode::Auto
        }),
        "manual_work" => config::update(app, config::Mode::Full, |s| {
            s.monitor.manual = ManualMode::Work
        }),
        "manual_fish" => config::update(app, config::Mode::Full, |s| {
            s.monitor.manual = ManualMode::Fish
        }),
        "quit" => {
            app.exit(0);
            Ok(())
        }
        other => {
            log_error!("tray", "未知的托盘菜单项: {other}");
            Ok(())
        }
    };
    if let Err(e) = result {
        log_error!("tray", "处理托盘菜单失败: {e}");
        windows::toast(app, tr("tray.actionFailed"), e);
    }
}
