<script setup lang="ts">
import { ref, watch } from 'vue'

import { clamp } from '../../lib/format'

const props = withDefaults(
  defineProps<{
    modelValue: number
    min?: number
    max?: number
    step?: number | 'any'
    suffix?: string
    disabled?: boolean
    width?: string
  }>(),
  { min: undefined, max: undefined, step: 1, suffix: '', disabled: false, width: '7.5rem' },
)

const emit = defineEmits<{ 'update:modelValue': [value: number] }>()

const text = ref(String(props.modelValue))

// 外部（比如重置配置）改了值时同步显示
watch(
  () => props.modelValue,
  (value) => {
    if (Number(text.value) !== value) text.value = String(value)
  },
)

function bounded(raw: number): number {
  let value = raw
  if (props.min !== undefined && props.max !== undefined) value = clamp(value, props.min, props.max)
  else if (props.min !== undefined) value = Math.max(props.min, value)
  else if (props.max !== undefined) value = Math.min(props.max, value)
  return value
}

// 失焦或回车时才提交：避免输入到一半就把 "1" 当成 1 存进去
function commit() {
  const value = bounded(Number.isFinite(Number(text.value)) ? Number(text.value) : props.modelValue)
  text.value = String(value)
  if (value !== props.modelValue) emit('update:modelValue', value)
}

function onEnter(event: KeyboardEvent) {
  ;(event.target as HTMLInputElement).blur()
}

/**
 * 上下方向键按 step 增减。
 * 不用浏览器自带的 step：它会连带做"步进校验"（min=1、step=10 时 100 反而不合法），
 * 把所在表单的提交整个拦住。
 */
function nudge(direction: 1 | -1) {
  const size = typeof props.step === 'number' && props.step > 0 ? props.step : 1
  const base = Number(text.value)
  const start = Number.isFinite(base) ? base : props.modelValue
  const digits = size < 1 ? Math.ceil(-Math.log10(size)) : 0
  const value = bounded(Number((start + direction * size).toFixed(digits)))
  text.value = String(value)
  if (value !== props.modelValue) emit('update:modelValue', value)
}
</script>

<template>
  <span class="number">
    <input
      v-model="text"
      class="input"
      type="number"
      inputmode="decimal"
      step="any"
      :min="min"
      :max="max"
      :disabled="disabled"
      :style="{ width }"
      @change="commit"
      @blur="commit"
      @keydown.enter.prevent="onEnter"
      @keydown.up.prevent="nudge(1)"
      @keydown.down.prevent="nudge(-1)"
    />
    <span v-if="suffix" class="number__suffix">{{ suffix }}</span>
  </span>
</template>
