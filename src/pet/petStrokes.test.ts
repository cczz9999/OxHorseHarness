import { expect, it } from 'vitest'

import { PetStrokes } from './petStrokes'

it('两次有效折返后按距离增加开心值，不额外填满', () => {
  const strokes = new PetStrokes()
  const samples = [0, 14, 0, 14, 19]
  const gains = samples.map((x, i) => strokes.move(x, 0, i * 16))
  expect(gains.slice(0, 3)).toEqual([0, 0, 0])
  expect(gains[3]).toBeCloseTo(0.21)
  expect(gains[4]).toBeCloseTo(0.075)
})

it('忽略微抖和跳点，离开或停顿后重新计数', () => {
  const strokes = new PetStrokes()
  expect([0, 1.5, 100, 114, 100, 114].map((x, i) => strokes.move(x, 0, i * 16)))
    .toEqual([0, 0, 0, 0, 0, 0.21])
  expect(strokes.move(100, 0, 2400)).toBe(0)
  strokes.reset()
  expect(strokes.move(114, 0, 2416)).toBe(0)
})
