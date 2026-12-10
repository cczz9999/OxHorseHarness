/**
 * 浏览器预览用的假后端（非 Tauri 环境）。
 *
 * 只为在浏览器里调界面：用固定数字模拟各种状态，不实现任何计薪逻辑。
 * 通过 URL 参数切换预览状态：?win=float&state=overtime&form=mini
 */
import { defaultSettings } from './defaults'
import type {
  AppInfo,
  AppUsage,
  DayRecord,
  HideMode,
  ManualMode,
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

let settings = defaultSettings()
if (formParam === 'mini' || formParam === 'card') settings.display.form = formParam
if (hideParam) settings.privacy.hideMode = hideParam

const DAILY = 10000 / 23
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
    monthEarned: 2608.7 + earned,
    monthExpected: 10000,
    periodEarned: 434.78 + earned,
    periodExpected: 10000,
    periodStart: dateText(new Date(now.getTime() - 86400 * 1000)),
    periodDay: 2,
    periodLen: 31,
    nextPayday: dateText(new Date(now.getTime() + 86400 * 1000)),
    daysToPayday: 1,
    isPayday: false,
    quote: ['上一天班，就离辞职近一天。', '钱是赚不完的，但可以被慢慢花完。', '每敲一行代码，就有一枚硬币落入口袋。'][
      Math.floor(now.getMinutes() / 10) % 3
    ],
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
      earned: w.basis === 'today' ? earned : 2608.7 + earned,
      progress: Math.min(1, (w.basis === 'today' ? earned : 2608.7 + earned) / Math.max(1, w.price)),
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
  return { monthly: 10000, daily: DAILY, hourly: DAILY / 8, perSecond: PER_SECOND, paidDays: 23, dailyHours: 8 }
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
    case 'take_yesterday_brief':
      return done(null)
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
      settings.display.background = { kind: 'none', file: '' }
      return done(null)
    case 'app_info':
      return done<AppInfo>({ version: '0.1.0-preview', portable: false, dev: true })
    case 'sync_time_now':
      return done({ offsetMs: 320, applied: false })
    case 'read_log_tail':
      return done('2026-12-10 14:30:00 [INFO ] [app] 启动 v0.1.0-preview')
    case 'check_update_now':
      return Promise.reject('浏览器预览不支持检查更新')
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
