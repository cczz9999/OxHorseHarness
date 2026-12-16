import { describe, expect, it } from 'vitest'

import type { AppCategory, AppUsage, DayRecord } from '../api/types'
import {
  barColors,
  bestEquivalence,
  classifyDay,
  dailyToCsv,
  equivalenceParams,
  fishSeconds,
  monthGrid,
  monthRange,
  pickEquivalence,
  previousMonthRange,
  previousWeekRange,
  rangeBefore,
  roundCount,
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

describe('排行配色', () => {
  const names = ['code', 'chrome', 'wechat', 'excel', 'bilibili', 'explorer', 'idea', 'typora', 'feishu']
  const colorOf = (list: string[], name: string) =>
    barColors(list.map((process) => ({ process }))).get(name)

  it('颜色下标都在循环配色范围内', () => {
    for (const name of names) {
      const index = colorOf(names, name)!
      expect(index).toBeGreaterThanOrEqual(0)
      expect(index).toBeLessThan(8)
    }
  })

  it('排名变了颜色也不变（前提是相邻的应用没有撞色）', () => {
    // 只留哈希互不相同的几个应用：它们谁挨着谁都不会撞色，怎么排都该是同一个颜色
    const unique = names.filter(
      (a, i) => i === names.findIndex((b) => colorOf([b], b) === colorOf([a], a)),
    )
    expect(unique.length).toBeGreaterThan(3)
    const reversed = [...unique].reverse()
    for (const name of unique) expect(colorOf(reversed, name)).toBe(colorOf(unique, name))
  })

  it('相邻两行不撞色', () => {
    const indexes = names.map((name) => colorOf(names, name)!)
    indexes.slice(1).forEach((index, i) => expect(index).not.toBe(indexes[i]))
  })

  it('行数不超过配色数时，每行的颜色都不一样', () => {
    const short = names.slice(0, 6)
    const indexes = new Set(short.map((name) => colorOf(short, name)))
    expect(indexes.size).toBe(6)
  })

  it('哈希撞上时后一行会让开一个颜色', () => {
    const pool = Array.from({ length: 60 }, (_, i) => `app${i}`)
    const pair = pool.flatMap((a, i) =>
      pool.slice(i + 1).filter((b) => colorOf([a], a) === colorOf([b], b)).map((b) => [a, b] as const),
    )[0]
    expect(pair).toBeDefined()
    const [a, b] = pair!
    const alone = colorOf([b], b)!
    expect(colorOf([a, b], b)).toBe((alone + 1) % 8)
  })
})

describe('带薪摸鱼', () => {
  const usage = (process: string, seconds: number, otSeconds: number, category: AppCategory): AppUsage => ({
    date: '2026-12-10',
    process,
    seconds,
    otSeconds,
    category,
  })
  const items = [
    { name: '奶茶', unit: '杯', price: 20 },
    { name: '电影票', unit: '张', price: 50 },
    { name: 'Switch', unit: '台', price: 2099 },
  ]

  it('只算摸鱼应用在正常计薪时段的秒数', () => {
    const total = fishSeconds([
      usage('chrome', 1200, 300, 'fish'),
      usage('code', 9000, 0, 'work'),
      usage('bilibili', 600, 0, 'fish'),
    ])
    expect(total).toBe(1800)
    expect(fishSeconds([])).toBe(0)
  })

  it('换得起的里面挑数量最多的，数量留一位小数', () => {
    expect(bestEquivalence(65, items)).toEqual({ name: '奶茶', unit: '杯', count: 3.25 })
    expect(roundCount(bestEquivalence(65, items)!.count)).toBe(3.3)
  })

  it('都换不起时给出最接近的那件', () => {
    expect(bestEquivalence(4, items)?.name).toBe('奶茶')
  })

  it('没有有效单价的物品时没有结果', () => {
    expect(bestEquivalence(100, [{ name: '白送', unit: '份', price: 0 }])).toBeNull()
    expect(bestEquivalence(100, [])).toBeNull()
  })

  it('算好数量的清单里也是同一个挑法', () => {
    const counted = [
      { name: '奶茶', unit: '杯', count: 3.25 },
      { name: 'Switch', unit: '台', count: 0.03 },
      { name: '咖啡', unit: '杯', count: 3.25 },
    ]
    expect(pickEquivalence(counted)).toEqual({ name: '奶茶', unit: '杯', count: 3.25 })
    expect(pickEquivalence([{ name: 'Switch', unit: '台', count: 0.03 }])?.name).toBe('Switch')
    expect(pickEquivalence([])).toBeNull()
    // 句子里要填的三样：数量已经取整
    expect(equivalenceParams(counted[0])).toEqual({ count: 3.3, unit: '杯', name: '奶茶' })
  })

  it('上了两位数就取整', () => {
    expect(roundCount(12.4)).toBe(12)
    expect(roundCount(9.96)).toBe(10)
  })
})

describe('战报的日期范围', () => {
  it('上一个完整的星期是上周一到上周日，周内任何一天算出来都一样', () => {
    expect(previousWeekRange('2026-12-14')).toEqual({ from: '2026-12-07', to: '2026-12-13' })
    expect(previousWeekRange('2026-12-20')).toEqual({ from: '2026-12-07', to: '2026-12-13' })
    expect(previousWeekRange('2027-01-01')).toEqual({ from: '2026-12-21', to: '2026-12-27' })
  })

  it('上一个完整的自然月', () => {
    expect(previousMonthRange('2026-12-15')).toEqual({ from: '2026-11-01', to: '2026-11-30' })
    expect(previousMonthRange('2027-01-01')).toEqual({ from: '2026-12-01', to: '2026-12-31' })
  })

  it('周报的对比期整体往前挪一个星期', () => {
    expect(rangeBefore({ from: '2026-12-14', to: '2026-12-16' }, 'week')).toEqual({ from: '2026-12-07', to: '2026-12-09' })
    expect(rangeBefore({ from: '2026-12-07', to: '2026-12-13' }, 'week')).toEqual({ from: '2026-11-30', to: '2026-12-06' })
  })

  it('整个月的月报对比上一个自然月；不满一个月的对比紧挨在前面、天数相同的一段', () => {
    expect(rangeBefore({ from: '2026-12-01', to: '2026-12-31' }, 'month')).toEqual({ from: '2026-11-01', to: '2026-11-30' })
    expect(rangeBefore({ from: '2027-01-01', to: '2027-01-31' }, 'month')).toEqual({ from: '2026-12-01', to: '2026-12-31' })
    expect(rangeBefore({ from: '2026-12-01', to: '2026-12-10' }, 'month')).toEqual({ from: '2026-11-21', to: '2026-11-30' })
  })
})
