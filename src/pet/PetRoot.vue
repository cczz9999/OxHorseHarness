<script setup lang="ts">
// 桌宠窗口：按设置显示随工作状态变表情的角色。
//
// 桌宠是纯装饰——精灵图载入失败就退回 2D 图标，
// 绝不影响悬浮窗上的金额和计时。所以这里所有失败路径都走降级，不抛异常。
import { onBeforeUnmount, onMounted, ref, shallowRef, watch } from 'vue'

import { api, isTauri } from '../api'
import type { PetCharacter, WorkState } from '../api/types'
import { t } from '../i18n'
import { useLiveStore } from '../stores/live'
import { PetMouseGesture, type PetPointer } from './petMouseGesture'
import { STATE_MOODS } from './petTypes'
import type { PetSpriteRenderer } from './petSprite'
import PetFallback from './PetFallback.vue'

const live = useLiveStore()

const canvas = ref<HTMLCanvasElement | null>(null)
/** 精灵图没载入成功时退回 2D */
const fallback = shallowRef(false)
/** 角色已经就位 */
const ready = shallowRef(false)
const character = shallowRef<PetCharacter | null>(null)
const visible = shallowRef(!document.hidden)

let renderer: PetSpriteRenderer | null = null
let observer: ResizeObserver | null = null
let unlistenCursor: (() => void) | null = null
let unlistenSettings: (() => void) | null = null
let mounted = false
let drag: PetPointer | null = null
let nativeDragStarted = false
const mouse = new PetMouseGesture(startDrag)

watch([character, visible], async ([id, shown], _prev, onCleanup) => {
  const el = canvas.value
  if (!el || !id || !shown) return

  let cancelled = false
  let pending: PetSpriteRenderer | null = null
  onCleanup(() => {
    cancelled = true
    pending?.dispose()
  })

  try {
    const { PetSpriteRenderer: Sprite } = await import('./petSprite')
    if (cancelled) return
    const next = new Sprite(el, id)
    pending = next
    const started = await next.start()
    if (cancelled) return
    if (!started) {
      fallback.value = !renderer
      return
    }

    pending = null
    const state = live.snap?.state
    if (state) next.setMood(STATE_MOODS[state])
    // 新素材载入期间保留当前桌宠。就绪后再替换，避免快速切换时闪空。
    mouse.cancel()
    finishDrag()
    renderer?.dispose()
    renderer = next
    fallback.value = false
    ready.value = true
  } catch (error) {
    if (cancelled) return
    console.error('桌宠引擎载入失败', id, error)
    fallback.value = !renderer
  } finally {
    pending?.dispose()
  }
})

async function watchSettings(): Promise<void> {
  let receivedChange = false
  try {
    const stop = await api.onSettingsChanged(({ display }) => {
      if (!mounted) return
      receivedChange = true
      character.value = display.petCharacter ?? 'dafeiyu'
    })
    if (!mounted) {
      stop()
      return
    }
    unlistenSettings = stop
  } catch (error) {
    console.error('桌宠订阅配置失败', error)
  }

  try {
    const { display } = await api.getSettings()
    if (mounted && !receivedChange) character.value = display.petCharacter ?? 'dafeiyu'
  } catch (error) {
    console.error('桌宠读取配置失败', error)
    if (mounted) character.value ??= 'dafeiyu'
  }
}

/** 全局光标：桌宠是独立窗口，眼睛要跨屏幕跟着鼠标转 */
async function watchCursor(): Promise<void> {
  let first = true
  try {
    const stop = await api.onPetCursor((pos) => {
      if (!mounted) return
      if (nativeDragStarted && !pos.primaryDown) finishDrag()
      renderer?.setCursor(pos.x, pos.y, pos.primaryDown || pos.secondaryDown)
      if (first) {
        first = false
        // 记一笔到应用日志：确认后端的光标通道真的通了
        api
          .debugLog(`[桌宠] 收到光标位置 (${pos.x.toFixed(1)}, ${pos.y.toFixed(1)})`)
          .catch(() => {})
      }
    })
    if (mounted) unlistenCursor = stop
    else stop()
  } catch (error) {
    console.error('桌宠订阅光标位置失败', error)
  }
}

function onVisibility(): void {
  visible.value = !document.hidden
  // 窗口看不见时别浪费 CPU
  if (!visible.value) {
    mouse.cancel()
    finishDrag()
    renderer?.dispose()
    renderer = null
  }
}

function pointerPoint(event: PointerEvent): PetPointer {
  return { pointerId: event.pointerId, x: event.clientX, y: event.clientY }
}

function onPointerDown(event: PointerEvent): void {
  if (event.pointerType !== 'mouse' || event.button !== 0 || drag) return
  const point = pointerPoint(event)
  if (ready.value && !fallback.value && !renderer?.hitTest(point.x, point.y)) return
  if (!mouse.press(point)) return
  event.preventDefault()
  const target = event.currentTarget as HTMLElement
  target.setPointerCapture(event.pointerId)
  renderer?.setPointerPressed(true)
}

function onPointerMove(event: PointerEvent): void {
  if (event.pointerType !== 'mouse') return
  if (!isTauri) renderer?.setCursor(event.clientX, event.clientY, (event.buttons & 3) !== 0)
  mouse.move(pointerPoint(event))
}

function onPointerUp(event: PointerEvent): void {
  if (event.button !== 0) return
  if (drag?.pointerId === event.pointerId) finishDrag()
  const tap = mouse.release(pointerPoint(event))
  renderer?.setPointerPressed(false)
  if (tap) renderer?.tap(tap.x, tap.y)
}

function onPointerCancel(event: PointerEvent): void {
  if (mouse.cancel(event.pointerId)) renderer?.setPointerPressed(false)
  if (!isTauri && drag?.pointerId === event.pointerId) finishDrag()
}

async function startDrag(point: PetPointer): Promise<void> {
  drag = point
  renderer?.setDragging(true)
  if (!isTauri) return
  try {
    const started = await api.beginPetDrag()
    if (drag !== point) return
    if (started) nativeDragStarted = true
    else finishDrag()
  } catch (error) {
    if (drag === point) finishDrag()
    console.error('桌宠拖动启动失败', error)
  }
}

function finishDrag(): void {
  drag = null
  nativeDragStarted = false
  renderer?.setPointerPressed(false)
  renderer?.setDragging(false)
}

function onContextMenu(event: MouseEvent): void {
  event.preventDefault()
  if (!isTauri) return
  api.openPetMenu(event.clientX, event.clientY).catch((error: unknown) => {
    console.error('打开桌宠菜单失败', error)
  })
}

onMounted(() => {
  mounted = true
  void live.start().catch((error: unknown) => {
    console.error('桌宠订阅实时数据失败', error)
  })
  void watchSettings()
  void watchCursor()

  if (canvas.value?.parentElement) {
    observer = new ResizeObserver(() => renderer?.resize())
    observer.observe(canvas.value.parentElement)
  }
  document.addEventListener('visibilitychange', onVisibility)
})

watch(
  () => live.snap?.state,
  (state: WorkState | undefined) => {
    if (state) renderer?.setMood(STATE_MOODS[state])
  },
)

onBeforeUnmount(() => {
  mounted = false
  document.removeEventListener('visibilitychange', onVisibility)
  observer?.disconnect()
  unlistenCursor?.()
  unlistenSettings?.()
  mouse.cancel()
  finishDrag()
  renderer?.dispose()
  renderer = null
})
</script>

<template>
  <div
    class="pet"
    @pointerdown="onPointerDown"
    @pointermove="onPointerMove"
    @pointerup="onPointerUp"
    @pointercancel="onPointerCancel"
    @lostpointercapture="onPointerCancel"
    @contextmenu="onContextMenu"
  >
    <canvas v-show="!fallback" ref="canvas" class="pet__canvas" />
    <PetFallback v-if="fallback" :state="live.snap?.state ?? 'rest'" />
    <p v-else-if="!ready" class="pet__hint">{{ t('common.loading') }}</p>
  </div>
</template>

<style scoped>
.pet {
  position: absolute;
  inset: 0;
  overflow: hidden;
  /* 桌面端是透明窗口：这里必须让画布的透明背景透出来 */
  background: transparent;
}

.pet__canvas {
  /*
   * 用绝对定位而不是 grid 的 100%：
   * canvas 是替换元素，放在 grid 里 height:100% 会解析失败、退回固有属性尺寸，
   * 结果画布比窗口还高，底部被裁掉。
   */
  position: absolute;
  inset: 0;
  display: block;
  width: 100%;
  height: 100%;
}

.pet__hint {
  position: absolute;
  inset: 0;
  display: grid;
  place-items: center;
  margin: 0;
  color: var(--text-3);
  font-size: 0.75rem;
}
</style>
