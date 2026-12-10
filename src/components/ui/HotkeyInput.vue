<script setup lang="ts">
// 热键录入框：点一下进入录制，按下新的组合键即生效。
// 存下来的写法（如 Ctrl+Alt+M）与后端解析热键的格式一致。
import { onBeforeUnmount, onMounted, ref } from 'vue'

import { t } from '../../i18n'
import { useFeedbackStore } from '../../stores/feedback'
import AppIcon from './AppIcon.vue'

const props = defineProps<{ modelValue: string; disabled?: boolean }>()
const emit = defineEmits<{ 'update:modelValue': [value: string] }>()

const recording = ref(false)

const NAMED: Record<string, string> = {
  Space: 'Space',
  Minus: '-',
  Equal: '=',
  Comma: ',',
  Period: '.',
  Semicolon: ';',
  Slash: '/',
  Backquote: '`',
  BracketLeft: '[',
  BracketRight: ']',
  Backslash: '\\',
  Quote: "'",
}

/** 物理按键 → 后端认得的写法 */
function keyLabel(event: KeyboardEvent): string | null {
  const code = event.code
  if (/^Key[A-Z]$/.test(code)) return code.slice(3)
  if (/^Digit\d$/.test(code)) return code.slice(5)
  if (/^F\d{1,2}$/.test(code)) return code
  return NAMED[code] ?? null
}

function onKeyDown(event: KeyboardEvent): void {
  if (!recording.value) return
  event.preventDefault()
  event.stopPropagation()
  if (event.key === 'Escape') {
    recording.value = false
    return
  }
  const label = keyLabel(event)
  if (!label) return // 只按了修饰键，继续等
  const parts: string[] = []
  if (event.ctrlKey) parts.push('Ctrl')
  if (event.altKey) parts.push('Alt')
  if (event.shiftKey) parts.push('Shift')
  if (event.metaKey) parts.push('Super')
  if (!parts.length) {
    useFeedbackStore().push(t('privacy.hotkeyNeedModifier'), 'error')
    return
  }
  recording.value = false
  emit('update:modelValue', [...parts, label].join('+'))
}

onMounted(() => window.addEventListener('keydown', onKeyDown, true))
onBeforeUnmount(() => window.removeEventListener('keydown', onKeyDown, true))
</script>

<template>
  <button
    type="button"
    class="hotkey"
    :class="{ 'is-recording': recording }"
    :disabled="disabled"
    :title="recording ? t('privacy.hotkeyRecording') : t('privacy.hotkeyRecord')"
    @click="recording = !recording"
    @blur="recording = false"
  >
    <AppIcon name="keyboard" :size="14" />
    <span class="num">
      <template v-if="recording">{{ t('privacy.hotkeyRecording') }}</template>
      <template v-else-if="props.modelValue">{{ props.modelValue }}</template>
      <template v-else>{{ t('privacy.hotkeyEmpty') }}</template>
    </span>
  </button>
</template>

<style scoped>
.hotkey {
  display: inline-flex;
  align-items: center;
  gap: 0.4375rem;
  min-width: 9.5rem;
  height: 2rem;
  padding: 0 0.625rem;
  border: 1px solid var(--line);
  border-radius: var(--radius-sm);
  background: var(--bg-0);
  color: var(--text-1);
  font-size: 0.8125rem;
  text-align: left;
  transition:
    border-color var(--dur-fast) var(--ease-out),
    box-shadow var(--dur-fast) var(--ease-out);
}

.hotkey:hover:not(:disabled) {
  border-color: var(--line-strong);
}

.hotkey.is-recording {
  border-color: var(--accent);
  box-shadow: 0 0 0 3px var(--accent-soft);
  color: var(--accent);
}

.hotkey:disabled {
  opacity: 0.45;
  cursor: not-allowed;
}

.hotkey :deep(.icon) {
  color: var(--text-3);
}

.hotkey.is-recording :deep(.icon) {
  color: var(--accent);
}
</style>
