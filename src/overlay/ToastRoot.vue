<script setup lang="ts">
// 气泡通知窗口：提醒、里程碑、更新提示都从这里弹出，一条播完再播下一条。
import { onBeforeUnmount, onMounted, shallowRef } from 'vue'

import { api, isTauri } from '../api'
import type { ToastMsg } from '../api/types'
import AppIcon from '../components/ui/AppIcon.vue'
import { t } from '../i18n'

const DURATION = 4200
const LEAVE = 380

const current = shallowRef<ToastMsg | null>(null)
const updating = shallowRef(false)
let busy = false
let disposed = false
let dismissTimer: number | undefined
let stop: (() => void) | null = null

const wait = (ms: number) => new Promise<void>((resolve) => window.setTimeout(resolve, ms))

function show(msg: ToastMsg): void {
  if (busy || disposed) return
  busy = true
  current.value = msg
  scheduleDismiss()
}

function scheduleDismiss(): void {
  dismissTimer = window.setTimeout(() => void dismiss(), DURATION)
}

async function dismiss(): Promise<void> {
  current.value = null
  await wait(LEAVE)
  if (disposed) return
  busy = false
  const more = await api.nextToast().catch(() => false)
  if (!more) await api.closeToast().catch(() => {})
}

async function installUpdate(): Promise<void> {
  const notice = current.value
  if (notice?.kind !== 'update' || updating.value) return
  window.clearTimeout(dismissTimer)
  updating.value = true
  current.value = { ...notice, title: t('system.updating') }
  try {
    const restarting = await api.installUpdateNow()
    if (disposed) return
    if (restarting) {
      current.value = { ...notice, title: t('system.updating'), body: t('system.updateInstalling') }
      return
    }
    current.value = { title: t('updateToast.upToDate'), body: '', kind: 'info' }
  } catch (error) {
    if (disposed) return
    current.value = { title: t('updateToast.failed'), body: String(error), kind: 'update' }
  }
  updating.value = false
  scheduleDismiss()
}

onMounted(async () => {
  const unlisten = await api.onToast(show)
  if (disposed) {
    unlisten()
    return
  }
  stop = unlisten
  // 先订阅、再报到，保证不会漏掉第一条
  const pending = await api.toastReady().catch(() => false)
  if (!pending && isTauri) {
    await api.closeToast().catch(() => {})
    return
  }
  if (!isTauri) {
    show({
      title: t('toast.sampleTitle'),
      body: t('toast.sampleBody'),
      kind: 'info',
    })
  }
})

onBeforeUnmount(() => {
  disposed = true
  window.clearTimeout(dismissTimer)
  stop?.()
})
</script>

<template>
  <div class="toast-host">
    <Transition name="toast">
      <div
        v-if="current"
        class="toast"
        :class="[`toast--${current.kind}`, { 'is-action': current.kind === 'update' && !updating }]"
        @click="installUpdate"
      >
        <span class="toast__icon">
          <AppIcon :name="current.kind === 'update' ? 'download' : 'bell'" :size="18" />
        </span>
        <div class="toast__text" role="status">
          <div class="toast__title">{{ current.title }}</div>
          <div v-if="current.body" class="toast__body selectable">{{ current.body }}</div>
        </div>
        <button v-if="current.kind === 'update' && !updating" type="button" class="toast__action">
          {{ t('updateToast.install') }}
        </button>
      </div>
    </Transition>
  </div>
</template>

<style scoped>
.toast-host {
  height: 100%;
  padding: 0 0.375rem 0.375rem 0;
}

.toast {
  display: flex;
  align-items: flex-start;
  gap: 0.625rem;
  height: 100%;
  padding: 0.75rem 0.875rem;
  border: 1px solid var(--line-strong);
  border-radius: var(--radius-md);
  background: var(--bg-1);
  box-shadow: var(--shadow-2);
}

.toast.is-action {
  cursor: pointer;
  border-color: color-mix(in srgb, var(--accent) 60%, transparent);
}

.toast__icon {
  display: inline-flex;
  flex: none;
  margin-top: 0.0625rem;
  color: var(--accent);
}

.toast--update .toast__icon {
  color: var(--info);
}

.toast__text {
  min-width: 0;
}

.toast__title {
  color: var(--text-1);
  font-size: 0.875rem;
  font-weight: 600;
  line-height: 1.35;
}

.toast__body {
  display: -webkit-box;
  overflow: hidden;
  color: var(--text-2);
  font-size: 0.8125rem;
  line-height: 1.4;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 2;
}

.toast__action {
  flex: none;
  margin: 0.125rem 0 0 auto;
  padding: 0.25rem 0.375rem;
  border: 1px solid currentColor;
  border-radius: var(--radius-md);
  background: none;
  color: var(--accent);
  font: inherit;
  font-size: 0.75rem;
  cursor: pointer;
}

.toast-enter-active {
  transition:
    opacity 0.38s var(--ease-spring),
    transform 0.42s var(--ease-spring);
}

.toast-leave-active {
  transition:
    opacity 0.38s var(--ease-out),
    transform 0.38s var(--ease-out);
}

.toast-enter-from,
.toast-leave-to {
  opacity: 0;
  transform: translateY(1.25rem) scale(0.96);
}
</style>
