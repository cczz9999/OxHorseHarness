<script setup lang="ts">
import { computed } from 'vue'

const props = withDefaults(
  defineProps<{
    modelValue: string
    disabled?: boolean
  }>(),
  { disabled: false },
)

const emit = defineEmits<{ 'update:modelValue': [value: string] }>()

// <input type="time"> 只认 HH:MM
const shown = computed(() => props.modelValue.slice(0, 5))

function onChange(event: Event) {
  const value = (event.target as HTMLInputElement).value
  if (value) emit('update:modelValue', value)
}
</script>

<template>
  <input
    class="input"
    type="time"
    :value="shown"
    :disabled="disabled"
    @change="onChange"
  />
</template>
