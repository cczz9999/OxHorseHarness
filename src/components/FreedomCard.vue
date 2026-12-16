<script setup lang="ts">
// 裸辞倒计时：填目标存款、已经攒了多少、每月能存，算出离"随时可以走"还有多远。
// 三个数都是用户自己填的，应用不读取任何账户。
import { computed } from 'vue'

import type { Freedom } from '../api/types'
import AppNumber from './ui/AppNumber.vue'
import AppProgress from './ui/AppProgress.vue'
import { model } from '../composables/model'
import { t } from '../i18n'
import { formatMoney, formatYearMonth } from '../lib/format'
import { freedomPlan } from '../lib/freedom'
import { useSettingsStore } from '../stores/settings'

const settings = useSettingsStore()
const s = computed(() => settings.settings!)

const freedom = computed(() => s.value.wish.freedom)

function setFreedom(patch: Partial<Freedom>): void {
  void settings.save((draft) => {
    Object.assign(draft.wish.freedom, patch)
  })
}

const target = model(() => freedom.value.target, (value) => setFreedom({ target: value }))
const saved = model(() => freedom.value.saved, (value) => setFreedom({ saved: value }))
const monthly = model(() => freedom.value.monthly, (value) => setFreedom({ monthly: value }))

const plan = computed(() => freedomPlan(freedom.value))
const money = (value: number) =>
  formatMoney(value, s.value.salary.currency, s.value.salary.decimals)
const percent = computed(() => Math.floor((plan.value?.progress ?? 0) * 100))

/** 结论：一句大字，加一句小字 */
const verdict = computed(() => {
  const current = plan.value
  // 目标还没填：给一句引导
  if (!current) return { title: t('freedom.setup'), note: '' }
  const left = t('freedom.left', { money: money(current.left) })
  if (current.done) return { title: t('freedom.doneTitle'), note: t('freedom.doneText') }
  if (current.months === null) return { title: left, note: t('freedom.noMonthly') }
  const until = t('freedom.until', { date: formatYearMonth(current.date!) })
  return {
    title: current.months === 1 ? t('freedom.month') : t('freedom.months', { n: current.months }),
    note: `${until} · ${left}`,
  }
})
</script>

<template>
  <div class="card freedom">
    <h3 class="card__title">{{ t('freedom.title') }}</h3>
    <p class="card__desc">{{ t('freedom.desc') }}</p>

    <div class="freedom__form">
      <label class="freedom__field">
        <span class="freedom__label">{{ t('freedom.target') }}</span>
        <AppNumber v-model="target" :min="0" :max="1000000000000" :step="1000" width="9.5rem" />
      </label>
      <label class="freedom__field">
        <span class="freedom__label">{{ t('freedom.saved') }}</span>
        <AppNumber v-model="saved" :min="0" :max="1000000000000" :step="1000" width="9.5rem" />
      </label>
      <label class="freedom__field">
        <span class="freedom__label">{{ t('freedom.monthly') }}</span>
        <AppNumber v-model="monthly" :min="0" :max="1000000000000" :step="500" width="9.5rem" />
      </label>
    </div>
    <p class="faint freedom__hint">{{ t('freedom.monthlyHint') }}</p>

    <template v-if="plan">
      <AppProgress :value="plan.progress" class="freedom__bar" />
      <div class="freedom__progress num">
        <span>{{ t('freedom.savedSoFar', { percent }) }}</span>
        <span>{{ money(freedom.saved) }} / {{ money(freedom.target) }}</span>
      </div>
    </template>

    <p class="freedom__verdict">{{ verdict.title }}</p>
    <p v-if="verdict.note" class="freedom__note">{{ verdict.note }}</p>
  </div>
</template>

<style scoped>
.freedom__form {
  display: flex;
  flex-wrap: wrap;
  gap: 0.75rem 1.25rem;
}

.freedom__field {
  display: grid;
  gap: 0.25rem;
}

.freedom__label {
  color: var(--text-3);
  font-size: 0.75rem;
}

.freedom__hint {
  margin-top: 0.5rem;
  font-size: 0.75rem;
}

.freedom__bar {
  --state: var(--accent);
  margin-top: 1rem;
}

.freedom__progress {
  display: flex;
  justify-content: space-between;
  margin-top: 0.375rem;
  color: var(--text-3);
  font-size: 0.75rem;
}

.freedom__verdict {
  margin-top: 0.75rem;
  color: var(--accent);
  font-size: 1.25rem;
  font-weight: 700;
  line-height: 1.35;
  overflow-wrap: anywhere;
}

.freedom__note {
  margin-top: 0.125rem;
  color: var(--text-2);
  font-size: 0.8125rem;
  overflow-wrap: anywhere;
}
</style>
