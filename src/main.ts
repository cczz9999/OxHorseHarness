// 入口：每个窗口加载同一份前端包，按窗口标签决定挂载哪个根组件。
// 用动态 import 把各窗口的代码拆开——悬浮窗不需要加载设置页的那一大坨。
import { createApp, type Component } from 'vue'
import { createPinia } from 'pinia'

import { api, currentWindowLabel } from './api'
import { setSystemLocale } from './i18n'
import './styles/base.css'

type WindowKind = 'float' | 'menu' | 'panel' | 'flex' | 'toast' | 'celebrate' | 'pet'

const ROOTS: Record<WindowKind, () => Promise<{ default: Component }>> = {
  float: () => import('./float/FloatRoot.vue'),
  menu: () => import('./float/MenuRoot.vue'),
  panel: () => import('./panel/PanelRoot.vue'),
  flex: () => import('./flex/FlexRoot.vue'),
  toast: () => import('./overlay/ToastRoot.vue'),
  celebrate: () => import('./overlay/CelebrateRoot.vue'),
  pet: () => import('./pet/PetRoot.vue'),
}

/** 桌面端看窗口标签；浏览器预览看 ?win= 参数 */
function detectKind(): WindowKind {
  const label = currentWindowLabel()
  if (label && label in ROOTS) return label as WindowKind
  const query = new URLSearchParams(location.search).get('win')
  return query && query in ROOTS ? (query as WindowKind) : 'panel'
}

async function bootstrap(): Promise<void> {
  const kind = detectKind()
  document.documentElement.dataset.window = kind
  // 语言定下来之前先按中文标着；之后由 setLang 改成实际的语言
  document.documentElement.lang = 'zh-CN'
  // 先问清楚界面用什么语言再挂载：气泡、桌宠这些不读配置的窗口也要有正确的语言，而且不能先闪一下中文
  const [, { default: Root }] = await Promise.all([
    api.uiLanguage().then(setSystemLocale, () => {}),
    ROOTS[kind](),
  ])
  void api.onUiLanguage(setSystemLocale)
  createApp(Root).use(createPinia()).mount('#app')
}

bootstrap().catch((error: unknown) => {
  console.error('Failed to start the UI', error)
  const app = document.getElementById('app')
  if (app) app.textContent = String(error)
})
