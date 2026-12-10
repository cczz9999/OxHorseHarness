<script setup lang="ts">
// 进度条。颜色跟随父元素的 .st-* 状态类（--state），没有状态时用强调色
import { computed } from 'vue'

const props = defineProps<{ value: number }>()

const width = computed(() => {
  const ratio = Number.isFinite(props.value) ? Math.min(1, Math.max(0, props.value)) : 0
  return `${Math.round(ratio * 1000) / 10}%`
})
</script>

<template>
  <div class="track">
    <div class="track__fill" :style="{ width }" />
  </div>
</template>
