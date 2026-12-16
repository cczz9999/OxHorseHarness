/**
 * 浏览器预览用的假后端（非 Tauri 环境）。
 *
 * 只为在浏览器里调界面：用固定数字模拟各种状态，不实现任何计薪逻辑。
 * 通过 URL 参数切换预览状态：?win=float&state=overtime&form=mini
 * 再加 &stress=1 换成极端数据（超长名称、超长数字），用来检查界面会不会被撑破；
 * &audit=1 只开启溢出自检（数据照常），两者可以叠加。
 */
import { defaultSettings } from './defaults'
import type {
  AppInfo,
  AppUsage,
  DayRecord,
  HideMode,
  ManualMode,
  PaidFish,
  PeriodBriefs,
  SalarySummary,
  Settings,
  Snapshot,
  WorkState,
} from './types'


const params = new URLSearchParams(location.search)
/** night 是预览专用的状态：按"上班中"显示，但金额归属到明天 */
type PreviewState = WorkState | 'night'
const stateParam = (params.get('state') as PreviewState | null) ?? 'working'
const formParam = params.get('form')
const hideParam = params.get('hide') as HideMode | null
/** &lang=en-US 直接预览英文界面 */
const langParam = params.get('lang')

const stress = params.get('stress') === '1'
/** 是否开启溢出自检 */
const audit = stress || params.get('audit') === '1'
const LONG_APP = 'a-very-long-application-process-name-without-extension'
const LONG_QUOTE =
  '这是一条特别特别特别特别特别特别特别特别特别长的自定义语录，用来看悬浮窗上的语录会不会把卡片撑破。'

let settings = defaultSettings()
if (formParam === 'mini' || formParam === 'card') settings.display.form = formParam
if (hideParam) settings.privacy.hideMode = hideParam
if (langParam) settings.system.language = langParam
// 预览英文界面时，默认的等价换算物品和内置语录也换成英文的：真实应用里这两样本来就跟着语言走
const ENGLISH = langParam === 'en-US'
const EN_QUOTES = [
  'Every second you work brings you one second closer to quitting.',
  'The money will never run out, but it can be spent, slowly.',
  'Every line of code drops another coin in your pocket.',
]
if (ENGLISH) {
  settings.wish.equivalents = [
    { name: 'cups of coffee', unit: '', price: 30 },
    { name: 'bubble teas', unit: '', price: 20 },
    { name: 'burgers', unit: '', price: 25 },
    { name: 'movie tickets', unit: '', price: 50 },
    { name: 'hotpot dinners', unit: '', price: 150 },
    { name: 'lipsticks', unit: '', price: 300 },
    { name: 'plane tickets', unit: '', price: 800 },
    { name: 'Switch consoles', unit: '', price: 2099 },
  ]
}
if (stress) {
  // 都取界面允许的最大值：金额、小数位、货币符号、名称长度，以及最小的单价
  Object.assign(settings.salary, { amount: 100000000, currency: '人民币', decimals: 6 })
  settings.display.showItems = {
    date: true,
    time: true,
    lunar: true,
    rate: true,
    countdown: true,
    progress: true,
    monthTotal: true,
    periodTotal: true,
    payday: true,
    quote: true,
    equivalents: true,
    wish: true,
    character: true,
  }
  settings.monitor = {
    enabled: true,
    fishApps: ['bilibili', LONG_APP],
    workApps: ['code'],
    manual: 'auto',
  }
  settings.wish.equivalents.unshift({ name: '名字特别特别长的等价物品', unit: '超大杯装', price: 0.01 })
  settings.wish.items = [
    {
      id: 'stress-1',
      name: '攒钱换一台顶配笔记本电脑、机械键盘、新手机，然后请年假去旅行吃大餐'.padEnd(40, '！'),
      price: 100000000,
      basis: 'month',
    },
    { id: 'stress-2', name: '短愿望', price: 0.5, basis: 'today' },
  ]
}

const DAILY = stress ? 100000000 / 23 : 10000 / 23
/** 本月在今天之前已经赚到的 */
const MONTH_BEFORE = stress ? DAILY * 22 : 2608.7
const PLANNED = 28800
const PER_SECOND = DAILY / PLANNED
const started = Date.now()
const base = new Date()
base.setHours(14, 30, 0, 0)
let clock = base.getTime()

const tickListeners = new Set<(snap: Snapshot) => void>()
const settingsListeners = new Set<(settings: Settings) => void>()

setInterval(() => {
  clock += 1000
  if (tickListeners.size === 0) return
  const snap = snapshot()
  for (const fn of tickListeners) fn(snap)
}, 1000)

function dateText(d: Date): string {
  const p = (n: number) => String(n).padStart(2, '0')
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}`
}

function snapshot(): Snapshot {
  const elapsed = Math.floor((Date.now() - started) / 1000)
  const now = new Date(clock)
  const date = dateText(now)
  let work = 16200 + elapsed
  let overtime = 0
  let earned = 0
  let countdown: Snapshot['countdown'] = null
  let multiplier: number | null = null
  let nightShift = false

  switch (stateParam) {
    case 'lunch':
      work = 10800
      countdown = { kind: 'work_end', seconds: 19800 - elapsed }
      break
    case 'before':
      work = 0
      countdown = { kind: 'work_start', seconds: 3600 - elapsed }
      break
    case 'overtime':
      work = PLANNED
      overtime = 5400 + elapsed
      multiplier = 1.5
      countdown = { kind: 'overtime_end', seconds: 1800 }
      break
    case 'off':
      work = PLANNED
      break
    case 'rest':
    case 'leave':
      work = 0
      break
    case 'allday': {
      const dayStart = new Date(now)
      dayStart.setHours(0, 0, 0, 0)
      work = Math.floor((now.getTime() - dayStart.getTime()) / 1000)
      break
    }
    case 'night':
      nightShift = true
      work = 3600 + elapsed
      countdown = { kind: 'work_end', seconds: 25200 - elapsed }
      break
    default:
      countdown = { kind: 'work_end', seconds: Math.max(0, 12600 - elapsed) }
  }

  if (stateParam === 'allday') {
    earned = (work / 86400) * (10000 / 31)
  } else if (stateParam === 'overtime') {
    earned = DAILY + overtime * PER_SECOND * 1.5
  } else {
    earned = work * PER_SECOND
  }

  const dayTarget = stateParam === 'allday' ? 10000 / 31 : DAILY
  const dayCap = multiplier ? DAILY + 7200 * PER_SECOND * 1.5 : dayTarget
  const focusDate =
    nightShift && now.getHours() >= 22
      ? dateText(new Date(now.getTime() + 86400 * 1000))
      : date

  return {
    now: clock,
    date,
    focusDate,
    state: stateParam === 'night' ? 'working' : stateParam,
    nightShift,
    lunchPaid: settings.schedule.lunch.paid,
    earned,
    todayEarned: earned,
    todayWorkSeconds: work,
    todayOvertimeSeconds: overtime,
    dayTarget,
    dayCap,
    perSecond: PER_SECOND,
    perMinute: PER_SECOND * 60,
    hourly: DAILY / 8,
    daily: DAILY,
    workSeconds: work,
    plannedSeconds: stateParam === 'allday' ? 86400 : PLANNED,
    overtimeSeconds: overtime,
    overtimeMaxSeconds: multiplier ? 7200 : 0,
    overtimeMultiplier: multiplier,
    progress: stateParam === 'allday' ? work / 86400 : Math.min(1, work / PLANNED),
    countdown,
    schedule: { start: '09:00', end: '18:00', lunch: '12:00-13:00' },
    monthEarned: MONTH_BEFORE + earned,
    monthExpected: DAILY * 23,
    periodEarned: 434.78 + earned,
    periodExpected: 10000,
    periodStart: dateText(new Date(now.getTime() - 86400 * 1000)),
    periodDay: 2,
    periodLen: 31,
    nextPayday: dateText(new Date(now.getTime() + 86400 * 1000)),
    daysToPayday: 1,
    isPayday: false,
    quote: (stress
      ? [LONG_QUOTE]
      : ENGLISH
        ? EN_QUOTES
        : ['上一天班，就离辞职近一天。', '钱是赚不完的，但可以被慢慢花完。', '每敲一行代码，就有一枚硬币落入口袋。']
    )[Math.floor(now.getMinutes() / 10) % 3],
    equivalents: settings.wish.equivalents.map((e) => ({
      name: e.name,
      unit: e.unit,
      count: earned / e.price,
    })),
    wishes: settings.wish.items.map((w) => ({
      id: w.id,
      name: w.name,
      price: w.price,
      basis: w.basis,
      earned: w.basis === 'today' ? earned : MONTH_BEFORE + earned,
      progress: Math.min(1, (w.basis === 'today' ? earned : MONTH_BEFORE + earned) / Math.max(1, w.price)),
      eta: dateText(new Date(now.getTime() + 86400 * 1000 * 4)),
    })),
    income: {
      work: earned * 0.62,
      fish: earned * 0.08,
      overtime: overtime * PER_SECOND * 1.5,
      neutral: earned * 0.3,
    },
  }
}

function dailyRecords(from: string, to: string): DayRecord[] {
  const out: DayRecord[] = []
  const cursor = new Date(`${from}T00:00:00`)
  const end = new Date(`${to}T00:00:00`)
  while (cursor <= end) {
    const dow = cursor.getDay()
    const work = dow >= 1 && dow <= 5
    out.push({
      date: dateText(cursor),
      earned: work ? DAILY : 0,
      workSeconds: work ? PLANNED : 0,
      overtimeSeconds: 0,
      status: work ? 'full' : 'rest',
      fishSeconds: work ? 1800 : 0,
      workappSeconds: work ? PLANNED - 1800 : 0,
      neutralSeconds: 0,
      sealed: true,
    })
    cursor.setDate(cursor.getDate() + 1)
  }
  return out
}

const usageSample: AppUsage[] = [
  { date: '', process: 'code', seconds: 9300, otSeconds: 0, category: 'work' },
  { date: '', process: 'chrome', seconds: 4200, otSeconds: 300, category: 'fish' },
  { date: '', process: 'wechat', seconds: 2100, otSeconds: 0, category: 'neutral' },
  { date: '', process: 'excel', seconds: 1800, otSeconds: 0, category: 'work' },
  { date: '', process: 'bilibili', seconds: 1500, otSeconds: 600, category: 'fish' },
  { date: '', process: 'explorer', seconds: 600, otSeconds: 0, category: 'neutral' },
]
if (stress) {
  usageSample.unshift({
    date: '',
    process: LONG_APP,
    seconds: 12345,
    otSeconds: 6789,
    category: 'neutral',
  })
}

function download(name: string, content: string | Blob): void {
  const blob = typeof content === 'string' ? new Blob([content], { type: 'text/plain' }) : content
  const url = URL.createObjectURL(blob)
  const a = document.createElement('a')
  a.href = url
  a.download = name
  a.click()
  setTimeout(() => URL.revokeObjectURL(url), 1000)
}

function summary(): SalarySummary {
  return { monthly: DAILY * 23, daily: DAILY, hourly: DAILY / 8, perSecond: PER_SECOND, paidDays: 23, dailyHours: 8 }
}

/**
 * 假的 invoke：命令名与 Rust 端一致，返回固定的预览数据。
 * 未知命令一律返回 null，避免预览时报错。
 */
export function mockInvoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const done = <V,>(value: V) => Promise.resolve(value as unknown as T)
  switch (cmd) {
    case 'get_settings':
      return done(structuredClone(settings))
    case 'save_settings':
      settings = structuredClone(args?.settings as Settings)
      for (const fn of settingsListeners) fn(structuredClone(settings))
      return done(structuredClone(settings))
    case 'reset_settings':
      settings = defaultSettings()
      return done(structuredClone(settings))
    case 'ui_language':
      return done(ENGLISH ? 'en-US' : 'zh-CN')
    case 'get_snapshot':
      return done(snapshot())
    case 'salary_summary':
      return done(summary())
    case 'set_form':
      settings.display.form = args?.form as Settings['display']['form']
      for (const fn of settingsListeners) fn(structuredClone(settings))
      return done(null)
    case 'set_hide_mode':
      settings.privacy.hideMode = args?.mode as HideMode
      for (const fn of settingsListeners) fn(structuredClone(settings))
      return done(null)
    case 'toggle_click_through':
      settings.privacy.clickThrough = !settings.privacy.clickThrough
      for (const fn of settingsListeners) fn(structuredClone(settings))
      return done(settings.privacy.clickThrough)
    case 'set_manual_mode':
      settings.monitor.manual = args?.mode as ManualMode
      return done(null)
    case 'open_float_menu':
      for (const fn of menuListeners) fn({ x: Number(args?.x), y: Number(args?.y) })
      return done(null)
    case 'close_float_menu':
    case 'resize_float':
    case 'resize_menu':
      return done(null)
    case 'window_visible':
      // 浏览器预览里的窗口永远是"显示着"的
      return done(true)
    case 'get_daily': {
      const rows = dailyRecords(String(args?.from), String(args?.to))
      return done(rows)
    }
    case 'get_app_usage': {
      const date = String(args?.date)
      return done(usageSample.map((u) => ({ ...u, date })))
    }
    case 'get_app_usage_range':
      return done(usageSample.map((u) => ({ ...u, seconds: u.seconds * 5, otSeconds: u.otSeconds * 5 })))
    case 'paid_fish': {
      const seconds = usageSample
        .filter((u) => u.category === 'fish')
        .reduce((sum, u) => sum + u.seconds, 0)
      return done<PaidFish>({ seconds, income: seconds * PER_SECOND })
    }
    case 'take_yesterday_brief':
      return done(null)
    case 'take_period_briefs':
      // 预览里不自动弹战报：想看效果用统计页的"战报"按钮
      return done<PeriodBriefs>({ week: false, month: false })
    case 'write_text_file': {
      const path = String(args?.path)
      download(path.split(/[\\/]/).pop() ?? 'export.csv', String(args?.content ?? ''))
      return done(null)
    }
    case 'write_binary_file': {
      const path = String(args?.path)
      const bytes = new Uint8Array(args?.bytes as number[])
      download(path.split(/[\\/]/).pop() ?? 'image.png', new Blob([bytes]))
      return done(null)
    }
    case 'export_backup':
      download('oxhorse-backup.bin', 'mock backup')
      return done(1024)
    case 'pick_background':
      return Promise.reject('浏览器预览不支持自定义背景')
    case 'clear_background':
      settings.display.background = { ...settings.display.background, kind: 'none', file: '' }
      return done(null)
    case 'app_info':
      return done<AppInfo>({ version: '0.1.0-preview', portable: false, dev: true })
    case 'sync_time_now':
      return done({ offsetMs: 320, applied: false })
    case 'read_log_tail':
      return done('2026-12-10 14:30:00 [INFO ] [app] 启动 v0.1.0-preview')
    case 'check_update_now':
      return Promise.reject('浏览器预览不支持检查更新')
    case 'fetch_holidays':
      return Promise.reject('请在 Windows 应用中导入节假日')
    case 'install_update_now':
      return Promise.reject('浏览器预览不支持应用内更新')
    case 'open_external':
      window.open(String(args?.target), '_blank')
      return done(null)
    default:
      return done(null)
  }
}

export function mockOnTick(fn: (snap: Snapshot) => void): () => void {
  tickListeners.add(fn)
  return () => tickListeners.delete(fn)
}

export function mockOnSettings(fn: (settings: Settings) => void): () => void {
  settingsListeners.add(fn)
  return () => settingsListeners.delete(fn)
}

const menuListeners = new Set<(pos: { x: number; y: number }) => void>()

export function mockOnMenu(fn: (pos: { x: number; y: number }) => void): () => void {
  menuListeners.add(fn)
  return () => menuListeners.delete(fn)
}

// 极端数据模式顺带启动溢出自检：有内容伸出盒子就在页面上画红框；
// window.__oxhorseWhy(元素) 可以进一步查出是谁把它撑宽的
if (audit) {
  void import('./overflowAudit').then((tool) => {
    tool.startOverflowAudit()
    ;(window as unknown as { __oxhorseWhy?: typeof tool.widestInside }).__oxhorseWhy = tool.widestInside
  })
}
