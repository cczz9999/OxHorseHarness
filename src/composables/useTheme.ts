// 把配置里的主题 / 配色 / 缩放应用到 <html> 上。每个窗口的根组件各调用一次。
import { onBeforeUnmount, onMounted, watch } from 'vue'

import { useSettingsStore } from '../stores/settings'

const darkMedia =
  typeof window !== 'undefined' && typeof window.matchMedia === 'function'
    ? window.matchMedia('(prefers-color-scheme: dark)')
    : null

export function useTheme(): void {
  const store = useSettingsStore()

  const apply = () => {
    const display = store.settings?.display
    const root = document.documentElement
    const theme = display?.theme ?? 'dark'
    root.dataset.theme = theme === 'system' ? (darkMedia?.matches ? 'dark' : 'light') : theme
    root.dataset.palette = display?.palette ?? 'default'
    // 所有尺寸都用 rem，改根字号即可整体等比缩放
    root.style.fontSize = `${16 * (display?.scale ?? 1)}px`
  }

  watch(
    () => [
      store.settings?.display.theme,
      store.settings?.display.palette,
      store.settings?.display.scale,
    ],
    apply,
    { immediate: true },
  )

  const onChange = () => apply()
  onMounted(() => darkMedia?.addEventListener('change', onChange))
  onBeforeUnmount(() => darkMedia?.removeEventListener('change', onChange))
}
