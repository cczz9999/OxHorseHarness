<script setup lang="ts">
// 摸鱼统计：今日收入分账、应用排行（点一下就能归类）、每日摸鱼日报
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'

import { api } from '../../api'
import type { AppCategory, AppUsage, DayRecord, ManualMode } from '../../api/types'
import AppBtn from '../../components/ui/AppBtn.vue'
import AppIcon from '../../components/ui/AppIcon.vue'
import AppSegmented from '../../components/ui/AppSegmented.vue'
import { t } from '../../i18n'
import { addDays, formatHours, formatMoney, parseDate, toDateText } from '../../lib/format'
import { usageToCsv } from '../../lib/stats'
import { useFeedbackStore } from '../../stores/feedback'
import { useLiveStore } from '../../stores/live'
import { useSettingsStore } from '../../stores/settings'

const live = useLiveStore()
const settings = useSettingsStore()
const feedback = useFeedbackStore()

const snap = computed(() => live.snap)
const s = computed(() => settings.settings!)
const today = computed(() => snap.value?.date ?? '')
const salary = computed(() => s.value.salary)
const monitorOn = computed(() => s.value.monitor.enabled)

const money = (value: number) =>
  formatMoney(value, salary.value.currency, salary.value.decimals)

// ─────────────── 手动切换 ───────────────
const MANUAL = computed(() => [
  { value: 'auto' as const, label: t('monitor.manual.auto') },
  { value: 'work' as const, label: t('monitor.manual.work') },
  { value: 'fish' as const, label: t('monitor.manual.fish') },
])

const manual = computed<ManualMode>({
  get: () => s.value.monitor.manual,
  set: (value) => void api.setManualMode(value).catch((error) => feedback.push(String(error), 'error')),
})

// ─────────────── 今日 ───────────────
const usage = ref<AppUsage[]>([])

async function load(): Promise<void> {
  if (!today.value || !monitorOn.value) {
    usage.value = []
    return
  }
  usage.value = await api.getAppUsage(today.value).catch(() => [])
}

// 跨零点、切换手动模式后重新读取
watch([today, monitorOn, () => s.value.monitor.manual], () => void load(), { immediate: true })

// 后端每秒都在累计，这里定时刷新让排行跟着动
let refreshTimer = 0
onMounted(() => {
  refreshTimer = window.setInterval(() => void load(), 5000)
})
onBeforeUnmount(() => window.clearInterval(refreshTimer))

const split = computed(() => {
  const income = snap.value?.income ?? { work: 0, fish: 0, overtime: 0, neutral: 0 }
  const total = income.work + income.fish + income.overtime + income.neutral
  return [
    { key: 'work', value: income.work, pct: total > 0 ? (income.work / total) * 100 : 0 },
    { key: 'fish', value: income.fish, pct: total > 0 ? (income.fish / total) * 100 : 0 },
    { key: 'overtime', value: income.overtime, pct: total > 0 ? (income.overtime / total) * 100 : 0 },
    { key: 'neutral', value: income.neutral, pct: total > 0 ? (income.neutral / total) * 100 : 0 },
  ].filter((item) => item.value > 0)
})

const trackedSeconds = computed(() =>
  usage.value.reduce((sum, item) => sum + item.seconds + item.otSeconds, 0),
)

const topApps = computed(() => usage.value.slice(0, 10))
const maxAppSeconds = computed(() => Math.max(1, ...topApps.value.map((item) => item.seconds + item.otSeconds)))

const CATEGORY_ORDER: AppCategory[] = ['work', 'fish', 'neutral']

function cleanName(process: string): string {
  return process.trim().toLowerCase().replace(/\.exe$/i, '')
}

/** 把一个应用归到某一类：写进对应名单，并从另一份名单里移除 */
function setCategory(process: string, category: AppCategory): void {
  const name = cleanName(process)
  void settings.save((draft) => {
    draft.monitor.workApps = draft.monitor.workApps.filter((item) => cleanName(item) !== name)
    draft.monitor.fishApps = draft.monitor.fishApps.filter((item) => cleanName(item) !== name)
    if (category === 'work') draft.monitor.workApps.push(name)
    else if (category === 'fish') draft.monitor.fishApps.push(name)
  })
  // 先在界面上改掉，数据库里的分类会在下一次落库时跟上
  usage.value = usage.value.map((item) =>
    cleanName(item.process) === name ? { ...item, category } : item,
  )
}

function cycleCategory(item: AppUsage): void {
  const index = CATEGORY_ORDER.indexOf(item.category)
  setCategory(item.process, CATEGORY_ORDER[(index + 1) % CATEGORY_ORDER.length])
}

// ─────────────── 日报 ───────────────
const reportDate = ref('')
const reportUsage = ref<AppUsage[]>([])
const report = ref<DayRecord | null>(null)

watch(
  today,
  (value) => {
    if (value) reportDate.value = value
  },
  { immediate: true },
)

watch(reportDate, async (value) => {
  reportUsage.value = []
  report.value = null
  if (!value) return
  const [rows, days] = await Promise.all([
    api.getAppUsage(value).catch(() => []),
    api.getDaily(value, value).catch(() => []),
  ])
  reportUsage.value = rows
  report.value = days[0] ?? null
  // immediate：日期可能在监听器注册之前就已经就绪
}, { immediate: true })

const canGoForward = computed(() => !!today.value && reportDate.value < today.value)

function shiftReport(delta: number): void {
  reportDate.value = toDateText(addDays(parseDate(reportDate.value), delta))
}

function backToToday(): void {
  reportDate.value = today.value
}

const reportTop = computed(() => reportUsage.value.slice(0, 6))
const fishMinutes = computed(() => Math.round((report.value?.fishSeconds ?? 0) / 60))
const reportTotal = computed(() => reportUsage.value.reduce((sum, item) => sum + item.seconds + item.otSeconds, 0))

async function exportReport(): Promise<void> {
  const path = await api.pickSavePath(
    [{ name: 'CSV', extensions: ['csv'] }],
    `oxhorse-usage-${reportDate.value}.csv`,
  )
  if (!path) return
  await api
    .writeTextFile(path, usageToCsv(reportUsage.value))
    .then(() => feedback.push(t('stats.exported'), 'success'))
    .catch((error) => feedback.push(String(error), 'error'))
}

async function enable(): Promise<void> {
  await settings.patch('monitor', { enabled: true })
}
</script>

<template>
  <div class="monitor">
    <h2 class="section-title">{{ t('nav.monitor') }}</h2>
    <p class="section-desc">{{ t('monitor.pageDesc') }}</p>

    <div v-if="!monitorOn" class="card intro">
      <span class="intro__icon"><AppIcon name="fish" :size="30" :stroke-width="1.5" /></span>
      <div>
        <h3 class="card__title">{{ t('monitor.introTitle') }}</h3>
        <p class="card__desc">{{ t('monitor.privacy') }}</p>
        <div class="intro__actions">
          <AppBtn variant="primary" @click="enable"><AppIcon name="play" :size="15" />{{ t('monitor.enable') }}</AppBtn>
        </div>
      </div>
    </div>

    <template v-else>
      <div class="card">
        <header class="monitor__head">
          <h3 class="card__title">{{ t('monitor.todayTitle') }}</h3>
          <div class="monitor__manual">
            <span class="faint">{{ t('monitor.manualLabel') }}</span>
            <AppSegmented v-model="manual" :options="MANUAL" />
          </div>
        </header>

        <div class="stack">
          <i v-for="item in split" :key="item.key" :class="`stack__seg stack__seg--${item.key}`" :style="{ width: `${item.pct}%` }" />
        </div>
        <ul class="split">
          <li v-for="item in split" :key="item.key" class="split__row">
            <i class="split__dot" :class="`split__dot--${item.key}`" />
            <span>{{ t(`monitor.income.${item.key}`) }}</span>
            <span class="num split__value">{{ money(item.value) }}</span>
          </li>
          <li v-if="!split.length" class="faint">{{ t('monitor.noData') }}</li>
        </ul>
        <p class="faint monitor__tip">
          {{ t('monitor.tracked', { time: formatHours(trackedSeconds) }) }}
        </p>
      </div>

      <div class="card">
        <h3 class="card__title">{{ t('monitor.todayApps') }}</h3>
        <p class="card__desc">{{ t('monitor.todayAppsHint') }}</p>
        <p v-if="!topApps.length" class="faint">{{ t('monitor.noData') }}</p>
        <ul v-else class="apps">
          <li v-for="item in topApps" :key="item.process" class="apps__row">
            <button
              type="button"
              class="apps__cat"
              :class="`apps__cat--${item.category}`"
              :title="t('monitor.reclassify')"
              @click="cycleCategory(item)"
            >
              {{ t(`monitor.cat.${item.category}`) }}
            </button>
            <span class="apps__name num">{{ item.process }}</span>
            <div class="apps__track">
              <div class="apps__fill" :class="`apps__fill--${item.category}`" :style="{ width: `${((item.seconds + item.otSeconds) / maxAppSeconds) * 100}%` }" />
            </div>
            <span class="apps__time num">{{ t('stats.minutes', { n: Math.round((item.seconds + item.otSeconds) / 60) }) }}</span>
          </li>
        </ul>
      </div>

      <div class="card">
        <header class="monitor__head">
          <h3 class="card__title">{{ t('monitor.reportTitle') }}</h3>
          <div class="pager">
            <button type="button" class="icon-btn" @click="shiftReport(-1)">
              <AppIcon name="chevronLeft" :size="16" />
            </button>
            <input v-model="reportDate" class="input pager__date" type="date" :max="today" />
            <button type="button" class="icon-btn" :disabled="!canGoForward" @click="shiftReport(1)">
              <AppIcon name="chevronRight" :size="16" />
            </button>
            <AppBtn v-if="reportDate !== today" size="sm" variant="ghost" @click="backToToday">{{ t('calendar.today') }}</AppBtn>
            <AppBtn size="sm" variant="ghost" :disabled="!reportUsage.length" @click="exportReport">
              <AppIcon name="fileDown" :size="14" />
              {{ t('stats.export') }}
            </AppBtn>
          </div>
        </header>

        <dl v-if="report" class="facts">
          <div class="facts__item">
            <dt>{{ t('stats.earned') }}</dt>
            <dd class="num">{{ money(report.earned) }}</dd>
          </div>
          <div class="facts__item">
            <dt>{{ t('brief.hours') }}</dt>
            <dd class="num">{{ formatHours(report.workSeconds) }}</dd>
          </div>
          <div class="facts__item">
            <dt>{{ t('brief.overtime') }}</dt>
            <dd class="num">{{ formatHours(report.overtimeSeconds) }}</dd>
          </div>
          <div class="facts__item">
            <dt>{{ t('monitor.fishMinutes') }}</dt>
            <dd class="num">{{ fishMinutes }}</dd>
          </div>
        </dl>
        <p v-else class="faint">{{ t('monitor.noReport') }}</p>

        <ul v-if="reportTop.length" class="apps">
          <li v-for="item in reportTop" :key="item.process" class="apps__row">
            <span class="apps__cat apps__cat--static" :class="`apps__cat--${item.category}`">{{ t(`monitor.cat.${item.category}`) }}</span>
            <span class="apps__name num">{{ item.process }}</span>
            <div class="apps__track">
              <div class="apps__fill" :class="`apps__fill--${item.category}`" :style="{ width: `${((item.seconds + item.otSeconds) / Math.max(1, reportTotal)) * 100}%` }" />
            </div>
            <span class="apps__time num">{{ t('stats.minutes', { n: Math.round((item.seconds + item.otSeconds) / 60) }) }}</span>
          </li>
        </ul>
      </div>
    </template>
  </div>
</template>

<style scoped>
.monitor {
  display: grid;
  gap: 0.875rem;
  max-width: 48rem;
  padding: 1.25rem 1.75rem 2rem;
}

.intro {
  display: flex;
  gap: 1rem;
  align-items: flex-start;
}

.intro__icon {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 4rem;
  height: 4rem;
  border-radius: 1rem;
  background: color-mix(in srgb, var(--info) 16%, transparent);
  color: var(--info);
}

.intro .card__desc {
  margin-bottom: 0.75rem;
  white-space: pre-line;
}

.monitor__head {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 0.5rem 1rem;
  margin-bottom: 0.625rem;
}

.monitor__head .card__title {
  margin-bottom: 0;
}

.monitor__manual {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  font-size: 0.75rem;
}

.stack {
  display: flex;
  height: 0.75rem;
  overflow: hidden;
  border-radius: var(--radius-pill);
  background: var(--bg-2);
}

.stack__seg--work,
.split__dot--work,
.apps__fill--work {
  background: var(--ok);
}

.stack__seg--fish,
.split__dot--fish,
.apps__fill--fish {
  background: var(--info);
}

.stack__seg--overtime,
.split__dot--overtime {
  background: var(--danger);
}

.stack__seg--neutral,
.split__dot--neutral,
.apps__fill--neutral {
  background: var(--text-3);
}

.split {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(11rem, 1fr));
  gap: 0.375rem 1.5rem;
  margin: 0.875rem 0 0;
  padding: 0;
  list-style: none;
  font-size: 0.8125rem;
}

.split__row {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  color: var(--text-2);
}

.split__dot {
  width: 0.5rem;
  height: 0.5rem;
  border-radius: 50%;
}

.split__value {
  margin-left: auto;
  color: var(--text-1);
}

.monitor__tip {
  margin-top: 0.5rem;
  font-size: 0.75rem;
}

.apps {
  display: grid;
  gap: 0.375rem;
  margin: 0;
  padding: 0;
  list-style: none;
  font-size: 0.8125rem;
}

.apps__row {
  display: grid;
  grid-template-columns: 3.75rem minmax(5rem, 9rem) 1fr 4rem;
  align-items: center;
  gap: 0.625rem;
}

.apps__cat {
  padding: 0.1875rem 0;
  border: 1px solid var(--line);
  border-radius: var(--radius-pill);
  background: var(--bg-0);
  color: var(--text-2);
  font-size: 0.6875rem;
  transition:
    border-color var(--dur-fast) var(--ease-out),
    color var(--dur-fast) var(--ease-out);
}

button.apps__cat:hover {
  border-color: var(--line-strong);
  color: var(--text-1);
}

.apps__cat--work {
  border-color: transparent;
  background: color-mix(in srgb, var(--ok) 16%, transparent);
  color: var(--ok);
}

.apps__cat--fish {
  border-color: transparent;
  background: color-mix(in srgb, var(--info) 16%, transparent);
  color: var(--info);
}

.apps__name {
  overflow: hidden;
  color: var(--text-1);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.apps__track {
  height: 0.5rem;
  overflow: hidden;
  border-radius: var(--radius-pill);
  background: var(--bg-2);
}

.apps__fill {
  height: 100%;
  border-radius: inherit;
}

.apps__time {
  color: var(--text-2);
  text-align: right;
}

.pager {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 0.375rem;
}

.pager__date {
  width: 9.5rem;
}

.facts {
  display: grid;
  grid-template-columns: repeat(4, 1fr);
  gap: 0.5rem;
  margin: 0 0 0.75rem;
}

.facts__item {
  display: grid;
  gap: 0.125rem;
  padding: 0.625rem 0.75rem;
  border: 1px solid var(--line);
  border-radius: var(--radius-sm);
  background: var(--bg-0);
}

.facts dt {
  color: var(--text-3);
  font-size: 0.6875rem;
}

.facts dd {
  margin: 0;
  color: var(--text-1);
  font-size: 1rem;
  font-weight: 600;
}
</style>
