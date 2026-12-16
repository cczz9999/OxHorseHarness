<script setup lang="ts">
// 顶部状态胶囊：绿=上班，蓝=午休，红=加班，灰=休息
import { computed } from 'vue'

import type { WorkState } from '../api/types'
import { t } from '../i18n'

const props = defineProps<{ state: WorkState }>()

const label = computed(() => t(`state.${props.state}`))
</script>

<template>
  <span class="pill" :class="`st-${state}`">
    <i class="pill__dot" />
    <slot>{{ label }}</slot>
  </span>
</template>

<style scoped>
.pill {
  display: inline-flex;
  align-items: center;
  gap: 0.375rem;
  padding: 0.1875rem 0.625rem 0.1875rem 0.5rem;
  border-radius: var(--radius-pill);
  background: color-mix(in srgb, var(--state) 14%, transparent);
  color: var(--state);
  font-size: 0.75rem;
  font-weight: 600;
  white-space: nowrap;
}

.pill__dot {
  position: relative;
  z-index: 0;
  width: 0.4375rem;
  height: 0.4375rem;
  border-radius: 50%;
  background: var(--state);
}

/* 呼吸的光环画在圆点下面。用缩放代替逐帧改 box-shadow：
   动画只动 transform 和 opacity，交给合成器处理，主线程不必每帧重绘（高刷屏上这一项很费电） */
.pill__dot::before {
  content: '';
  position: absolute;
  inset: 0;
  z-index: -1;
  border-radius: 50%;
  box-shadow: 0 0 0 0.3rem color-mix(in srgb, var(--state) 55%, transparent);
  opacity: 0;
  transform: scale(0.42);
}

/* 上班 / 加班时的小圆点缓慢呼吸，表示"正在计时" */
.st-working .pill__dot::before,
.st-overtime .pill__dot::before {
  animation: breathe 2.4s ease-in-out infinite;
}

@keyframes breathe {
  0%,
  100% {
    opacity: 1;
    transform: scale(0.42); /* 光环整个藏在圆点后面 */
  }
  50% {
    opacity: 0;
    transform: scale(1);
  }
}
</style>
