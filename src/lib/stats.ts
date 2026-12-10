// 统计与日历的纯计算：周/月汇总、热力图分类、月历网格、CSV 导出。
import type { DayRecord } from '../api/types'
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

/** 历史收入导出：附带工时，可用来核对考勤 */
export function dailyToCsv(records: DayRecord[]): string {
  const statusText: Record<string, string> = {
    full: '满勤',
    partial: '未满',
    rest: '休息',
    leave: '请假',
  }
  return toCsv(
    ['日期', '收入', '计薪小时', '加班小时', '状态', '摸鱼分钟', '搬砖分钟', '中性分钟'],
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
  const categoryText: Record<string, string> = { work: '搬砖', fish: '摸鱼', neutral: '中性' }
  return toCsv(
    ['应用', '分类', '正常计薪分钟', '加班分钟'],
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
