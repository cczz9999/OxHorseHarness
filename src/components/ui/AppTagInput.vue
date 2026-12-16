<script setup lang="ts">
// 可增删的字符串清单：摸鱼/搬砖应用名单、自定义语录等
import { computed, ref } from 'vue'

import { t } from '../../i18n'
import AppIcon from './AppIcon.vue'

const props = withDefaults(
  defineProps<{
    modelValue: string[]
    placeholder?: string
    /** 可以点一下直接添加的候选 */
    suggestions?: string[]
    /** process：按进程名归一（小写、去掉 .exe） */
    normalize?: 'none' | 'process'
    variant?: 'default' | 'fish'
  }>(),
  { placeholder: '', suggestions: () => [], normalize: 'none', variant: 'default' },
)

const emit = defineEmits<{ 'update:modelValue': [value: string[]] }>()

const draft = ref('')

const used = computed(() => new Set(props.modelValue))

const pendingSuggestions = computed(() =>
  props.suggestions.filter((item) => !used.value.has(item)).slice(0, 12),
)

function clean(text: string): string {
  const trimmed = text.trim()
  return props.normalize === 'process'
    ? trimmed.replace(/\.exe$/i, '').toLowerCase()
    : trimmed
}

function add(raw: string) {
  const value = clean(raw)
  draft.value = ''
  if (!value || used.value.has(value)) return
  emit('update:modelValue', [...props.modelValue, value])
}

function remove(item: string) {
  emit(
    'update:modelValue',
    props.modelValue.filter((v) => v !== item),
  )
}

function onKey(event: KeyboardEvent) {
  if (event.key === 'Enter' || event.key === ',' || event.key === '，') {
    event.preventDefault()
    add(draft.value)
  }
}
</script>

<template>
  <div class="tag-input">
    <div class="tags" @click.self="($event.currentTarget as HTMLElement).querySelector('input')?.focus()">
      <span
        v-for="item in modelValue"
        :key="item"
        class="tag"
        :class="{ 'tag--fish': variant === 'fish' }"
      >
        {{ item }}
        <button type="button" class="tag__remove" :aria-label="t('common.removeItem', { item })" @click="remove(item)">
          <AppIcon name="x" :size="12" :stroke-width="2.5" />
        </button>
      </span>
      <input
        v-model="draft"
        class="tag-input__entry"
        :placeholder="placeholder"
        @keydown="onKey"
        @blur="add(draft)"
      />
    </div>
    <div v-if="pendingSuggestions.length" class="tag-input__suggest">
      <button
        v-for="item in pendingSuggestions"
        :key="item"
        type="button"
        class="suggest"
        @mousedown.prevent="add(item)"
      >
        + {{ item }}
      </button>
    </div>
  </div>
</template>

<style scoped>
.tag-input__entry {
  flex: 1;
  min-width: 6rem;
  height: 1.5rem;
  border: 0;
  outline: none;
  background: transparent;
  color: var(--text-1);
  font-size: 0.8125rem;
  user-select: text;
}

.tag-input__entry::placeholder {
  color: var(--text-3);
}

.tag-input__suggest {
  display: flex;
  flex-wrap: wrap;
  gap: 0.375rem;
  margin-top: 0.5rem;
}
</style>
