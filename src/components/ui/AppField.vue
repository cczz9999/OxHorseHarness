<script setup lang="ts">
// "说明在左、控件在右"的一行设置项
withDefaults(defineProps<{ label: string; hint?: string; stack?: boolean }>(), {
  hint: undefined,
  stack: false,
})

defineSlots<{
  default?(): unknown
}>()
</script>

<template>
  <div class="field" :class="{ 'field--stack': stack }">
    <div class="field__text">
      <span class="field__label">{{ label }}</span>
      <span v-if="hint" class="field__hint">{{ hint }}</span>
    </div>
    <div class="field__control">
      <slot />
    </div>
  </div>
</template>
