import { describe, expect, it } from 'vitest'

import type { DayRecord } from '../api/types'
import {
  classifyDay,
  dailyToCsv,
  monthGrid,
  monthRange,
  summarize,
  usageToCsv,
  weekRange,
} from './stats'

function record(date: string, patch: Partial<DayRecord> = {}): DayRecord {
  return {
    date,
    earned: 400,
    workSeconds: 28800,
    overtimeSeconds: 0,
    status: 'full',
    fishSeconds: 0,
    workappSeconds: 0,
    neutralSeconds: 0,
    sealed: true,
    ...patch,
  }
}

describe('周/月汇总', () => {
  it('累计收入、平均日薪、满勤天数', () => {
    const summary = summarize([
      record('2026-12-07'),
      record('2026-12-08', { earned: 200, status: 'partial' }),
      record('2026-12-09', { earned: 0, workSeconds: 0, status: 'rest' }),
    ])
    expect(summary.earned).toBe(600)
    expect(summary.days).toBe(2)
    expect(summary.fullDays).toBe(1)
    expect(summary.avgDaily).toBe(300)
    expect(summary.workSeconds).toBe(57600)
  })

  it('空列表', () => {
    const summary = summarize([])
    expect(summary.earned).toBe(0)
    expect(summary.avgDaily).toBe(0)
  })
})

describe('时间范围', () => {
  it('本周从周一开始到今天', () => {
    // 2026-12-10 是周四
    expect(weekRange('2026-12-10')).toEqual({ from: '2026-12-07', to: '2026-12-10' })
    // 周一当天
    expect(weekRange('2026-12-07')).toEqual({ from: '2026-12-07', to: '2026-12-07' })
    // 周日
    expect(weekRange('2026-12-13')).toEqual({ from: '2026-12-07', to: '2026-12-13' })
  })

  it('自然月', () => {
    expect(monthRange(2026, 12)).toEqual({ from: '2026-12-01', to: '2026-12-31' })
    expect(monthRange(2027, 2)).toEqual({ from: '2027-02-01', to: '2027-02-28' })
  })
})

describe('月历网格', () => {
  it('从周一开始，固定 42 格', () => {
    const grid = monthGrid(2026, 12)
    expect(grid).toHaveLength(42)
    // 2026-12-01 是周二，所以第一格是 11-30
    expect(grid[0]).toEqual({ date: '2026-11-30', day: 30, inMonth: false })
    expect(grid[1]).toEqual({ date: '2026-12-01', day: 1, inMonth: true })
    expect(grid.filter((cell) => cell.inMonth)).toHaveLength(31)
  })
})

describe('热力图分类', () => {
  const today = '2026-12-10'

  it('未来、今天、无记录', () => {
    expect(classifyDay(undefined, '2026-12-11', today)).toBe('future')
    expect(classifyDay(undefined, today, today)).toBe('today')
    expect(classifyDay(undefined, '2026-12-08', today)).toBe('rest')
  })

  it('休息与请假', () => {
    expect(classifyDay(record('2026-12-08', { status: 'rest', earned: 0 }), '2026-12-08', today)).toBe('rest')
    expect(classifyDay(record('2026-12-08', { status: 'leave', earned: 0 }), '2026-12-08', today)).toBe('leave')
  })

  it('摸鱼占比达到 40% 算摸鱼日', () => {
    const fish = record('2026-12-08', { fishSeconds: 4000, workappSeconds: 5000, neutralSeconds: 1000 })
    expect(classifyDay(fish, '2026-12-08', today)).toBe('fish')
    const focused = record('2026-12-08', { fishSeconds: 1000, workappSeconds: 8000, neutralSeconds: 1000 })
    expect(classifyDay(focused, '2026-12-08', today)).toBe('full')
  })

  it('未满勤且没有摸鱼数据', () => {
    expect(classifyDay(record('2026-12-08', { status: 'partial' }), '2026-12-08', today)).toBe('partial')
    expect(classifyDay(record(today, { status: 'partial' }), today, today)).toBe('today')
  })
})

describe('CSV 导出', () => {
  it('带 BOM、表头，分钟数取整', () => {
    const csv = dailyToCsv([
      record('2026-12-08', { fishSeconds: 125, workappSeconds: 60, neutralSeconds: 0 }),
    ])
    expect(csv.charCodeAt(0)).toBe(0xfeff)
    const lines = csv.slice(1).split('\r\n')
    expect(lines[0]).toBe('日期,收入,计薪小时,加班小时,状态,摸鱼分钟,搬砖分钟,中性分钟')
    expect(lines[1]).toBe('2026-12-08,400.00,8.00,0.00,满勤,2,1,0')
  })

  it('含逗号和引号的字段会被转义', () => {
    const csv = usageToCsv([{ process: 'a,b"c', seconds: 60, otSeconds: 0, category: 'fish' }])
    expect(csv).toContain('"a,b""c",摸鱼,1,0')
  })
})
