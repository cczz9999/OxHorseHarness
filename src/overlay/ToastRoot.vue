<script setup lang="ts">
// 气泡通知窗口：提醒、里程碑、更新提示都从这里弹出，一条播完再播下一条。
import { onBeforeUnmount, onMounted, ref } from 'vue'

import { api, isTauri } from '../api'
import type { ToastMsg } from '../api/types'
import AppIcon from '../components/ui/AppIcon.vue'

const DURATION = 4200
const LEAVE = 380

const current = ref<ToastMsg | null>(null)
let busy = false
let stop: (() => void) | null = null

const wait = (ms: number) => new Promise<void>((resolve) => window.setTimeout(resolve, ms))

async function show(msg: ToastMsg): Promise<void> {
  if (busy) return
  busy = true
  current.value = msg
  await wait(DURATION)
  current.value = null
  await wait(LEAVE)
  busy = false
  const more = await api.nextToast().catch(() => false)
  if (!more) await api.closeToast().catch(() => {})
}

async function onClick(): Promise<void> {
  const url = current.value?.actionUrl
  if (url) await api.openExternal(url).catch(() => {})
  current.value = null
  await api.closeToast().catch(() => {})
}

onMounted(async () => {
  stop = await api.onToast(show)
  // 先订阅、再报到，保证不会漏掉第一条
  const pending = await api.toastReady().catch(() => false)
  if (!pending && isTauri) {
    await api.closeToast().catch(() => {})
    return
  }
  if (!isTauri) {
    void show({ title: '下班啦', body: '今日入账 ¥434.78', kind: 'info', actionUrl: null })
  }
})

onBeforeUnmount(() => stop?.())
</script>

<template>
  <div class="toast-host">
    <Transition name="toast">
      <div
        v-if="current"
        class="toast"
        :class="[`toast--${current.kind}`, { 'is-action': !!current.actionUrl }]"
        role="status"
        @click="onClick"
      >
        <span class="toast__icon">
          <AppIcon :name="current.kind === 'update' ? 'download' : 'bell'" :size="18" />
        </span>
        <div class="toast__text">
          <div class="toast__title">{{ current.title }}</div>
          <div class="toast__body selectable">{{ current.body }}</div>
        </div>
        <span v-if="current.actionUrl" class="toast__action">
          <AppIcon name="external" :size="14" />
        </span>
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
  display: inline-flex;
  flex: none;
  margin: 0.125rem 0 0 auto;
  color: var(--accent);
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
