<script setup lang="ts">
// Flex 全屏模式：把悬浮窗所在的那块屏幕变成一块大看板，纯为了"炫"。
// Esc 或右上角按钮收起。
import { computed, onBeforeUnmount, onMounted } from 'vue'
import { getCurrentWindow } from '@tauri-apps/api/window'

import { api, isTauri } from '../api'
import type { Snapshot, WorkState } from '../api/types'
import { t } from '../i18n'
import {
  formatDurationCompact,
  formatDateShort,
  formatHours,
  formatMoney,
  pad2,
  weekdayName,
} from '../lib/format'
import { useLunar } from '../lib/lunar'
import { useLiveStore } from '../stores/live'
import { useSettingsStore } from '../stores/settings'
import { useTheme } from '../composables/useTheme'
import AppIcon from '../components/ui/AppIcon.vue'
import AppProgress from '../components/ui/AppProgress.vue'
import MoneyText from '../components/MoneyText.vue'
import StatePill from '../components/StatePill.vue'

const settings = useSettingsStore()
const live = useLiveStore()
useTheme()

const snap = computed<Snapshot | null>(() => live.snap)
const state = computed<WorkState>(() => snap.value?.state ?? 'rest')
const salary = computed(() => settings.settings?.salary)
const background = computed(
  () => settings.settings?.display.background ?? { kind: 'none', file: '', pauseWhenOff: true },
)
const backdrop = computed(() =>
  background.value.kind === 'gradient' || background.value.kind === 'none'
    ? 'gradient'
    : 'media',
)
const mediaUrl = computed(() => api.fileUrl(background.value.kind === 'none' ? '' : background.value.file))

const hidden = computed(() => settings.settings?.privacy.hideMode !== 'none')

// 防窥时所有金额都换成 ****
const money = (value: number) =>
  hidden.value ? '****' : salary.value ? formatMoney(value, salary.value.currency, salary.value.decimals) : ''

const dateText = computed(() => {
  const date = snap.value?.date
  return date ? `${formatDateShort(date)} ${weekdayName(date)}` : ''
})
const lunar = useLunar(computed(() => snap.value?.date ?? ''))

const timeText = computed(() => {
  const now = snap.value?.now
  if (!now) return ''
  const d = new Date(now)
  return `${pad2(d.getHours())}:${pad2(d.getMinutes())}:${pad2(d.getSeconds())}`
})

const rateText = computed(() => {
  const s = snap.value
  if (!s || !salary.value || hidden.value) return ''
  const decimals = Math.min(6, Math.max(3, salary.value.decimals))
  const mult = s.state === 'overtime' ? (s.overtimeMultiplier ?? 1) : 1
  const perSecond = formatMoney(s.perSecond * mult, salary.value.currency, decimals)
  const hourly = money(s.hourly * mult)
  return mult !== 1
    ? t('flex.rateOvertime', { rate: perSecond, mult })
    : t('float.rate', { rate: perSecond, hourly })
})

const progressText = computed(() => {
  const s = snap.value
  if (!s) return ''
  return t('float.progress', {
    worked: formatHours(s.workSeconds),
    planned: formatHours(s.plannedSeconds),
    percent: Math.round(s.progress * 100),
  })
})

const countdownText = computed(() => {
  const s = snap.value
  if (!s?.countdown) return ''
  const left = formatDurationCompact(s.countdown.seconds)
  if (s.state === 'before') return t('float.untilStart', { time: s.schedule.start, left })
  if (s.state === 'allday') return t('float.alldayLeft', { left })
  if (s.state === 'overtime') return t('flex.overtime', { time: formatHours(s.overtimeSeconds), left })
  return t('float.untilEnd', { time: s.schedule.end, left })
})

const stats = computed(() => {
  const s = snap.value
  if (!s) return []
  return [
    { label: t('flex.today'), value: money(s.todayEarned), sub: t('flex.dayTarget', { amount: money(s.dayTarget) }) },
    { label: t('flex.overtimeHours'), value: t('flex.hours', { time: formatHours(s.overtimeSeconds) }), sub: t('flex.worked', { time: formatHours(s.workSeconds) }) },
    { label: t('float.month'), value: money(s.monthEarned), sub: `/ ${money(s.monthExpected)}` },
    { label: t('float.period', { day: s.periodDay }), value: money(s.periodEarned), sub: `/ ${money(s.periodExpected)}` },
    {
      label: t('float.payday'),
      value: s.isPayday ? t('float.paydayToday') : t('flex.days', { days: s.daysToPayday }),
      sub: s.isPayday ? '' : formatDateShort(s.nextPayday),
    },
  ]
})

async function close(): Promise<void> {
  await api.setFlexVisible(false).catch(() => {})
}

function onKey(event: KeyboardEvent) {
  if (event.key === 'Escape') void close()
}

onMounted(async () => {
  window.addEventListener('keydown', onKey)
  await settings.load()
  await live.start()
  // 不抢键盘焦点的话 Esc 收不到
  if (isTauri) getCurrentWindow().setFocus().catch(() => {})
})

onBeforeUnmount(() => {
  window.removeEventListener('keydown', onKey)
  live.stop()
})
</script>

<template>
  <div v-if="snap" class="flex" :class="[`st-${state}`, `flex--${backdrop}`]">
    <video
      v-if="backdrop === 'media' && background.kind === 'video'"
      class="flex__media"
      :src="mediaUrl"
      autoplay
      loop
      muted
      playsinline
    />
    <img v-else-if="backdrop === 'media'" class="flex__media" :src="mediaUrl" alt="" draggable="false" />
    <div class="flex__veil" />

    <button type="button" class="icon-btn flex__close" :title="t('flex.close')" @click="close">
      <AppIcon name="x" :size="20" />
    </button>

    <div class="flex__body">
      <header class="flex__head">
        <StatePill :state="state" class="flex__pill">{{ t(`state.${state}`) }}</StatePill>
        <span class="flex__date">{{ dateText }}<template v-if="lunar"> · {{ lunar }}</template></span>
        <span class="flex__time num">{{ timeText }}</span>
      </header>

      <section class="flex__hero">
        <MoneyText
          class="flex__amount"
          :value="snap.earned"
          :currency="salary?.currency ?? '¥'"
          :decimals="salary?.decimals ?? 2"
          :hide-mode="settings.settings?.privacy.hideMode"
          fit
          :min-scale="0.35"
        />
        <div class="flex__rate num">{{ rateText }}</div>

        <div class="flex__progress">
          <AppProgress :value="snap.progress" />
          <div class="flex__progressText">{{ progressText }}</div>
        </div>

        <div class="flex__countdown">
          <AppIcon class="flex__countdownIcon" :name="state === 'overtime' ? 'flame' : 'clock'" :size="20" />
          <span>{{ countdownText }}</span>
        </div>
      </section>

      <section class="flex__stats">
        <div v-for="stat in stats" :key="stat.label" class="flex__stat">
          <span class="flex__statLabel">{{ stat.label }}</span>
          <span class="flex__statValue num">{{ stat.value }}</span>
          <span class="flex__statSub num">{{ stat.sub }}</span>
        </div>
      </section>

      <p v-if="snap.quote && !hidden" class="flex__quote">{{ t('float.quoteWrap', { quote: snap.quote }) }}</p>
    </div>
  </div>
</template>

<style scoped>
.flex {
  position: relative;
  display: flex;
  height: 100%;
  overflow: hidden;
  color: var(--text-1);
  background: var(--bg-0);
}

/* 动态渐变背景：两团很暗的光缓慢游走 */
.flex--gradient {
  background:
    radial-gradient(60% 70% at 15% 20%, color-mix(in srgb, var(--accent) 16%, transparent), transparent 70%),
    radial-gradient(55% 65% at 85% 80%, color-mix(in srgb, var(--state) 14%, transparent), transparent 70%),
    var(--bg-0);
  background-size:
    100% 100%,
    100% 100%,
    100% 100%;
  animation: flex-drift 18s ease-in-out infinite alternate;
}

.flex__media {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  object-fit: cover;
}

.flex__veil {
  position: absolute;
  inset: 0;
  background: linear-gradient(180deg, rgb(0 0 0 / 0.35), rgb(0 0 0 / 0.62));
}

.flex__close {
  position: absolute;
  top: 1.25rem;
  right: 1.25rem;
  z-index: 2;
  width: 2.5rem;
  height: 2.5rem;
  border-radius: 50%;
  background: rgb(0 0 0 / 0.3);
  color: var(--text-2);
}

.flex__body {
  position: relative;
  z-index: 1;
  display: flex;
  flex: 1;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 3.5vmin;
  padding: 5vmin 6vmin;
}

.flex__head {
  display: flex;
  align-items: center;
  gap: 1.25rem;
  color: var(--text-2);
  font-size: clamp(0.875rem, 1.8vmin, 1.5rem);
}

.flex__pill {
  padding: 0.4em 0.9em 0.4em 0.75em;
  font-size: 1em;
}

.flex__time {
  color: var(--text-1);
}

.flex__hero {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 2vmin;
}

.flex__amount {
  max-width: 100%;
  font-size: clamp(3.5rem, 15vmin, 13rem);
  font-weight: 600;
  letter-spacing: -0.015em;
}

.flex__rate {
  color: var(--text-2);
  font-size: clamp(0.875rem, 2.4vmin, 2rem);
}

.flex__progress {
  width: min(52vmin, 46rem);
  margin-top: 1vmin;
}

.flex__progress :deep(.track) {
  height: clamp(0.5rem, 1vmin, 0.875rem);
}

.flex__progressText {
  margin-top: 0.75vmin;
  color: var(--text-3);
  font-size: clamp(0.75rem, 1.7vmin, 1.375rem);
  text-align: center;
}

.flex__countdown {
  display: flex;
  align-items: center;
  gap: 0.5em;
  color: var(--state, var(--text-2));
  font-size: clamp(1rem, 2.8vmin, 2.25rem);
  font-weight: 600;
}

.flex__countdownIcon {
  width: 0.9em;
  height: 0.9em;
}

.flex__stats {
  /* 五格放不满一行时自动折行，不会伸出屏幕被裁掉 */
  display: flex;
  flex-wrap: wrap;
  justify-content: center;
  max-width: 100%;
  gap: 1px;
  overflow: hidden;
  border: 1px solid rgb(255 255 255 / 0.08);
  border-radius: var(--radius-md);
  background: rgb(255 255 255 / 0.08);
}

.flex__stat {
  display: grid;
  gap: 0.4vmin;
  min-width: 13vmin;
  padding: 1.8vmin 2.4vmin;
  background: rgb(10 9 12 / 0.55);
  text-align: center;
}

.flex__statLabel {
  color: var(--text-3);
  font-size: clamp(0.6875rem, 1.4vmin, 1.125rem);
}

.flex__statValue {
  color: var(--text-1);
  font-size: clamp(1rem, 2.4vmin, 2rem);
  font-weight: 600;
  white-space: nowrap;
}

.flex__statSub {
  color: var(--text-3);
  font-size: clamp(0.6875rem, 1.4vmin, 1.125rem);
  white-space: nowrap;
}

.flex__quote {
  color: var(--text-3);
  font-size: clamp(0.8125rem, 1.6vmin, 1.25rem);
  text-align: center;
}

@keyframes flex-drift {
  from {
    background-position:
      0 0,
      0 0,
      0 0;
  }
  to {
    background-position:
      8% 6%,
      -8% -5%,
      0 0;
  }
}
</style>
