// 多语言入口。第一版只有简体中文，但所有界面文字都必须经过这里，后续加语言只需新增词典。
import { zhCN } from './zh-CN'

export type Dict = Record<string, string>

const dicts: Record<string, Dict> = { 'zh-CN': zhCN }
let current = 'zh-CN'

/** 切换语言（预留） */
export function setLang(lang: string) {
  current = dictKey(lang)
}

function dictKey(lang: string): string {
  return lang in dicts ? lang : 'zh-CN'
}

/**
 * 取界面文字。
 * @param key 形如 "nav.settings"
 * @param params 形如 { n: 3 }，替换词典里的 {n}
 */
export function t(key: string, params?: Record<string, string | number>): string {
  const dict = dicts[current]
  const text = dict[key] ?? zhCN[key] ?? key
  if (!params) return text
  return text.replace(/\{(\w+)\}/g, (whole, name: string) =>
    name in params ? String(params[name]) : whole,
  )
}
