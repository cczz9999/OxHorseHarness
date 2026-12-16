/**
 * 与 Rust 端结构一一对应的类型（JSON 为 camelCase）。
 * 修改任何字段时，请同步 `src-tauri/src/settings.rs` 与 `engine/mod.rs`。
 */

// ─────────────── 配置 ───────────────

export type SalaryKind = 'monthly' | 'daily' | 'hourly'
export type PaidDaysMode = 'schedule' | 'fixed'
export type RestSystem = 'double' | 'single' | 'alternate' | 'custom'
export type CalcMode = 'work' | 'allday'
/** 对某一天的手动覆盖：上班 / 休息 / 请假 */
export type DayOverride = 'work' | 'rest' | 'leave'
export type Form = 'card' | 'mini'
export type Theme = 'dark' | 'light' | 'system'
export type Palette = 'default' | 'cyber' | 'gold'
export type BackgroundKind = 'none' | 'image' | 'video' | 'gradient'
export type HideMode = 'none' | 'mask' | 'emoji' | 'blur'
export type ManualMode = 'auto' | 'work' | 'fish'
export type WishBasis = 'today' | 'month'

export interface Salary {
  kind: SalaryKind
  amount: number
  currency: string
  /** 小数位 0–6 */
  decimals: number
  paidDaysMode: PaidDaysMode
  fixedPaidDays: number
}

export interface DayTimes {
  start: string
  end: string
}

export interface Lunch {
  enabled: boolean
  start: string
  end: string
  /** 午休也计薪 */
  paid: boolean
}

export interface Overtime {
  enabled: boolean
  multiplier: number
  /** 加班时长上限（小时），null 表示不封顶 */
  capHours: number | null
}

export interface Schedule {
  start: string
  end: string
  /** 每日不同作息 */
  perDayEnabled: boolean
  /** 下标 0=周一 … 6=周日 */
  perDay: (DayTimes | null)[]
  lunch: Lunch
  /** 1=周一 … 7=周日 */
  workdays: number[]
  restSystem: RestSystem
  /** 大小周参考日：该日所在周的周六上班，之后每隔一周上一次 */
  alternateAnchor: string | null
  overtime: Overtime
  mode: CalcMode
  /** 日期(YYYY-MM-DD) → 手动覆盖 */
  dayOverrides: Record<string, DayOverride>
}

export interface Payday {
  /** 每月几号发薪（1–28） */
  day: number
  /** 撞周末自动提前到最近的工作日 */
  autoAdvance: boolean
}

export interface Opacity {
  /** 背景透明度 0–100 */
  bg: number
  /** 信息卡透明度 0–100 */
  card: number
  /** 整体透明度 0–100 */
  global: number
}

export interface Background {
  kind: BackgroundKind
  /** 已复制进数据目录的文件路径 */
  file: string
  /** 不在计薪的时段（休息日、请假、下班后）让视频背景停下 */
  pauseWhenOff: boolean
}

export interface ShowItems {
  date: boolean
  time: boolean
  lunar: boolean
  rate: boolean
  countdown: boolean
  progress: boolean
  monthTotal: boolean
  periodTotal: boolean
  payday: boolean
  quote: boolean
  equivalents: boolean
  wish: boolean
  character: boolean
}

export interface Quotes {
  enabled: boolean
  includeBuiltin: boolean
  custom: string[]
  /** 轮换间隔（分钟） */
  intervalMinutes: number
}

export interface Positions {
  card: [number, number] | null
  mini: [number, number] | null
  panel: [number, number] | null
  /** 桌宠窗口 */
  pet: [number, number] | null
}

export const PET_CHARACTERS = ['dafeiyu', 'claude', 'gpt', 'gemini'] as const
export type PetCharacter = (typeof PET_CHARACTERS)[number]

export interface Display {
  form: Form
  theme: Theme
  palette: Palette
  opacity: Opacity
  /** 界面缩放 0.5–1.5 */
  scale: number
  background: Background
  showItems: ShowItems
  quotes: Quotes
  /** 刷新间隔（秒）1–60 */
  refreshSeconds: number
  alwaysOnTop: boolean
  snapToEdge: boolean
  /** 金额金色高亮 */
  goldHighlight: boolean
  /** 显示独立桌宠窗口 */
  petEnabled: boolean
  petCharacter: PetCharacter
  positions: Positions
}

export interface Privacy {
  hideMode: HideMode
  clickThrough: boolean
  /** 不出现在截图 / 录屏里 */
  excludeScreenshot: boolean
}

export interface Celebrate {
  offWork: boolean
  payday: boolean
  milestone: boolean
}

export interface Dnd {
  enabled: boolean
  start: string
  end: string
}

export interface Reminder {
  workStart: boolean
  beforeOff: boolean
  beforeOffMinutes: number
  offWork: boolean
  milestone: boolean
  /** 每满多少金额提示一次 */
  milestoneStep: number
  overtimeWarn: boolean
  restDay: boolean
  celebrate: Celebrate
  dnd: Dnd
  health: Health
}

/** 一条健康提醒：隔多久提醒一次 */
export interface HealthReminder {
  enabled: boolean
  /** 每隔多少分钟提醒一次 */
  minutes: number
}

/** 健康提醒：按"人在电脑前连续待了多久"计时，走开一会儿就重新算 */
export interface Health {
  /** 久坐：起来活动 */
  sit: HealthReminder
  /** 护眼：20-20-20 法则 */
  eye: HealthReminder
  /** 喝水 */
  water: HealthReminder
}

export interface Monitor {
  enabled: boolean
  /** 摸鱼应用（进程名） */
  fishApps: string[]
  /** 搬砖应用（进程名） */
  workApps: string[]
  manual: ManualMode
}

export interface Wish {
  id: string
  name: string
  price: number
  basis: WishBasis
}

export interface Equivalent {
  name: string
  /** 量词，如 "杯" */
  unit: string
  price: number
}

/** 裸辞倒计时的三个数，都是用户自己填的 */
export interface Freedom {
  /** 目标存款 */
  target: number
  /** 已经攒了 */
  saved: number
  /** 每月能存 */
  monthly: number
}

export interface WishSettings {
  items: Wish[]
  equivalents: Equivalent[]
  freedom: Freedom
}

export interface Hotkeys {
  enabled: boolean
  toggleWindow: string
  toggleHide: string
  toggleClickThrough: string
}

export interface System {
  autostart: boolean
  checkUpdate: boolean
  /** GitHub 仓库 "owner/repo"，留空则不检查更新 */
  updateRepo: string
  timeSync: boolean
  lastBriefDate: string | null
  /** 上次弹周报 / 月报对应的是哪一期；由后端维护 */
  lastWeekBrief: string | null
  lastMonthBrief: string | null
  /** 界面语言：zh-CN / en-US / system（跟随系统） */
  language: string
}

/** 这次该弹的战报 */
export interface PeriodBriefs {
  week: boolean
  month: boolean
}

export interface Settings {
  salary: Salary
  schedule: Schedule
  payday: Payday
  display: Display
  privacy: Privacy
  reminder: Reminder
  monitor: Monitor
  wish: WishSettings
  hotkeys: Hotkeys
  system: System
}

// ─────────────── 实时数据 ───────────────

export type WorkState =
  | 'rest'
  | 'leave'
  | 'before'
  | 'working'
  | 'lunch'
  | 'overtime'
  | 'off'
  | 'allday'

export interface Countdown {
  kind: 'work_start' | 'work_end' | 'overtime_end' | 'day_end'
  seconds: number
}

export interface ScheduleText {
  start: string
  end: string
  lunch: string | null
}

export interface EquivalentCount {
  name: string
  unit: string
  count: number
}

export interface WishProgress {
  id: string
  name: string
  price: number
  basis: WishBasis
  earned: number
  progress: number
  /** 预计达成日 */
  eta: string | null
}

/** 今日收入按来源拆分 */
export interface IncomeSplit {
  work: number
  fish: number
  overtime: number
  neutral: number
}

/** 一天里带薪摸鱼的时长与收入 */
export interface PaidFish {
  /** 摸鱼类应用在正常计薪时段里的秒数 */
  seconds: number
  income: number
}

export interface Snapshot {
  now: number
  /** 日历上的今天 */
  date: string
  /** 金额归属日（夜班跨零点时是明天） */
  focusDate: string
  state: WorkState
  nightShift: boolean
  lunchPaid: boolean
  /** 归属日已赚（悬浮窗显示的数字） */
  earned: number
  todayEarned: number
  todayWorkSeconds: number
  todayOvertimeSeconds: number
  /** 应得（不含加班） */
  dayTarget: number
  /** 封顶（含加班上限） */
  dayCap: number
  perSecond: number
  perMinute: number
  hourly: number
  daily: number
  workSeconds: number
  plannedSeconds: number
  overtimeSeconds: number
  overtimeMaxSeconds: number
  overtimeMultiplier: number | null
  progress: number
  countdown: Countdown | null
  schedule: ScheduleText
  monthEarned: number
  monthExpected: number
  periodEarned: number
  periodExpected: number
  periodStart: string
  periodDay: number
  periodLen: number
  nextPayday: string
  daysToPayday: number
  isPayday: boolean
  quote: string | null
  equivalents: EquivalentCount[]
  wishes: WishProgress[]
  income: IncomeSplit
}

export interface SalarySummary {
  monthly: number
  daily: number
  hourly: number
  perSecond: number
  paidDays: number
  dailyHours: number
}

// ─────────────── 历史与应用信息 ───────────────

/** full（满勤）| partial（未满）| rest（休息）| leave（请假） */
export type DayStatus = 'full' | 'partial' | 'rest' | 'leave'

export interface DayRecord {
  date: string
  earned: number
  workSeconds: number
  overtimeSeconds: number
  status: DayStatus
  fishSeconds: number
  workappSeconds: number
  neutralSeconds: number
  sealed: boolean
}

export type AppCategory = 'work' | 'fish' | 'neutral'

export interface AppUsage {
  date: string
  process: string
  seconds: number
  otSeconds: number
  category: AppCategory
}

export interface ReleaseAsset {
  name: string
  size: number
  /** GitHub 提供的 "sha256:..." 校验值 */
  digest: string | null
  url: string
}

export interface ReleaseInfo {
  tag: string
  name: string
  url: string
  notes: string
  publishedAt: string
  assets: ReleaseAsset[]
  newer: boolean
}

/** 应用内更新的进度事件 */
export interface UpdateProgress {
  stage: 'checking' | 'downloading' | 'verifying' | 'installing' | 'up_to_date'
  percent: number
  version: string
}

export interface SyncResult {
  /** 网络时间 − 本机时间（毫秒） */
  offsetMs: number
  applied: boolean
}

export interface AppInfo {
  version: string
  portable: boolean
  dev: boolean
}

export interface ImportSummary {
  days: number
  apps: number
  exportedAt: string
}

export interface ToastMsg {
  title: string
  body: string
  kind: 'info' | 'update'
}
