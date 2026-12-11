//! Windows 原生能力：只用少量 Win32 调用，避免再引入一层封装 crate。
//!
//! 包含：前台窗口进程、空闲检测、截图隐藏、工作区计算、打开外部链接。

#![allow(non_snake_case)]
// 类型名沿用 Win32 的写法（HWND、RECT…），方便对照微软文档
#![allow(clippy::upper_case_acronyms)]

use std::ffi::c_void;
use std::os::windows::ffi::OsStrExt;

type HWND = *mut c_void;
type HANDLE = *mut c_void;

const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
/// 指定点不在任何显示器上时返回空
const MONITOR_DEFAULTTONULL: u32 = 0;
const MONITOR_DEFAULTTONEAREST: u32 = 2;
const WDA_NONE: u32 = 0x00;
/// 不出现在截图 / 录屏 / 窗口采集里（Win10 2004+）
const WDA_EXCLUDEFROMCAPTURE: u32 = 0x11;
const MDT_EFFECTIVE_DPI: i32 = 0;

#[repr(C)]
struct LASTINPUTINFO {
    cbSize: u32,
    dwTime: u32,
}

#[repr(C)]
struct POINT {
    x: i32,
    y: i32,
}

#[repr(C)]
struct RECT {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
struct MONITORINFO {
    cbSize: u32,
    rcMonitor: RECT,
    rcWork: RECT,
    dwFlags: u32,
}

/// 一块矩形区域（物理像素）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Area {
    #[cfg(test)]
    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }
}

#[link(name = "user32")]
extern "system" {
    fn GetForegroundWindow() -> HWND;
    fn GetWindowThreadProcessId(hWnd: HWND, lpdwProcessId: *mut u32) -> u32;
    fn GetLastInputInfo(plii: *mut LASTINPUTINFO) -> i32;
    fn SetWindowDisplayAffinity(hWnd: HWND, dwAffinity: u32) -> i32;
    fn ShellExecuteW(
        hwnd: HWND,
        lpOperation: *const u16,
        lpFile: *const u16,
        lpParameters: *const u16,
        lpDirectory: *const u16,
        nShowCmd: i32,
    ) -> isize;
    fn MonitorFromWindow(hwnd: HWND, dwFlags: u32) -> HANDLE;
    fn MonitorFromPoint(pt: POINT, dwFlags: u32) -> HANDLE;
    fn GetMonitorInfoW(hMonitor: HANDLE, lpmi: *mut MONITORINFO) -> i32;
    fn GetCursorPos(lpPoint: *mut POINT) -> i32;
    fn ScreenToClient(hWnd: HWND, lpPoint: *mut POINT) -> i32;
    fn GetAsyncKeyState(vKey: i32) -> i16;
    fn GetSystemMetrics(nIndex: i32) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn OpenProcess(dwDesiredAccess: u32, bInheritHandle: i32, dwProcessId: u32) -> HANDLE;
    fn QueryFullProcessImageNameW(
        hProcess: HANDLE,
        dwFlags: u32,
        lpExeName: *mut u16,
        lpdwSize: *mut u32,
    ) -> i32;
    fn CloseHandle(hObject: HANDLE) -> i32;
    fn GetTickCount() -> u32;
}

#[link(name = "shcore")]
extern "system" {
    fn GetDpiForMonitor(hmonitor: HANDLE, dpiType: i32, dpiX: *mut u32, dpiY: *mut u32) -> i32;
}

fn wide(s: &str) -> Vec<u16> {
    std::ffi::OsStr::new(s)
        .encode_wide()
        .chain(Some(0))
        .collect()
}

unsafe fn monitor_info(hmonitor: HANDLE) -> Option<(Area, Area, f64)> {
    if hmonitor.is_null() {
        return None;
    }
    let mut mi = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        rcMonitor: RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        },
        rcWork: RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        },
        dwFlags: 0,
    };
    if GetMonitorInfoW(hmonitor, &mut mi) == 0 {
        return None;
    }
    let area = |r: RECT| Area {
        x: r.left,
        y: r.top,
        w: r.right - r.left,
        h: r.bottom - r.top,
    };
    let mut dx = 96u32;
    let mut dy = 96u32;
    if GetDpiForMonitor(hmonitor, MDT_EFFECTIVE_DPI, &mut dx, &mut dy) != 0 || dx == 0 {
        dx = 96;
    }
    Some((area(mi.rcMonitor), area(mi.rcWork), dx as f64 / 96.0))
}

/// 前台窗口所属进程：(pid, 进程名小写且不含 .exe)。
/// 桌面锁定或没有前台窗口时返回 None。
pub fn foreground_process() -> Option<(u32, String)> {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() {
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == 0 {
            return None;
        }
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return Some((pid, String::new()));
        }
        let mut buf = vec![0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut len);
        CloseHandle(handle);
        if ok == 0 {
            return Some((pid, String::new()));
        }
        let path = String::from_utf16_lossy(&buf[..len as usize]);
        let name = std::path::Path::new(&path)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_lowercase();
        Some((pid, name))
    }
}

/// 用户已经多少秒没有键鼠输入
pub fn idle_seconds() -> u64 {
    unsafe {
        let mut lii = LASTINPUTINFO {
            cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
            dwTime: 0,
        };
        if GetLastInputInfo(&mut lii) == 0 {
            return 0;
        }
        (GetTickCount().wrapping_sub(lii.dwTime) / 1000) as u64
    }
}

/// 让窗口不出现在截图 / 录屏里
pub fn set_exclude_capture(hwnd: isize, on: bool) -> bool {
    unsafe {
        SetWindowDisplayAffinity(
            hwnd as HWND,
            if on { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE },
        ) != 0
    }
}

/// 用系统默认程序打开链接或路径
pub fn open_external(target: &str) -> bool {
    let op = wide("open");
    let file = wide(target);
    unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            op.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            1,
        ) > 32
    }
}

/// 某个窗口所在显示器的 (整屏, 工作区, 缩放)
pub fn monitor_of_window(hwnd: isize) -> Option<(Area, Area, f64)> {
    unsafe { monitor_info(MonitorFromWindow(hwnd as HWND, MONITOR_DEFAULTTONEAREST)) }
}

/// 某个点所在显示器的 (整屏, 工作区, 缩放)；点不在任何显示器上时为 None
pub fn monitor_of_point(x: i32, y: i32) -> Option<(Area, Area, f64)> {
    unsafe { monitor_info(MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONULL)) }
}

/// 光标相对某个窗口客户区的位置（物理像素）。
///
/// 桌宠是独立的小窗口，只能收到落在自己身上的鼠标事件；
/// 但它的眼睛要看着光标跨屏幕转，所以这里要拿全局位置再换算回窗口坐标。
pub fn cursor_in_client(hwnd: isize) -> Option<(i32, i32)> {
    unsafe {
        let mut pt = POINT { x: 0, y: 0 };
        if GetCursorPos(&mut pt) == 0 {
            return None;
        }
        if ScreenToClient(hwnd as HWND, &mut pt) == 0 {
            return None;
        }
        Some((pt.x, pt.y))
    }
}

pub fn primary_mouse_down() -> bool {
    mouse_buttons_down().0
}

pub fn mouse_buttons_down() -> (bool, bool) {
    const VK_LBUTTON: i32 = 0x01;
    const VK_RBUTTON: i32 = 0x02;
    const SM_SWAPBUTTON: i32 = 23;
    unsafe {
        let (left, right) = (
            GetAsyncKeyState(VK_LBUTTON) < 0,
            GetAsyncKeyState(VK_RBUTTON) < 0,
        );
        if GetSystemMetrics(SM_SWAPBUTTON) == 0 {
            (left, right)
        } else {
            (right, left)
        }
    }
}

/// 主显示器
pub fn primary_monitor() -> Option<(Area, Area, f64)> {
    unsafe {
        monitor_info(MonitorFromPoint(
            POINT { x: 0, y: 0 },
            MONITOR_DEFAULTTONEAREST,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn area_helpers() {
        let a = Area {
            x: 100,
            y: 50,
            w: 400,
            h: 200,
        };
        assert!(a.contains(100, 50));
        assert!(a.contains(499, 249));
        assert!(!a.contains(500, 249));
    }

    #[test]
    fn primary_monitor_exists() {
        // 单元测试在交互式会话里运行时应当能拿到主屏；拿不到也不算失败
        if let Some((full, work, scale)) = primary_monitor() {
            assert!(full.w > 0 && full.h > 0);
            assert!(work.w <= full.w && work.h <= full.h);
            assert!((0.5..=8.0).contains(&scale));
        }
    }

    #[test]
    fn idle_seconds_is_bounded() {
        assert!(idle_seconds() < 60 * 60 * 24 * 60);
    }
}
