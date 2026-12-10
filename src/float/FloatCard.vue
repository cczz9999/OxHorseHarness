<script setup lang="ts">
// 悬浮卡片（默认形态）。
// 这里只负责把快照里的数字摆好看，不做任何计算——所有数字都来自后端引擎。
import { computed } from 'vue'

import type { Snapshot, WorkState } from '../api/types'
import { t } from '../i18n'
import {
  formatDurationCompact,
  formatDateShort,
  formatHours,
  formatMoney,
  pad2,
  weekdayName,
} from '../lib/format'
import { useLunar } from '../lib/lunar'
import { useLiveStore } from '../stores/live'
import { useSettingsStore } from '../stores/settings'
import MoneyText from '../components/MoneyText.vue'
import StatePill from '../components/StatePill.vue'
import AppIcon from '../components/ui/AppIcon.vue'
import AppProgress from '../components/ui/AppProgress.vue'
import PetCat from './PetCat.vue'

// 背景：纯色 / 自定义图片视频（卡片变成半透明色罩）/ 动态渐变
withDefaults(defineProps<{ backdrop?: 'solid' | 'media' | 'gradient' }>(), { backdrop: 'solid' })

const settings = useSettingsStore()
const live = useLiveStore()

const snap = computed<Snapshot | null>(() => live.snap)
const state = computed<WorkState>(() => snap.value?.state ?? 'rest')
const show = computed(() => settings.settings?.display.showItems)
const salary = computed(() => settings.settings?.salary)
const hideMode = computed(() => settings.settings?.privacy.hideMode ?? 'none')
const gold = computed(() => settings.settings?.display.goldHighlight ?? true)

const money = (value: number) =>
  salary.value ? formatMoney(value, salary.value.currency, salary.value.decimals) : ''

// 防窥不只是把大数字遮住：时薪、月累计、等价换算这些同样能反推出工资，一律要藏
const hidden = computed(() => hideMode.value !== 'none')
const SECRET = '****'
const secretMoney = (value: number) => (hidden.value ? SECRET : money(value))

const dateText = computed(() => {
  const date = snap.value?.date
  return date ? `${formatDateShort(date)} ${weekdayName(date)}` : ''
})

const lunar = useLunar(computed(() => snap.value?.date ?? ''))

const timeText = computed(() => {
  const now = snap.value?.now
  if (!now) return ''
  const d = new Date(now)
  return `${pad2(d.getHours())}:${pad2(d.getMinutes())}`
})

// 速率行：每秒 / 时薪；加班时按倍率换算
const rateText = computed(() => {
  const s = snap.value
  if (!s || !salary.value) return ''
  const decimals = Math.min(6, Math.max(3, salary.value.decimals))
  const mult = s.state === 'overtime' ? (s.overtimeMultiplier ?? 1) : 1
  const perSecond = formatMoney(s.perSecond * mult, salary.value.currency, decimals)
  const hourly = formatMoney(s.hourly * mult, salary.value.currency, salary.value.decimals)
  if (mult !== 1) return t('float.rateOvertime', { rate: perSecond, hourly, mult })
  return t('float.rate', { rate: perSecond, hourly })
})

const hasPlan = computed(() => (snap.value?.plannedSeconds ?? 0) > 0)

const progressText = computed(() => {
  const s = snap.value
  if (!s) return ''
  const percent = Math.round(s.progress * 100)
  return t('float.progress', {
    worked: formatHours(s.workSeconds),
    planned: formatHours(s.plannedSeconds),
    percent,
  })
})

// 倒计时行：上班前是"上班倒计时"，之后是"下班倒计时"（含未结束的午休）
const countdown = computed(() => {
  const s = snap.value
  if (!s) return null
  const left = formatDurationCompact(s.countdown?.seconds ?? 0)
  switch (s.state) {
    case 'before':
      return { icon: 'alarm', text: t('float.untilStart', { time: s.schedule.start, left }) }
    case 'working':
    case 'lunch':
      return { icon: 'clock', text: t('float.untilEnd', { time: s.schedule.end, left }) }
    case 'overtime': {
      const until = s.countdown ? targetClock(s.countdown.seconds, s.now) : ''
      return {
        icon: 'flame',
        text: s.overtimeMaxSeconds > 0
          ? t('float.overtimeCapped', { time: until, left })
          : t('float.overtimeOpen', { time: until }),
      }
    }
    case 'off':
      return { icon: 'check', text: t('float.capped', { amount: secretMoney(s.dayCap) }) }
    case 'allday':
      return { icon: 'moon', text: t('float.alldayLeft', { left }) }
    default:
      return null
  }
})

/** 距今 n 秒之后是几点 */
function targetClock(seconds: number, now: number): string {
  const d = new Date(now + seconds * 1000)
  return `${pad2(d.getHours())}:${pad2(d.getMinutes())}`
}

const monthRatio = computed(() => {
  const s = snap.value
  if (!s || s.monthExpected <= 0) return 0
  return Math.min(1, s.monthEarned / s.monthExpected)
})

const paydayText = computed(() => {
  const s = snap.value
  if (!s) return ''
  if (s.isPayday) return t('float.paydayToday')
  return t('float.paydayIn', { days: s.daysToPayday, date: formatDateShort(s.nextPayday) })
})

// 等价换算：优先挑"已经换得到"的东西里最贵的那件，最有成就感
const equivalent = computed(() => {
  const s = snap.value
  if (!s || s.earned <= 0 || !s.equivalents.length) return null
  const affordable = s.equivalents.filter((item) => item.count >= 1)
  const list = affordable.length ? affordable : s.equivalents
  return [...list].sort((a, b) => b.count - a.count || b.name.localeCompare(a.name))[0]
})

const equivalentText = computed(() => {
  const item = equivalent.value
  if (!item) return ''
  const count = item.count >= 10 ? Math.round(item.count) : Math.round(item.count * 10) / 10
  return t('float.equivalent', { count, unit: item.unit, name: item.name })
})

const wish = computed(() => snap.value?.wishes[0] ?? null)

const wishText = computed(() => {
  const w = wish.value
  if (!w) return ''
  const percent = Math.floor(w.progress * 100)
  if (w.progress >= 1) return t('float.wishDone', { name: w.name })
  return w.eta ? t('float.wishEta', { percent, date: formatDateShort(w.eta) }) : t('float.wish', { percent })
})

const lunchNote = computed(() => (snap.value?.state === 'lunch' && snap.value.lunchPaid ? t('float.lunchPaid') : ''))
</script>

<template>
  <div
    v-if="snap"
    class="fcard"
    :class="[`st-${state}`, `fcard--${backdrop}`, { 'fcard--pet': show?.character }]"
  >
    <header class="fcard__head">
      <StatePill :state="state">
        {{ t(`state.${state}`) }}
        <span v-if="lunchNote" class="fcard__note">{{ lunchNote }}</span>
      </StatePill>
      <div v-if="show?.date || show?.time" class="fcard__date">
        <span v-if="show?.date">{{ dateText }}</span>
        <span v-if="show?.lunar && lunar" class="fcard__lunar">{{ lunar }}</span>
        <span v-if="show?.time" class="fcard__time num">{{ timeText }}</span>
      </div>
    </header>

    <div class="fcard__amount">
      <MoneyText
        :value="snap.earned"
        :currency="salary?.currency ?? '¥'"
        :decimals="salary?.decimals ?? 2"
        :hide-mode="hideMode"
        :plain="!gold"
        fit
        :min-scale="0.35"
      />
    </div>

    <div v-if="show?.rate && rateText && !hidden" class="fcard__rate num">{{ rateText }}</div>

    <div
      v-if="show?.progress && hasPlan && ['working', 'lunch', 'overtime'].includes(state)"
      class="fcard__progress"
    >
      <AppProgress :value="snap.progress" />
      <div class="fcard__progressText num">
        <span>{{ progressText }}</span>
        <span v-if="snap.overtimeSeconds > 0" class="fcard__ot">
          {{ t('float.otTag', { time: formatHours(snap.overtimeSeconds) }) }}
        </span>
      </div>
    </div>

    <div v-if="show?.countdown && countdown" class="fcard__countdown">
      <AppIcon class="fcard__countdownIcon" :name="countdown.icon" :size="14" />
      <span class="num">{{ countdown.text }}</span>
    </div>

    <div class="fcard__panel">
      <div v-if="show?.monthTotal" class="fcard__row">
        <span class="fcard__label">{{ t('float.month') }}</span>
        <span class="fcard__value num">
          <b>{{ secretMoney(snap.monthEarned) }}</b>
          <span class="fcard__sep">/</span>
          <span class="faint">{{ secretMoney(snap.monthExpected) }}</span>
        </span>
      </div>
      <div v-if="show?.monthTotal" class="fcard__thin">
        <AppProgress :value="monthRatio" />
      </div>

      <div v-if="show?.periodTotal" class="fcard__row">
        <span class="fcard__label">{{ t('float.period', { day: snap.periodDay }) }}</span>
        <span class="fcard__value num">{{ secretMoney(snap.periodEarned) }}</span>
      </div>

      <div v-if="show?.payday" class="fcard__row">
        <span class="fcard__label">{{ t('float.payday') }}</span>
        <span class="fcard__value">{{ paydayText }}</span>
      </div>

      <div v-if="show?.wish && wish && !hidden" class="fcard__wish">
        <div class="fcard__row">
          <span class="fcard__label" :title="wish.name">
            <AppIcon name="heart" :size="13" />
            <span class="ellipsis">{{ wish.name }}</span>
          </span>
          <span class="fcard__value num">{{ money(wish.price) }}</span>
        </div>
        <AppProgress :value="wish.progress" />
        <div class="fcard__hint">{{ wishText }}</div>
      </div>
    </div>

    <p v-if="show?.quote && snap.quote" class="fcard__quote">「{{ snap.quote }}」</p>
    <p v-if="show?.equivalents && equivalentText && !hidden" class="fcard__equiv num">{{ equivalentText }}</p>

    <PetCat v-if="show?.character" :state="state" />
  </div>
</template>

<style scoped>
.fcard {
  position: relative;
  width: 17.75rem;
  padding: 0.875rem 1rem 0.9375rem;
  border: 1px solid color-mix(in srgb, var(--line-strong) 70%, transparent);
  border-color: var(--card-border, color-mix(in srgb, var(--line-strong) 70%, transparent));
  border-radius: var(--radius-lg);
  background:
    radial-gradient(120% 70% at 100% 0%, var(--card-glow, color-mix(in srgb, var(--accent) 7%, transparent)), transparent 60%),
    var(
      --card-bg,
      color-mix(in srgb, var(--bg-1) calc(var(--o-bg) * 100%), transparent)
    );
  box-shadow: var(--shadow-1);
  overflow: hidden;
}

/* 有自定义图片 / 视频背景时，卡片退成一层薄色罩 */
.fcard--media {
  --card-bg: color-mix(
    in srgb,
    color-mix(in srgb, var(--bg-1) calc(var(--o-bg) * 100%), transparent),
    transparent 45%
  );
}

/* 动态渐变：两种很淡的光晕缓慢游走 */
.fcard--gradient {
  --card-bg: linear-gradient(
    125deg,
    color-mix(in srgb, var(--accent) 24%, var(--bg-1)),
    var(--bg-1) 48%,
    color-mix(in srgb, var(--info) 20%, var(--bg-1))
  );
  background-size:
    120% 70%,
    220% 220%;
  animation: card-drift 16s ease-in-out infinite alternate;
}

/* 加班时整张卡片转红，提示"时薪正在被稀释" */
.fcard.st-overtime {
  --card-border: color-mix(in srgb, var(--danger) 55%, transparent);
  --card-glow: color-mix(in srgb, var(--danger) 12%, transparent);
  box-shadow:
    0 0 0 1px color-mix(in srgb, var(--danger) 18%, transparent),
    var(--shadow-1);
}

@keyframes card-drift {
  from {
    background-position:
      0 0,
      0% 0%;
  }
  to {
    background-position:
      0 0,
      100% 100%;
  }
}

.fcard.st-overtime :deep(.money) {
  color: var(--danger);
}

.fcard__head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 0.5rem;
  min-height: 1.5rem;
}

.fcard__note {
  margin-left: 0.125rem;
  font-weight: 400;
  opacity: 0.8;
}

.fcard__date {
  display: flex;
  flex-wrap: wrap;
  justify-content: flex-end;
  gap: 0.375rem;
  color: var(--text-3);
  font-size: 0.75rem;
}

.fcard__time {
  color: var(--text-2);
}

.fcard__amount {
  margin: 0.5rem 0 0.125rem;
  font-size: 2.625rem;
  font-weight: 600;
  letter-spacing: -0.01em;
}

.fcard__rate {
  color: var(--text-2);
  font-size: 0.75rem;
}

.fcard__progress {
  margin-top: 0.625rem;
}

.fcard__progressText {
  display: flex;
  justify-content: space-between;
  margin-top: 0.25rem;
  color: var(--text-3);
  font-size: 0.6875rem;
}

.fcard__ot {
  color: var(--danger);
  font-weight: 600;
}

.fcard__countdown {
  display: flex;
  align-items: center;
  gap: 0.375rem;
  margin-top: 0.5rem;
  color: var(--text-2);
  font-size: 0.8125rem;
}

.fcard__countdownIcon {
  color: var(--state, var(--text-3));
}

/* 信息卡：悬浮窗里"背景 / 信息卡"两层透明度中的第二层 */
.fcard__panel {
  display: grid;
  /* 列宽钉死为卡片宽度：默认的 auto 会被最宽的一行（比如很长的愿望名）顶开 */
  grid-template-columns: minmax(0, 1fr);
  gap: 0.375rem;
  margin-top: 0.625rem;
  padding: 0.625rem 0.75rem;
  border-radius: var(--radius-md);
  background: color-mix(in srgb, var(--bg-0) calc(var(--o-card) * 100%), transparent);
}

.fcard__panel:empty {
  display: none;
}

.fcard__row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 0.125rem 0.75rem;
  min-height: 1.25rem;
  font-size: 0.75rem;
}

.fcard__label {
  display: inline-flex;
  align-items: center;
  gap: 0.25rem;
  min-width: 0;
  color: var(--text-3);
  white-space: nowrap;
}

.fcard__label :deep(.icon) {
  color: var(--danger);
}

.fcard__value {
  /* 值太长、和标签挤不下一行时挪到下一行靠右；再放不下才在数字中间折行 */
  margin-left: auto;
  color: var(--text-2);
  overflow-wrap: anywhere;
}

.fcard__value b {
  color: var(--text-1);
  font-weight: 600;
}

.fcard__sep {
  margin: 0 0.1875rem;
  color: var(--text-3);
}

.fcard__thin {
  margin-top: -0.125rem;
}

.fcard__thin .track {
  height: 0.1875rem;
  --state: var(--accent);
}

.fcard__wish {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: 0.375rem;
}

.fcard__wish .track {
  height: 0.375rem;
  --state: var(--danger);
}

.fcard__hint {
  color: var(--text-3);
  font-size: 0.6875rem;
}

.fcard__quote {
  margin-top: 0.625rem;
  color: var(--text-3);
  font-size: 0.75rem;
  line-height: 1.5;
}

.fcard__equiv {
  margin-top: 0.25rem;
  color: var(--text-2);
  font-size: 0.75rem;
}

.fcard--pet {
  padding-bottom: 2.75rem;
}
</style>
