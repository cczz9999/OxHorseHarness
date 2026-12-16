<script setup lang="ts">
// 统计：今日概览、周/月汇总、月度热力图、近 14 天走势、应用排行、CSV 导出
import { computed, ref, watch } from 'vue'

import { api } from '../../api'
import type { AppUsage, DayRecord } from '../../api/types'
import AppBtn from '../../components/ui/AppBtn.vue'
import AppIcon from '../../components/ui/AppIcon.vue'
import AppProgress from '../../components/ui/AppProgress.vue'
import MoneyText from '../../components/MoneyText.vue'
import StatePill from '../../components/StatePill.vue'
import UsageRank from '../../components/UsageRank.vue'
import { t } from '../../i18n'
import {
  addDays,
  formatCompactAmount,
  formatHours,
  formatMoney,
  parseDate,
  toDateText,
} from '../../lib/format'
import { classifyDay, dailyToCsv, monthGrid, monthRange, summarize, weekRange, type Heat } from '../../lib/stats'
import { useFeedbackStore } from '../../stores/feedback'
import { useLiveStore } from '../../stores/live'
import { useSettingsStore } from '../../stores/settings'
import PeriodBrief from '../PeriodBrief.vue'

const live = useLiveStore()
const settings = useSettingsStore()
const feedback = useFeedbackStore()

const snap = computed(() => live.snap)
const today = computed(() => snap.value?.date ?? toDateText(new Date()))
const salary = computed(() => settings.settings?.salary)
const monitorOn = computed(() => settings.settings?.monitor.enabled ?? false)

const money = (value: number) =>
  salary.value ? formatMoney(value, salary.value.currency, salary.value.decimals) : ''

// ─────────────── 今日收入分账 ───────────────
const split = computed(() => {
  const income = snap.value?.income ?? { work: 0, fish: 0, overtime: 0, neutral: 0 }
  const total = income.work + income.fish + income.overtime + income.neutral
  const pct = (value: number) => (total > 0 ? (value / total) * 100 : 0)
  return [
    { key: 'work', value: income.work, pct: pct(income.work) },
    { key: 'fish', value: income.fish, pct: pct(income.fish) },
    { key: 'overtime', value: income.overtime, pct: pct(income.overtime) },
    { key: 'neutral', value: income.neutral, pct: pct(income.neutral) },
  ].filter((item) => item.value > 0)
})

// ─────────────── 历史记录 ───────────────
const view = ref({ year: parseDate(today.value).getFullYear(), month: parseDate(today.value).getMonth() + 1 })
const records = ref<DayRecord[]>([])

const byDate = computed(() => new Map(records.value.map((record) => [record.date, record])))

// 最近 31 天，用来画走势
const trendDays = computed(() => {
  const start = addDays(parseDate(today.value), -30)
  return Array.from({ length: 31 }, (_, index) => {
    const date = toDateText(addDays(start, index))
    const record = byDate.value.get(date)
    const day = Number(date.slice(8))
    return { date, earned: record?.earned ?? 0, label: date.slice(8), major: day === 1 || day % 5 === 0 }
  })
})

const trendMax = computed(() => Math.max(1, ...trendDays.value.map((day) => day.earned)))

async function load(): Promise<void> {
  const from = toDateText(addDays(parseDate(today.value), -95))
  try {
    records.value = await api.getDaily(from, today.value)
  } catch (error) {
    feedback.push(String(error), 'error')
  }
}

// 等到拿到"今天"再加载；跨零点后重新加载
watch(today, (value, previous) => {
  if (!value) return
  if (!previous) {
    view.value = { year: parseDate(value).getFullYear(), month: parseDate(value).getMonth() + 1 }
  }
  void load()
}, { immediate: true })

const week = computed(() => {
  const range = weekRange(today.value)
  return summarize(records.value.filter((r) => r.date >= range.from && r.date <= range.to))
})

const month = computed(() => {
  const range = monthRange(view.value.year, view.value.month)
  return summarize(records.value.filter((r) => r.date >= range.from && r.date <= range.to))
})

// ─────────────── 周报 / 月报 ───────────────
type ReportKind = 'week' | 'month'

/** 手动打开的战报：看的是本周、或者正在看的那个月，到今天为止 */
const report = ref<{ kind: ReportKind; from: string; to: string } | null>(null)

function openReport(kind: ReportKind): void {
  const date = today.value
  if (!date) return
  const range =
    kind === 'week'
      ? weekRange(date)
      : // 正在看的月份比现在还晚时，只算到今天
        { from: monthRange(view.value.year, view.value.month).from, to: date }
  report.value = { kind, ...range }
}

// ─────────────── 热力图 ───────────────
const grid = computed(() => monthGrid(view.value.year, view.value.month))

function heat(date: string): Heat {
  return classifyDay(byDate.value.get(date), date, today.value)
}

function shiftMonth(delta: number): void {
  const date = new Date(view.value.year, view.value.month - 1 + delta, 1)
  view.value = { year: date.getFullYear(), month: date.getMonth() + 1 }
}

function backToToday(): void {
  const date = parseDate(today.value)
  view.value = { year: date.getFullYear(), month: date.getMonth() + 1 }
}

const monthTitle = computed(() => t('stats.monthTitle', { y: view.value.year, m: view.value.month }))
const isCurrentMonth = computed(
  () =>
    view.value.year === parseDate(today.value).getFullYear() &&
    view.value.month === parseDate(today.value).getMonth() + 1,
)

const LEGEND = computed(() => ['full', 'fish', 'partial', 'rest', 'leave'] as const)

const WEEKDAYS = computed(() =>
  ['mon', 'tue', 'wed', 'thu', 'fri', 'sat', 'sun'].map((key) => t(`week.short.${key}`)),
)

// ─────────────── 应用排行（本周） ───────────────
const apps = ref<AppUsage[]>([])

watch(
  [today, monitorOn],
  async ([date, on]) => {
    apps.value = []
    if (!on || !date) return
    const range = weekRange(date)
    apps.value = await api.getAppUsageRange(range.from, range.to).catch(() => [])
  },
  { immediate: true },
)

const topApps = computed(() => apps.value.slice(0, 6))

// ─────────────── 导出 ───────────────
const exporting = ref(false)

async function exportCsv(): Promise<void> {
  exporting.value = true
  try {
    const name = `oxhorse-history-${today.value}.csv`
    const path = await api.pickSavePath([{ name: 'CSV', extensions: ['csv'] }], name)
    if (!path) return
    await api.writeTextFile(path, dailyToCsv(records.value))
    feedback.push(t('stats.exported'), 'success')
  } catch (error) {
    feedback.push(String(error), 'error')
  } finally {
    exporting.value = false
  }
}
</script>

<template>
  <div class="stats">
    <header class="stats__head">
      <h2 class="section-title">{{ t('nav.stats') }}</h2>
      <AppBtn size="sm" :disabled="exporting" @click="exportCsv">
        <AppIcon name="fileDown" :size="14" />
        {{ t('stats.export') }}
      </AppBtn>
    </header>

    <div v-if="snap" class="today" :class="`st-${snap.state}`">
      <div class="today__main">
        <StatePill :state="snap.state">{{ t(`state.${snap.state}`) }}</StatePill>
        <MoneyText
          class="today__amount"
          :value="snap.earned"
          :currency="salary?.currency ?? '¥'"
          :decimals="salary?.decimals ?? 2"
          :hide-mode="settings.settings?.privacy.hideMode"
          fit
          :min-scale="0.5"
        />
        <div class="today__sub num">
          {{ t('stats.todayTarget', { target: money(snap.dayTarget), cap: money(snap.dayCap) }) }}
        </div>
        <div class="today__progress">
          <AppProgress :value="snap.progress" />
          <span class="today__progressText num">
            {{ t('float.progress', { worked: formatHours(snap.workSeconds), planned: formatHours(snap.plannedSeconds), percent: Math.round(snap.progress * 100) }) }}
          </span>
        </div>
      </div>

      <div v-if="monitorOn" class="today__split">
        <h3 class="today__splitTitle">{{ t('stats.incomeSplit') }}</h3>
        <div class="stack">
          <i v-for="item in split" :key="item.key" :class="`stack__seg stack__seg--${item.key}`" :style="{ width: `${item.pct}%` }" />
        </div>
        <ul class="split">
          <li v-for="item in split" :key="item.key" class="split__row">
            <i class="split__dot" :class="`split__dot--${item.key}`" />
            <span>{{ t(`monitor.income.${item.key}`) }}</span>
            <span class="num split__value">{{ money(item.value) }}</span>
          </li>
        </ul>
      </div>
    </div>

    <div class="ranges">
      <div class="card range">
        <header class="range__head">
          <h3 class="card__title">{{ t('stats.week') }}</h3>
          <AppBtn size="sm" variant="ghost" @click="openReport('week')">{{ t('stats.report') }}</AppBtn>
        </header>
        <p class="range__big num">{{ money(week.earned) }}</p>
        <dl class="range__facts">
          <div><dt>{{ t('stats.avgDaily') }}</dt><dd class="num">{{ money(week.avgDaily) }}</dd></div>
          <div><dt>{{ t('stats.fullDays') }}</dt><dd class="num">{{ week.fullDays }}</dd></div>
          <div><dt>{{ t('stats.overtimeHours') }}</dt><dd class="num">{{ formatHours(week.overtimeSeconds) }}</dd></div>
        </dl>
      </div>
      <div class="card range">
        <header class="range__head">
          <h3 class="card__title">{{ monthTitle }}</h3>
          <AppBtn size="sm" variant="ghost" @click="openReport('month')">{{ t('stats.report') }}</AppBtn>
        </header>
        <p class="range__big num">{{ money(month.earned) }}</p>
        <dl class="range__facts">
          <div><dt>{{ t('stats.avgDaily') }}</dt><dd class="num">{{ money(month.avgDaily) }}</dd></div>
          <div><dt>{{ t('stats.fullDays') }}</dt><dd class="num">{{ month.fullDays }}</dd></div>
          <div><dt>{{ t('stats.overtimeHours') }}</dt><dd class="num">{{ formatHours(month.overtimeSeconds) }}</dd></div>
        </dl>
      </div>
    </div>

    <div class="card">
      <header class="card__head">
        <h3 class="card__title">{{ t('stats.heatmap') }}</h3>
        <div class="pager">
          <button type="button" class="icon-btn" :title="t('stats.prevMonth')" @click="shiftMonth(-1)">
            <AppIcon name="chevronLeft" :size="16" />
          </button>
          <span class="pager__title num">{{ monthTitle }}</span>
          <button type="button" class="icon-btn" :title="t('stats.nextMonth')" @click="shiftMonth(1)">
            <AppIcon name="chevronRight" :size="16" />
          </button>
          <button v-if="!isCurrentMonth" type="button" class="btn btn--ghost btn--sm" @click="backToToday">
            {{ t('stats.thisMonth') }}
          </button>
        </div>
      </header>

      <div class="cal">
        <span v-for="name in WEEKDAYS" :key="name" class="cal__weekday">{{ name }}</span>
        <div
          v-for="cell in grid"
          :key="cell.date"
          class="cal__cell"
          :class="[`cal__cell--${heat(cell.date)}`, { 'cal__cell--out': !cell.inMonth }]"
          :title="`${cell.date} ${byDate.get(cell.date) ? money(byDate.get(cell.date)!.earned) : ''}`"
        >
          <span class="cal__day num">{{ cell.day }}</span>
          <span v-if="byDate.get(cell.date)?.earned" class="cal__amount num">
            {{ formatCompactAmount(byDate.get(cell.date)!.earned) }}
          </span>
        </div>
      </div>

      <div class="legend">
        <span v-for="key in LEGEND" :key="key" class="legend__item">
          <i class="legend__chip" :class="`cal__cell--${key}`" />
          {{ t(`stats.status.${key}`) }}
        </span>
      </div>
    </div>

    <div class="card">
      <h3 class="card__title">{{ t('stats.trend') }}</h3>
      <div class="bars">
        <div v-for="day in trendDays" :key="day.date" class="bars__col" :title="`${day.date} ${money(day.earned)}`">
          <div class="bars__track">
            <div class="bars__fill" :class="{ 'bars__fill--rest': day.earned <= 0 }" :style="{ height: `${(day.earned / trendMax) * 100}%` }" />
          </div>
          <span v-if="day.major" class="bars__label num">{{ day.label }}</span>
        </div>
      </div>
    </div>

    <div v-if="monitorOn" class="card">
      <h3 class="card__title">{{ t('stats.topApps') }}</h3>
      <UsageRank :rows="topApps" />
    </div>

    <PeriodBrief v-if="report" :key="report.kind" v-bind="report" @close="report = null" />
  </div>
</template>

<style scoped>
.stats {
  display: grid;
  /* 下面几块"窄了就改排版"都以它的宽度为准 */
  container-type: inline-size;
  gap: 0.875rem;
  max-width: 52rem;
  padding: 1.25rem 1.75rem 2rem;
}

.stats__head,
.card__head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 1rem;
  margin-bottom: 0.5rem;
}

.stats__head {
  margin-bottom: 0;
}

.stats__head .section-title {
  margin: 0;
}

.today {
  display: grid;
  grid-template-columns: minmax(0, 1.4fr) minmax(0, 1fr);
  gap: 1.25rem;
  padding: 1.125rem 1.375rem;
  border: 1px solid var(--line);
  border-radius: var(--radius-md);
  background:
    radial-gradient(90% 120% at 0% 0%, color-mix(in srgb, var(--state, var(--accent)) 9%, transparent), transparent 60%),
    var(--bg-1);
}

.today__main,
.today__split {
  min-width: 0;
}

/* 窄窗口（或者界面放大）时左右两栏上下叠放，大数字才有地方摆 */
@container (width < 36rem) {
  .today {
    grid-template-columns: minmax(0, 1fr);
  }
}

.today__amount {
  display: block;
  max-width: 100%;
  margin: 0.5rem 0 0.125rem;
  font-size: 2.5rem;
  font-weight: 600;
}

.today__sub {
  color: var(--text-3);
  font-size: 0.8125rem;
  overflow-wrap: anywhere;
}

.today__progress {
  display: grid;
  gap: 0.375rem;
  margin-top: 0.75rem;
}

.today__progressText {
  color: var(--text-3);
  font-size: 0.75rem;
}

.today__splitTitle {
  margin-bottom: 0.625rem;
  color: var(--text-2);
  font-size: 0.8125rem;
  font-weight: 600;
}

.stack {
  display: flex;
  height: 0.625rem;
  overflow: hidden;
  border-radius: var(--radius-pill);
  background: var(--bg-3);
}

.stack__seg--work {
  background: var(--ok);
}

.stack__seg--fish {
  background: var(--info);
}

.stack__seg--overtime {
  background: var(--danger);
}

.stack__seg--neutral {
  background: var(--text-3);
}

.split {
  display: grid;
  gap: 0.25rem;
  margin: 0.625rem 0 0;
  padding: 0;
  list-style: none;
  font-size: 0.8125rem;
}

.split__row {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  min-width: 0;
  color: var(--text-2);
}

.split__dot {
  width: 0.5rem;
  height: 0.5rem;
  border-radius: 50%;
  background: var(--text-3);
}

.split__dot--work {
  background: var(--ok);
}

.split__dot--fish {
  background: var(--info);
}

.split__dot--overtime {
  background: var(--danger);
}

.split__value {
  margin-left: auto;
  color: var(--text-1);
  overflow-wrap: anywhere;
}

.ranges {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(min(100%, 17rem), 1fr));
  gap: 0.875rem;
}

.range {
  min-width: 0;
}

.ranges .card + .card {
  margin-top: 0;
}

.range__head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 0.75rem;
}

.range__head .card__title {
  margin-bottom: 0;
}

.range__big {
  margin: 0.25rem 0 0.625rem;
  color: var(--amount);
  font-size: 1.625rem;
  font-weight: 600;
  overflow-wrap: anywhere;
}

.range__facts {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 0.75rem;
  margin: 0;
}

.range__facts div {
  display: grid;
  gap: 0.125rem;
  min-width: 0;
}

.range__facts dt {
  color: var(--text-3);
  font-size: 0.75rem;
}

.range__facts dd {
  margin: 0;
  color: var(--text-1);
  font-size: 0.875rem;
  overflow-wrap: anywhere;
}

.pager {
  display: flex;
  align-items: center;
  gap: 0.25rem;
}

.pager__title {
  min-width: 5.5rem;
  color: var(--text-2);
  font-size: 0.8125rem;
  text-align: center;
}

.cal {
  display: grid;
  grid-template-columns: repeat(7, minmax(0, 1fr));
  gap: 0.25rem;
}

.cal__weekday {
  padding: 0.25rem 0;
  color: var(--text-3);
  font-size: 0.6875rem;
  text-align: center;
}

.cal__cell {
  display: grid;
  align-content: center;
  justify-items: center;
  gap: 0.0625rem;
  min-height: 2.875rem;
  border: 1px solid transparent;
  border-radius: var(--radius-sm);
  background: var(--bg-2);
}

.cal__cell--out {
  opacity: 0.35;
}

.cal__cell--full {
  background: color-mix(in srgb, var(--accent) 34%, var(--bg-2));
}

.cal__cell--partial {
  background: color-mix(in srgb, var(--accent) 15%, var(--bg-2));
}

.cal__cell--fish {
  background: color-mix(in srgb, var(--info) 24%, var(--bg-2));
}

.cal__cell--rest,
.cal__cell--leave {
  background: var(--bg-0);
}

.cal__cell--leave {
  border-color: color-mix(in srgb, var(--warn) 45%, transparent);
}

.cal__cell--today {
  border-color: var(--accent);
}

.cal__cell--future {
  background: transparent;
  border: 1px dashed var(--line);
}

.cal__day {
  color: var(--text-2);
  font-size: 0.75rem;
}

.cal__cell--full .cal__day {
  color: var(--text-1);
}

.cal__amount {
  color: var(--text-3);
  font-size: 0.625rem;
}

.legend {
  display: flex;
  flex-wrap: wrap;
  gap: 0.875rem;
  margin-top: 0.75rem;
  color: var(--text-3);
  font-size: 0.75rem;
}

.legend__item {
  display: inline-flex;
  align-items: center;
  gap: 0.375rem;
}

.legend__chip {
  width: 0.75rem;
  height: 0.75rem;
  border-radius: 0.1875rem;
}

.bars {
  display: grid;
  /* 日期字号跟着自己的宽度走：窄的时候跟着变小，不会比一根柱子还宽 */
  container-type: inline-size;
  grid-template-columns: repeat(31, minmax(0, 1fr));
  gap: 0.1875rem;
  align-items: end;
  height: 7.5rem;
}

.bars__col {
  min-width: 0;
  display: grid;
  grid-template-rows: 1fr auto;
  justify-items: center;
  gap: 0.1875rem;
  height: 100%;
}

.bars__track {
  display: flex;
  align-items: flex-end;
  width: 100%;
  height: 100%;
}

.bars__fill {
  width: 100%;
  min-height: 0.125rem;
  border-radius: 0.1875rem 0.1875rem 0 0;
  background: linear-gradient(180deg, var(--accent-strong), var(--accent));
  transition: height 0.5s var(--ease-out);
}

.bars__fill--rest {
  background: var(--bg-3);
}

.bars__label {
  color: var(--text-3);
  font-size: min(0.5625rem, 2.2cqw);
  white-space: nowrap;
}

</style>
