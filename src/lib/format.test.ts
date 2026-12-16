import { afterEach, describe, expect, it } from 'vitest'

import { setLang } from '../i18n/index'
import {
  addDays,
  clamp,
  formatBytes,
  formatClock,
  formatCompactAmount,
  formatDateLong,
  formatDateShort,
  formatDurationCompact,
  formatHours,
  formatMoney,
  formatNumber,
  formatYearMonth,
  isoWeekday,
  parseDate,
  parseHm,
  toDateText,
  tokenize,
  weekdayName,
} from './format'

describe('金额格式化', () => {
  it('千分位与小数位跟随系统区域设置', () => {
    const expected = new Intl.NumberFormat(undefined, {
      minimumFractionDigits: 2,
      maximumFractionDigits: 2,
    }).format(1234567.891)
    expect(formatMoney(1234567.891, '¥', 2)).toBe(`¥${expected}`)
    expect(formatNumber(12, 0)).toBe('12')
    expect(formatNumber(0.5, 3)).toMatch(/^0[.,]500$/)
  })

  it('货币符号可以是任意字符', () => {
    expect(formatMoney(9, '$', 0)).toBe('$9')
  })
})

describe('时长格式化', () => {
  it('紧凑写法：1h02m、52m、59s、1d1h', () => {
    expect(formatDurationCompact(3720)).toBe('1h02m')
    expect(formatDurationCompact(3150)).toBe('52m')
    expect(formatDurationCompact(59)).toBe('59s')
    expect(formatDurationCompact(90000)).toBe('1d1h')
    expect(formatDurationCompact(-5)).toBe('0s')
  })

  it('小时数去掉多余的零', () => {
    expect(formatHours(28800)).toBe('8')
    expect(formatHours(4500)).toBe('1.25')
    expect(formatHours(0)).toBe('0')
  })

  it('时钟写法', () => {
    expect(formatClock(5530)).toBe('1:32:10')
    expect(formatClock(1930)).toBe('32:10')
  })
})

describe('时间与日期', () => {
  it('解析 HH:MM', () => {
    expect(parseHm('09:00')).toBe(540)
    expect(parseHm('9:5')).toBe(545)
    expect(parseHm('25:00')).toBeNull()
    expect(parseHm('12:60')).toBeNull()
    expect(parseHm('abc')).toBeNull()
  })

  it('日期工具', () => {
    // 2026-12-10 是周四
    expect(weekdayName('2026-12-10')).toBe('周四')
    expect(isoWeekday(parseDate('2026-12-10'))).toBe(4)
    expect(isoWeekday(parseDate('2026-12-13'))).toBe(7)
    expect(formatDateShort('2026-12-10')).toBe('12月10日')
    expect(toDateText(addDays(parseDate('2026-12-31'), 1))).toBe('2027-01-01')
  })
})

describe('数字滚动的拆分', () => {
  it('数字一位一项，符号作为整体', () => {
    expect(tokenize('1,234.50')).toEqual([
      { type: 'digit', value: '1' },
      { type: 'symbol', value: ',' },
      { type: 'digit', value: '2' },
      { type: 'digit', value: '3' },
      { type: 'digit', value: '4' },
      { type: 'symbol', value: '.' },
      { type: 'digit', value: '5' },
      { type: 'digit', value: '0' },
    ])
  })
})

describe('其他', () => {
  it('字节数', () => {
    expect(formatBytes(0)).toBe('0 B')
    expect(formatBytes(1536)).toBe('1.5 KB')
    expect(formatBytes(5 * 1024 * 1024)).toBe('5.0 MB')
  })

  it('clamp 处理 NaN', () => {
    expect(clamp(5, 0, 3)).toBe(3)
    expect(clamp(-1, 0, 3)).toBe(0)
    expect(clamp(Number.NaN, 0, 3)).toBe(0)
  })
})

describe('窄格子里的紧凑金额', () => {
  it('万以下原样取整', () => {
    expect(formatCompactAmount(0)).toBe('0')
    expect(formatCompactAmount(4347.83)).toBe('4348')
    expect(formatCompactAmount(9999.6)).toBe('10000')
  })

  it('万以上用"万"，只留一位小数并去掉多余的 0', () => {
    expect(formatCompactAmount(10000)).toBe('1万')
    expect(formatCompactAmount(43478.26)).toBe('4.3万')
    expect(formatCompactAmount(200000)).toBe('20万')
  })

  it('接近一亿时进到"亿"', () => {
    expect(formatCompactAmount(99999999)).toBe('1亿')
    expect(formatCompactAmount(123456789)).toBe('1.23亿')
  })
})

describe('只到月的日期', () => {
  it('年月从日期文本里取', () => {
    expect(formatYearMonth('2027-08-15')).toBe('2027 年 8 月')
    expect(formatYearMonth('2026-12-01')).toBe('2026 年 12 月')
  })
})

describe('日期写法跟着界面语言走', () => {
  afterEach(() => setLang('zh-CN'))

  it('简体中文', () => {
    expect(formatDateLong('2026-12-10')).toBe('2026年12月10日')
    expect(formatDateShort('2026-12-10')).toBe('12月10日')
    expect(weekdayName('2026-12-10')).toBe('周四')
  })

  it('English', () => {
    setLang('en-US')
    expect(formatDateLong('2026-12-10')).toBe('12/10/2026')
    expect(formatDateShort('2026-12-10')).toBe('12/10')
    expect(weekdayName('2026-12-10')).toBe('Thu')
    expect(weekdayName('2026-12-13')).toBe('Sun')
  })
})

describe('紧凑金额的单位跟着界面语言走', () => {
  afterEach(() => setLang('zh-CN'))

  it('English 用 k 和 M', () => {
    setLang('en-US')
    expect(formatCompactAmount(999)).toBe('999')
    expect(formatCompactAmount(4347.83)).toBe('4.3k')
    expect(formatCompactAmount(43478.26)).toBe('43.5k')
    expect(formatCompactAmount(1234567)).toBe('1.23M')
    // 999.5k 进位到 1M，而不是 1000k
    expect(formatCompactAmount(999600)).toBe('1M')
  })
})
