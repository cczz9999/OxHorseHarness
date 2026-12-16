//! 配置模型：与前端 `src/types.ts` 字段一一对应（JSON 为 camelCase）。
//!
//! 所有结构都带 `#[serde(default)]`，升级后新增的字段自动落到默认值，旧配置可直接读取。

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

use crate::resources;
use crate::timeutil::{parse_date, parse_hm};

// ─────────────── 枚举 ───────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum SalaryKind {
    #[default]
    Monthly,
    Daily,
    Hourly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum PaidDaysMode {
    /// 当月排班天数
    #[default]
    Schedule,
    /// 固定天数（默认 21.75）
    Fixed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum RestSystem {
    #[default]
    Double,
    Single,
    /// 大小周：周六隔周上班
    Alternate,
    /// 自定义月休：除自选休息日外都上班
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum CalcMode {
    /// 上班才赚钱
    #[default]
    Work,
    /// 全天候：月薪摊到整月每秒
    Allday,
}

/// 对某一天的手动覆盖
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DayOverride {
    /// 上班（补班/临时加班日）
    Work,
    /// 休息
    Rest,
    /// 请假：当日 0 计薪，但不改变排班天数
    Leave,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum Form {
    #[default]
    Card,
    Mini,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum Theme {
    #[default]
    Dark,
    Light,
    System,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum Palette {
    #[default]
    Default,
    Cyber,
    Gold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum BackgroundKind {
    #[default]
    None,
    Image,
    Video,
    Gradient,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum HideMode {
    #[default]
    None,
    Mask,
    Emoji,
    Blur,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum ManualMode {
    #[default]
    Auto,
    Work,
    Fish,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum WishBasis {
    /// 按今日已赚
    #[default]
    Today,
    /// 按本月累计
    Month,
}

// ─────────────── 结构 ───────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub salary: Salary,
    pub schedule: Schedule,
    pub payday: Payday,
    pub display: Display,
    pub privacy: Privacy,
    pub reminder: Reminder,
    pub monitor: Monitor,
    pub wish: WishSettings,
    pub hotkeys: Hotkeys,
    pub system: System,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Salary {
    pub kind: SalaryKind,
    pub amount: f64,
    pub currency: String,
    /// 小数位 0–6
    pub decimals: u32,
    pub paid_days_mode: PaidDaysMode,
    pub fixed_paid_days: f64,
}

impl Default for Salary {
    fn default() -> Self {
        Self {
            kind: SalaryKind::Monthly,
            amount: 10000.0,
            currency: "¥".into(),
            decimals: 2,
            paid_days_mode: PaidDaysMode::Schedule,
            fixed_paid_days: 21.75,
        }
    }
}

/// 某个星期几的独立作息
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DayTimes {
    pub start: String,
    pub end: String,
}

impl Default for DayTimes {
    fn default() -> Self {
        Self {
            start: "09:00".into(),
            end: "18:00".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Lunch {
    pub enabled: bool,
    pub start: String,
    pub end: String,
    /// 午休也计薪
    pub paid: bool,
}

impl Default for Lunch {
    fn default() -> Self {
        Self {
            enabled: true,
            start: "12:00".into(),
            end: "13:00".into(),
            paid: false,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Overtime {
    pub enabled: bool,
    pub multiplier: f64,
    /// 加班时长上限（小时），None 表示不封顶（到午夜或下一班次）
    pub cap_hours: Option<f64>,
}

impl Default for Overtime {
    fn default() -> Self {
        Self {
            enabled: false,
            multiplier: 1.5,
            cap_hours: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Schedule {
    pub start: String,
    pub end: String,
    /// 每日不同作息
    pub per_day_enabled: bool,
    /// 下标 0=周一 … 6=周日
    pub per_day: Vec<Option<DayTimes>>,
    pub lunch: Lunch,
    /// 1=周一 … 7=周日
    pub workdays: Vec<u8>,
    pub rest_system: RestSystem,
    /// 大小周参考日：该日所在周的周六上班，之后每隔一周上一次
    pub alternate_anchor: Option<String>,
    pub overtime: Overtime,
    pub mode: CalcMode,
    /// 日期 → 手动覆盖
    pub day_overrides: BTreeMap<String, DayOverride>,
}

impl Default for Schedule {
    fn default() -> Self {
        Self {
            start: "09:00".into(),
            end: "18:00".into(),
            per_day_enabled: false,
            per_day: vec![None; 7],
            lunch: Lunch::default(),
            workdays: vec![1, 2, 3, 4, 5],
            rest_system: RestSystem::Double,
            alternate_anchor: None,
            overtime: Overtime::default(),
            mode: CalcMode::Work,
            day_overrides: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Payday {
    /// 每月几号发薪（1–28）
    pub day: u32,
    /// 撞周末自动提前到最近的工作日
    pub auto_advance: bool,
}

impl Default for Payday {
    fn default() -> Self {
        Self {
            day: 10,
            auto_advance: true,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Opacity {
    /// 背景透明度 0–100
    pub bg: u8,
    /// 信息卡透明度 0–100
    pub card: u8,
    /// 整体透明度 0–100
    pub global: u8,
}

impl Default for Opacity {
    fn default() -> Self {
        Self {
            bg: 92,
            card: 86,
            global: 100,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Background {
    pub kind: BackgroundKind,
    /// 已复制进数据目录的文件名（图片/视频）
    pub file: String,
    /// 不在计薪的时段（休息日、请假、下班后）让视频背景停下：金额这时本来就不动，
    /// 逐帧重画只是在耗电
    pub pause_when_off: bool,
}

impl Default for Background {
    fn default() -> Self {
        Self {
            kind: BackgroundKind::None,
            file: String::new(),
            pause_when_off: true,
        }
    }
}

/// 悬浮窗内容开关
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ShowItems {
    pub date: bool,
    pub time: bool,
    pub lunar: bool,
    pub rate: bool,
    pub countdown: bool,
    pub progress: bool,
    pub month_total: bool,
    pub period_total: bool,
    pub payday: bool,
    pub quote: bool,
    pub equivalents: bool,
    pub wish: bool,
    pub character: bool,
}

impl Default for ShowItems {
    fn default() -> Self {
        Self {
            date: true,
            time: false,
            lunar: false,
            rate: true,
            countdown: true,
            progress: true,
            month_total: true,
            period_total: false,
            payday: true,
            quote: true,
            equivalents: true,
            wish: true,
            character: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Quotes {
    pub enabled: bool,
    pub include_builtin: bool,
    pub custom: Vec<String>,
    /// 轮换间隔（分钟）
    pub interval_minutes: u32,
}

impl Default for Quotes {
    fn default() -> Self {
        Self {
            enabled: true,
            include_builtin: true,
            custom: Vec::new(),
            interval_minutes: 10,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Positions {
    /// [x, y] 物理像素
    pub card: Option<[i32; 2]>,
    pub mini: Option<[i32; 2]>,
    pub panel: Option<[i32; 2]>,
    /// 桌宠窗口
    pub pet: Option<[i32; 2]>,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PetCharacter {
    Claude,
    Gpt,
    Gemini,
    #[default]
    #[serde(other)]
    Dafeiyu,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Display {
    pub form: Form,
    pub theme: Theme,
    pub palette: Palette,
    pub opacity: Opacity,
    /// 界面缩放 0.5–1.5
    pub scale: f64,
    pub background: Background,
    pub show_items: ShowItems,
    pub quotes: Quotes,
    /// 刷新间隔（秒）1–60
    pub refresh_seconds: u64,
    pub always_on_top: bool,
    pub snap_to_edge: bool,
    /// 金额金色高亮
    pub gold_highlight: bool,
    /// 显示独立桌宠窗口
    pub pet_enabled: bool,
    pub pet_character: PetCharacter,
    pub positions: Positions,
}

impl Default for Display {
    fn default() -> Self {
        Self {
            form: Form::Card,
            theme: Theme::Dark,
            palette: Palette::Default,
            opacity: Opacity::default(),
            scale: 1.0,
            background: Background::default(),
            show_items: ShowItems::default(),
            quotes: Quotes::default(),
            refresh_seconds: 1,
            always_on_top: true,
            snap_to_edge: true,
            gold_highlight: true,
            pet_enabled: false,
            pet_character: PetCharacter::default(),
            positions: Positions::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Privacy {
    pub hide_mode: HideMode,
    pub click_through: bool,
    /// 不出现在截图/录屏里
    pub exclude_screenshot: bool,
}

impl Default for Privacy {
    fn default() -> Self {
        Self {
            hide_mode: HideMode::None,
            click_through: false,
            exclude_screenshot: false,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Celebrate {
    pub off_work: bool,
    pub payday: bool,
    pub milestone: bool,
}

impl Default for Celebrate {
    fn default() -> Self {
        Self {
            off_work: true,
            payday: true,
            milestone: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Dnd {
    pub enabled: bool,
    pub start: String,
    pub end: String,
}

impl Default for Dnd {
    fn default() -> Self {
        Self {
            enabled: false,
            start: "22:00".into(),
            end: "08:00".into(),
        }
    }
}

/// 一条健康提醒：隔多久提醒一次
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct HealthReminder {
    pub enabled: bool,
    /// 每隔多少分钟提醒一次
    pub minutes: u32,
}

impl Default for HealthReminder {
    fn default() -> Self {
        Self {
            enabled: false,
            minutes: 60,
        }
    }
}

/// 健康提醒：久坐、护眼、喝水。按"人在电脑前连续待了多久"计时，走开一会儿就重新算。
/// 默认全部关闭，不想被打扰的人不会看到任何一条。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Health {
    /// 久坐：起来活动
    pub sit: HealthReminder,
    /// 护眼：20-20-20 法则
    pub eye: HealthReminder,
    /// 喝水
    pub water: HealthReminder,
}

impl Default for Health {
    fn default() -> Self {
        Self {
            sit: HealthReminder {
                enabled: false,
                minutes: 60,
            },
            eye: HealthReminder {
                enabled: false,
                minutes: 20,
            },
            water: HealthReminder {
                enabled: false,
                minutes: 45,
            },
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Reminder {
    pub work_start: bool,
    pub before_off: bool,
    pub before_off_minutes: u32,
    pub off_work: bool,
    pub milestone: bool,
    /// 每满多少金额提示一次
    pub milestone_step: f64,
    pub overtime_warn: bool,
    pub rest_day: bool,
    pub celebrate: Celebrate,
    pub dnd: Dnd,
    pub health: Health,
}

impl Default for Reminder {
    fn default() -> Self {
        Self {
            work_start: false,
            before_off: false,
            before_off_minutes: 5,
            off_work: false,
            milestone: false,
            milestone_step: 100.0,
            overtime_warn: false,
            rest_day: false,
            celebrate: Celebrate::default(),
            dnd: Dnd::default(),
            health: Health::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Monitor {
    pub enabled: bool,
    /// 摸鱼应用（进程名，不区分大小写，可省略 .exe）
    pub fish_apps: Vec<String>,
    /// 搬砖应用
    pub work_apps: Vec<String>,
    pub manual: ManualMode,
}

impl Default for Monitor {
    fn default() -> Self {
        Self {
            enabled: false,
            fish_apps: Vec::new(),
            work_apps: Vec::new(),
            manual: ManualMode::Auto,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Wish {
    pub id: String,
    pub name: String,
    pub price: f64,
    pub basis: WishBasis,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Equivalent {
    pub name: String,
    /// 量词，如 "杯"
    pub unit: String,
    pub price: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct WishSettings {
    pub items: Vec<Wish>,
    pub equivalents: Vec<Equivalent>,
    pub freedom: Freedom,
}

impl Default for WishSettings {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            equivalents: resources::default_equivalents(crate::i18n::lang()),
            freedom: Freedom::default(),
        }
    }
}

/// 裸辞倒计时的三个数：目标存款、已经攒了多少、每月能存。
/// 都是用户自己填的，应用不读取任何账户。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Freedom {
    pub target: f64,
    pub saved: f64,
    pub monthly: f64,
}

impl Default for Freedom {
    fn default() -> Self {
        Self {
            target: 0.0,
            saved: 0.0,
            monthly: 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Hotkeys {
    pub enabled: bool,
    pub toggle_window: String,
    pub toggle_hide: String,
    pub toggle_click_through: String,
}

impl Default for Hotkeys {
    fn default() -> Self {
        Self {
            enabled: true,
            toggle_window: "Ctrl+Alt+M".into(),
            toggle_hide: "Ctrl+Alt+H".into(),
            toggle_click_through: "Ctrl+Alt+T".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct System {
    pub autostart: bool,
    pub check_update: bool,
    /// GitHub 仓库 "owner/repo"；留空时使用构建时内置的仓库
    pub update_repo: String,
    pub time_sync: bool,
    /// 上次展示"昨日账单"的日期
    pub last_brief_date: Option<String>,
    /// 上次弹周报 / 月报时对应的是哪一期（上周一的日期 / 上个月的 YYYY-MM）：同一期只弹一次
    pub last_week_brief: Option<String>,
    pub last_month_brief: Option<String>,
    /// 界面语言：`zh-CN`、`en-US`，或者 `system`（跟随 Windows 的显示语言）
    pub language: String,
}

impl Default for System {
    fn default() -> Self {
        Self {
            autostart: false,
            check_update: true,
            update_repo: default_update_repo(),
            time_sync: false,
            last_brief_date: None,
            last_week_brief: None,
            last_month_brief: None,
            language: "system".into(),
        }
    }
}

/// 构建时注入的发布仓库（"owner/repo"）：发版流程会把它编译进程序，
/// 应用启动后据此自动检查更新；本地手工构建时为空
fn default_update_repo() -> String {
    option_env!("OxHORSE_UPDATE_REPO")
        .unwrap_or("")
        .trim()
        .to_string()
}

fn finite(v: f64) -> f64 {
    if v.is_finite() {
        v
    } else {
        0.0
    }
}

impl Settings {
    /// 取值合法性兜底：保证引擎拿到的配置始终可用
    pub fn normalize(&mut self) {
        let sal = &mut self.salary;
        sal.amount = finite(sal.amount).max(0.0);
        let cur = sal.currency.trim();
        sal.currency = if cur.is_empty() {
            "¥".to_string()
        } else {
            cur.chars().take(4).collect()
        };
        sal.decimals = sal.decimals.min(6);
        sal.fixed_paid_days = finite(sal.fixed_paid_days).clamp(1.0, 31.0);

        let sch = &mut self.schedule;
        if parse_hm(&sch.start).is_none() {
            sch.start = "09:00".into();
        }
        if parse_hm(&sch.end).is_none() {
            sch.end = "18:00".into();
        }
        sch.per_day.resize(7, None);
        for t in sch.per_day.iter_mut().flatten() {
            if parse_hm(&t.start).is_none() {
                t.start = sch.start.clone();
            }
            if parse_hm(&t.end).is_none() {
                t.end = sch.end.clone();
            }
        }
        let lunch_ok = parse_hm(&sch.lunch.start).is_some()
            && parse_hm(&sch.lunch.end).is_some()
            && sch.lunch.start < sch.lunch.end;
        if !lunch_ok {
            // 午休时段非法：视为没有午休
            sch.lunch.enabled = false;
            sch.lunch.start = "12:00".into();
            sch.lunch.end = "13:00".into();
        }
        sch.workdays.retain(|d| (1..=7).contains(d));
        sch.workdays.sort_unstable();
        sch.workdays.dedup();
        if sch.workdays.is_empty() && sch.rest_system != RestSystem::Custom {
            sch.workdays = vec![1, 2, 3, 4, 5];
        }
        sch.alternate_anchor = sch
            .alternate_anchor
            .take()
            .filter(|s| parse_date(s).is_some());
        sch.overtime.multiplier = finite(sch.overtime.multiplier).clamp(0.1, 10.0);
        sch.overtime.cap_hours = sch
            .overtime
            .cap_hours
            .filter(|h| h.is_finite() && *h > 0.0)
            .map(|h| h.min(24.0));
        sch.day_overrides.retain(|k, _| parse_date(k).is_some());

        self.payday.day = self.payday.day.clamp(1, 28);

        let d = &mut self.display;
        d.scale = finite(d.scale).clamp(0.5, 1.5);
        d.refresh_seconds = d.refresh_seconds.clamp(1, 60);
        d.opacity.bg = d.opacity.bg.min(100);
        d.opacity.card = d.opacity.card.min(100);
        d.opacity.global = d.opacity.global.clamp(10, 100);
        d.quotes.interval_minutes = d.quotes.interval_minutes.clamp(1, 1440);

        let r = &mut self.reminder;
        r.before_off_minutes = r.before_off_minutes.clamp(1, 180);
        r.milestone_step = finite(r.milestone_step).max(1.0);
        for item in [&mut r.health.sit, &mut r.health.eye, &mut r.health.water] {
            item.minutes = item.minutes.clamp(1, 180);
        }
        if parse_hm(&r.dnd.start).is_none() {
            r.dnd.start = "22:00".into();
        }
        if parse_hm(&r.dnd.end).is_none() {
            r.dnd.end = "08:00".into();
        }

        for w in &mut self.wish.items {
            w.price = finite(w.price).max(0.0);
        }
        for e in &mut self.wish.equivalents {
            e.price = finite(e.price).max(0.0);
        }
        if self.wish.equivalents.is_empty() {
            self.wish.equivalents = resources::default_equivalents(crate::i18n::lang());
        }
        let f = &mut self.wish.freedom;
        f.target = finite(f.target).max(0.0);
        f.saved = finite(f.saved).max(0.0);
        f.monthly = finite(f.monthly).max(0.0);

        let hk = &mut self.hotkeys;
        hk.toggle_window = hk.toggle_window.trim().to_string();
        hk.toggle_hide = hk.toggle_hide.trim().to_string();
        hk.toggle_click_through = hk.toggle_click_through.trim().to_string();

        // 界面语言只认这三种写法，其余一律跟随系统
        if !matches!(self.system.language.as_str(), "zh-CN" | "en-US" | "system") {
            self.system.language = "system".into();
        }

        // 写得不像 owner/repo 就回落到内置仓库；想关掉更新检查请用开关
        let repo = self.system.update_repo.trim().to_string();
        self.system.update_repo = match repo.split_once('/') {
            Some((o, r))
                if !o.is_empty() && !r.is_empty() && !o.contains(' ') && !r.contains(' ') =>
            {
                repo
            }
            _ => default_update_repo(),
        };
    }

    pub fn normalized(mut self) -> Settings {
        self.normalize();
        self
    }

    /// 读取配置；文件损坏时备份为 `.bak` 并回落到默认值，绝不让应用起不来
    pub fn load(path: &Path) -> Settings {
        let Ok(text) = std::fs::read_to_string(path) else {
            return Settings::default();
        };
        match serde_json::from_str::<Settings>(&text) {
            Ok(s) => s.normalized(),
            Err(e) => {
                let _ = std::fs::copy(path, path.with_extension("json.bak"));
                crate::log_error!("settings", "配置解析失败，已改用默认值: {e}");
                Settings::default()
            }
        }
    }

    /// 原子写入：先写临时文件再替换，断电也不会留下半截配置
    pub fn save(&self, path: &Path) -> Result<(), String> {
        let tmp = path.with_extension("json.tmp");
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, path).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_json_falls_back_to_defaults() {
        let s: Settings = serde_json::from_str(r#"{"salary":{"amount":12345}}"#).unwrap();
        assert_eq!(s.salary.amount, 12345.0);
        assert_eq!(s.salary.kind, SalaryKind::Monthly);
        assert_eq!(s.schedule.workdays, vec![1, 2, 3, 4, 5]);
        assert_eq!(s.payday.day, 10);
        assert!(!s.wish.equivalents.is_empty());
    }

    #[test]
    fn normalize_clamps_bad_values() {
        let mut s = Settings::default();
        s.salary.decimals = 99;
        s.salary.amount = f64::NAN;
        s.payday.day = 40;
        s.display.scale = 9.0;
        s.schedule.workdays = vec![9, 3, 3];
        s.system.update_repo = "not a repo".into();
        s.normalize();
        assert_eq!(s.salary.decimals, 6);
        assert_eq!(s.salary.amount, 0.0);
        assert_eq!(s.payday.day, 28);
        assert_eq!(s.display.scale, 1.5);
        assert_eq!(s.schedule.workdays, vec![3]);
        assert!(s.system.update_repo.is_empty());
    }

    #[test]
    fn roundtrip_json_is_camel_case() {
        let s = Settings::default().normalized();
        let json = serde_json::to_value(&s).unwrap();
        assert!(json["salary"]["paidDaysMode"].is_string());
        assert!(json["schedule"]["perDayEnabled"].is_boolean());
        assert!(json["display"]["showItems"]["monthTotal"].is_boolean());
        let back: Settings = serde_json::from_value(json).unwrap();
        assert_eq!(back.salary.amount, s.salary.amount);
    }

    #[test]
    fn pet_character_roundtrips_and_defaults_for_older_settings() {
        for character in ["dafeiyu", "claude", "gpt", "gemini"] {
            let input =
                serde_json::json!({"display": {"petEnabled": true, "petCharacter": character}});
            let settings: Settings = serde_json::from_value(input).unwrap();
            let json = serde_json::to_value(settings).unwrap();
            assert_eq!(json["display"]["petCharacter"], character);
        }

        for display in [
            serde_json::json!({"petEnabled": true}),
            serde_json::json!({"petEnabled": true, "petCharacter": "future-character"}),
        ] {
            let settings: Settings =
                serde_json::from_value(serde_json::json!({"display": display})).unwrap();
            let json = serde_json::to_value(settings).unwrap();
            assert_eq!(json["display"]["petCharacter"], "dafeiyu");
            assert_eq!(json["display"]["petEnabled"], true);
        }
    }
}
