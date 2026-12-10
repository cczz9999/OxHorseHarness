<script setup lang="ts">
// 金额显示：货币符号 + 滚动数字，并处理防窥模式（**** / Emoji / 高斯模糊）。
import { computed } from 'vue'

import { formatNumber } from '../lib/format'
import type { HideMode } from '../api/types'
import Odometer from './Odometer.vue'

const props = withDefaults(
  defineProps<{
    value: number
    currency: string
    decimals: number
    hideMode?: HideMode
    /** 关掉金色高亮 */
    plain?: boolean
  }>(),
  { hideMode: 'none', plain: false },
)

const text = computed(() => formatNumber(props.value, props.decimals))

// 防窥时每个数字固定换成同一个表情，避免每秒乱跳
const EMOJIS = ['🍎', '🚀', '⭐', '🌙', '🌸', '☕', '🎮', '💎', '🍋', '🌈']

const emojis = computed(() =>
  Array.from(text.value, (ch) => (ch >= '0' && ch <= '9' ? EMOJIS[Number(ch)] : ch)),
)
</script>

<template>
  <span
    class="money"
    :class="{ 'money--plain': plain, 'money--blurred': hideMode === 'blur' }"
    :aria-label="`${currency}${text}`"
  >
    <span class="money__currency">{{ currency }}</span>
    <span v-if="hideMode === 'mask'" class="money__mask">****</span>
    <span v-else-if="hideMode === 'emoji'" class="money__emoji">
      <span v-for="(ch, index) in emojis" :key="index" class="money__emoji-item">{{ ch }}</span>
    </span>
    <Odometer v-else :value="text" />
  </span>
</template>

<style scoped>
.money {
  display: inline-flex;
  align-items: flex-start;
  color: var(--amount);
  font-family: var(--font-num);
  font-variant-numeric: tabular-nums;
  font-feature-settings: 'tnum' 1;
}

.money--plain {
  color: var(--text-1);
}

.money--blurred {
  filter: blur(0.4em);
  opacity: 0.85;
}

.money__currency {
  margin-top: 0.16em;
  margin-right: 0.2em;
  color: var(--text-2);
  font-size: 0.5em;
  font-weight: 600;
  line-height: 1;
}

.money--plain .money__currency {
  color: var(--text-3);
}

.money__mask,
.money__emoji {
  line-height: 1;
}

.money__emoji-item {
  display: inline-block;
  font-size: 0.78em;
  line-height: 1.28;
}
</style>
