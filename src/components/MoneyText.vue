<script setup lang="ts">
// 金额显示：货币符号 + 滚动数字，并处理防窥模式（**** / Emoji / 高斯模糊）。
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'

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
    /** 盒子放不下时缩小字号，始终一行显示（最小缩到原来的 minScale） */
    fit?: boolean
    minScale?: number
  }>(),
  { hideMode: 'none', plain: false, fit: false, minScale: 0.6 },
)

const text = computed(() => formatNumber(props.value, props.decimals))

// 防窥时每个数字固定换成同一个表情，避免每秒乱跳
const EMOJIS = ['🍎', '🚀', '⭐', '🌙', '🌸', '☕', '🎮', '💎', '🍋', '🌈']

const emojis = computed(() =>
  Array.from(text.value, (ch) => (ch >= '0' && ch <= '9' ? EMOJIS[Number(ch)] : ch)),
)

// ─────────────── 缩放适配 ───────────────
const root = ref<HTMLElement | null>(null)
let observer: ResizeObserver | null = null

/** 一行放不下就整体缩小；盒子变宽或数字变短后再放大回去 */
function fit(): void {
  const el = root.value
  if (!el || !props.fit) return
  el.style.zoom = ''
  // 盒子被 max-width 限住时：clientWidth 是可用宽度，scrollWidth 是内容真正需要的宽度
  const raw = el.scrollWidth > 0 ? el.clientWidth / el.scrollWidth : 1
  // 放得下就保持原样；放不下再用 zoom 整体缩小（而不是改字号：外层字号怎么变它都按比例跟着走）。
  // 缩的时候留半个百分点的余量：宽度和缩放都会被舍入，卡着算会差出一两像素
  el.style.zoom = raw < 1 ? String(Math.max(raw * 0.995, props.minScale)) : ''
}

// 位数变了宽度才会变：等页面更新完再量
watch([text, () => props.hideMode], fit, { flush: 'post' })

onMounted(() => {
  if (!props.fit || !root.value) return
  fit()
  // 推迟一帧再量：在回调里直接改尺寸，浏览器会报一次"ResizeObserver 循环未送达通知"
  observer = new ResizeObserver(() => requestAnimationFrame(fit))
  observer.observe(root.value)
})

onBeforeUnmount(() => observer?.disconnect())
</script>

<template>
  <span
    ref="root"
    class="money"
    :class="{ 'money--plain': plain, 'money--blurred': hideMode === 'blur', 'money--fit': fit }"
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
  /* 金额永远是一行：折行会把货币符号竖着排、把数字拆成两截 */
  white-space: nowrap;
}

.money--plain {
  color: var(--text-1);
}

.money--blurred {
  filter: blur(0.4em);
  opacity: 0.85;
}

.money--fit {
  max-width: 100%;
}

.money__currency {
  flex: none;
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
  flex: none;
  line-height: 1;
}

.money__emoji-item {
  display: inline-block;
  font-size: 0.78em;
  line-height: 1.28;
}
</style>
