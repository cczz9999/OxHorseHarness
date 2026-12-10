<script setup lang="ts">
// 悬浮窗右键菜单所在的独立小窗口。失焦由后端负责关闭，这里只处理 Escape 和尺寸。
import { onBeforeUnmount, onMounted, ref } from 'vue'

import { api, isTauri } from '../api'
import { useTheme } from '../composables/useTheme'
import { useLiveStore } from '../stores/live'
import { useSettingsStore } from '../stores/settings'
import FloatMenu from './FloatMenu.vue'

useTheme()

const settings = useSettingsStore()
const live = useLiveStore()
const box = ref<HTMLElement | null>(null)

let observer: ResizeObserver | null = null
let frame = 0

/** 菜单内容有多大，窗口就缩到多大，免得透明的空白处挡住下面的点击 */
function report() {
  frame = 0
  const el = box.value
  if (!el || !isTauri) return
  const rect = el.getBoundingClientRect()
  if (rect.width < 8 || rect.height < 8) return
  // 内容相对窗口左上角有一圈留白，右侧和下侧留同样宽
  const width = rect.width + rect.left * 2
  const height = rect.height + rect.top * 2
  api.resizeMenu(Math.ceil(width), Math.ceil(height)).catch(() => {})
}

async function close() {
  await api.closeMenu().catch(() => {})
}

function onKey(event: KeyboardEvent) {
  if (event.key === 'Escape') void close()
}

onMounted(async () => {
  window.addEventListener('keydown', onKey)
  await settings.load()
  await live.start()
  if (box.value) {
    observer = new ResizeObserver(() => {
      if (!frame) frame = requestAnimationFrame(report)
    })
    observer.observe(box.value)
  }
  report()
})

onBeforeUnmount(() => {
  window.removeEventListener('keydown', onKey)
  observer?.disconnect()
  live.stop()
})
</script>

<template>
  <div ref="box" class="menu-root">
    <FloatMenu v-if="settings.ready" @close="close" />
  </div>
</template>

<style scoped>
.menu-root {
  position: absolute;
  top: 0.375rem;
  left: 0.375rem;
  display: inline-block;
}

.menu-root :deep(.fmenu) {
  box-shadow: var(--shadow-2);
}
</style>
