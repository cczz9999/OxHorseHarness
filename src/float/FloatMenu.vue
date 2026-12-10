<script setup lang="ts">
// 悬浮窗右键菜单的内容：设置 / 形态切换 / 穿透 / 防窥 / 隐藏 / 退出。
// 它运行在独立的小窗口里（见 MenuRoot），失焦自动关闭。
import { computed } from 'vue'

import { api } from '../api'
import type { Form, HideMode, ManualMode } from '../api/types'
import { t } from '../i18n'
import { formatMoney, parseDate } from '../lib/format'
import { patternWorks } from '../lib/schedule'
import { useLiveStore } from '../stores/live'
import { useSettingsStore } from '../stores/settings'
import AppIcon from '../components/ui/AppIcon.vue'

const emit = defineEmits<{ close: [] }>()

const settings = useSettingsStore()
const live = useLiveStore()

const current = computed(() => settings.settings)
const state = computed(() => live.snap?.state ?? 'rest')
const amount = computed(() => {
  const snap = live.snap
  const salary = current.value?.salary
  if (!snap || !salary) return ''
  return current.value?.privacy.hideMode === 'none'
    ? formatMoney(snap.earned, salary.currency, salary.decimals)
    : '****'
})

const HIDE_OPTIONS: { value: HideMode; label: string; icon: string }[] = [
  { value: 'none', label: 'off', icon: 'eye' },
  { value: 'mask', label: 'mask', icon: 'eyeOff' },
  { value: 'emoji', label: 'emoji', icon: 'star' },
  { value: 'blur', label: 'blur', icon: 'sparkles' },
]

const MANUAL_OPTIONS: { value: ManualMode; label: string }[] = [
  { value: 'auto', label: 'auto' },
  { value: 'work', label: 'work' },
  { value: 'fish', label: 'fish' },
]

const hotkeyHide = computed(() => formatHotkey(current.value?.hotkeys.enabled ? current.value?.hotkeys.toggleHide : null))
const hotkeyClick = computed(() =>
  formatHotkey(current.value?.hotkeys.enabled ? current.value?.hotkeys.toggleClickThrough : null),
)

function formatHotkey(text: string | null | undefined): string {
  return text ? text.replace('Ctrl', '^') : ''
}

/**
 * "今天"的快捷标记：工作日可以一键请假，休息日可以一键补班，已经标记过的可以一键取消。
 * 等价于在日历里点今天那一格。
 */
const todayMark = computed<{ action: 'leave' | 'work' | 'clear'; label: string; icon: string } | null>(() => {
  const schedule = current.value?.schedule
  const today = live.snap?.date
  if (!schedule || !today) return null
  const override = schedule.dayOverrides[today]
  if (override) {
    const key =
      override === 'leave'
        ? 'float.menu.clearLeave'
        : override === 'work'
          ? 'float.menu.clearExtraWork'
          : 'float.menu.clearRestMark'
    return { action: 'clear', label: t(key), icon: 'bed' }
  }
  return patternWorks(schedule, parseDate(today))
    ? { action: 'leave', label: t('float.menu.markLeave'), icon: 'bed' }
    : { action: 'work', label: t('float.menu.markWork'), icon: 'calendarCheck' }
})

function toggleTodayMark() {
  const mark = todayMark.value
  const today = live.snap?.date
  if (!mark || !today) return Promise.resolve()
  return run(() =>
    settings.save((draft) => {
      if (mark.action === 'clear') delete draft.schedule.dayOverrides[today]
      else draft.schedule.dayOverrides[today] = mark.action
    }),
  )
}

/** 执行一个动作后关闭菜单；失败也不把菜单卡在那里 */
async function run(action: () => Promise<unknown>) {
  try {
    await action()
  } catch (error) {
    console.error(error)
  }
  emit('close')
}

function setForm(form: Form) {
  return run(() => api.setForm(form))
}

function setHide(mode: HideMode) {
  return run(() => api.setHideMode(mode))
}

function toggleClickThrough() {
  return run(() => api.toggleClickThrough())
}

function setManual(mode: ManualMode) {
  return run(() => api.setManualMode(mode))
}

function toggleTopmost() {
  return run(() => settings.patch('display', { alwaysOnTop: !current.value?.display.alwaysOnTop }))
}

function toggleFlex() {
  return run(() => api.setFlexVisible(true))
}

function hide() {
  return run(() => api.toggleFloatVisible())
}

function openSettings() {
  return run(() => api.openPanel('settings'))
}

function quit() {
  return run(() => api.quit())
}
</script>

<template>
  <div class="fmenu" @contextmenu.prevent>
    <header class="fmenu__head" :class="`st-${state}`">
      <i class="fmenu__dot" />
      <span class="fmenu__state">{{ t(`state.${state}`) }}</span>
      <span class="fmenu__amount num">{{ amount }}</span>
    </header>

    <button type="button" class="fmenu__item" @click="openSettings">
      <AppIcon name="settings" :size="15" />
      <span>{{ t('float.menu.settings') }}</span>
    </button>

    <div v-if="todayMark" class="fmenu__group">
      <span class="fmenu__label">{{ t('float.menu.today') }}</span>
      <div class="fmenu__row">
        <button
          type="button"
          class="fmenu__chip"
          :class="{ 'is-active': todayMark.action === 'clear' }"
          @click="toggleTodayMark"
        >
          <AppIcon :name="todayMark.icon" :size="13" />
          {{ todayMark.label }}
        </button>
      </div>
    </div>

    <div class="fmenu__group">
      <span class="fmenu__label">{{ t('float.menu.form') }}</span>
      <div class="fmenu__row">
        <button
          type="button"
          class="fmenu__chip"
          :class="{ 'is-active': current?.display.form === 'card' }"
          @click="setForm('card')"
        >
          <AppIcon name="appWindow" :size="13" />
          {{ t('float.menu.card') }}
        </button>
        <button
          type="button"
          class="fmenu__chip"
          :class="{ 'is-active': current?.display.form === 'mini' }"
          @click="setForm('mini')"
        >
          <AppIcon name="minimize" :size="13" />
          {{ t('float.menu.mini') }}
        </button>
        <button type="button" class="fmenu__chip" @click="toggleFlex">
          <AppIcon name="maximize" :size="13" />
          {{ t('float.menu.flex') }}
        </button>
      </div>
    </div>

    <div class="fmenu__sep" />

    <div class="fmenu__group">
      <span class="fmenu__label">{{ t('float.menu.hide') }}<kbd v-if="hotkeyHide">{{ hotkeyHide }}</kbd></span>
      <div class="fmenu__row">
        <button
          v-for="option in HIDE_OPTIONS"
          :key="option.value"
          type="button"
          class="fmenu__chip"
          :class="{ 'is-active': current?.privacy.hideMode === option.value }"
          :title="t(`privacy.hide.${option.label}`)"
          @click="setHide(option.value)"
        >
          <AppIcon :name="option.icon" :size="13" />
          {{ t(`privacy.hide.${option.label}`) }}
        </button>
      </div>
    </div>

    <button type="button" class="fmenu__item" @click="toggleClickThrough">
      <AppIcon name="click" :size="15" />
      <span>{{ t('float.menu.clickThrough') }}</span>
      <i v-if="current?.privacy.clickThrough" class="fmenu__check"><AppIcon name="check" :size="13" /></i>
      <kbd v-else-if="hotkeyClick">{{ hotkeyClick }}</kbd>
    </button>

    <button type="button" class="fmenu__item" @click="toggleTopmost">
      <AppIcon :name="current?.display.alwaysOnTop ? 'pin' : 'pinOff'" :size="15" />
      <span>{{ t('float.menu.topmost') }}</span>
      <i v-if="current?.display.alwaysOnTop" class="fmenu__check"><AppIcon name="check" :size="13" /></i>
    </button>

    <template v-if="current?.monitor.enabled">
      <div class="fmenu__sep" />
      <div class="fmenu__group">
        <span class="fmenu__label">{{ t('float.menu.manual') }}</span>
        <div class="fmenu__row">
          <button
            v-for="option in MANUAL_OPTIONS"
            :key="option.value"
            type="button"
            class="fmenu__chip"
            :class="{ 'is-active': current.monitor.manual === option.value }"
            @click="setManual(option.value)"
          >
            {{ t(`monitor.manual.${option.label}`) }}
          </button>
        </div>
      </div>
    </template>

    <div class="fmenu__sep" />

    <button type="button" class="fmenu__item" @click="hide">
      <AppIcon name="eyeOff" :size="15" />
      <span>{{ t('float.menu.hideWindow') }}</span>
    </button>

    <button type="button" class="fmenu__item fmenu__item--danger" @click="quit">
      <AppIcon name="logout" :size="15" />
      <span>{{ t('float.menu.quit') }}</span>
    </button>
  </div>
</template>

<style scoped>
.fmenu {
  display: flex;
  flex-direction: column;
  gap: 0.125rem;
  padding: 0.375rem;
  border: 1px solid var(--line-strong);
  border-radius: var(--radius-md);
  background: var(--bg-1);
  box-shadow: var(--shadow-2);
  font-size: 0.8125rem;
}

.fmenu__head {
  display: flex;
  align-items: center;
  gap: 0.4375rem;
  padding: 0.4375rem 0.625rem 0.5625rem;
  color: var(--state, var(--text-3));
}

.fmenu__dot {
  width: 0.5rem;
  height: 0.5rem;
  border-radius: 50%;
  background: var(--state, var(--text-3));
}

.fmenu__state {
  color: var(--text-1);
  font-weight: 600;
}

.fmenu__amount {
  margin-left: auto;
  color: var(--amount);
  font-weight: 600;
}

.fmenu__item {
  display: flex;
  align-items: center;
  gap: 0.5625rem;
  width: 100%;
  padding: 0.4375rem 0.625rem;
  border: 0;
  border-radius: var(--radius-xs);
  background: transparent;
  color: var(--text-1);
  text-align: left;
  transition: background var(--dur-fast) var(--ease-out);
}

.fmenu__item:hover,
.fmenu__item:focus-visible {
  outline: none;
  background: var(--bg-3);
}

.fmenu__item :deep(.icon) {
  color: var(--text-3);
}

.fmenu__item--danger {
  color: var(--danger);
}

.fmenu__item--danger :deep(.icon) {
  color: var(--danger);
}

.fmenu__item--danger:hover {
  background: color-mix(in srgb, var(--danger) 14%, transparent);
}

.fmenu__check {
  display: inline-flex;
  margin-left: auto;
  color: var(--accent);
}

kbd {
  margin-left: auto;
  padding: 0 0.3125rem;
  border: 1px solid var(--line);
  border-radius: 0.25rem;
  background: var(--bg-0);
  color: var(--text-3);
  font-family: var(--font-num);
  font-size: 0.6875rem;
}

.fmenu__sep {
  height: 1px;
  margin: 0.3125rem 0.25rem;
  background: var(--line);
}

.fmenu__group {
  display: grid;
  gap: 0.3125rem;
  padding: 0.3125rem 0.25rem 0.375rem;
}

.fmenu__label {
  display: flex;
  align-items: center;
  padding: 0 0.375rem;
  color: var(--text-3);
  font-size: 0.6875rem;
}

.fmenu__row {
  display: flex;
  flex-wrap: wrap;
  gap: 0.25rem;
}

.fmenu__chip {
  display: inline-flex;
  align-items: center;
  gap: 0.25rem;
  padding: 0.25rem 0.5rem;
  border: 1px solid var(--line);
  border-radius: var(--radius-pill);
  background: var(--bg-0);
  color: var(--text-2);
  font-size: 0.75rem;
  white-space: nowrap;
  transition:
    border-color var(--dur-fast) var(--ease-out),
    color var(--dur-fast) var(--ease-out),
    background var(--dur-fast) var(--ease-out);
}

.fmenu__chip:hover {
  border-color: var(--line-strong);
  color: var(--text-1);
}

.fmenu__chip.is-active {
  border-color: var(--accent);
  background: var(--accent-soft);
  color: var(--accent);
}
</style>
