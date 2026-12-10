<script setup lang="ts" generic="T extends string | number">
withDefaults(
  defineProps<{
    options: { value: T; label: string }[]
    modelValue: T
    disabled?: boolean
  }>(),
  { disabled: false },
)

const emit = defineEmits<{ 'update:modelValue': [value: T] }>()
</script>

<template>
  <div class="segmented" role="radiogroup">
    <button
      v-for="opt in options"
      :key="String(opt.value)"
      type="button"
      class="segmented__item"
      :class="{ 'is-active': opt.value === modelValue }"
      role="radio"
      :aria-checked="opt.value === modelValue"
      :disabled="disabled"
      @click="emit('update:modelValue', opt.value)"
    >
      {{ opt.label }}
    </button>
  </div>
</template>
