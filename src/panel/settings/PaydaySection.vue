<script setup lang="ts">
// 发薪日与周期
import { computed } from 'vue'

import type { Snapshot } from '../../api/types'
import AppField from '../../components/ui/AppField.vue'
import AppNumber from '../../components/ui/AppNumber.vue'
import AppToggle from '../../components/ui/AppToggle.vue'
import { model } from '../../composables/model'
import { t } from '../../i18n'
import { formatDateLong, formatMoney, weekdayName } from '../../lib/format'
import { useLiveStore } from '../../stores/live'
import { useSettingsStore } from '../../stores/settings'

const settings = useSettingsStore()
const live = useLiveStore()
const s = computed(() => settings.settings!)

const day = model(() => s.value.payday.day, (v) => void settings.patch('payday', { day: v }))
const autoAdvance = model(() => s.value.payday.autoAdvance, (v) =>
  void settings.patch('payday', { autoAdvance: v }),
)

const snap = computed<Snapshot | null>(() => live.snap)

const money = (value: number) =>
  formatMoney(value, s.value.salary.currency, s.value.salary.decimals)

const paydayText = computed(() => {
  const current = snap.value
  if (!current) return ''
  const date = `${formatDateLong(current.nextPayday)} ${weekdayName(current.nextPayday)}`
  return current.isPayday ? t('payday.isToday', { date }) : t('payday.inDays', { date, days: current.daysToPayday })
})

const periodText = computed(() => {
  const current = snap.value
  if (!current) return ''
  return t('payday.periodLine', {
    start: current.periodStart,
    day: current.periodDay,
    len: current.periodLen,
    earned: money(current.periodEarned),
  })
})
</script>

<template>
  <section>
    <h2 class="section-title">{{ t('settings.sections.payday') }}</h2>
    <p class="section-desc">{{ t('payday.desc') }}</p>

    <div class="card">
      <AppField :label="t('payday.day')" :hint="t('payday.dayHint')">
        <AppNumber v-model="day" :min="1" :max="28" :step="1" width="6rem" />
      </AppField>
      <AppField :label="t('payday.autoAdvance')" :hint="t('payday.autoAdvanceHint')">
        <AppToggle v-model="autoAdvance" />
      </AppField>
    </div>

    <div v-if="snap" class="card">
      <h3 class="card__title">{{ t('payday.preview') }}</h3>
      <dl class="preview">
        <div class="preview__row">
          <dt>{{ t('payday.next') }}</dt>
          <dd>{{ paydayText }}</dd>
        </div>
        <div class="preview__row">
          <dt>{{ t('payday.period') }}</dt>
          <dd class="num">{{ periodText }}</dd>
        </div>
      </dl>
    </div>
  </section>
</template>

<style scoped>
.preview {
  margin: 0;
}

.preview__row {
  display: flex;
  justify-content: space-between;
  gap: 1rem;
  padding: 0.375rem 0;
  font-size: 0.8125rem;
}

.preview dt {
  color: var(--text-3);
}

.preview dd {
  margin: 0;
  color: var(--text-1);
  text-align: right;
}
</style>
