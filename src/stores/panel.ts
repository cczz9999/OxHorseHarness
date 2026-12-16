// 主面板的导航状态（只在主面板窗口里使用）。
import { defineStore } from 'pinia'
import { reactive, ref, shallowRef } from 'vue'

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
  /** 主面板窗口此刻是显示着（true）还是收在托盘里。收起来时页面里的定时刷新应当停掉 */
  const visible = shallowRef(true)

  function go(next: Page, section?: Section): void {
    page.value = next
    if (section) settingsSection.value = section
    visited.add(next)
  }

  return { page, settingsSection, visited, visible, go }
})
