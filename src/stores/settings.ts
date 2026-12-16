// 配置 store。后端是唯一的真相来源：这里只持有一份副本，任何修改都整份提交给后端。
import { defineStore } from 'pinia'
import { computed, ref, shallowRef } from 'vue'

import { api } from '../api'
import type { Settings } from '../api/types'
import { setLang } from '../i18n'
import { useFeedbackStore } from './feedback'

export const useSettingsStore = defineStore('settings', () => {
  // shallowRef + 整体替换：配置是纯数据，不需要深层响应式的开销
  const settings = shallowRef<Settings | null>(null)
  const ready = computed(() => settings.value !== null)
  const loadError = ref('')

  /** 配置的每一次更新都从这里进来：顺带把界面语言切到配置里写的那一个 */
  function apply(next: Settings): void {
    setLang(next.system.language)
    settings.value = next
  }

  // 保存按顺序排队：连续两次修改时，第二次要基于第一次的结果，避免互相覆盖
  let queue: Promise<void> = Promise.resolve()

  async function load(): Promise<void> {
    try {
      apply(await api.getSettings())
      loadError.value = ''
    } catch (error) {
      loadError.value = String(error)
    }
  }

  /** 修改并保存。`mutate` 拿到的是当前配置的深拷贝，直接改它即可。 */
  function save(mutate: (draft: Settings) => void): Promise<void> {
    queue = queue.then(async () => {
      const current = settings.value
      if (!current) return
      const draft = JSON.parse(JSON.stringify(current)) as Settings
      mutate(draft)
      try {
        apply(await api.saveSettings(draft))
      } catch (error) {
        useFeedbackStore().push(String(error), 'error')
        // 回到后端的真实状态，避免界面停在一份没保存成功的配置上
        apply(await api.getSettings())
      }
    })
    return queue
  }

  /** 修改某个分区的一部分字段，例如 patch('privacy', { clickThrough: true }) */
  function patch<K extends keyof Settings>(key: K, value: Partial<Settings[K]>): Promise<void> {
    return save((draft) => {
      Object.assign(draft[key], value)
    })
  }

  // 其它入口（托盘菜单、全局热键）改了配置时同步过来
  api.onSettingsChanged((next) => {
    apply(next)
  })

  return { settings, ready, loadError, load, save, patch }
})
