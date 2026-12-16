<script setup lang="ts">
// 悬浮窗根组件：卡片 / 迷你条切换、拖动、双击切换形态、右键菜单、尺寸回报、背景。
import { computed, onBeforeUnmount, onMounted, ref, shallowRef } from 'vue'
import { getCurrentWindow } from '@tauri-apps/api/window'

import { api, isTauri } from '../api'
import { usePauseWhenHidden } from '../composables/usePauseWhenHidden'
import { useTheme } from '../composables/useTheme'
import { useLiveStore } from '../stores/live'
import { useSettingsStore } from '../stores/settings'
import FloatCard from './FloatCard.vue'
import FloatMenu from './FloatMenu.vue'
import FloatMini from './FloatMini.vue'
import MediaBackdrop from './MediaBackdrop.vue'

type Backdrop = 'solid' | 'media' | 'gradient'

const settings = useSettingsStore()
const live = useLiveStore()
useTheme()

const root = ref<HTMLElement | null>(null)
/** 浏览器预览时菜单直接画在页面里；桌面端菜单是独立窗口 */
const previewMenu = ref<{ x: number; y: number } | null>(null)

const ready = computed(() => settings.ready && live.snap !== null)
const form = computed(() => settings.settings?.display.form ?? 'card')

const background = computed(
  () => settings.settings?.display.background ?? { kind: 'none', file: '', pauseWhenOff: true },
)

const backdrop = computed<Backdrop>(() =>
  background.value.kind === 'gradient'
    ? 'gradient'
    : background.value.kind !== 'none' && background.value.file
      ? 'media'
      : 'solid',
)

// 图片 / 视频背景只给悬浮卡片用：迷你条太小，垫上背景只会糊成一团
const cardBackdrop = computed<Backdrop>(() => (form.value === 'card' ? backdrop.value : 'solid'))
const miniBackdrop = computed<'solid' | 'gradient'>(() =>
  backdrop.value === 'gradient' ? 'gradient' : 'solid',
)

const mediaUrl = computed(() => api.fileUrl(background.value.file))

// ─────────────── 背景什么时候该停 ───────────────
/** 悬浮窗此刻在屏幕上是否看得见。窗口的 hide() 不改变页面的 visibilityState，只能靠后端通知 */
const floatVisible = shallowRef(true)
/** 浏览器预览时用：标签页切到了后台 */
const pageHidden = shallowRef(document.hidden)
/** 金额不再涨、也没有倒计时的状态 */
const QUIET_STATES = new Set(['off', 'rest', 'leave'])

const pauseWhenOff = computed(() => background.value.pauseWhenOff ?? true)
/** 窗口看不见，或者（设置允许时）金额已经不在动：这时逐帧画视频只是在耗电 */
const backdropPaused = computed(
  () =>
    !floatVisible.value ||
    pageHidden.value ||
    (pauseWhenOff.value && QUIET_STATES.has(live.snap?.state ?? '')),
)
// 被收起来时页面里的动画（呼吸的小圆点、卡片的漂移）也一并停掉
usePauseWhenHidden(floatVisible)

// 三层透明度：背景、信息卡、整体
const rootStyle = computed<Record<string, string>>(() => {
  const opacity = settings.settings?.display.opacity
  return {
    '--o-bg': String((opacity?.bg ?? 92) / 100),
    '--o-card': String((opacity?.card ?? 86) / 100),
    opacity: String((opacity?.global ?? 100) / 100),
  }
})

let observer: ResizeObserver | null = null
let frame = 0
let stopMenu: (() => void) | null = null
let stopVisibility: (() => void) | null = null

/** 把内容的实际尺寸报给后端，让窗口贴合内容 */
function report() {
  frame = 0
  const el = root.value
  if (!el) return
  const rect = el.getBoundingClientRect()
  if (rect.width < 8 || rect.height < 8) return
  api.resizeFloat(Math.ceil(rect.width), Math.ceil(rect.height)).catch(() => {})
}

function scheduleReport() {
  if (!frame) frame = requestAnimationFrame(report)
}

async function toggleForm() {
  await api.setForm(form.value === 'card' ? 'mini' : 'card')
}

function onMouseDown(event: MouseEvent) {
  if (event.button !== 0) return
  const target = event.target as HTMLElement | null
  if (target?.closest('button, input, a, select, textarea')) return
  if (previewMenu.value) previewMenu.value = null
  // 双击：卡片 ↔ 迷你条
  if (event.detail >= 2) {
    event.preventDefault()
    event.stopPropagation()
    void toggleForm()
    return
  }
  // 单击拖动：整张卡片（包括上面的文字）都可以拖
  if (isTauri) {
    event.preventDefault()
    api.beginDrag().catch(() => {})
    getCurrentWindow()
      .startDragging()
      .catch(() => {})
  }
}

function onContextMenu(event: MouseEvent) {
  if (isTauri) {
    // 桌面端：菜单是独立窗口，传屏幕坐标
    api.openFloatMenu(event.screenX, event.screenY).catch(() => {})
  } else {
    previewMenu.value = { x: event.clientX, y: event.clientY }
  }
}

onMounted(async () => {
  await settings.load()
  await live.start()
  window.addEventListener('mousedown', onMouseDown, true)
  if (root.value) {
    observer = new ResizeObserver(scheduleReport)
    observer.observe(root.value)
  }
  stopMenu = await api.onMenuRequest((pos) => {
    previewMenu.value = pos
  })
  stopVisibility = await api.onFloatVisibility((visible) => {
    floatVisible.value = visible
  })
  document.addEventListener('visibilitychange', onVisibility)
  scheduleReport()
})

function onVisibility(): void {
  pageHidden.value = document.hidden
}

onBeforeUnmount(() => {
  window.removeEventListener('mousedown', onMouseDown, true)
  document.removeEventListener('visibilitychange', onVisibility)
  observer?.disconnect()
  live.stop()
  stopMenu?.()
  stopVisibility?.()
  if (frame) cancelAnimationFrame(frame)
})
</script>

<template>
  <div
    ref="root"
    class="float"
    :style="rootStyle"
    @contextmenu.prevent.stop="onContextMenu"
  >
    <MediaBackdrop
      v-if="cardBackdrop === 'media'"
      :kind="background.kind === 'video' ? 'video' : 'image'"
      :src="mediaUrl"
      :paused="backdropPaused"
    />
    <FloatCard v-if="ready && form === 'card'" :backdrop="cardBackdrop" />
    <FloatMini v-else-if="ready" :backdrop="miniBackdrop" />
    <Teleport to="body">
      <FloatMenu
        v-if="previewMenu"
        class="float__previewMenu"
        :style="{ left: `${previewMenu.x}px`, top: `${previewMenu.y}px` }"
        @close="previewMenu = null"
      />
    </Teleport>
  </div>
</template>

<style scoped>
.float {
  position: absolute;
  top: 0;
  left: 0;
  display: inline-block;
}

.float__previewMenu {
  position: fixed;
  z-index: 50;
}

.float__previewMenu :deep(.fmenu) {
  box-shadow: var(--shadow-2);
}
</style>
