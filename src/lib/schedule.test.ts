import { describe, expect, it } from 'vitest'

import { defaultSettings } from '../api/defaults'
import type { Schedule } from '../api/types'
import { isoWeek, nextOverride, patternWorks, resolveDay, thisSaturday, unmarkedHolidays } from './schedule'

function schedule(patch: Partial<Schedule> = {}): Schedule {
  return { ...defaultSettings().schedule, ...patch }
}

// 2026-12-10 是周四，12-12 周六，12-13 周日

describe('排班规则', () => {
  it('双休：周一到周五上班', () => {
    const s = schedule()
    expect(patternWorks(s, new Date(2026, 11, 10))).toBe(true)
    expect(patternWorks(s, new Date(2026, 11, 12))).toBe(false)
    expect(patternWorks(s, new Date(2026, 11, 13))).toBe(false)
  })

  it('大小周：周六隔周上班', () => {
    const s = schedule({
      restSystem: 'alternate',
      workdays: [1, 2, 3, 4, 5, 6],
      alternateAnchor: '2026-12-12',
    })
    expect(patternWorks(s, new Date(2026, 11, 12))).toBe(true)
    expect(patternWorks(s, new Date(2026, 11, 19))).toBe(false)
    expect(patternWorks(s, new Date(2026, 11, 26))).toBe(true)
    // 周日永远不上班
    expect(patternWorks(s, new Date(2026, 11, 13))).toBe(false)
  })

  it('自定义月休：默认每天都上班', () => {
    const s = schedule({ restSystem: 'custom' })
    expect(patternWorks(s, new Date(2026, 11, 13))).toBe(true)
    expect(patternWorks(s, new Date(2026, 11, 12))).toBe(true)
  })
})

describe('手动标记', () => {
  it('resolveDay 合并手动标记', () => {
    const s = schedule({ dayOverrides: { '2026-12-10': 'leave', '2026-12-12': 'work', '2026-12-11': 'rest' } })
    expect(resolveDay(s, '2026-12-10')).toBe('leave')
    expect(resolveDay(s, '2026-12-11')).toBe('rest')
    expect(resolveDay(s, '2026-12-12')).toBe('work')
    expect(resolveDay(s, '2026-12-13')).toBe('rest')
  })

  it('工作日点击循环：默认 → 请假 → 休息 → 默认', () => {
    const s = schedule()
    const step1 = nextOverride(s, '2026-12-10')
    expect(step1).toEqual({ '2026-12-10': 'leave' })
    const step2 = nextOverride({ ...s, dayOverrides: step1 }, '2026-12-10')
    expect(step2).toEqual({ '2026-12-10': 'rest' })
    const step3 = nextOverride({ ...s, dayOverrides: step2 }, '2026-12-10')
    expect(step3).toEqual({})
  })

  it('休息日点击循环：默认 → 上班 → 默认', () => {
    const s = schedule()
    const step1 = nextOverride(s, '2026-12-12')
    expect(step1).toEqual({ '2026-12-12': 'work' })
    expect(nextOverride({ ...s, dayOverrides: step1 }, '2026-12-12')).toEqual({})
  })

  it('切换某一天不影响其他日期的标记', () => {
    const s = schedule({ dayOverrides: { '2026-12-09': 'leave' } })
    expect(nextOverride(s, '2026-12-10')).toEqual({ '2026-12-09': 'leave', '2026-12-10': 'leave' })
  })
})

it('节假日导入保留历史和手动标记，重复导入没有改动', () => {
  const original = schedule({ dayOverrides: { '2027-01-02': 'leave' } })
  const dates = {
    '2026-12-25': 'rest',
    '2026-12-31': 'rest',
    '2027-01-01': 'rest',
    '2027-01-02': 'rest',
    '2027-01-31': 'work',
  } as const
  const added = unmarkedHolidays(original, dates, '2026-12-31')
  expect(added).toEqual({ '2027-01-01': 'rest', '2027-01-31': 'work' })

  const merged = { ...original, dayOverrides: { ...original.dayOverrides, ...added } }
  expect(resolveDay(merged, '2027-01-02')).toBe('leave')
  expect(resolveDay(merged, '2027-01-31')).toBe('work')
  expect(unmarkedHolidays(merged, dates, '2026-12-31')).toEqual({})
})

describe('周', () => {
  it('ISO 周号', () => {
    expect(isoWeek(new Date(2026, 0, 1))).toBe(1)
    expect(isoWeek(new Date(2026, 11, 10))).toBe(50)
  })

  it('本周周六', () => {
    expect(thisSaturday('2026-12-10')).toBe('2026-12-12')
    expect(thisSaturday('2026-12-12')).toBe('2026-12-12')
    // 周日：仍然属于同一个 ISO 周，本周六是前一天
    expect(thisSaturday('2026-12-13')).toBe('2026-12-12')
  })
})
