// 多语言入口。所有界面文字都必须经过这里；新增一门语言只需新增一份词典。
import { shallowRef } from 'vue'

import { enUS } from './en-US'
import { zhCN } from './zh-CN'

export type Dict = Record<string, string>
/** 实际生效的语言 */
export type Locale = 'zh-CN' | 'en-US'

const dicts: Record<Locale, Dict> = { 'zh-CN': zhCN, 'en-US': enUS }
/** 词典键以简体中文为准：别的语言缺了某一条时回退到它 */
const fallback = zhCN

/**
 * 当前语言。它是响应式的：模板和 computed 里调用 `t()` 就建立了依赖，
 * 切换语言后所有界面自动重渲染，不需要重新加载窗口。
 */
const locale = shallowRef<Locale>('zh-CN')

/** 看浏览器自己的语言：主语言是汉语就用中文，其余一律英文 */
function sniffLocale(): Locale {
  const system = typeof navigator === 'undefined' ? 'zh-CN' : navigator.language
  return system.toLowerCase().startsWith('zh') ? 'zh-CN' : 'en-US'
}

/**
 * "跟随系统"实际是哪门语言。托盘菜单和提醒气泡的文字由后端翻译，
 * 所以这里由后端说了算（`setSystemLocale`），两边才不会一个英文一个中文。
 * 后端还没说之前先按浏览器自己的语言。
 */
let systemLocale: Locale = sniffLocale()

/** 语言设置的原样写法（`zh-CN` / `en-US` / `system`） */
let setting: string | undefined

export function currentLocale(): Locale {
  return locale.value
}

/** 设置里的写法（`zh-CN` / `en-US` / `system`）换成实际语言；不认识的写法都按跟随系统处理 */
export function resolveLocale(value: string | undefined): Locale {
  if (value === 'en-US' || value === 'zh-CN') return value
  return systemLocale
}

/** 切换语言 */
export function setLang(value: string | undefined): void {
  setting = value
  const next = resolveLocale(value)
  if (next === locale.value) return
  locale.value = next
  if (typeof document !== 'undefined') document.documentElement.lang = next === 'en-US' ? 'en' : 'zh-CN'
}

/**
 * 后端告知界面实际用的语言：每个窗口启动时问一次，之后语言一变后端再推。
 * 设成固定语言的窗口不受影响；正跟着系统的会立刻换过来。
 */
export function setSystemLocale(lang: string | undefined): void {
  if (lang !== 'zh-CN' && lang !== 'en-US') return
  if (lang === systemLocale) return
  systemLocale = lang
  setLang(setting)
}

type Param = string | number

/**
 * 文案里的占位符：`{name}` 换成参数值；
 * `{name|单数|复数}` 换成"参数值 + 空格 + 名词"，名词跟着数值选——英文的 "1 day / 2 days"。
 */
const PLACEHOLDER = /\{(\w+)(?:\|([^{}|]*)\|([^{}|]*))?\}/g

/**
 * 取界面文字。
 * @param key 形如 "nav.settings"
 * @param params 形如 { n: 3 }，替换词典里的 {n}
 */
export function t(key: string, params?: Record<string, Param>): string {
  // 读取当前语言会建立依赖：语言一变，所有用到这条文案的界面都会重新渲染
  const text = dicts[locale.value][key] ?? fallback[key] ?? key
  if (!params) return text
  return text.replace(
    PLACEHOLDER,
    (whole, name: string, one: string | undefined, many: string) => {
      if (!(name in params)) return whole
      const value = String(params[name])
      // 数值正好是 1 用单数；0 和小数（1.5 days）都用复数
      return one === undefined ? value : `${value} ${value === '1' ? one : many}`
    },
  )
}

/** 本身就以 ies 结尾、却没有复数的词 */
const IE_SINGLETONS = new Set(['series', 'species'])

/**
 * 英文的复数词变回单数，只认最常见的三种构词法：
 * movies → movie、boxes / glasses → box / glass、cups → cup。认不出来的原样返回。
 */
function singularWord(word: string): string {
  if (IE_SINGLETONS.has(word.toLowerCase())) return word
  if (/\w{3,}ies$/.test(word)) return `${word.slice(0, -3)}y`
  if (/(ch|sh|x|z|ss)es$/.test(word)) return word.slice(0, -2)
  // 词尾是 ss、us、is 的不是复数；ves 可能是不规则变化（knives、wolves），不碰
  const regular = /[a-z]s$/.test(word) && !/[sui]s$|ves$/.test(word)
  return regular ? word.slice(0, -1) : word
}

/**
 * 配着一个数量用的名词。等价物品的名字是用户自己填的、按复数给（"bubble teas"），
 * 所以英文里数量正好是 1 时改成单数；中文没有单复数，原样返回。
 */
export function noun(name: string, count: number): string {
  if (count !== 1 || locale.value !== 'en-US') return name
  // 被数的是哪个词："cups of coffee" 在开头，"bubble teas" 在结尾
  const words = name.split(' ')
  const index = /\bof\b/i.test(name) ? 0 : words.length - 1
  words[index] = singularWord(words[index])
  return words.join(' ')
}
