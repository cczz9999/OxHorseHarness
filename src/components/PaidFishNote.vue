<script setup lang="ts">
// "带薪摸鱼"的一句话总结：摸了多久、白拿了多少钱、够买什么。
// 摸鱼统计的"今日"和"摸鱼日报"共用；不足一分钟或没有收入时整句不显示。
import { computed } from 'vue'

import type { Equivalence } from '../lib/stats'
import AppIcon from './ui/AppIcon.vue'
import { t } from '../i18n'
import { formatMoney } from '../lib/format'
import { bestEquivalence, equivalenceParams } from '../lib/stats'
import { useSettingsStore } from '../stores/settings'

const { seconds, income, currency = '¥', decimals = 2 } = defineProps<{
  /** 摸鱼类应用在正常计薪时段里的秒数 */
  seconds: number
  income: number
  currency?: string
  decimals?: number
}>()

const settings = useSettingsStore()
/** 一笔钱最够换的那件东西。等价换算的设置随时会变，所以跟着 store 走 */
const equivalence = computed<Equivalence | null>(() =>
  bestEquivalence(income, settings.settings?.wish.equivalents ?? []),
)

const visible = computed(() => seconds >= 60 && income > 0)

const duration = computed(() => {
  const total = Math.floor(seconds / 60)
  const h = Math.floor(total / 60)
  const m = total % 60
  if (h && m) return t('monitor.durationHm', { h, m })
  if (h) return t('monitor.durationH', { h })
  return t('monitor.durationM', { m })
})

const summary = computed(() =>
  t('monitor.paidFish', { time: duration.value, money: formatMoney(income, currency, decimals) }),
)

const equals = computed(() => {
  const best = equivalence.value
  if (!best) return ''
  // 买得起说"够买"；还差一点就说"再攒一点"，不把 0.98 杯四舍五入成"够买 1 杯"
  return best.count >= 1
    ? t('monitor.paidFishEquals', equivalenceParams(best))
    : t('monitor.paidFishAlmost', equivalenceParams(best, Math.ceil(best.count)))
})
</script>

<template>
  <p v-if="visible" class="paidfish">
    <AppIcon name="coffee" :size="15" />
    <span>{{ summary }}</span>
    <span v-if="equals" class="paidfish__equals">· {{ equals }}</span>
  </p>
</template>

<style scoped>
.paidfish {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 0.375rem;
  margin-top: 0.625rem;
  padding: 0.5rem 0.75rem;
  border-radius: var(--radius-sm);
  background: var(--accent-soft);
  color: var(--accent);
  font-size: 0.8125rem;
  font-weight: 600;
  overflow-wrap: anywhere;
}

.paidfish__equals {
  color: var(--text-2);
  font-weight: 400;
}
</style>
