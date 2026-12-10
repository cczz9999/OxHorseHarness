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
  width: 0.4375rem;
  height: 0.4375rem;
  border-radius: 50%;
  background: var(--state);
  box-shadow: 0 0 0 0 color-mix(in srgb, var(--state) 55%, transparent);
}

/* 上班 / 加班时的小圆点缓慢呼吸，表示"正在计时" */
.st-working .pill__dot,
.st-overtime .pill__dot {
  animation: breathe 2.4s ease-in-out infinite;
}

@keyframes breathe {
  50% {
    box-shadow: 0 0 0 0.3rem color-mix(in srgb, var(--state) 0%, transparent);
  }
}
</style>
