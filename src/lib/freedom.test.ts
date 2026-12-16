import { describe, expect, it } from 'vitest'

import { addMonths, freedomPlan } from './freedom'

const today = '2026-12-15'

describe('裸辞倒计时', () => {
  it('目标没填时没有计划', () => {
    expect(freedomPlan({ target: 0, saved: 3000, monthly: 1000 }, today)).toBeNull()
  })

  it('按每月能存算出还要攒几个整月，不足一个月也算一个月', () => {
    const plan = freedomPlan({ target: 100000, saved: 30000, monthly: 5000 }, today)!
    expect(plan).toMatchObject({ progress: 0.3, left: 70000, done: false, months: 14 })
    expect(plan.date).toBe('2028-02-15')
    // 还差 4000、每月能存 5000：不足一个月，仍然算一个月
    expect(freedomPlan({ target: 100000, saved: 96000, monthly: 5000 }, today)!.months).toBe(1)
  })

  it('已经攒够了', () => {
    const plan = freedomPlan({ target: 100000, saved: 120000, monthly: 0 }, today)!
    expect(plan).toMatchObject({ progress: 1, left: 0, done: true, months: 0 })
    expect(plan.date).toBe(today)
  })

  it('每月能存没填时算不出日期', () => {
    const plan = freedomPlan({ target: 100000, saved: 30000, monthly: 0 }, today)!
    expect(plan).toMatchObject({ progress: 0.3, left: 70000, done: false, months: null, date: null })
  })

  it('加月份时月末不会翻过去', () => {
    expect(addMonths('2026-12-31', 1)).toBe('2027-01-31')
    expect(addMonths('2027-01-31', 1)).toBe('2027-02-28')
    expect(addMonths('2026-02-28', 12)).toBe('2027-02-28')
    expect(addMonths('2026-12-15', 0)).toBe('2026-12-15')
  })
})
