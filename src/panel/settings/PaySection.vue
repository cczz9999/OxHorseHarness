<script setup lang="ts">
// 薪资与计薪口径
import { computed, ref, watch } from 'vue'

import { api } from '../../api'
import type { CalcMode, PaidDaysMode, SalaryKind, SalarySummary } from '../../api/types'
import AppField from '../../components/ui/AppField.vue'
import AppNumber from '../../components/ui/AppNumber.vue'
import AppSegmented from '../../components/ui/AppSegmented.vue'
import AppSlider from '../../components/ui/AppSlider.vue'
import { model } from '../../composables/model'
import { t } from '../../i18n'
import { formatMoney, formatNumber } from '../../lib/format'
import { useSettingsStore } from '../../stores/settings'

const settings = useSettingsStore()
const s = computed(() => settings.settings!)

const KINDS = computed(() => [
  { value: 'monthly' as const, label: t('pay.kind.monthly') },
  { value: 'daily' as const, label: t('pay.kind.daily') },
  { value: 'hourly' as const, label: t('pay.kind.hourly') },
])

const PAID_DAYS = computed(() => [
  { value: 'schedule' as const, label: t('pay.paidDays.schedule') },
  { value: 'fixed' as const, label: t('pay.paidDays.fixed') },
])

const MODES = computed(() => [
  { value: 'work' as const, label: t('pay.mode.work') },
  { value: 'allday' as const, label: t('pay.mode.allday') },
])

const kind = model<SalaryKind>(() => s.value.salary.kind, (v) => void settings.patch('salary', { kind: v }))
const amount = model(() => s.value.salary.amount, (v) => void settings.patch('salary', { amount: v }))
const currency = model(() => s.value.salary.currency, (v) => void settings.patch('salary', { currency: v }))
const decimals = model(() => s.value.salary.decimals, (v) => void settings.patch('salary', { decimals: v }))
const paidDaysMode = model<PaidDaysMode>(
  () => s.value.salary.paidDaysMode,
  (v) => void settings.patch('salary', { paidDaysMode: v }),
)
const fixedPaidDays = model(() => s.value.salary.fixedPaidDays, (v) =>
  void settings.patch('salary', { fixedPaidDays: v }),
)
const mode = model<CalcMode>(() => s.value.schedule.mode, (v) => void settings.patch('schedule', { mode: v }))

// 折算结果由后端引擎给出：它知道当月排班天数和每日计薪小时，和悬浮窗上的数字完全一致
const summary = ref<SalarySummary | null>(null)

watch(
  () => settings.settings,
  async () => {
    try {
      summary.value = await api.salarySummary()
    } catch {
      summary.value = null
    }
  },
  { immediate: true },
)

const money = (value: number, digits = s.value.salary.decimals) =>
  formatMoney(value, s.value.salary.currency, digits)

const perSecondText = computed(() => {
  const value = summary.value?.perSecond ?? 0
  return formatMoney(value, s.value.salary.currency, Math.min(6, Math.max(4, s.value.salary.decimals)))
})
</script>

<template>
  <section>
    <h2 class="section-title">{{ t('settings.sections.pay') }}</h2>
    <p class="section-desc">{{ t('pay.desc') }}</p>

    <div class="card">
      <AppField :label="t('pay.kindLabel')">
        <AppSegmented v-model="kind" :options="KINDS" />
      </AppField>
      <AppField :label="t(`pay.amount.${kind}`)" :hint="t('pay.amountHint')">
        <AppNumber v-model="amount" :min="0" :max="100000000" :step="100" width="9.5rem" />
      </AppField>
      <AppField :label="t('pay.currency')">
        <input v-model="currency" class="input" maxlength="4" style="width: 5rem; text-align: center" />
      </AppField>
      <AppField :label="t('pay.decimals')">
        <AppSlider v-model="decimals" :min="0" :max="6" :step="1">
          <template #value="{ value }">{{ t('pay.decimalsValue', { n: value }) }}</template>
        </AppSlider>
      </AppField>
    </div>

    <div v-if="kind === 'monthly'" class="card">
      <h3 class="card__title">{{ t('pay.paidDaysTitle') }}</h3>
      <AppField :label="t('pay.paidDaysLabel')" :hint="t('pay.paidDaysHint')">
        <AppSegmented v-model="paidDaysMode" :options="PAID_DAYS" />
      </AppField>
      <AppField v-if="paidDaysMode === 'fixed'" :label="t('pay.fixedPaidDays')">
        <AppNumber v-model="fixedPaidDays" :min="1" :max="31" :step="0.25" width="7.5rem" />
      </AppField>
    </div>

    <div class="card">
      <h3 class="card__title">{{ t('pay.modeTitle') }}</h3>
      <AppField :label="t('pay.modeLabel')" :hint="t(`pay.modeHint.${mode}`)">
        <AppSegmented v-model="mode" :options="MODES" />
      </AppField>
    </div>

    <div v-if="summary" class="card card--summary">
      <h3 class="card__title">{{ t('pay.summaryTitle') }}</h3>
      <dl class="summary">
        <div class="summary__item">
          <dt>{{ t('pay.kind.monthly') }}</dt>
          <dd class="num">{{ money(summary.monthly) }}</dd>
        </div>
        <div class="summary__item">
          <dt>{{ t('pay.kind.daily') }}</dt>
          <dd class="num">{{ money(summary.daily) }}</dd>
        </div>
        <div class="summary__item">
          <dt>{{ t('pay.kind.hourly') }}</dt>
          <dd class="num">{{ money(summary.hourly) }}</dd>
        </div>
        <div class="summary__item">
          <dt>{{ t('pay.perSecond') }}</dt>
          <dd class="num">{{ perSecondText }}</dd>
        </div>
      </dl>
      <p class="card__desc summary__foot">
        {{ t('pay.summaryFoot', { days: formatNumber(summary.paidDays, 2), hours: formatNumber(summary.dailyHours, 2) }) }}
      </p>
    </div>
  </section>
</template>

<style scoped>
/* 折算结果里的数字长短差很多：卡片窄了（或者界面放大）就把四栏折成两栏、一栏 */
.card--summary {
  container-type: inline-size;
}

.summary {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 0.75rem;
  margin: 0;
}

@container (width < 30rem) {
  .summary {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
}

@container (width < 15rem) {
  .summary {
    grid-template-columns: minmax(0, 1fr);
  }
}

.summary__item {
  display: grid;
  gap: 0.125rem;
  min-width: 0;
}

.summary dt {
  color: var(--text-3);
  font-size: 0.75rem;
}

.summary dd {
  margin: 0;
  color: var(--amount);
  font-size: 1.125rem;
  font-weight: 600;
  overflow-wrap: anywhere;
}

.summary__foot {
  margin: 0.75rem 0 0;
}
</style>
