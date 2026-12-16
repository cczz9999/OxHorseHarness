// 裸辞倒计时：离"随时可以走"还有多远。全部是纯函数，便于测试。
import { parseDate, toDateText } from './format'

export interface FreedomInput {
  /** 目标存款 */
  target: number
  /** 已经攒了 */
  saved: number
  /** 每月能存 */
  monthly: number
}

export interface FreedomPlan {
  /** 已经攒的占目标的比例，0–1 */
  progress: number
  /** 还差多少钱 */
  left: number
  /** 已经攒够了 */
  done: boolean
  /** 还要攒几个整月。攒够了是 0；"每月能存"没填而还差钱时算不出来，是 null */
  months: number | null
  /** 按这个速度攒够的那一天 */
  date: string | null
}

/**
 * 算出倒计时的各项数字。目标没填（≤ 0）时返回 null，由界面显示引导。
 *
 * @param today 今天的日期（YYYY-MM-DD），留空取系统时间
 */
export function freedomPlan(
  { target, saved, monthly }: FreedomInput,
  today = toDateText(new Date()),
): FreedomPlan | null {
  if (!(target > 0)) return null
  const left = Math.max(0, target - saved)
  const done = left <= 0
  // 不足一个月也算一个月：说的是"再撑过几个发薪日"，不是精确到天
  const months = done ? 0 : monthly > 0 ? Math.ceil(left / monthly) : null
  return {
    progress: done ? 1 : Math.min(1, Math.max(0, saved / target)),
    left,
    done,
    months,
    date: months === null ? null : addMonths(today, months),
  }
}

/** n 个月后的同一天。先挪到当月 1 号再加月份，31 号加一个月才不会翻到下下个月去 */
export function addMonths(dateText: string, months: number): string {
  const base = parseDate(dateText)
  const day = base.getDate()
  const result = new Date(base.getFullYear(), base.getMonth() + months, 1)
  const lastDay = new Date(result.getFullYear(), result.getMonth() + 1, 0).getDate()
  result.setDate(Math.min(day, lastDay))
  return toDateText(result)
}
