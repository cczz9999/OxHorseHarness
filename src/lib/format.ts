// 格式化工具：金额、时长、日期。全部是纯函数，便于测试。
// 日期写法和紧凑金额的单位跟着界面语言走，所以这里会读当前语言。
import { currentLocale, t } from '../i18n'

const formatterCache = new Map<string, Intl.NumberFormat>()

/** 千分位跟随系统区域设置 */
export function formatNumber(value: number, decimals = 0): string {
  const key = String(decimals)
  let formatter = formatterCache.get(key)
  if (!formatter) {
    formatter = new Intl.NumberFormat(undefined, {
      minimumFractionDigits: decimals,
      maximumFractionDigits: decimals,
    })
    formatterCache.set(key, formatter)
  }
  return formatter.format(value)
}

interface CompactUnit {
  /** 数值达到多少就改用这一档 */
  limit: number
  /** 换算成这一档要除以多少 */
  scale: number
  digits: number
  suffix: string
}

/** 各语言的紧凑金额单位，从大到小。中文用"万 / 亿"，英文用 k / M */
const COMPACT_UNITS: Record<ReturnType<typeof currentLocale>, readonly [CompactUnit, CompactUnit]> = {
  'zh-CN': [
    { limit: 9999.5e4, scale: 1e8, digits: 2, suffix: '亿' },
    { limit: 1e4, scale: 1e4, digits: 1, suffix: '万' },
  ],
  'en-US': [
    { limit: 999.5e3, scale: 1e6, digits: 2, suffix: 'M' },
    { limit: 1e3, scale: 1e3, digits: 1, suffix: 'k' },
  ],
}

/**
 * 窄格子（日历、热力图）里的金额：中文写成 "1.2万" "3.45亿"，英文写成 "12k" "1.2M"，
 * 最多五六个字符，不会被省略号截掉。完整金额放在格子的提示里。
 */
export function formatCompactAmount(value: number): string {
  // 从大到小找第一个够得着的档：9999.5 万应该写成 "1亿"，而不是 "10000万"
  const hit = COMPACT_UNITS[currentLocale()].find((unit) => Math.abs(value) >= unit.limit)
  if (!hit) return String(Math.round(value))
  return `${Number((value / hit.scale).toFixed(hit.digits))}${hit.suffix}`
}

/** 带货币符号的金额 */
export function formatMoney(value: number, currency: string, decimals: number): string {
  return `${currency}${formatNumber(value, decimals)}`
}

export const pad2 = (n: number) => String(n).padStart(2, '0')

/** "HH:MM" → 当天第几分钟；写法非法时返回 null */
export function parseHm(text: string): number | null {
  const match = /^\s*(\d{1,2})\s*:\s*(\d{1,2})\s*$/.exec(text)
  if (!match) return null
  const h = Number(match[1])
  const m = Number(match[2])
  if (h > 24 || m > 59) return null
  return h * 60 + m
}

/** "YYYY-MM-DD" → 本地时区的当天零点 */
export function parseDate(text: string): Date {
  const [y, m, d] = text.split('-').map(Number)
  return new Date(y, m - 1, d)
}

export function toDateText(date: Date): string {
  return `${date.getFullYear()}-${pad2(date.getMonth() + 1)}-${pad2(date.getDate())}`
}

export function addDays(date: Date, days: number): Date {
  const next = new Date(date)
  next.setDate(next.getDate() + days)
  return next
}

/** 紧凑时长：2d3h、1h52m、52m、59s（语言无关，悬浮窗空间有限时用） */
export function formatDurationCompact(seconds: number): string {
  const s = Math.max(0, Math.floor(seconds))
  const d = Math.floor(s / 86400)
  const h = Math.floor((s % 86400) / 3600)
  const m = Math.floor((s % 3600) / 60)
  if (d > 0) return `${d}d${h}h`
  if (h > 0) return `${h}h${pad2(m)}m`
  if (m > 0) return `${m}m`
  return `${s}s`
}

/** 小时数：28800 → "8"，4500 → "1.25" */
export function formatHours(seconds: number): string {
  return String(Number((Math.max(0, seconds) / 3600).toFixed(2)))
}

/** 时长 → "1:32:10" / "32:10" */
export function formatClock(seconds: number): string {
  const s = Math.max(0, Math.floor(seconds))
  const h = Math.floor(s / 3600)
  const m = Math.floor((s % 3600) / 60)
  const sec = s % 60
  return h > 0 ? `${h}:${pad2(m)}:${pad2(sec)}` : `${m}:${pad2(sec)}`
}

/** 带年份的日期："2026-12-10" → "2026年12月10日"（英文 "12/10/2026"） */
export function formatDateLong(text: string): string {
  const [y, m, d] = text.split('-').map(Number)
  return t('format.dateLong', { y, m, d })
}

/** 不带年份的日期："2026-12-10" → "12月10日"（英文 "12/10"） */
export function formatDateShort(text: string): string {
  const [, m, d] = text.split('-').map(Number)
  return t('format.dateShort', { m, d })
}

/** 只说到月："2027-08-15" → "2027 年 8 月"（英文 "8/2027"） */
export function formatYearMonth(text: string): string {
  const [y, m] = text.split('-').map(Number)
  return t('format.yearMonth', { y, m })
}

/** 星期几："2026-12-10" → "周四"（英文 "Thu"） */
export function weekdayName(text: string): string {
  return t(`weekday.${parseDate(text).getDay()}`)
}

/** 0=周日 … 6=周六 → 1=周一 … 7=周日 */
export function isoWeekday(date: Date): number {
  const day = date.getDay()
  return day === 0 ? 7 : day
}

/**
 * 把格式化好的金额拆成一个个字符，供数字滚动组件使用。
 * "12,853.50" → 数字一位一项，符号（逗号、小数点）作为整体。
 */
export type Token = { type: 'digit' | 'symbol'; value: string }

export function tokenize(value: string): Token[] {
  return Array.from(value, (ch) => ({
    type: ch >= '0' && ch <= '9' ? ('digit' as const) : ('symbol' as const),
    value: ch,
  }))
}

/** 字节数 → "1.2 MB" */
export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes < 0) return '0 B'
  const units = ['B', 'KB', 'MB', 'GB']
  let value = bytes
  let index = 0
  while (value >= 1024 && index < units.length - 1) {
    value /= 1024
    index += 1
  }
  return `${index === 0 ? value : value.toFixed(1)} ${units[index]}`
}

/** 生成一个短 id（心愿单等本地列表用） */
export function uid(): string {
  return `${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 8)}`
}

/** 把数值限制在 [min, max]，并处理 NaN */
export function clamp(value: number, min: number, max: number): number {
  if (!Number.isFinite(value)) return min
  return Math.min(max, Math.max(min, value))
}
