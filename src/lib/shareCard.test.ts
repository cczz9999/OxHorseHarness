import { describe, expect, it } from 'vitest'

import { clipLines, type Brush } from './shareCard'

/** 假画笔：每个字符 10px 宽，省略号也算 10px */
const brush: Brush = {
  measureText: (text) => ({ width: Array.from(text).length * 10 }) as TextMetrics,
}

describe('分享卡的文字兜底', () => {
  it('放得下就原样一行', () => {
    expect(clipLines(brush, '12 杯奶茶', 200, 2)).toEqual(['12 杯奶茶'])
  })

  it('放不下就折行，行数以内全部保留', () => {
    expect(clipLines(brush, '人民币98,009', 50, 2)).toEqual(['人民币98', ',009'])
  })

  it('行数不够时最后一行以省略号收尾，并且不超出宽度', () => {
    const lines = clipLines(brush, '一二三四五六七八九十甲乙', 50, 2)
    expect(lines).toEqual(['一二三四五', '六七八九…'])
    for (const line of lines) expect(brush.measureText(line).width).toBeLessThanOrEqual(50)
  })
})
