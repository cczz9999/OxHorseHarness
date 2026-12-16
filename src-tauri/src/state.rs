//! 运行时状态：由主线程、ticker 线程、命令线程共享。
//!
//! 锁的获取顺序统一为 cfg → inner，任何地方都不要反过来。

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::AtomicI64;
use std::sync::{Arc, Mutex, MutexGuard, RwLock, RwLockReadGuard, RwLockWriteGuard};
use std::time::Instant;

use chrono::{Duration, Local, NaiveDate};
use tauri::{AppHandle, Manager};

use crate::db::{DayRecord, Db, UsageTotals};
use crate::engine::{Engine, PastEarns, Snapshot};
use crate::settings::Settings;
use crate::timeutil::Dt;
use crate::tray::Tray;
use crate::windows::ToastMsg;

/// 配置 + 由它派生的引擎。两者成对替换，保证同一个 tick 里看到的是同一份。
pub struct Cfg {
    pub settings: Settings,
    pub engine: Engine,
}

impl Cfg {
    pub fn new(settings: Settings) -> Cfg {
        Cfg {
            engine: Engine::new(settings.clone()),
            settings,
        }
    }
}

/// 历史窗口长度（天）：足够覆盖最长的发薪周期
pub const HISTORY_DAYS: i64 = 70;

/// 某个前台应用当天的累计
#[derive(Debug, Clone)]
pub struct UsageAcc {
    /// 正常计薪状态下的秒数
    pub normal: i64,
    /// 加班状态下的秒数
    pub overtime: i64,
    pub category: String,
}

/// 提醒去重用的记忆，跨天时重置
#[derive(Debug, Default)]
pub struct ReminderMem {
    /// 是否已经用首次快照初始化（初始化那次不触发任何提醒）
    pub initialized: bool,
    pub last_state: String,
    pub before_off_fired: bool,
    pub rest_fired: bool,
    /// 今天已经越过的里程碑序号
    pub milestone_n: i64,
    pub payday_fired: Option<NaiveDate>,
}

pub struct Inner {
    pub date: Option<NaiveDate>,
    /// 最近 HISTORY_DAYS 天的每日记录（不含今天）
    pub history: Vec<DayRecord>,
    pub past: PastEarns,
    /// 今天各前台应用的累计
    pub usage: HashMap<String, UsageAcc>,
    pub last_sample: Option<Instant>,
    pub rem: ReminderMem,
    /// 悬浮窗最近一次移动（由窗口事件写入，ticker 防抖后处理）
    pub pending_move: Option<(i32, i32, Instant)>,
    /// 用户是否正在亲手拖动悬浮窗（只有这种移动才需要吸附和记忆位置）
    pub user_dragging: bool,
    /// 桌宠最近一次移动（由窗口事件写入，ticker 防抖后处理）
    pub pet_pending_move: Option<(i32, i32, Instant)>,
    /// 用户是否正在亲手拖动桌宠
    pub pet_dragging: bool,
    /// 下一个 tick 强制推送一次（改配置、切形态后立即生效）
    pub force_tick: bool,
    pub toasts: VecDeque<ToastMsg>,
    pub toast_ready: bool,
    pub celebration: Option<String>,
    pub celebrate_ready: bool,
    pub float_visible: bool,
    /// 切换形态后，等待新内容量好尺寸再恢复记忆位置
    pub pending_restore: bool,
    /// 主面板是否已经恢复过记忆位置
    pub panel_placed: bool,
    /// 健康提醒（久坐、护眼、喝水）各自的计时
    pub health: crate::health::HealthState,
}

impl Default for Inner {
    fn default() -> Self {
        Self {
            health: crate::health::HealthState::default(),
            date: None,
            history: Vec::new(),
            past: PastEarns::default(),
            usage: HashMap::new(),
            last_sample: None,
            rem: ReminderMem::default(),
            pending_move: None,
            user_dragging: false,
            pet_pending_move: None,
            pet_dragging: false,
            force_tick: true,
            toasts: VecDeque::new(),
            toast_ready: false,
            celebration: None,
            celebrate_ready: false,
            float_visible: false,
            pending_restore: false,
            panel_placed: false,
        }
    }
}

impl Inner {
    /// 今天按分类汇总的秒数
    pub fn usage_totals(&self) -> UsageTotals {
        let mut t = UsageTotals::default();
        for acc in self.usage.values() {
            t.overtime += acc.overtime;
            match acc.category.as_str() {
                "work" => t.work += acc.normal,
                "fish" => t.fish += acc.normal,
                _ => t.neutral += acc.normal,
            }
        }
        t
    }
}

pub struct Paths {
    pub settings: PathBuf,
    /// 自定义背景素材目录
    pub bg_dir: PathBuf,
    pub db: PathBuf,
}

pub struct App {
    pub cfg: RwLock<Arc<Cfg>>,
    pub db: Db,
    pub paths: Paths,
    /// 网络校时得到的偏移（毫秒），所有"现在"都加上它
    pub time_offset_ms: AtomicI64,
    pub inner: Mutex<Inner>,
    pub tray: Mutex<Option<Tray>>,
    /// 便携模式：数据放在 exe 旁边的 data 目录
    pub portable: bool,
}

impl App {
    /// 应用认定的"现在"
    pub fn now(&self) -> Dt {
        Local::now()
            + Duration::milliseconds(
                self.time_offset_ms
                    .load(std::sync::atomic::Ordering::Relaxed),
            )
    }

    pub fn snapshot(&self, cfg: &Cfg, now: Dt) -> Snapshot {
        cfg.engine.snapshot(now, &lock(&self.inner).past)
    }
}

/// 取出全局状态的共享句柄
pub fn state(app: &AppHandle) -> Arc<App> {
    app.state::<Arc<App>>().inner().clone()
}

/// 锁可能因为别的线程 panic 而"毒化"；这里的状态都可以安全复用，所以直接接管
pub fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn read<T>(rw: &RwLock<T>) -> RwLockReadGuard<'_, T> {
    rw.read().unwrap_or_else(|e| e.into_inner())
}

pub fn write<T>(rw: &RwLock<T>) -> RwLockWriteGuard<'_, T> {
    rw.write().unwrap_or_else(|e| e.into_inner())
}
