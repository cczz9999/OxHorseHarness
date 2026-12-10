import { describe, expect, it } from 'vitest'

import { lunarText } from './lunar'

describe('农历', () => {
  it('能给出非空的农历文字', async () => {
    const text = await lunarText('2026-12-10')
    expect(text.length).toBeGreaterThan(1)
    expect(text).not.toMatch(/\d{4}/)
  })

  it('非法日期不会抛异常', async () => {
    expect(typeof (await lunarText('2026-13-40'))).toBe('string')
  })
})
