<script setup lang="ts">
// 应用时长排行：一行 = 分类标签 + 应用名 + 彩色条 + 时长。
// 摸鱼统计页（今日、日报）和统计页（本周）共用；打开 categorize 后点标签可以改分类。
import { computed } from 'vue'

import type { AppUsage } from '../api/types'
import { t } from '../i18n'
import { barColors } from '../lib/stats'

const props = withDefaults(
  defineProps<{
    /** 已按时长从多到少排好 */
    rows: AppUsage[]
    /** 条长的满格值（秒）；不传取第一名的时长 */
    total?: number
    /** 标签可点：在 搬砖 / 摸鱼 / 中性 之间循环切换 */
    categorize?: boolean
  }>(),
  { total: 0, categorize: false },
)
const emit = defineEmits<{ recategorize: [item: AppUsage] }>()

const seconds = (item: AppUsage) => item.seconds + item.otSeconds

const full = computed(() => props.total || Math.max(1, ...props.rows.map(seconds)))
const colors = computed(() => barColors(props.rows))

const widthOf = (item: AppUsage) => `${(seconds(item) / full.value) * 100}%`
const colorOf = (item: AppUsage) => `var(--chart-${(colors.value.get(item.process) ?? 0) + 1})`
const labelOf = (item: AppUsage) => t(`monitor.cat.${item.category}`)
</script>

<template>
  <ul v-if="rows.length" class="rank">
    <li v-for="item in rows" :key="item.process" class="rank__row">
      <button
        v-if="categorize"
        type="button"
        class="rank__cat"
        :class="`rank__cat--${item.category}`"
        :title="t('monitor.reclassify')"
        @click="emit('recategorize', item)"
      >
        {{ labelOf(item) }}
      </button>
      <span v-else class="rank__cat" :class="`rank__cat--${item.category}`">{{ labelOf(item) }}</span>
      <span class="rank__name num ellipsis" :title="item.process">{{ item.process }}</span>
      <div class="rank__track">
        <div class="rank__fill" :style="{ width: widthOf(item), '--bar': colorOf(item) }" />
      </div>
      <span class="rank__time num">{{ t('stats.minutes', { n: Math.round(seconds(item) / 60) }) }}</span>
    </li>
  </ul>
  <p v-else class="faint">{{ t('monitor.noData') }}</p>
</template>

<style scoped>
.rank {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: 0.375rem;
  margin: 0;
  padding: 0;
  list-style: none;
  font-size: 0.8125rem;
}

.rank__row {
  display: grid;
  grid-template-columns: 3.75rem minmax(4.5rem, 9rem) minmax(2rem, 1fr) 4rem;
  align-items: center;
  gap: 0.625rem;
}

/* 标签里的字永远居中：button 默认居中，span 默认靠左，所以统一用 grid 摆 */
.rank__cat {
  display: grid;
  place-items: center;
  padding: 0.1875rem 0;
  border: 1px solid var(--line);
  border-radius: var(--radius-pill);
  background: var(--bg-0);
  color: var(--text-2);
  font-size: 0.6875rem;
  text-align: center;
  white-space: nowrap;
  transition:
    border-color var(--dur-fast) var(--ease-out),
    color var(--dur-fast) var(--ease-out);
}

button.rank__cat:hover {
  border-color: var(--line-strong);
  color: var(--text-1);
}

.rank__cat--work {
  border-color: transparent;
  background: color-mix(in srgb, var(--ok) 16%, transparent);
  color: var(--ok);
}

.rank__cat--fish {
  border-color: transparent;
  background: color-mix(in srgb, var(--info) 16%, transparent);
  color: var(--info);
}

.rank__name {
  color: var(--text-1);
}

.rank__track {
  min-width: 0;
  height: 0.5rem;
  overflow: hidden;
  border-radius: var(--radius-pill);
  background: var(--bg-2);
}

/* 每个应用一个固定颜色：条的末端压暗一点，比纯色更有层次 */
.rank__fill {
  height: 100%;
  border-radius: inherit;
  background: linear-gradient(90deg, var(--bar), color-mix(in srgb, var(--bar) 76%, #000));
  transition: width 0.6s var(--ease-out);
}

.rank__time {
  color: var(--text-2);
  text-align: right;
  white-space: nowrap;
}
</style>
