<script setup lang="ts">
// 主面板内的轻提示
import { useFeedbackStore } from '../stores/feedback'
import AppIcon from './ui/AppIcon.vue'

const feedback = useFeedbackStore()

const ICONS = { info: 'info', success: 'ok', error: 'alert' } as const
</script>

<template>
  <Teleport to="body">
    <div class="feedback" aria-live="polite">
      <TransitionGroup name="feedback">
        <div
          v-for="item in feedback.items"
          :key="item.id"
          class="feedback__item"
          :class="`feedback__item--${item.kind}`"
        >
          <AppIcon :name="ICONS[item.kind]" :size="16" />
          <span class="selectable">{{ item.text }}</span>
        </div>
      </TransitionGroup>
    </div>
  </Teleport>
</template>

<style scoped>
.feedback {
  position: fixed;
  bottom: 1.25rem;
  left: 50%;
  z-index: 70;
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 0.5rem;
  transform: translateX(-50%);
  pointer-events: none;
}

.feedback__item {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  max-width: 32rem;
  padding: 0.5rem 0.875rem;
  border: 1px solid var(--line-strong);
  border-radius: var(--radius-md);
  background: var(--bg-2);
  box-shadow: var(--shadow-1);
  color: var(--text-1);
  font-size: 0.8125rem;
}

.feedback__item--success :deep(.icon) {
  color: var(--ok);
}

.feedback__item--error {
  border-color: color-mix(in srgb, var(--danger) 50%, transparent);
}

.feedback__item--error :deep(.icon) {
  color: var(--danger);
}

.feedback-enter-active,
.feedback-leave-active {
  transition:
    opacity var(--dur-base) var(--ease-out),
    transform var(--dur-base) var(--ease-out);
}

.feedback-enter-from,
.feedback-leave-to {
  opacity: 0;
  transform: translateY(0.5rem);
}
</style>
