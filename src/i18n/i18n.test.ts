// 文案覆盖率：保证界面里用到的每个 key 在词典里都有，不会在界面上露出 "a.b.c" 这样的原始键名。
import { readFileSync, readdirSync, statSync } from 'node:fs'
import { join, relative } from 'node:path'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'

import { setLang, t } from './index'
import { zhCN } from './zh-CN'

const SRC = fileURLToPath(new URL('..', import.meta.url))

function sourceFiles(dir: string): string[] {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name)
    if (statSync(path).isDirectory()) return sourceFiles(path)
    return /\.(vue|ts)$/.test(name) && !/i18n[\\/]/.test(relative(SRC, path)) ? [path] : []
  })
}

/** 扫描源码，收集 t('...') 里的静态 key 和 t(`...${...}`) 里的动态前缀 */
function collect(): { keys: Set<string>; prefixes: Set<string> } {
  const keys = new Set<string>()
  const prefixes = new Set<string>()
  for (const file of sourceFiles(SRC)) {
    const text = readFileSync(file, 'utf8')
    for (const match of text.matchAll(/\bt\(\s*'([^']+)'/g)) keys.add(match[1])
    for (const match of text.matchAll(/\bt\(\s*`([^`]*?)\$\{/g)) prefixes.add(match[1])
  }
  return { keys, prefixes }
}

describe('文案词典', () => {
  const { keys, prefixes } = collect()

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

  it('切换到还没有翻译的语言时回退到简体中文', () => {
    setLang('en-US')
    expect(t('nav.settings')).toBe('设置')
    setLang('zh-CN')
    expect(t('nav.settings')).toBe('设置')
  })
})
