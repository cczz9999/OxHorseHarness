<script setup lang="ts">
// 作息与排班：上下班时间、午休、每周工作日、休息制度、加班
import { computed } from 'vue'

import type { DayTimes, RestSystem } from '../../api/types'
import { useLiveStore } from '../../stores/live'
import { usePanelStore } from '../../stores/panel'
import AppBtn from '../../components/ui/AppBtn.vue'
import AppField from '../../components/ui/AppField.vue'
import AppIcon from '../../components/ui/AppIcon.vue'
import AppNumber from '../../components/ui/AppNumber.vue'
import AppSegmented from '../../components/ui/AppSegmented.vue'
import AppTimeInput from '../../components/ui/AppTimeInput.vue'
import AppToggle from '../../components/ui/AppToggle.vue'
import { model } from '../../composables/model'
import { t } from '../../i18n'
import { formatDateShort } from '../../lib/format'
import { thisSaturday } from '../../lib/schedule'
import { useSettingsStore } from '../../stores/settings'

const settings = useSettingsStore()
const live = useLiveStore()
const panel = usePanelStore()
const s = computed(() => settings.settings!)

const WEEKDAYS = computed(() =>
  ['mon', 'tue', 'wed', 'thu', 'fri', 'sat', 'sun'].map((key) => t(`week.long.${key}`)),
)

const REST = computed(() => [
  { value: 'double' as const, label: t('schedule.rest.double') },
  { value: 'single' as const, label: t('schedule.rest.single') },
  { value: 'alternate' as const, label: t('schedule.rest.alternate') },
  { value: 'custom' as const, label: t('schedule.rest.custom') },
])

const start = model(() => s.value.schedule.start, (v) => void settings.patch('schedule', { start: v }))
const end = model(() => s.value.schedule.end, (v) => void settings.patch('schedule', { end: v }))
const perDayEnabled = model(() => s.value.schedule.perDayEnabled, (v) =>
  void settings.patch('schedule', { perDayEnabled: v }),
)
const lunchEnabled = model(() => s.value.schedule.lunch.enabled, (v) =>
  void settings.save((draft) => {
    draft.schedule.lunch.enabled = v
  }),
)
const lunchStart = model(() => s.value.schedule.lunch.start, (v) =>
  void settings.save((draft) => {
    draft.schedule.lunch.start = v
  }),
)
const lunchEnd = model(() => s.value.schedule.lunch.end, (v) =>
  void settings.save((draft) => {
    draft.schedule.lunch.end = v
  }),
)
const lunchPaid = model(() => s.value.schedule.lunch.paid, (v) =>
  void settings.save((draft) => {
    draft.schedule.lunch.paid = v
  }),
)
const overtimeEnabled = model(() => s.value.schedule.overtime.enabled, (v) =>
  void settings.save((draft) => {
    draft.schedule.overtime.enabled = v
  }),
)
const multiplier = model(() => s.value.schedule.overtime.multiplier, (v) =>
  void settings.save((draft) => {
    draft.schedule.overtime.multiplier = v
  }),
)
/** 0 表示不封顶 */
const capHours = model(
  () => s.value.schedule.overtime.capHours ?? 0,
  (v) =>
    void settings.save((draft) => {
      draft.schedule.overtime.capHours = v > 0 ? v : null
    }),
)

function dayTimes(index: number): DayTimes {
  return s.value.schedule.perDay[index] ?? { start: s.value.schedule.start, end: s.value.schedule.end }
}

function setDayTime(index: number, patch: Partial<DayTimes>): void {
  void settings.save((draft) => {
    draft.schedule.perDay[index] = { ...dayTimes(index), ...patch }
  })
}

function clearDayTime(index: number): void {
  void settings.save((draft) => {
    draft.schedule.perDay[index] = null
  })
}

function toggleWorkday(day: number): void {
  void settings.save((draft) => {
    const set = new Set(draft.schedule.workdays)
    if (set.has(day)) set.delete(day)
    else set.add(day)
    draft.schedule.workdays = [...set].sort((a, b) => a - b)
  })
}

/** 双休 / 单休 / 大小周本质上是几种固定的每周工作日 */
function setRestSystem(system: RestSystem): void {
  void settings.save((draft) => {
    draft.schedule.restSystem = system
    if (system === 'double') draft.schedule.workdays = [1, 2, 3, 4, 5]
    else if (system === 'single' || system === 'alternate') draft.schedule.workdays = [1, 2, 3, 4, 5, 6]
  })
}

const customRestCount = computed(
  () => Object.values(s.value.schedule.dayOverrides).filter((v) => v === 'rest').length,
)

function makeThisWeekSingleRest(): void {
  const today = live.snap?.date
  if (!today) return
  const saturday = thisSaturday(today)
  void settings.save((draft) => {
    draft.schedule.alternateAnchor = saturday
  })
}

const anchorText = computed(() =>
  s.value.schedule.alternateAnchor ? formatDateShort(s.value.schedule.alternateAnchor) : '',
)
</script>

<template>
  <section>
    <h2 class="section-title">{{ t('settings.sections.schedule') }}</h2>
    <p class="section-desc">{{ t('schedule.desc') }}</p>

    <div class="card">
      <h3 class="card__title">{{ t('schedule.hoursTitle') }}</h3>
      <AppField :label="t('schedule.workTime')" :hint="t('schedule.nightShiftHint')">
        <AppTimeInput v-model="start" />
        <span class="faint">–</span>
        <AppTimeInput v-model="end" />
      </AppField>

      <AppField :label="t('schedule.perDay')" :hint="t('schedule.perDayHint')">
        <AppToggle v-model="perDayEnabled" />
      </AppField>
      <div v-if="perDayEnabled" class="perday">
        <div v-for="(name, index) in WEEKDAYS" :key="name" class="perday__row">
          <span class="perday__name">{{ name }}</span>
          <AppTimeInput
            :model-value="dayTimes(index).start"
            @update:model-value="setDayTime(index, { start: $event })"
          />
          <span class="faint">–</span>
          <AppTimeInput
            :model-value="dayTimes(index).end"
            @update:model-value="setDayTime(index, { end: $event })"
          />
          <button
            type="button"
            class="icon-btn"
            :disabled="!s.schedule.perDay[index]"
            :title="t('schedule.perDayClear')"
            @click="clearDayTime(index)"
          >
            <AppIcon name="x" :size="14" />
          </button>
        </div>
      </div>

      <AppField :label="t('schedule.lunch')" :hint="t('schedule.lunchHint')">
        <AppToggle v-model="lunchEnabled" />
      </AppField>
      <template v-if="s.schedule.lunch.enabled">
        <AppField :label="t('schedule.lunchTime')">
          <AppTimeInput v-model="lunchStart" />
          <span class="faint">–</span>
          <AppTimeInput v-model="lunchEnd" />
        </AppField>
        <AppField :label="t('schedule.lunchPaid')" :hint="t('schedule.lunchPaidHint')">
          <AppToggle v-model="lunchPaid" />
        </AppField>
      </template>
    </div>

    <div class="card">
      <h3 class="card__title">{{ t('schedule.restTitle') }}</h3>
      <AppField :label="t('schedule.restSystem')" :hint="t(`schedule.restHint.${s.schedule.restSystem}`)">
        <AppSegmented :model-value="s.schedule.restSystem" :options="REST" @update:model-value="setRestSystem" />
      </AppField>

      <div v-if="s.schedule.restSystem !== 'custom'" class="field">
        <div class="field__text">
          <span class="field__label">{{ t('schedule.workdays') }}</span>
          <span class="field__hint">{{ t('schedule.workdaysHint') }}</span>
        </div>
        <div class="field__control weekdays">
          <button
            v-for="(name, index) in WEEKDAYS"
            :key="name"
            type="button"
            class="weekday"
            :class="{ 'is-on': s.schedule.workdays.includes(index + 1) }"
            @click="toggleWorkday(index + 1)"
          >
            {{ t(`week.short.${['mon', 'tue', 'wed', 'thu', 'fri', 'sat', 'sun'][index]}`) }}
          </button>
        </div>
      </div>

      <AppField v-if="s.schedule.restSystem === 'alternate'" :label="t('schedule.alternateLabel')" :hint="t('schedule.alternateHint', { date: anchorText })">
        <AppBtn size="sm" @click="makeThisWeekSingleRest">{{ t('schedule.alternateThisWeek') }}</AppBtn>
      </AppField>

      <AppField v-if="s.schedule.restSystem === 'custom'" :label="t('schedule.customRestLabel')" :hint="t('schedule.customRestHint', { n: customRestCount })">
        <AppBtn size="sm" @click="panel.go('calendar')">{{ t('schedule.customRestGo') }}</AppBtn>
      </AppField>
    </div>

    <div class="card">
      <h3 class="card__title">{{ t('schedule.overtimeTitle') }}</h3>
      <AppField :label="t('schedule.overtime')" :hint="t('schedule.overtimeHint')">
        <AppToggle v-model="overtimeEnabled" />
      </AppField>
      <template v-if="s.schedule.overtime.enabled">
        <AppField :label="t('schedule.multiplier')">
          <AppNumber v-model="multiplier" :min="0.1" :max="10" :step="0.1" suffix="×" />
        </AppField>
        <AppField :label="t('schedule.otCap')" :hint="t('schedule.otCapHint')">
          <AppNumber v-model="capHours" :min="0" :max="24" :step="0.5" suffix="h" />
        </AppField>
      </template>
    </div>
  </section>
</template>

<style scoped>
.perday {
  display: grid;
  gap: 0.375rem;
  padding: 0.25rem 0 0.75rem;
  margin-left: auto;
}

.perday__row {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 0.5rem;
}

.perday__name {
  min-width: 4.5rem;
  color: var(--text-2);
  font-size: 0.8125rem;
  text-align: right;
}

.weekdays {
  display: inline-flex;
  gap: 0.25rem;
}

.weekday {
  width: 2rem;
  height: 2rem;
  border: 1px solid var(--line);
  border-radius: var(--radius-sm);
  background: var(--bg-0);
  color: var(--text-2);
  font-size: 0.75rem;
  transition:
    background var(--dur-fast) var(--ease-out),
    border-color var(--dur-fast) var(--ease-out),
    color var(--dur-fast) var(--ease-out);
}

.weekday:hover {
  border-color: var(--line-strong);
  color: var(--text-1);
}

.weekday.is-on {
  border-color: var(--accent);
  background: var(--accent-soft);
  color: var(--accent);
  font-weight: 600;
}
</style>
