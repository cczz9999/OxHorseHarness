// 组件导入检查：模板里用到的每个组件都必须在 <script setup> 里导入。
// Vue 遇到没导入的组件只会打一条运行时告警、然后渲染成空标签，类型检查发现不了，
// 所以用这条测试兜底。
import { readFileSync, readdirSync, statSync } from 'node:fs'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'

const SRC = fileURLToPath(new URL('..', import.meta.url))

const BUILTINS = new Set([
  'Transition',
  'TransitionGroup',
  'Teleport',
  'KeepAlive',
  'Suspense',
  'Component',
  'component',
])

function vueFiles(dir: string): string[] {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name)
    return statSync(path).isDirectory() ? vueFiles(path) : name.endsWith('.vue') ? [path] : []
  })
}

function unimported(file: string): string[] {
  const source = readFileSync(file, 'utf8')
  const templateAt = source.indexOf('<template')
  if (templateAt < 0) return []
  const script = source.slice(0, templateAt)
  const template = source.slice(templateAt)
  const tags = new Set(
    [...template.matchAll(/<([A-Z][A-Za-z0-9]*)/g)]
      .map((match) => match[1])
      .filter((tag) => !BUILTINS.has(tag)),
  )
  return [...tags].filter(
    (tag) => !new RegExp(`\\b${tag}\\b`).test(script.split('<style')[0]),
  )
}

describe('组件导入', () => {
  it('模板里用到的组件都在脚本里导入或声明了', () => {
    const files = vueFiles(SRC)
    expect(files.length).toBeGreaterThan(20)
    const problems = files.map((file) => [file, unimported(file)] as const).filter(([, missing]) => missing.length)
    expect(problems.map(([file, missing]) => `${file}: ${missing.join(', ')}`)).toEqual([])
  })
})
