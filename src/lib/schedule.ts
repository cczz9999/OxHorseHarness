// 排班规则的前端镜像：只用于日历上"预览"某一天默认是上班还是休息。
// 真正的计薪一律以 Rust 引擎为准，这里的逻辑改动时请同步 engine/mod.rs。
import type { Schedule } from '../api/types'
import { addDays, isoWeekday, parseDate, toDateText } from './format'

/** ISO 周号（周一为一周的第一天） */
export function isoWeek(date: Date): number {
  const thursday = new Date(date)
  const weekday = isoWeekday(date)
  thursday.setDate(thursday.getDate() + (4 - weekday))
  const january1 = new Date(thursday.getFullYear(), 0, 1)
  return Math.floor((thursday.getTime() - january1.getTime()) / (7 * 24 * 3600 * 1000)) + 1
}

function mondayOf(date: Date): Date {
  return addDays(date, 1 - isoWeekday(date))
}

/** 大小周：周六是否上班 */
function saturdayWorks(schedule: Schedule, date: Date): boolean {
  if (schedule.alternateAnchor) {
    const anchor = parseDate(schedule.alternateAnchor)
    const weeks = Math.round(
      (mondayOf(date).getTime() - mondayOf(anchor).getTime()) / (7 * 24 * 3600 * 1000),
    )
    return weeks % 2 === 0
  }
  return isoWeek(date) % 2 === 0
}

/** 按休息制度，这一天是否排了班（不看手动标记） */
export function patternWorks(schedule: Schedule, date: Date): boolean {
  const weekday = isoWeekday(date)
  switch (schedule.restSystem) {
    case 'custom':
      return true
    case 'alternate':
      return schedule.workdays.includes(weekday) && (weekday !== 6 || saturdayWorks(schedule, date))
    default:
      return schedule.workdays.includes(weekday)
  }
}

export type ResolvedDay = 'work' | 'rest' | 'leave'

/** 某一天最终是上班、休息还是请假（合并手动标记） */
export function resolveDay(schedule: Schedule, text: string): ResolvedDay {
  const override = schedule.dayOverrides[text]
  if (override === 'work') return 'work'
  if (override === 'rest') return 'rest'
  if (override === 'leave') return 'leave'
  return patternWorks(schedule, parseDate(text)) ? 'work' : 'rest'
}

/** 点击日历时的切换顺序：默认 → 请假 → 休息 → 回到默认（休息日的默认则只有 → 上班） */
export function nextOverride(schedule: Schedule, text: string): Schedule['dayOverrides'] {
  const current = schedule.dayOverrides[text] ?? null
  const patternWork = patternWorks(schedule, parseDate(text))
  const order: (Schedule['dayOverrides'][string] | null)[] = patternWork
    ? [null, 'leave', 'rest']
    : [null, 'work']
  const index = order.indexOf(current)
  const next = order[(index + 1) % order.length]
  const overrides = { ...schedule.dayOverrides }
  if (next === null) delete overrides[text]
  else overrides[text] = next
  return overrides
}

/** 导入未来尚未标记的日期，保留用户排班和已经产生的计薪记录。 */
export function unmarkedHolidays(
  schedule: Schedule,
  dates: Schedule['dayOverrides'],
  today: string,
): Schedule['dayOverrides'] {
  return Object.fromEntries(
    Object.entries(dates).filter(([date]) => date > today && !Object.hasOwn(schedule.dayOverrides, date)),
  )
}

/** 本周周六的日期 */
export function thisSaturday(today: string): string {
  const date = parseDate(today)
  return toDateText(addDays(date, 6 - isoWeekday(date)))
}
