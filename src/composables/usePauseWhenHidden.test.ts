import { afterEach, describe, expect, it, vi } from 'vitest'
import { ref } from 'vue'

import { HIDDEN_MARK, markWindowHidden, usePauseWhenHidden } from './usePauseWhenHidden'

/** 测试环境里没有页面：造一个只带 classList 的 <html> */
function fakeDocument(): Set<string> {
  const classes = new Set<string>()
  vi.stubGlobal('document', {
    documentElement: {
      classList: {
        toggle(name: string, force?: boolean) {
          if (force) classes.add(name)
          else classes.delete(name)
        },
      },
    },
  })
  return classes
}

describe('窗口看不见时暂停动画', () => {
  afterEach(() => vi.unstubAllGlobals())

  it('隐藏时打上记号，露面时去掉', () => {
    const classes = fakeDocument()
    markWindowHidden(true)
    expect(classes.has(HIDDEN_MARK)).toBe(true)
    markWindowHidden(false)
    expect(classes.has(HIDDEN_MARK)).toBe(false)
  })

  it('跟着窗口的可见状态走，一开始就按当前状态打一次', () => {
    const classes = fakeDocument()
    // 收在托盘里启动：一上来就该有记号
    const visible = ref(false)
    usePauseWhenHidden(visible)
    expect(classes.has(HIDDEN_MARK)).toBe(true)
    visible.value = true
    expect(classes.has(HIDDEN_MARK)).toBe(false)
    visible.value = false
    expect(classes.has(HIDDEN_MARK)).toBe(true)
  })
})
