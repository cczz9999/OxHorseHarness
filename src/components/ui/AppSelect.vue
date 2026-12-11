<script setup lang="ts" generic="T extends string | number">
import AppIcon from './AppIcon.vue'

const props = withDefaults(
  defineProps<{
    options: { value: T; label: string }[]
    modelValue: T
    label?: string
    disabled?: boolean
  }>(),
  { disabled: false },
)

const emit = defineEmits<{ 'update:modelValue': [value: T] }>()

function onChange(event: Event) {
  const raw = (event.target as HTMLSelectElement).value
  const hit = props.options.find((o) => String(o.value) === raw)
  if (hit) emit('update:modelValue', hit.value)
}
</script>

<template>
  <span class="select-wrap">
    <select class="input" :aria-label="label" :value="String(modelValue)" :disabled="disabled" @change="onChange">
      <option v-for="opt in options" :key="String(opt.value)" :value="String(opt.value)">
        {{ opt.label }}
      </option>
    </select>
    <AppIcon class="select-wrap__icon" name="chevronDown" :size="14" />
  </span>
</template>
