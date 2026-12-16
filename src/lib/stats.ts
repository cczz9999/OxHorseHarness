// 统计与日历的纯计算：周/月汇总、热力图分类、月历网格、CSV 导出。
import type { AppUsage, DayRecord } from '../api/types'
import { noun, t } from '../i18n'
import { addDays, isoWeekday, parseDate, toDateText } from './format'

export interface RangeSummary {
  /** 累计收入 */
  earned: number
  /** 有收入的天数 */
  days: number
  /** 满勤天数 */
  fullDays: number
  /** 平均日薪（按有收入的天数） */
  avgDaily: number
  workSeconds: number
  overtimeSeconds: number
}

export function summarize(records: DayRecord[]): RangeSummary {
  const summary: RangeSummary = {
    earned: 0,
    days: 0,
    fullDays: 0,
    avgDaily: 0,
    workSeconds: 0,
    overtimeSeconds: 0,
  }
  for (const record of records) {
    summary.earned += record.earned
    summary.workSeconds += record.workSeconds
    summary.overtimeSeconds += record.overtimeSeconds
    if (record.status === 'full') summary.fullDays += 1
    if (record.earned > 0) summary.days += 1
  }
  summary.avgDaily = summary.days > 0 ? summary.earned / summary.days : 0
  return summary
}

/** "本周"从周一开始，到今天为止 */
export function weekRange(today: string): { from: string; to: string } {
  const date = parseDate(today)
  return { from: toDateText(addDays(date, 1 - isoWeekday(date))), to: today }
}

/** 整个自然月 */
export function monthRange(year: number, month: number): { from: string; to: string } {
  const pad = (n: number) => String(n).padStart(2, '0')
  const last = new Date(year, month, 0).getDate()
  return { from: `${year}-${pad(month)}-01`, to: `${year}-${pad(month)}-${pad(last)}` }
}

/** 上一个完整的星期：上周一到上周日 */
export function previousWeekRange(today: string): { from: string; to: string } {
  const date = parseDate(today)
  const monday = addDays(date, 1 - isoWeekday(date))
  return { from: toDateText(addDays(monday, -7)), to: toDateText(addDays(monday, -1)) }
}

/** 上一个完整的自然月 */
export function previousMonthRange(today: string): { from: string; to: string } {
  const date = parseDate(today)
  // getMonth() 从 0 数：0 是一月，上个月要落到前一年的十二月
  return date.getMonth() === 0
    ? monthRange(date.getFullYear() - 1, 12)
    : monthRange(date.getFullYear(), date.getMonth())
}

/**
 * 战报用来做对比的上一期。
 * 周报整体往前挪一个星期（"本周到周三"对比的是"上周一到周三"，才公平）；
 * 整个自然月的月报对比上一个自然月；其余的对比紧挨在前面、天数相同的一段。
 */
export function rangeBefore(
  range: { from: string; to: string },
  kind: 'week' | 'month',
): { from: string; to: string } {
  const from = parseDate(range.from)
  const to = parseDate(range.to)
  if (kind === 'week') {
    return { from: toDateText(addDays(from, -7)), to: toDateText(addDays(to, -7)) }
  }
  if (from.getDate() === 1 && toDateText(addDays(to, 1)).endsWith('-01')) {
    return previousMonthRange(range.from)
  }
  const length = Math.round((to.getTime() - from.getTime()) / 86400000) + 1
  return { from: toDateText(addDays(from, -length)), to: toDateText(addDays(from, -1)) }
}

export interface CalendarCell {
  date: string
  day: number
  /** 是否属于当前显示的月份 */
  inMonth: boolean
}

/** 月历网格：从周一开始，固定 6 行 42 格 */
export function monthGrid(year: number, month: number): CalendarCell[] {
  const first = new Date(year, month - 1, 1)
  const offset = isoWeekday(first) - 1
  const start = addDays(first, -offset)
  return Array.from({ length: 42 }, (_, index) => {
    const date = addDays(start, index)
    return { date: toDateText(date), day: date.getDate(), inMonth: date.getMonth() === month - 1 }
  })
}

/** 热力图分类：满勤 / 摸鱼 / 未满 / 休息 / 请假 / 未来 */
export type Heat = 'future' | 'today' | 'full' | 'fish' | 'partial' | 'rest' | 'leave'

/** 摸鱼时长占已记录时长的比例达到这个值就算"摸鱼日" */
const FISH_RATIO = 0.4

export function classifyDay(record: DayRecord | undefined, date: string, today: string): Heat {
  if (date > today) return 'future'
  if (!record) return date === today ? 'today' : 'rest'
  if (record.status === 'rest') return 'rest'
  if (record.status === 'leave') return 'leave'
  const tracked = record.fishSeconds + record.workappSeconds + record.neutralSeconds
  if (tracked > 0 && record.fishSeconds / tracked >= FISH_RATIO) return 'fish'
  if (record.status === 'full') return 'full'
  return date === today ? 'today' : 'partial'
}

function csvCell(value: string | number): string {
  const text = String(value)
  return /[",\n]/.test(text) ? `"${text.replace(/"/g, '""')}"` : text
}

function toCsv(header: string[], rows: (string | number)[][]): string {
  // 开头带 BOM，Excel 才能正确识别中文
  const lines = [header, ...rows].map((row) => row.map(csvCell).join(','))
  // 用码点写 BOM，避免源码里出现看不见的字符
  return String.fromCharCode(0xfeff) + lines.join('\r\n')
}

/** 历史收入导出：附带工时，可用来核对考勤。表头和状态跟界面语言走 */
export function dailyToCsv(records: DayRecord[]): string {
  const statusText: Record<string, string> = {
    full: t('stats.status.full'),
    partial: t('stats.status.partial'),
    rest: t('stats.status.rest'),
    leave: t('stats.status.leave'),
  }
  return toCsv(
    t('csv.dailyColumns').split(','),
    records.map((r) => [
      r.date,
      r.earned.toFixed(2),
      (r.workSeconds / 3600).toFixed(2),
      (r.overtimeSeconds / 3600).toFixed(2),
      statusText[r.status] ?? r.status,
      Math.round(r.fishSeconds / 60),
      Math.round(r.workappSeconds / 60),
      Math.round(r.neutralSeconds / 60),
    ]),
  )
}

export function usageToCsv(
  rows: { process: string; seconds: number; otSeconds: number; category: string }[],
): string {
  const categoryText: Record<string, string> = {
    work: t('monitor.cat.work'),
    fish: t('monitor.cat.fish'),
    neutral: t('monitor.cat.neutral'),
  }
  return toCsv(
    t('csv.usageColumns').split(','),
    rows.map((r) => [
      r.process,
      categoryText[r.category] ?? r.category,
      Math.round(r.seconds / 60),
      Math.round(r.otSeconds / 60),
    ]),
  )
}

// ─────────────── 排行条形图的配色 ───────────────

/** 循环配色的个数（对应样式里的 --chart-1 … --chart-8） */
export const BAR_COLORS = 8

/**
 * 给排行的每一行定一个颜色下标（从 0 起），返回"应用名 → 下标"。
 * 以应用名的哈希为底，排名变了颜色也基本不动。撞色时往后顺延：
 * 行数不超过配色数时每个应用都分到不同的颜色，更多之后只保证相邻两行不同。
 */
export function barColors(rows: { process: string }[]): Map<string, number> {
  const colors = new Map<string, number>()
  // 是否要求整份排行里颜色都不重复
  const distinct = rows.length <= BAR_COLORS
  const used = new Set<number>()
  let previous = -1
  for (const { process } of rows) {
    if (colors.has(process)) continue
    let index = hash(process) % BAR_COLORS
    for (let step = 0; step < BAR_COLORS && (distinct ? used.has(index) : index === previous); step += 1) {
      index = (index + 1) % BAR_COLORS
    }
    colors.set(process, index)
    used.add(index)
    previous = index
  }
  return colors
}

function hash(text: string): number {
  let value = 0
  for (const ch of text) value = (value * 31 + (ch.codePointAt(0) ?? 0)) >>> 0
  return value
}

// ─────────────── 带薪摸鱼 ───────────────

/** 摸鱼类应用在正常计薪时段里一共用了多久（秒）。加班时段的秒数不算：那时所有人都在加班 */
export function fishSeconds(usage: AppUsage[]): number {
  return usage
    .filter((item) => item.category === 'fish')
    .reduce((sum, item) => sum + item.seconds, 0)
}

export interface Equivalence {
  name: string
  unit: string
  count: number
}

/**
 * 已经算好数量的清单里挑一件：换得起的里面数量最多的那件，都换不起就在全部里面挑数量最多的。
 * 悬浮卡片的"相当于 N 杯奶茶"和带薪摸鱼的"够买 N 杯奶茶"是同一个挑法。
 */
export function pickEquivalence(counted: Equivalence[]): Equivalence | null {
  if (!counted.length) return null
  const affordable = counted.filter((item) => item.count >= 1)
  const list = affordable.length ? affordable : counted
  return [...list].sort((a, b) => b.count - a.count || b.name.localeCompare(a.name))[0]
}

/** 一笔钱最够换哪一样东西 */
export function bestEquivalence(
  amount: number,
  items: { name: string; unit: string; price: number }[],
): Equivalence | null {
  return pickEquivalence(
    items
      .filter((item) => item.price > 0)
      .map((item) => ({ name: item.name, unit: item.unit, count: amount / item.price })),
  )
}

/** 等价数量留一位小数；上了两位数就取整 */
export function roundCount(count: number): number {
  return count >= 10 ? Math.round(count) : Math.round(count * 10) / 10
}

/**
 * 填进"相当于 {count} {unit}{name}"的三样。
 * `count` 是要显示出来的数量：英文里正好是 1 时，物品的名字跟着改成单数。
 */
export function equivalenceParams(
  best: Equivalence,
  count = roundCount(best.count),
): { count: number; unit: string; name: string } {
  return { count, unit: best.unit, name: noun(best.name, count) }
}
