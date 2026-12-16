<script setup lang="ts">
// 主面板：左侧导航（设置 / 统计 / 日历 / 心愿单 / 摸鱼统计）+ 右侧内容。
// 面板"关闭"只是收进托盘，应用继续驻留。
import { computed, onBeforeUnmount, onMounted, ref, toRef } from 'vue'
import { getCurrentWindow } from '@tauri-apps/api/window'

import { api, isTauri } from '../api'
import type { DayRecord } from '../api/types'
import AppIcon from '../components/ui/AppIcon.vue'
import FeedbackHost from '../components/FeedbackHost.vue'
import MoneyText from '../components/MoneyText.vue'
import StatePill from '../components/StatePill.vue'
import { usePauseWhenHidden } from '../composables/usePauseWhenHidden'
import { useTheme } from '../composables/useTheme'
import { t } from '../i18n'
import { formatDateShort, pad2, weekdayName } from '../lib/format'
import { useLiveStore } from '../stores/live'
import { usePanelStore, type Page } from '../stores/panel'
import { useSettingsStore } from '../stores/settings'
import { previousMonthRange, previousWeekRange } from '../lib/stats'
import PeriodBrief from './PeriodBrief.vue'
import YesterdayBrief from './YesterdayBrief.vue'
import CalendarPage from './pages/CalendarPage.vue'
import MonitorPage from './pages/MonitorPage.vue'
import SettingsPage from './pages/SettingsPage.vue'
import StatsPage from './pages/StatsPage.vue'
import WishesPage from './pages/WishesPage.vue'

const panel = usePanelStore()
const settings = useSettingsStore()
const live = useLiveStore()
useTheme()
// 收进托盘后页面还在跑：看不见的动画（呼吸的小圆点）不该继续一帧一帧地画
usePauseWhenHidden(toRef(panel, 'visible'))

const PAGES: { key: Page; icon: string }[] = [
  { key: 'settings', icon: 'settings' },
  { key: 'stats', icon: 'chart' },
  { key: 'calendar', icon: 'calendar' },
  { key: 'wishes', icon: 'heart' },
  { key: 'monitor', icon: 'fish' },
]

const isPage = (value: string): value is Page => PAGES.some((item) => item.key === value)

/** 面板打开时可能要弹的东西。一次只弹一个，挑最重要的：月报 > 周报 > 昨日账单 */
type BriefKind = 'yesterday' | 'week' | 'month'

const brief = ref<BriefKind | null>(null)
const yesterday = ref<DayRecord | null>(null)

/** 自动弹出的周报 / 月报看的是刚过完的那一期 */
function rangeOf(kind: BriefKind): { from: string; to: string } {
  const date = snap.value?.date
  if (!date) return { from: '', to: '' }
  return kind === 'week' ? previousWeekRange(date) : previousMonthRange(date)
}

let stopNav: (() => void) | null = null
let stopFocus: (() => void) | null = null
let stopVisibility: (() => void) | null = null

const snap = computed(() => live.snap)
const state = computed(() => snap.value?.state ?? 'rest')
const salary = computed(() => settings.settings?.salary)
const hideMode = computed(() => settings.settings?.privacy.hideMode ?? 'none')

const clockText = computed(() => {
  const now = snap.value?.now
  if (!now) return ''
  const d = new Date(now)
  return `${pad2(d.getHours())}:${pad2(d.getMinutes())}`
})

const dateText = computed(() => {
  const date = snap.value?.date
  return date ? `${formatDateShort(date)} ${weekdayName(date)}` : ''
})

/**
 * 零点后第一次打开主面板时弹"昨日账单"；一个星期、一个月份过完后的第一次，弹周报 / 月报。
 * 几样同时轮到时只弹最重要的那个，没轮到的在统计页随时能看。
 * 主面板从托盘里被叫出来、或者被切回前台时会获得焦点，所以用焦点事件来触发；
 * 页面自己的 visibilitychange 在桌面壳里并不可靠（窗口隐藏时它不一定变化）。
 */
async function checkBrief(): Promise<void> {
  if (document.hidden) return
  try {
    const [record, periods] = await Promise.all([api.takeYesterdayBrief(), api.takePeriodBriefs()])
    const next: BriefKind | null = periods.month
      ? 'month'
      : periods.week
        ? 'week'
        : record
          ? 'yesterday'
          : null
    // 没有新东西就不动：这时可能正有一个弹窗开着
    if (!next) return
    if (record) yesterday.value = record
    brief.value = next
  } catch {
    // 拿不到就不弹，不影响使用
  }
}

function onVisibility(): void {
  void checkBrief()
}

onMounted(async () => {
  await settings.load()
  await live.start()
  document.addEventListener('visibilitychange', onVisibility)
  stopNav = await api.onNavigate((page) => {
    if (page === 'settings/pet') panel.go('settings', 'pet')
    else if (isPage(page)) panel.go(page)
  })
  if (isTauri) {
    stopFocus = await getCurrentWindow().onFocusChanged(({ payload: focused }) => {
      if (focused) void checkBrief()
    })
    // 面板收进托盘后窗口还在、页面还在跑；页面里的定时刷新靠这个知道该停了
    stopVisibility = await api.onPanelVisibility((visible) => {
      panel.visible = visible
    })
  }
  // 面板多半是收在托盘里启动的：问一次它现在显示着没有，之后靠上面的事件跟着变
  panel.visible = await api.windowVisible()
  await checkBrief()
})

onBeforeUnmount(() => {
  document.removeEventListener('visibilitychange', onVisibility)
  stopNav?.()
  stopFocus?.()
  stopVisibility?.()
  live.stop()
})
</script>

<template>
  <div class="panel">
    <aside class="panel__side">
      <div class="brand">
        <span class="brand__mark"><AppIcon name="yen" :size="22" /></span>
        <div>
          <div class="brand__name">牛马搭子</div>
          <div class="brand__slogan">{{ t('app.slogan') }}</div>
        </div>
      </div>

      <nav class="panel__nav">
        <button
          v-for="item in PAGES"
          :key="item.key"
          type="button"
          class="nav"
          :class="{ 'is-active': panel.page === item.key }"
          @click="panel.go(item.key)"
        >
          <AppIcon :name="item.icon" :size="18" />
          <span>{{ t(`nav.${item.key}`) }}</span>
        </button>
      </nav>

      <div v-if="snap" class="panel__today" :class="`st-${state}`">
        <StatePill :state="state">{{ t(`state.${state}`) }}</StatePill>
        <MoneyText
          class="panel__amount"
          :value="snap.earned"
          :currency="salary?.currency ?? '¥'"
          :decimals="salary?.decimals ?? 2"
          :hide-mode="hideMode"
          fit
          :min-scale="0.45"
        />
        <div class="panel__meta num">{{ clockText }} · {{ dateText }}</div>
      </div>
    </aside>

    <main class="panel__main">
      <SettingsPage v-show="panel.page === 'settings'" />
      <StatsPage v-if="panel.visited.has('stats')" v-show="panel.page === 'stats'" />
      <CalendarPage v-if="panel.visited.has('calendar')" v-show="panel.page === 'calendar'" />
      <WishesPage v-if="panel.visited.has('wishes')" v-show="panel.page === 'wishes'" />
      <MonitorPage v-if="panel.visited.has('monitor')" v-show="panel.page === 'monitor'" />
    </main>

    <FeedbackHost />
    <YesterdayBrief v-if="brief === 'yesterday'" :record="yesterday" @close="brief = null" />
    <PeriodBrief
      v-else-if="brief === 'week' || brief === 'month'"
      :key="brief"
      :kind="brief"
      v-bind="rangeOf(brief)"
      @close="brief = null"
    />
  </div>
</template>

<style scoped>
.panel {
  display: flex;
  height: 100%;
  background: var(--bg-0);
}

.panel__side {
  display: flex;
  flex: none;
  flex-direction: column;
  gap: 1rem;
  width: 220px;
  padding: 1rem 0.75rem;
  border-right: 1px solid var(--line);
  background: var(--bg-1);
}

.brand {
  display: flex;
  align-items: center;
  gap: 0.625rem;
  padding: 0.25rem 0.5rem 0.5rem;
}

.brand__mark {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 2.25rem;
  height: 2.25rem;
  border-radius: 0.625rem;
  background: color-mix(in srgb, var(--accent) 16%, transparent);
  color: var(--accent);
}

.brand__name {
  color: var(--text-1);
  font-size: 1rem;
  font-weight: 700;
  letter-spacing: 0.04em;
  line-height: 1.25;
}

.brand__slogan {
  overflow: hidden;
  color: var(--text-3);
  font-size: 0.6875rem;
  white-space: nowrap;
  text-overflow: ellipsis;
}

.panel__nav {
  display: grid;
  gap: 0.125rem;
}

.nav {
  display: flex;
  align-items: center;
  gap: 0.625rem;
  width: 100%;
  padding: 0.5rem 0.75rem;
  border: 0;
  border-radius: var(--radius-sm);
  background: transparent;
  color: var(--text-2);
  font-size: 0.875rem;
  text-align: left;
  transition:
    background var(--dur-fast) var(--ease-out),
    color var(--dur-fast) var(--ease-out);
}

.nav:hover {
  background: var(--bg-2);
  color: var(--text-1);
}

.nav.is-active {
  background: var(--accent-soft);
  color: var(--accent);
  font-weight: 600;
}

.panel__today {
  display: grid;
  gap: 0.375rem;
  justify-items: start;
  margin-top: auto;
  padding: 0.75rem;
  border: 1px solid var(--line);
  border-radius: var(--radius-md);
  background: var(--bg-0);
}

.panel__amount {
  max-width: 100%;
  overflow: hidden;
  font-size: 1.375rem;
  font-weight: 600;
}

.panel__meta {
  color: var(--text-3);
  font-size: 0.75rem;
  overflow-wrap: anywhere;
}

.panel__main {
  flex: 1;
  min-width: 0;
  overflow: auto;
}
</style>
