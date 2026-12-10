<script setup lang="ts">
// 虚拟角色（默认关闭）：一只跟着状态变表情的小猫。
// 角色只是装饰——它出任何问题都不影响金额显示，所以做成独立的叶子组件。
import { computed } from 'vue'

import type { WorkState } from '../api/types'
import { t } from '../i18n'
import AppIcon from '../components/ui/AppIcon.vue'

const props = defineProps<{ state: WorkState }>()

type Mood = 'typing' | 'sleep' | 'sweat' | 'party' | 'rest' | 'wait'

const MOODS: Record<WorkState, { icon: string; mood: Mood }> = {
  working: { icon: 'keyboard', mood: 'typing' },
  lunch: { icon: 'moon', mood: 'sleep' },
  overtime: { icon: 'flame', mood: 'sweat' },
  off: { icon: 'party', mood: 'party' },
  rest: { icon: 'sun', mood: 'rest' },
  before: { icon: 'alarm', mood: 'wait' },
  leave: { icon: 'bed', mood: 'rest' },
  allday: { icon: 'coins', mood: 'rest' },
}

const current = computed(() => MOODS[props.state] ?? MOODS.rest)
const tip = computed(() => t(`pet.${current.value.mood}`))
</script>

<template>
  <div class="pet" :class="`pet--${current.mood}`" :title="tip">
    <span class="pet__bubble">
      <AppIcon :name="current.icon" :size="13" :stroke-width="2" />
    </span>
    <AppIcon class="pet__cat" name="cat" :size="30" :stroke-width="1.6" />
  </div>
</template>

<style scoped>
.pet {
  position: absolute;
  right: 0.875rem;
  bottom: 0.75rem;
  display: inline-flex;
  align-items: flex-end;
  gap: 0.125rem;
  color: var(--text-3);
  pointer-events: none;
}

.pet__cat {
  color: var(--text-2);
  transform-origin: 50% 100%;
}

.pet__bubble {
  display: inline-flex;
  padding: 0.1875rem;
  border: 1px solid var(--line);
  border-radius: 0.5rem 0.5rem 0.5rem 0.125rem;
  background: var(--bg-2);
  color: var(--text-2);
  animation: bubble-in 0.4s var(--ease-spring);
}

.pet--typing .pet__cat {
  animation: pet-type 0.42s ease-in-out infinite;
}

.pet--typing .pet__bubble {
  color: var(--state);
}

.pet--sleep .pet__cat {
  opacity: 0.6;
  animation: pet-sleep 3.2s ease-in-out infinite;
}

.pet--sweat .pet__cat {
  color: var(--danger);
  animation: pet-shake 0.36s ease-in-out infinite;
}

.pet--sweat .pet__bubble {
  color: var(--danger);
}

.pet--party .pet__bubble {
  color: var(--accent);
  animation: pet-bounce 0.6s var(--ease-spring) infinite;
}

@keyframes pet-type {
  50% {
    transform: translateY(-1px) rotate(-3deg);
  }
}

@keyframes pet-sleep {
  50% {
    transform: translateY(1px);
  }
}

@keyframes pet-shake {
  25% {
    transform: rotate(-6deg);
  }
  75% {
    transform: rotate(6deg);
  }
}

@keyframes pet-bounce {
  50% {
    transform: translateY(-0.25rem);
  }
}

@keyframes bubble-in {
  from {
    opacity: 0;
    transform: scale(0.6);
  }
}
</style>
