<script setup lang="ts">
// 迷你条：只留金额 + 一个关键时间点，双击悬浮卡片切换过来。
import { computed } from 'vue'

import type { Snapshot, WorkState } from '../api/types'
import { t } from '../i18n'
import { useLiveStore } from '../stores/live'
import { useSettingsStore } from '../stores/settings'
import AppIcon from '../components/ui/AppIcon.vue'
import MoneyText from '../components/MoneyText.vue'

withDefaults(defineProps<{ backdrop?: 'solid' | 'gradient' }>(), { backdrop: 'solid' })

const settings = useSettingsStore()
const live = useLiveStore()

const snap = computed<Snapshot | null>(() => live.snap)
const state = computed<WorkState>(() => snap.value?.state ?? 'rest')
const salary = computed(() => settings.settings?.salary)
const hideMode = computed(() => settings.settings?.privacy.hideMode ?? 'none')
const gold = computed(() => settings.settings?.display.goldHighlight ?? true)

/** 右侧的时间点：还没上班显示上班时间，之后显示下班时间 */
const targetText = computed(() => {
  const s = snap.value
  if (!s) return ''
  switch (s.state) {
    case 'before':
      return s.schedule.start
    case 'working':
    case 'lunch':
      return s.schedule.end
    case 'overtime':
      return `×${s.overtimeMultiplier ?? 1}`
    case 'allday':
      return '24:00'
    case 'off':
      return t('float.miniOff')
    case 'leave':
      return t('state.leave')
    default:
      return t('float.miniRest')
  }
})

const targetIcon = computed(() => (state.value === 'overtime' ? 'flame' : 'clock'))
</script>

<template>
  <div v-if="snap" class="fmini" :class="[`st-${state}`, `fmini--${backdrop}`]">
    <i class="fmini__dot" />
    <MoneyText
      class="fmini__amount"
      :value="snap.earned"
      :currency="salary?.currency ?? '¥'"
      :decimals="salary?.decimals ?? 2"
      :hide-mode="hideMode"
      :plain="!gold"
    />
    <span class="fmini__target num">
      <AppIcon :name="targetIcon" :size="13" />
      {{ targetText }}
    </span>
  </div>
</template>

<style scoped>
.fmini {
  display: inline-flex;
  align-items: center;
  gap: 0.5rem;
  padding: 0.375rem 0.75rem 0.375rem 0.625rem;
  border: 1px solid color-mix(in srgb, var(--line-strong) 70%, transparent);
  border-radius: var(--radius-pill);
  background: color-mix(in srgb, var(--bg-1) calc(var(--o-bg) * 100%), transparent);
  box-shadow: var(--shadow-1);
  white-space: nowrap;
}

.fmini--gradient {
  background: linear-gradient(110deg, color-mix(in srgb, var(--accent) 30%, var(--bg-1)), var(--bg-1));
}

.fmini.st-overtime {
  border-color: color-mix(in srgb, var(--danger) 55%, transparent);
}

.fmini.st-overtime :deep(.money) {
  color: var(--danger);
}

.fmini__dot {
  flex: none;
  width: 0.5rem;
  height: 0.5rem;
  border-radius: 50%;
  background: var(--state, var(--text-3));
}

.fmini__amount {
  font-size: 1.0625rem;
  font-weight: 600;
}

.fmini__target {
  display: inline-flex;
  align-items: center;
  gap: 0.25rem;
  padding-left: 0.5rem;
  border-left: 1px solid var(--line);
  color: var(--text-2);
  font-size: 0.8125rem;
}
</style>
