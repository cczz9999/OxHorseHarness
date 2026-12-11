import { afterEach, describe, expect, it, vi } from 'vitest'

import { PetMouseGesture } from './petMouseGesture'

const origin = { pointerId: 1, x: 40, y: 50 }

describe('桌宠鼠标手势', () => {
  afterEach(() => vi.useRealTimers())

  it('允许轻微移动，松手只触发一次轻点', () => {
    vi.useFakeTimers()
    const onDrag = vi.fn()
    const gesture = new PetMouseGesture(onDrag)
    gesture.press(origin)
    vi.advanceTimersByTime(100)
    expect(gesture.release({ ...origin, x: 44 })).toEqual(origin)
    expect(gesture.release(origin)).toBeNull()
    vi.advanceTimersByTime(350)
    expect(onDrag).not.toHaveBeenCalled()
  })

  it('移动满六像素立即开始拖动，松手时没有轻点', () => {
    vi.useFakeTimers()
    const onDrag = vi.fn()
    const gesture = new PetMouseGesture(onDrag)
    gesture.press(origin)
    gesture.move({ ...origin, x: 46 })
    expect(onDrag).toHaveBeenCalledExactlyOnceWith(origin)
    expect(gesture.release(origin)).toBeNull()
    vi.advanceTimersByTime(320)
    expect(onDrag).toHaveBeenCalledTimes(1)
  })

  it('原地按住三百二十毫秒也会开始拖动', () => {
    vi.useFakeTimers()
    const onDrag = vi.fn()
    const gesture = new PetMouseGesture(onDrag)
    gesture.press(origin)
    vi.advanceTimersByTime(319)
    expect(onDrag).not.toHaveBeenCalled()
    vi.advanceTimersByTime(1)
    expect(onDrag).toHaveBeenCalledExactlyOnceWith(origin)
  })

  it('忽略另一指针并清除已取消手势的长按计时', () => {
    vi.useFakeTimers()
    const onDrag = vi.fn()
    const gesture = new PetMouseGesture(onDrag)
    gesture.press(origin)
    gesture.move({ pointerId: 2, x: 90, y: 90 })
    expect(gesture.release({ ...origin, pointerId: 2 })).toBeNull()
    expect(gesture.cancel(1)).toBe(true)
    expect(gesture.release(origin)).toBeNull()
    vi.advanceTimersByTime(320)
    expect(onDrag).not.toHaveBeenCalled()
  })
})
