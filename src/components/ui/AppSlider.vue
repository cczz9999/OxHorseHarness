<script setup lang="ts">
import { computed } from 'vue'

const props = withDefaults(
  defineProps<{
    modelValue: number
    min: number
    max: number
    step?: number
    disabled?: boolean
  }>(),
  { step: 1, disabled: false },
)

const emit = defineEmits<{ 'update:modelValue': [value: number] }>()

defineSlots<{
  // 自定义右侧数值的显示，比如 "60%" 或 "3 秒"
  value?(props: { value: number }): unknown
}>()

const fill = computed(() => {
  const span = props.max - props.min
  const ratio = span > 0 ? (props.modelValue - props.min) / span : 0
  return `${Math.round(Math.min(1, Math.max(0, ratio)) * 1000) / 10}%`
})

function onInput(event: Event) {
  emit('update:modelValue', Number((event.target as HTMLInputElement).value))
}
</script>

<template>
  <span class="slider">
    <input
      class="slider__track"
      type="range"
      :value="modelValue"
      :min="min"
      :max="max"
      :step="step"
      :disabled="disabled"
      :style="{ '--fill': fill }"
      @input="onInput"
    />
    <span class="slider__value num">
      <slot name="value" :value="modelValue">{{ modelValue }}</slot>
    </span>
  </span>
</template>
