<script setup lang="ts">
// 昨日账单：零点后第一次打开主面板时弹出，点"收下"翻篇。
import { computed, ref, watch } from 'vue'

import { api } from '../api'
import type { AppUsage, DayRecord } from '../api/types'
import { t } from '../i18n'
import { formatDateLong, formatHours, formatMoney, weekdayName } from '../lib/format'
import { useSettingsStore } from '../stores/settings'
import AppBtn from '../components/ui/AppBtn.vue'
import AppModal from '../components/ui/AppModal.vue'
import MoneyText from '../components/MoneyText.vue'

const props = defineProps<{ record: DayRecord | null }>()
const emit = defineEmits<{ close: [] }>()

const settings = useSettingsStore()
const usage = ref<AppUsage[]>([])

watch(
  () => props.record,
  async (record) => {
    usage.value = []
    if (!record) return
    try {
      usage.value = await api.getAppUsage(record.date)
    } catch {
      usage.value = []
    }
  },
  { immediate: true },
)

const open = computed(() => props.record !== null)
const salary = computed(() => settings.settings?.salary)
const hideMode = computed(() => settings.settings?.privacy.hideMode ?? 'none')

const dateText = computed(() =>
  props.record ? `${formatDateLong(props.record.date)} ${weekdayName(props.record.date)}` : '',
)

const money = (value: number) =>
  salary.value ? formatMoney(value, salary.value.currency, salary.value.decimals) : ''

const statusKey = computed(() => props.record?.status ?? 'full')

const topApps = computed(() =>
  [...usage.value]
    .sort((a, b) => b.seconds + b.otSeconds - (a.seconds + a.otSeconds))
    .slice(0, 3),
)
</script>

<template>
  <AppModal :open="open" :title="t('brief.title')" width="27rem" @close="emit('close')">
    <div v-if="record" class="brief">
      <p class="brief__date">{{ dateText }}</p>

      <p class="brief__caption">{{ t('brief.earned') }}</p>
      <MoneyText
        class="brief__amount"
        :value="record.earned"
        :currency="salary?.currency ?? '¥'"
        :decimals="salary?.decimals ?? 2"
        :hide-mode="hideMode"
        fit
      />

      <div class="brief__grid">
        <div class="brief__cell">
          <span class="brief__label">{{ t('brief.hours') }}</span>
          <span class="brief__value num">{{ formatHours(record.workSeconds) }}</span>
        </div>
        <div class="brief__cell">
          <span class="brief__label">{{ t('brief.overtime') }}</span>
          <span class="brief__value num">{{ formatHours(record.overtimeSeconds) }}</span>
        </div>
        <div class="brief__cell">
          <span class="brief__label">{{ t('brief.status') }}</span>
          <span class="brief__value">{{ t(`stats.status.${statusKey}`) }}</span>
        </div>
      </div>

      <p class="brief__note">{{ t('brief.note') }}</p>

      <div v-if="topApps.length" class="brief__apps">
        <span class="brief__label">{{ t('brief.topApps') }}</span>
        <div v-for="app in topApps" :key="app.process" class="brief__app">
          <span class="brief__appName">{{ app.process }}</span>
          <span class="brief__appNameSecondary">{{ t(`monitor.cat.${app.category}`) }}</span>
          <span class="num faint">{{ t('stats.minutes', { n: Math.round((app.seconds + app.otSeconds) / 60) }) }}</span>
        </div>
      </div>
    </div>

    <template #foot>
      <AppBtn variant="primary" @click="emit('close')">
        {{ record ? t('brief.claim', { amount: money(record.earned) }) : t('common.close') }}
      </AppBtn>
    </template>
  </AppModal>
</template>

<style scoped>
.brief {
  display: grid;
  gap: 0.75rem;
}

.brief__date {
  color: var(--text-2);
  font-size: 0.8125rem;
}

.brief__caption {
  margin-top: 0.25rem;
  color: var(--text-3);
  font-size: 0.75rem;
}

.brief__amount {
  max-width: 100%;
  font-size: 2.5rem;
  font-weight: 600;
}

.brief__grid {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 0.5rem;
  margin-top: 0.5rem;
}

.brief__cell {
  display: grid;
  gap: 0.125rem;
  min-width: 0;
  padding: 0.625rem 0.75rem;
  border: 1px solid var(--line);
  border-radius: var(--radius-sm);
  background: var(--bg-0);
}

.brief__label {
  color: var(--text-3);
  font-size: 0.6875rem;
}

.brief__value {
  overflow-wrap: anywhere;
  color: var(--text-1);
  font-size: 1rem;
  font-weight: 600;
}

.brief__note {
  color: var(--text-3);
  font-size: 0.75rem;
}

.brief__apps {
  display: grid;
  gap: 0.375rem;
  padding-top: 0.5rem;
  border-top: 1px solid var(--line);
}

.brief__app {
  display: flex;
  gap: 0.5rem;
  font-size: 0.8125rem;
}

/* 应用名再长也只折它自己：分类和时长不跟着挤 */
.brief__appName {
  flex: 1 1 auto;
  min-width: 0;
  overflow-wrap: anywhere;
}

.brief__appNameSecondary,
.brief__app .num {
  flex: none;
  white-space: nowrap;
}

.brief__appNameSecondary {
  margin-left: auto;
  color: var(--text-3);
}
</style>
