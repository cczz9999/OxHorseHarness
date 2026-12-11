//! 全局光标跟踪。
//!
//! 桌宠是独立的小窗口，只能收到落在自己身上的鼠标事件；
//! 但它的眼睛要看着光标跨屏幕转，眼睛被盯着时还要害羞地泛红——
//! 所以这里在 Rust 侧轮询全局光标位置，换算成桌宠窗口内的坐标后推给前端。
//!
//! 不用全局钩子（`SetWindowsHookEx`）是因为那套东西要注入、跨进程，代价太高；
//! 一次 `GetCursorPos` + `ScreenToClient` 只要几微秒，60Hz 轮询完全负担得起。

use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter, EventTarget, Manager};

use crate::platform;
use crate::windows;

/// 轮询间隔。60Hz 跟得住鼠标，再密只是白烧 CPU。
const POLL: Duration = Duration::from_millis(16);
/// 桌宠窗口不在时的休眠间隔
const IDLE_POLL: Duration = Duration::from_millis(250);
/// 缩放比例多久刷新一次（只有跨显示器时才会变）
const SCALE_TTL: Duration = Duration::from_secs(2);
/// 心跳间隔：光标没动也定期补推一次。
///
/// 前端刚加载好时可能错过第一条推送（那时候还没订阅），
/// 有了心跳，最迟一秒内就能拿到当前光标位置。
const HEARTBEAT: Duration = Duration::from_secs(1);

/// 光标相对桌宠窗口左上角的位置（逻辑像素）。
///
/// 可以是负数、也可以超出窗口尺寸：光标在屏幕别处时眼睛照样要跟着转。
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PetCursor {
    pub x: f64,
    pub y: f64,
    pub primary_down: bool,
    pub secondary_down: bool,
}

pub fn spawn(app: AppHandle) -> Result<(), String> {
    std::thread::Builder::new()
        .name("oxhorse-cursor".into())
        .spawn(move || run(app))
        .map_err(|e| format!("无法启动光标跟踪线程: {e}"))?;
    Ok(())
}

fn run(app: AppHandle) {
    let mut last = None;
    let mut scale = 1.0f64;
    let mut scale_at = Instant::now();
    let mut last_push = Instant::now() - HEARTBEAT;
    let mut logged = false;

    loop {
        let Some(w) = app.get_webview_window(windows::PET) else {
            // 桌宠还没开或者已经被关掉：歇一会儿再找
            last = None;
            std::thread::sleep(IDLE_POLL);
            continue;
        };
        let Ok(hwnd) = w.hwnd() else {
            std::thread::sleep(IDLE_POLL);
            continue;
        };
        let hwnd = hwnd.0 as isize;

        if scale_at.elapsed() >= SCALE_TTL {
            scale_at = Instant::now();
            if let Some((_, _, s)) = platform::monitor_of_window(hwnd) {
                scale = if s > 0.0 { s } else { 1.0 };
            }
        }

        let Some(pos) = platform::cursor_in_client(hwnd) else {
            std::thread::sleep(IDLE_POLL);
            continue;
        };
        let (primary_down, secondary_down) = platform::mouse_buttons_down();
        let sample = (pos, primary_down, secondary_down);
        let heartbeat = last_push.elapsed() >= HEARTBEAT;
        if last != Some(sample) || heartbeat {
            last = Some(sample);
            last_push = Instant::now();
            let payload = PetCursor {
                x: pos.0 as f64 / scale,
                y: pos.1 as f64 / scale,
                primary_down,
                secondary_down,
            };
            // 只发给桌宠窗口：其他窗口不需要知道光标在哪。
            // 用 `labeled`（而不是 `webview_window`）：前端是按窗口标签定向订阅的，
            // 两种 target 的匹配规则不同，配错了这条事件就永远送不到。
            match app.emit_to(EventTarget::labeled(windows::PET), "pet-cursor", payload) {
                Ok(()) => {
                    // 只记第一次：鼠标一动就是每秒几十条，日志会被刷爆
                    if !logged {
                        logged = true;
                        crate::log_info!(
                            "cursor",
                            "光标跟踪已就绪，当前位置 ({}, {})",
                            payload.x,
                            payload.y
                        );
                    }
                }
                Err(e) => {
                    crate::log_warn!("cursor", "推送光标位置失败: {e}");
                }
            }
        }
        std::thread::sleep(POLL);
    }
}
