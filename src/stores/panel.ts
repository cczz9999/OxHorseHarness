// 主面板的导航状态（只在主面板窗口里使用）。
import { defineStore } from 'pinia'
import { reactive, ref } from 'vue'

export type Page = 'settings' | 'stats' | 'calendar' | 'wishes' | 'monitor'
export type Section =
  | 'pay'
  | 'schedule'
  | 'payday'
  | 'float'
  | 'pet'
  | 'theme'
  | 'reminder'
  | 'privacy'
  | 'monitor'
  | 'system'
  | 'about'

export const usePanelStore = defineStore('panel', () => {
  const page = ref<Page>('settings')
  const settingsSection = ref<Section>('pay')
  /** 打开过的页面保持挂载，切回来时不丢状态 */
  const visited = reactive(new Set<Page>(['settings']))

  function go(next: Page, section?: Section): void {
    page.value = next
    if (section) settingsSection.value = section
    visited.add(next)
  }

  return { page, settingsSection, visited, go }
})
