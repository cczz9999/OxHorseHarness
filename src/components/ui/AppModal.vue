<script setup lang="ts">
import { onBeforeUnmount, onMounted } from 'vue'

import { t } from '../../i18n'
import AppIcon from './AppIcon.vue'

withDefaults(
  defineProps<{
    open: boolean
    title?: string
    width?: string
  }>(),
  { title: '', width: '34rem' },
)

const emit = defineEmits<{ close: [] }>()

defineSlots<{
  default?(): unknown
  foot?(): unknown
}>()

function onKey(event: KeyboardEvent) {
  if (event.key === 'Escape') emit('close')
}

onMounted(() => window.addEventListener('keydown', onKey))
onBeforeUnmount(() => window.removeEventListener('keydown', onKey))
</script>

<template>
  <Teleport to="body">
    <div v-if="open" class="modal" @mousedown.self="emit('close')">
      <div
        class="modal__box"
        role="dialog"
        aria-modal="true"
        :aria-label="title"
        :style="{ width: `min(${width}, 100%)` }"
      >
        <div class="modal__head">
          {{ title }}
          <button type="button" class="icon-btn modal__close" :aria-label="t('common.close')" @click="emit('close')">
            <AppIcon name="x" :size="16" />
          </button>
        </div>
        <div class="modal__body">
          <slot />
        </div>
        <div v-if="$slots.foot" class="modal__foot">
          <slot name="foot" />
        </div>
      </div>
    </div>
  </Teleport>
</template>

<style scoped>
.modal__head {
  display: flex;
  align-items: center;
  justify-content: space-between;
}

.modal__close {
  margin-left: auto;
}
</style>
