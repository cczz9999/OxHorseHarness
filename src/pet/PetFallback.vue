<script setup lang="ts">
// 桌宠的 2D 兜底：这台机器没有可用的 WebGL，或者模型没载入成功时顶上。
//
// 只是装饰，所以退化成一个图标 + CSS 动画就够了，不做多余的逻辑。
import { computed } from 'vue'

import type { WorkState } from '../api/types'
import AppIcon from '../components/ui/AppIcon.vue'

const props = defineProps<{ state: WorkState }>()

type Mood = 'typing' | 'sleep' | 'sweat' | 'party' | 'rest'

const MOODS: Record<WorkState, Mood> = {
  working: 'typing',
  lunch: 'sleep',
  overtime: 'sweat',
  off: 'party',
  rest: 'rest',
  before: 'rest',
  leave: 'rest',
  allday: 'rest',
}

const mood = computed(() => MOODS[props.state] ?? MOODS.rest)
</script>

<template>
  <div class="fallback" :class="`fallback--${mood}`">
    <AppIcon name="cat" :size="56" :stroke-width="1.4" />
  </div>
</template>

<style scoped>
.fallback {
  display: grid;
  place-items: center;
  width: 100%;
  height: 100%;
  color: var(--text-2);
}

.fallback--typing {
  animation: fb-type 0.42s ease-in-out infinite;
}

.fallback--sleep {
  opacity: 0.6;
  animation: fb-sleep 3.2s ease-in-out infinite;
}

.fallback--sweat {
  color: var(--danger);
  animation: fb-shake 0.36s ease-in-out infinite;
}

.fallback--party {
  color: var(--accent);
  animation: fb-bounce 0.6s ease-in-out infinite;
}

@keyframes fb-type {
  50% {
    transform: translateY(-2px) rotate(-3deg);
  }
}

@keyframes fb-sleep {
  50% {
    transform: translateY(2px);
  }
}

@keyframes fb-shake {
  25% {
    transform: rotate(-6deg);
  }
  75% {
    transform: rotate(6deg);
  }
}

@keyframes fb-bounce {
  50% {
    transform: translateY(-4px);
  }
}
</style>
