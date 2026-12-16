// 文案覆盖率：保证界面里用到的每个 key 在词典里都有，不会在界面上露出 "a.b.c" 这样的原始键名；
// 再保证每本词典和简体中文对得上，切换语言后不会有的句子还是中文。
import { readFileSync, readdirSync, statSync } from 'node:fs'
import { join, relative } from 'node:path'
import { fileURLToPath } from 'node:url'
import { afterEach, describe, expect, it } from 'vitest'

import { currentLocale, noun, resolveLocale, setLang, setSystemLocale, t } from './index'
import { enUS } from './en-US'
import { zhCN } from './zh-CN'

const SRC = fileURLToPath(new URL('..', import.meta.url))

function sourceFiles(dir: string): string[] {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name)
    if (statSync(path).isDirectory()) return sourceFiles(path)
    return /\.(vue|ts)$/.test(name) && !/i18n[\\/]/.test(relative(SRC, path)) ? [path] : []
  })
}

/** 文案里的占位符名字（`{n|单数|复数}` 也算 `{n}`），排好序方便比较 */
function placeholders(text: string): string[] {
  return [...text.matchAll(/\{(\w+)(?:\|[^{}]*)?\}/g)].map((match) => match[1]).sort()
}

const CJK = /[㐀-鿿]/

describe('文案词典', () => {
  afterEach(() => setLang('zh-CN'))

  const { keys, prefixes } = (() => {
    const keys = new Set<string>()
    const prefixes = new Set<string>()
    for (const file of sourceFiles(SRC)) {
      const text = readFileSync(file, 'utf8')
      for (const match of text.matchAll(/\bt\(\s*'([^']+)'/g)) keys.add(match[1])
      for (const match of text.matchAll(/\bt\(\s*`([^`]*?)\$\{/g)) prefixes.add(match[1])
    }
    return { keys, prefixes }
  })()

  it('确实扫到了文案', () => {
    expect(keys.size).toBeGreaterThan(300)
    expect(prefixes.size).toBeGreaterThan(10)
  })

  it('每个静态 key 都有对应文案', () => {
    const missing = [...keys].filter((key) => !(key in zhCN))
    expect(missing).toEqual([])
  })

  it('每个动态前缀都至少有一条文案', () => {
    const missing = [...prefixes].filter((prefix) => !Object.keys(zhCN).some((key) => key.startsWith(prefix)))
    expect(missing).toEqual([])
  })

  it('占位符会被替换，缺失的 key 回退为键名', () => {
    expect(t('float.untilEnd', { time: '18:00', left: '1h52m' })).toBe('18:00 下班 · 还有 1h52m')
    expect(t('stats.minutes', { n: 12 })).toBe('12 分钟')
    expect(t('no.such.key')).toBe('no.such.key')
    // 未提供占位符时保留原样，方便一眼看出问题
    expect(t('float.untilEnd')).toBe('{time} 下班 · 还有 {left}')
  })

  it('英文的数量正好是 1 时名词用单数', () => {
    setLang('en-US')
    expect(t('float.paydayIn', { days: 1, date: '12/16' })).toBe('In 1 day · 12/16')
    expect(t('float.paydayIn', { days: 2, date: '12/16' })).toBe('In 2 days · 12/16')
    expect(t('flex.days', { days: 0 })).toBe('0 days')
    // 写成 "1" 的字符串也算 1
    expect(t('flex.days', { days: '1' })).toBe('1 day')
  })

  it('用户自己填的名词在英文里数量是 1 时改成单数，中文原样', () => {
    setLang('en-US')
    // 被数的词在结尾，或者在 "N of Y" 的开头
    expect(noun('bubble teas', 1)).toBe('bubble tea')
    expect(noun('Switch consoles', 1)).toBe('Switch console')
    expect(noun('cups of coffee', 1)).toBe('cup of coffee')
    expect(noun('boxes of chocolates', 1)).toBe('box of chocolates')
    expect(noun('movie tickets', 1)).toBe('movie ticket')
    // 数量不是 1 就原样
    expect(noun('bubble teas', 1.1)).toBe('bubble teas')
    expect(noun('bubble teas', 0)).toBe('bubble teas')
    // 认不出构词法的、或者不规则变化的，不动
    expect(noun('fancy dinners', 0.5)).toBe('fancy dinners')
    expect(noun('knives', 1)).toBe('knives')
    expect(noun('a series', 1)).toBe('a series')
    expect(noun('bus', 1)).toBe('bus')
    setLang('zh-CN')
    expect(noun('奶茶', 1)).toBe('奶茶')
  })

  it('切换语言后取到的是另一种语言的文案', () => {
    setLang('en-US')
    expect(currentLocale()).toBe('en-US')
    expect(t('nav.settings')).toBe(enUS['nav.settings'])
    expect(t('nav.settings')).not.toBe(zhCN['nav.settings'])
    // 英文词典缺的条目回退到中文，而不是露出键名
    setLang('zh-CN')
    expect(t('nav.settings')).toBe(zhCN['nav.settings'])
  })

  it('语言设置里的写法会被解析；不认识的按系统语言处理', () => {
    expect(resolveLocale('zh-CN')).toBe('zh-CN')
    expect(resolveLocale('en-US')).toBe('en-US')
    expect(resolveLocale('system')).toBe(resolveLocale('whatever'))
    expect(resolveLocale(undefined)).toBe(resolveLocale('system'))
  })

  it('跟随系统的语言由后端决定，设成固定语言的不跟着变', () => {
    setLang('system')
    setSystemLocale('en-US')
    expect(resolveLocale('system')).toBe('en-US')
    expect(t('nav.settings')).toBe(enUS['nav.settings'])
    // 设成了固定语言的窗口：后端换语言跟它没关系
    setLang('zh-CN')
    setSystemLocale('zh-CN')
    setSystemLocale('en-US')
    expect(currentLocale()).toBe('zh-CN')
    // 不认识的值不理会
    setSystemLocale('klingon')
    expect(resolveLocale('system')).toBe('en-US')
    setSystemLocale('zh-CN')
  })

  it('英文词典的键和简体中文一一对应', () => {
    const zhKeys = Object.keys(zhCN).sort()
    const enKeys = Object.keys(enUS).sort()
    expect(enKeys).toEqual(zhKeys)
  })

  it('英文文案里的占位符和中文一致', () => {
    const mismatched = Object.keys(zhCN).filter(
      (key) => placeholders(zhCN[key]).join() !== placeholders(enUS[key] ?? '').join(),
    )
    expect(mismatched).toEqual([])
  })

  it('英文词典里没有没翻译的中文，也没有空文案', () => {
    // 语言选择器里用各种语言自己的名字（"简体中文" / "English"），这条是故意不翻的
    const nativeNames = new Set(['system.language.zh-CN'])
    // 英文里往往没有"个""杯"这样的量词：这种只有一个字的键允许留空
    const bareClassifier = (key: string) => zhCN[key].length <= 2
    const problems = Object.keys(enUS).filter((key) => {
      if (nativeNames.has(key)) return false
      if (!enUS[key].trim()) return !bareClassifier(key)
      return CJK.test(enUS[key]) || (CJK.test(zhCN[key]) && enUS[key] === zhCN[key])
    })
    expect(problems).toEqual([])
  })
})
