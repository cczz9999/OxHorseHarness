<script setup lang="ts">
// 作息日历：一眼看清哪天上班、哪天休息；点一下就能把某天标记为请假 / 休息 / 上班。
import { computed, ref, watch } from 'vue'

import { api } from '../../api'
import type { DayRecord, DayOverride } from '../../api/types'
import AppBtn from '../../components/ui/AppBtn.vue'
import AppIcon from '../../components/ui/AppIcon.vue'
import { t } from '../../i18n'
import { formatCompactAmount, formatMoney, parseDate, toDateText } from '../../lib/format'
import { monthGrid } from '../../lib/stats'
import { nextOverride, patternWorks, resolveDay, unmarkedHolidays, type ResolvedDay } from '../../lib/schedule'
import { useFeedbackStore } from '../../stores/feedback'
import { useLiveStore } from '../../stores/live'
import { usePanelStore } from '../../stores/panel'
import { useSettingsStore } from '../../stores/settings'

const live = useLiveStore()
const settings = useSettingsStore()
const panel = usePanelStore()
const feedback = useFeedbackStore()

const today = computed(() => live.snap?.date ?? toDateText(new Date()))
const schedule = computed(() => settings.settings?.schedule)

const view = ref({ year: 0, month: 0 })
const importingHolidays = ref(false)
const canImportHolidays = computed(() =>
  Boolean(schedule.value) && view.value.year >= parseDate(today.value).getFullYear(),
)

watch(
  today,
  (value) => {
    if (!value || view.value.year) return
    const date = parseDate(value)
    view.value = { year: date.getFullYear(), month: date.getMonth() + 1 }
  },
  { immediate: true },
)

const grid = computed(() => (view.value.year ? monthGrid(view.value.year, view.value.month) : []))

// 已落库的收入，显示在过去的日期上
const records = ref<DayRecord[]>([])
const byDate = computed(() => new Map(records.value.map((record) => [record.date, record])))

watch(
  () => [view.value.year, view.value.month, today.value] as const,
  async ([year, month, end]) => {
    if (!year) return
    const from = toDateText(new Date(year, month - 1, 1))
    const to = toDateText(new Date(year, month, 0))
    records.value = await api.getDaily(from, to < end ? to : end).catch(() => [])
  },
  { immediate: true },
)

function kind(date: string): ResolvedDay | null {
  return schedule.value ? resolveDay(schedule.value, date) : null
}

function overrideOf(date: string): DayOverride | undefined {
  return schedule.value?.dayOverrides[date]
}

/** 点击循环：默认 → 请假 → 休息（休息日则是 → 上班） */
function clickDay(date: string): void {
  if (!schedule.value) return
  void settings.save((draft) => {
    draft.schedule.dayOverrides = nextOverride(draft.schedule, date)
  })
}

async function importHolidays(): Promise<void> {
  if (!canImportHolidays.value || importingHolidays.value) return
  const year = view.value.year
  importingHolidays.value = true
  try {
    const dates = await api.fetchHolidays(year)
    const current = schedule.value
    if (!current) return
    if (Object.keys(unmarkedHolidays(current, dates, today.value)).length === 0) {
      feedback.push(t('calendar.holidaysNoChanges', { year }))
      return
    }

    let added: Record<string, DayOverride> = {}
    await settings.save((draft) => {
      added = unmarkedHolidays(draft.schedule, dates, today.value)
      Object.assign(draft.schedule.dayOverrides, added)
    })
    const saved = schedule.value?.dayOverrides
    const entries = Object.entries(added)
    if (entries.every(([date, kind]) => saved?.[date] === kind)) {
      feedback.push(
        entries.length
          ? t('calendar.holidaysImported', { year, count: entries.length })
          : t('calendar.holidaysNoChanges', { year }),
        entries.length ? 'success' : 'info',
      )
    }
  } catch (error) {
    feedback.push(String(error), 'error')
  } finally {
    importingHolidays.value = false
  }
}

const scheduled = computed(() => {
  if (!schedule.value) return 0
  return grid.value.filter((cell) => {
    if (!cell.inMonth) return false
    const override = overrideOf(cell.date)
    if (override === 'work') return true
    if (override === 'rest') return false
    return patternWorks(schedule.value!, parseDate(cell.date))
  }).length
})

const monthTitle = computed(() => t('stats.monthTitle', { y: view.value.year, m: view.value.month }))
const isCurrentMonth = computed(() => {
  if (!today.value) return false
  const date = parseDate(today.value)
  return date.getFullYear() === view.value.year && date.getMonth() + 1 === view.value.month
})

function shift(delta: number): void {
  const date = new Date(view.value.year, view.value.month - 1 + delta, 1)
  view.value = { year: date.getFullYear(), month: date.getMonth() + 1 }
}

function backToToday(): void {
  const date = parseDate(today.value)
  view.value = { year: date.getFullYear(), month: date.getMonth() + 1 }
}

const WEEKDAYS = computed(() =>
  ['mon', 'tue', 'wed', 'thu', 'fri', 'sat', 'sun'].map((key) => t(`week.short.${key}`)),
)

/** 格子的提示：有收入的日期先报金额，再提醒可以点 */
function dayTitle(date: string): string {
  const record = byDate.value.get(date)
  const hint = t('calendar.clickHint')
  const salary = settings.settings?.salary
  if (!record?.earned || !salary) return hint
  return `${formatMoney(record.earned, salary.currency, salary.decimals)} · ${hint}`
}

const MARKS: Record<DayOverride, { text: string; cls: string }> = {
  leave: { text: 'leave', cls: 'leave' },
  rest: { text: 'rest', cls: 'rest' },
  work: { text: 'work', cls: 'work' },
}
</script>

<template>
  <div class="calendar">
    <header class="calendar__head">
      <div>
        <h2 class="section-title">{{ t('nav.calendar') }}</h2>
        <p class="section-desc">{{ t('calendar.desc') }}</p>
      </div>
      <div class="calendar__actions">
        <AppBtn
          v-if="canImportHolidays"
          size="sm"
          :disabled="importingHolidays"
          :title="t('calendar.holidaysHint')"
          @click="importHolidays"
        >
          {{ importingHolidays ? t('calendar.holidaysImporting') : t('calendar.holidaysImport', { year: view.year }) }}
        </AppBtn>
        <AppBtn
          v-if="schedule?.restSystem === 'custom'"
          size="sm"
          @click="panel.go('settings', 'schedule')"
        >
          {{ t('calendar.restSetting') }}
        </AppBtn>
      </div>
    </header>

    <div class="card">
      <header class="card__head">
        <div class="pager">
          <button type="button" class="icon-btn" :title="t('stats.prevMonth')" @click="shift(-1)">
            <AppIcon name="chevronLeft" :size="16" />
          </button>
          <span class="pager__title num">{{ monthTitle }}</span>
          <button type="button" class="icon-btn" :title="t('stats.nextMonth')" @click="shift(1)">
            <AppIcon name="chevronRight" :size="16" />
          </button>
          <button v-if="!isCurrentMonth" type="button" class="btn btn--ghost btn--sm" @click="backToToday">
            {{ t('stats.thisMonth') }}
          </button>
        </div>
        <span class="calendar__count num">{{ t('calendar.scheduled', { n: scheduled }) }}</span>
      </header>

      <div class="grid">
        <span v-for="name in WEEKDAYS" :key="name" class="grid__weekday">{{ name }}</span>
        <button
          v-for="cell in grid"
          :key="cell.date"
          type="button"
          class="day"
          :class="[
            `day--${kind(cell.date) ?? 'rest'}`,
            {
              'day--out': !cell.inMonth,
              'day--today': cell.date === today,
              'day--future': cell.date > today,
              'day--marked': !!overrideOf(cell.date),
            },
          ]"
          :title="dayTitle(cell.date)"
          @click="clickDay(cell.date)"
        >
          <span class="day__top">
            <span class="day__num num">{{ cell.day }}</span>
            <span
              v-if="overrideOf(cell.date) && overrideOf(cell.date) !== 'rest'"
              class="day__mark"
              :class="`day__mark--${overrideOf(cell.date)}`"
            >
              {{ t(`calendar.mark.${MARKS[overrideOf(cell.date)!].text}`) }}
            </span>
          </span>
          <span class="day__amount num">
            <template v-if="byDate.get(cell.date)?.earned">{{ formatCompactAmount(byDate.get(cell.date)!.earned) }}</template>
            <template v-else-if="kind(cell.date) === 'rest' && cell.inMonth">{{ t('calendar.mark.rest') }}</template>
          </span>
        </button>
      </div>

      <div class="legend">
        <span class="legend__item"><i class="legend__chip day--work" />{{ t('calendar.legend.work') }}</span>
        <span class="legend__item"><i class="legend__chip day--rest" />{{ t('calendar.legend.rest') }}</span>
        <span class="legend__item"><i class="legend__chip day--leave" />{{ t('calendar.legend.leave') }}</span>
        <span class="legend__item"><i class="legend__chip day--work day--marked" />{{ t('calendar.legend.extraWork') }}</span>
        <span class="legend__hint">{{ t('calendar.hint') }}</span>
      </div>
    </div>

  </div>
</template>

<style scoped>
.calendar {
  display: grid;
  gap: 0.875rem;
  max-width: 52rem;
  padding: 1.25rem 1.75rem 2rem;
}

.calendar__head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 1rem;
}

.calendar__actions {
  display: flex;
  flex-wrap: wrap;
  justify-content: flex-end;
  gap: 0.5rem;
}

.card__head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 1rem;
  margin-bottom: 0.75rem;
}

.pager {
  display: flex;
  align-items: center;
  gap: 0.25rem;
}

.pager__title {
  min-width: 5.5rem;
  color: var(--text-1);
  font-size: 0.9375rem;
  font-weight: 600;
  text-align: center;
}

.calendar__count {
  color: var(--text-3);
  font-size: 0.8125rem;
}

/* 日历卡片窄了（小窗口、界面放大）就把格子和间距收一收，给格子里的金额多留一点地方 */
.card {
  container-type: inline-size;
}

.grid {
  display: grid;
  grid-template-columns: repeat(7, minmax(0, 1fr));
  gap: 0.375rem;
}

.grid__weekday {
  padding: 0.25rem 0;
  color: var(--text-3);
  font-size: 0.75rem;
  text-align: center;
}

.day {
  display: grid;
  align-content: space-between;
  gap: 0.25rem;
  min-height: 4rem;
  padding: 0.4375rem 0.5625rem;
  border: 1px solid transparent;
  border-radius: var(--radius-sm);
  background: color-mix(in srgb, var(--accent) 13%, var(--bg-2));
  text-align: left;
  transition:
    border-color var(--dur-fast) var(--ease-out),
    background var(--dur-fast) var(--ease-out),
    transform var(--dur-fast) var(--ease-out);
}

.day:hover {
  border-color: var(--line-strong);
}

.day:active {
  transform: scale(0.97);
}

.day--rest {
  background: var(--bg-0);
}

.day--out {
  opacity: 0.3;
}

.day--future {
  background: transparent;
  border: 1px dashed var(--line);
}

.day--today {
  border-color: var(--accent);
  box-shadow: 0 0 0 2px var(--accent-soft);
}

.day__top {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 0.25rem;
}

.day__num {
  color: var(--text-1);
  font-size: 0.875rem;
  font-weight: 600;
}

.day--rest .day__num {
  color: var(--text-2);
}

.day__mark {
  padding: 0 0.3125rem;
  border-radius: var(--radius-pill);
  font-size: 0.625rem;
  line-height: 1.25;
}

.day__mark--leave {
  background: color-mix(in srgb, var(--warn) 20%, transparent);
  color: var(--warn);
}

.day__mark--work {
  background: var(--accent-soft);
  color: var(--accent);
}

.day__amount {
  overflow: hidden;
  color: var(--text-3);
  font-size: 0.6875rem;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.day--work .day__amount {
  color: var(--text-2);
}

@container (width < 30rem) {
  .grid {
    gap: 0.25rem;
  }

  .day {
    padding-right: 0.375rem;
    padding-left: 0.375rem;
  }
}

.legend {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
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
  width: 0.875rem;
  height: 0.875rem;
  border-radius: 0.1875rem;
}

.legend__hint {
  margin-left: auto;
}

</style>
