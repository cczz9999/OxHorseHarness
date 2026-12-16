// 农历显示。农历数据来自开源库 lunar-typescript（MIT），
// 体积不小，所以只在真正需要显示时才按需加载。
import { ref, watch, type Ref } from 'vue'

import { currentLocale } from '../i18n'

let loader: Promise<typeof import('lunar-typescript') | null> | null = null
const cache = new Map<string, string>()

/** "2026-12-10" → "冬月初二"；当天是节气时返回节气名，如 "冬至" */
export async function lunarText(date: string): Promise<string> {
  const hit = cache.get(date)
  if (hit !== undefined) return hit
  if (!loader) {
    loader = import('lunar-typescript').catch(() => null)
  }
  const mod = await loader
  if (!mod) return ''
  try {
    const [year, month, day] = date.split('-').map(Number)
    const lunar = mod.Solar.fromYmd(year, month, day).getLunar()
    const term = lunar.getJieQi()
    const text = term || `${lunar.getMonthInChinese()}月${lunar.getDayInChinese()}`
    cache.set(date, text)
    return text
  } catch {
    return ''
  }
}

/** 跟随日期变化的农历文字 */
export function useLunar(date: Ref<string>): Ref<string> {
  const text = ref('')
  let seq = 0
  watch(
    date,
    async (value) => {
      // 农历只有中文的写法：换成别的语言就不显示了
      if (!value || currentLocale() !== 'zh-CN') {
        text.value = ''
        return
      }
      const mine = ++seq
      const result = await lunarText(value)
      if (mine === seq) text.value = result
    },
    { immediate: true },
  )
  return text
}
