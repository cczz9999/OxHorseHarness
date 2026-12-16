<script setup lang="ts">
// 周报 / 月报（战报）：一段时间里赚了多少、干了多久、和上一期比怎么样。
// 一个周期刚过完时会自动弹出一次（主面板负责排队），统计页也能随时打开本周 / 本月的。
import { computed, ref, shallowRef, watch } from 'vue'

import { api } from '../api'
import type { AppUsage, DayRecord } from '../api/types'
import AppBtn from '../components/ui/AppBtn.vue'
import AppModal from '../components/ui/AppModal.vue'
import MoneyText from '../components/MoneyText.vue'
import { t } from '../i18n'
import { formatDateShort, formatHours, formatMoney } from '../lib/format'
import { rangeBefore, summarize } from '../lib/stats'
import { useSettingsStore } from '../stores/settings'

const { kind, from, to } = defineProps<{
  kind: 'week' | 'month'
  from: string
  to: string
}>()
const emit = defineEmits<{ close: [] }>()

const settings = useSettingsStore()
const salary = computed(() => settings.settings?.salary)

const records = ref<DayRecord[]>([])
const previous = ref<DayRecord[]>([])
const usage = ref<AppUsage[]>([])
const loaded = shallowRef(false)

// 解构出来的 props 要用 getter 传给 watch，才跟得上变化（直接写 [from, to] 传进去的是两个字符串）
watch(
  [() => from, () => to],
  async ([start, end]) => {
    records.value = []
    previous.value = []
    usage.value = []
    loaded.value = false
    if (!start || !end) return
    const before = rangeBefore({ from: start, to: end }, kind)
    const [current, last, apps] = await Promise.all([
      api.getDaily(start, end).catch(() => []),
      api.getDaily(before.from, before.to).catch(() => []),
      api.getAppUsageRange(start, end).catch(() => []),
    ])
    records.value = current
    previous.value = last
    usage.value = apps
    loaded.value = true
  },
  { immediate: true },
)

const summary = computed(() => summarize(records.value))
const lastEarned = computed(() => summarize(previous.value).earned)
const fishSeconds = computed(() =>
  records.value.reduce((sum, record) => sum + record.fishSeconds, 0),
)

const money = (value: number) =>
  salary.value ? formatMoney(value, salary.value.currency, salary.value.decimals) : ''

/** 和上一期比。上一期没有收入（刚装上，或者整期休息）就没得比 */
const comparison = computed(() => {
  const last = lastEarned.value
  if (last <= 0) return null
  const delta = summary.value.earned - last
  const percent = Math.round((Math.abs(delta) / last) * 100)
  const period = kind === 'week' ? t('report.lastWeek') : t('report.lastMonth')
  if (percent === 0) return { text: t('report.same', { period }), up: false, down: false }
  const amount = money(Math.abs(delta))
  return {
    text: t(delta > 0 ? 'report.more' : 'report.less', { period, money: amount, percent }),
    up: delta > 0,
    down: delta < 0,
  }
})

/** 一句评语：先看有没有上班，再看加班多不多，最后才轮到摸鱼 */
const verdict = computed(() => {
  const s = summary.value
  if (s.days === 0) return t('report.verdict.rest')
  if (s.overtimeSeconds >= 2 * 3600) return t('report.verdict.overtime')
  if (s.workSeconds > 0 && fishSeconds.value > s.workSeconds * 0.3) return t('report.verdict.fish')
  return t('report.verdict.steady')
})

const title = computed(() => (kind === 'week' ? t('report.weekTitle') : t('report.monthTitle')))
const rangeText = computed(() => `${formatDateShort(from)} – ${formatDateShort(to)}`)

const facts = computed(() => [
  { label: t('report.days'), value: t('report.daysValue', { n: summary.value.days }) },
  { label: t('brief.hours'), value: formatHours(summary.value.workSeconds) },
  { label: t('brief.overtime'), value: formatHours(summary.value.overtimeSeconds) },
  { label: t('report.fish'), value: formatHours(fishSeconds.value) },
])

const topApps = computed(() =>
  [...usage.value]
    .sort((a, b) => b.seconds + b.otSeconds - (a.seconds + a.otSeconds))
    .slice(0, 3),
)
</script>

<template>
  <AppModal :open="true" :title="title" width="28rem" @close="emit('close')">
    <div class="report">
      <p class="report__range num">{{ rangeText }}</p>
      <p v-if="!loaded" class="faint">{{ t('common.loading') }}</p>
      <template v-else>
        <p class="report__caption">{{ t('report.earned') }}</p>
        <MoneyText
          class="report__amount"
          :value="summary.earned"
          :currency="salary?.currency ?? '¥'"
          :decimals="salary?.decimals ?? 2"
          :hide-mode="settings.settings?.privacy.hideMode"
          fit
        />
        <p v-if="comparison" class="report__compare" :class="{ 'is-up': comparison.up, 'is-down': comparison.down }">
          {{ comparison.text }}
        </p>

        <dl class="report__grid">
          <div v-for="fact in facts" :key="fact.label" class="report__cell">
            <dt>{{ fact.label }}</dt>
            <dd class="num">{{ fact.value }}</dd>
          </div>
        </dl>

        <p class="report__verdict">{{ verdict }}</p>

        <div v-if="topApps.length" class="report__apps">
          <span class="report__label">{{ t('report.topApps') }}</span>
          <div v-for="app in topApps" :key="app.process" class="report__app">
            <span class="report__appName">{{ app.process }}</span>
            <span class="report__appCategory">{{ t(`monitor.cat.${app.category}`) }}</span>
            <span class="num faint">{{ t('stats.minutes', { n: Math.round((app.seconds + app.otSeconds) / 60) }) }}</span>
          </div>
        </div>
      </template>
    </div>

    <template #foot>
      <AppBtn variant="primary" @click="emit('close')">{{ t('common.close') }}</AppBtn>
    </template>
  </AppModal>
</template>

<style scoped>
.report {
  display: grid;
  gap: 0.75rem;
}

.report__range {
  color: var(--text-2);
  font-size: 0.8125rem;
}

.report__caption {
  margin-top: 0.25rem;
  color: var(--text-3);
  font-size: 0.75rem;
}

.report__amount {
  max-width: 100%;
  font-size: 2.5rem;
  font-weight: 600;
}

.report__compare {
  color: var(--text-2);
  font-size: 0.8125rem;
}

.report__compare.is-up {
  color: var(--ok);
}

.report__compare.is-down {
  color: var(--danger);
}

.report__grid {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 0.5rem;
  margin: 0;
}

.report__cell {
  display: grid;
  gap: 0.125rem;
  min-width: 0;
  padding: 0.625rem 0.75rem;
  border: 1px solid var(--line);
  border-radius: var(--radius-sm);
  background: var(--bg-0);
}

.report__cell dt {
  color: var(--text-3);
  font-size: 0.6875rem;
}

.report__cell dd {
  margin: 0;
  color: var(--text-1);
  font-size: 1rem;
  font-weight: 600;
}

.report__verdict {
  color: var(--text-2);
}

.report__label {
  color: var(--text-3);
  font-size: 0.6875rem;
}

.report__apps {
  display: grid;
  gap: 0.375rem;
}

.report__app {
  display: flex;
  gap: 0.5rem;
  font-size: 0.8125rem;
}

.report__appName {
  flex: 1 1 auto;
  min-width: 0;
  overflow-wrap: anywhere;
}

.report__appCategory {
  flex: none;
  color: var(--text-3);
}
</style>
