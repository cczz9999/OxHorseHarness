<script setup lang="ts">
// 数字滚动：每一位是一条 0–9 的竖排数字带，数值变化时平滑滚到新的数字上。
// 进位（一次变了多位）时闪一下绿色；数字变小（新的一天归零、改了配置）时闪红色。
import { computed, ref, watch } from 'vue'

import { tokenize } from '../lib/format'

interface Cell {
  key: string
  /** 逗号、小数点等符号 */
  symbol: string | null
  digit: number
}

const props = defineProps<{ value: string }>()

/** 从右往左编号做 key：数字变长时已有的位不重建，新的位从左侧长出来 */
function toCells(value: string): Cell[] {
  const tokens = tokenize(value)
  return tokens.map((token, index) => ({
    key: String(tokens.length - 1 - index),
    symbol: token.type === 'symbol' ? token.value : null,
    digit: token.type === 'digit' ? Number(token.value) : 0,
  }))
}

const cells = computed(() => toCells(props.value))
const carried = ref(new Set<string>())
const fallen = ref(false)
let timer = 0

function toNumber(text: string): number {
  const parsed = Number(text.replace(/[^\d.-]/g, ''))
  return Number.isFinite(parsed) ? parsed : 0
}

watch(
  () => props.value,
  (next, prev) => {
    const before = new Map(toCells(prev).map((cell) => [cell.key, cell.digit]))
    const changed = new Set<string>()
    for (const cell of cells.value) {
      if (cell.symbol === null && before.get(cell.key) !== cell.digit) changed.add(cell.key)
    }
    // 只有一位在变属于正常走字；多位同时变才是进位
    carried.value = changed.size >= 2 ? changed : new Set<string>()
    fallen.value = toNumber(next) < toNumber(prev)
    window.clearTimeout(timer)
    timer = window.setTimeout(() => {
      carried.value = new Set<string>()
      fallen.value = false
    }, 700)
  },
)
</script>

<template>
  <span class="odometer" :class="{ 'is-fallen': fallen }">
    <template v-for="cell in cells" :key="cell.key">
      <span v-if="cell.symbol !== null" class="odometer__symbol">{{ cell.symbol }}</span>
      <span v-else class="odometer__digit" :class="{ 'is-carried': carried.has(cell.key) }">
        <span class="odometer__reel" :style="{ transform: `translateY(-${cell.digit}em)` }">
          <span v-for="n in 10" :key="n" class="odometer__face">{{ n - 1 }}</span>
        </span>
      </span>
    </template>
  </span>
</template>

<style scoped>
.odometer {
  display: inline-flex;
  align-items: flex-start;
  line-height: 1;
  transition: color 0.5s var(--ease-out);
}

.odometer.is-fallen {
  color: var(--danger);
}

.odometer__symbol,
.odometer__digit {
  display: block;
  height: 1em;
  line-height: 1;
}

.odometer__digit {
  overflow: hidden;
}

/* 新长出来的位淡入 */
.odometer__digit {
  animation: digit-in 0.4s var(--ease-out);
}

.odometer__reel {
  display: block;
  transition: transform 0.45s var(--ease-out);
  will-change: transform;
}

.odometer__face {
  display: block;
  height: 1em;
  line-height: 1;
}

.odometer__digit.is-carried {
  animation: carry-flash 0.7s var(--ease-out);
}

@keyframes digit-in {
  from {
    opacity: 0;
  }
}

@keyframes carry-flash {
  25% {
    color: var(--ok);
    text-shadow: 0 0 0.5rem color-mix(in srgb, var(--ok) 55%, transparent);
  }
}
</style>
