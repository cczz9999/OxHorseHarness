<script setup lang="ts">
// 悬浮窗：形态、置顶、贴边、内容开关、刷新间隔、语录
import { computed } from 'vue'

import { api } from '../../api'
import type { Form, ShowItems } from '../../api/types'
import AppBtn from '../../components/ui/AppBtn.vue'
import AppField from '../../components/ui/AppField.vue'
import AppIcon from '../../components/ui/AppIcon.vue'
import AppSegmented from '../../components/ui/AppSegmented.vue'
import AppSlider from '../../components/ui/AppSlider.vue'
import AppTagInput from '../../components/ui/AppTagInput.vue'
import AppToggle from '../../components/ui/AppToggle.vue'
import { model } from '../../composables/model'
import { currentLocale, t } from '../../i18n'
import { useSettingsStore } from '../../stores/settings'

const settings = useSettingsStore()
const s = computed(() => settings.settings!)

const FORMS = computed(() => [
  { value: 'card' as const, label: t('float.form.card') },
  { value: 'mini' as const, label: t('float.form.mini') },
])

/** 悬浮窗上可以单独开关的内容 */
const ITEMS = computed(() =>
  (
    [
      ['date', t('float.item.date')],
      ['time', t('float.item.time')],
      ['lunar', t('float.item.lunar')],
      ['rate', t('float.item.rate')],
      ['countdown', t('float.item.countdown')],
      ['progress', t('float.item.progress')],
      ['monthTotal', t('float.item.monthTotal')],
      ['periodTotal', t('float.item.periodTotal')],
      ['payday', t('float.item.payday')],
      ['quote', t('float.item.quote')],
      ['equivalents', t('float.item.equivalents')],
      ['wish', t('float.item.wish')],
      ['character', t('float.item.character')],
    ] as const
  )
    // 农历只有中文写法：换成别的语言就不给这个开关了
    .filter(([key]) => key !== 'lunar' || currentLocale() === 'zh-CN')
    .map(([key, label]) => ({ key: key as keyof ShowItems, label })),
)

const form = model<Form>(() => s.value.display.form, (v) => void api.setForm(v).catch(console.error))
const alwaysOnTop = model(() => s.value.display.alwaysOnTop, (v) =>
  void settings.patch('display', { alwaysOnTop: v }),
)
const snapToEdge = model(() => s.value.display.snapToEdge, (v) =>
  void settings.patch('display', { snapToEdge: v }),
)
const refreshSeconds = model(() => s.value.display.refreshSeconds, (v) =>
  void settings.patch('display', { refreshSeconds: Math.round(v) }),
)
const goldHighlight = model(() => s.value.display.goldHighlight, (v) =>
  void settings.patch('display', { goldHighlight: v }),
)
const quotesEnabled = model(() => s.value.display.quotes.enabled, (v) =>
  void settings.save((draft) => {
    draft.display.quotes.enabled = v
  }),
)
const includeBuiltin = model(() => s.value.display.quotes.includeBuiltin, (v) =>
  void settings.save((draft) => {
    draft.display.quotes.includeBuiltin = v
  }),
)
const intervalMinutes = model(() => s.value.display.quotes.intervalMinutes, (v) =>
  void settings.save((draft) => {
    draft.display.quotes.intervalMinutes = Math.round(v)
  }),
)
const customQuotes = model(() => s.value.display.quotes.custom, (v) =>
  void settings.save((draft) => {
    draft.display.quotes.custom = v
  }),
)

function setItem(key: keyof ShowItems, value: boolean): void {
  void settings.save((draft) => {
    draft.display.showItems[key] = value
  })
}

function toggleItem(key: keyof ShowItems): void {
  setItem(key, !s.value.display.showItems[key])
}

async function openFlex(): Promise<void> {
  await api.setFlexVisible(true).catch(console.error)
}
</script>

<template>
  <section>
    <h2 class="section-title">{{ t('settings.sections.float') }}</h2>
    <p class="section-desc">{{ t('float.desc') }}</p>

    <div class="card">
      <h3 class="card__title">{{ t('float.formTitle') }}</h3>
      <AppField :label="t('float.formLabel')" :hint="t('float.formHint')">
        <AppSegmented v-model="form" :options="FORMS" />
      </AppField>
      <AppField :label="t('float.flex')" :hint="t('float.flexHint')">
        <AppBtn size="sm" @click="openFlex"><AppIcon name="maximize" :size="14" />{{ t('float.openFlex') }}</AppBtn>
      </AppField>
      <AppField :label="t('float.alwaysOnTop')" :hint="t('float.alwaysOnTopHint')">
        <AppToggle v-model="alwaysOnTop" />
      </AppField>
      <AppField :label="t('float.snapToEdge')" :hint="t('float.snapToEdgeHint')">
        <AppToggle v-model="snapToEdge" />
      </AppField>
    </div>

    <div class="card">
      <h3 class="card__title">{{ t('float.itemsTitle') }}</h3>
      <p class="card__desc">{{ t('float.itemsHint') }}</p>
      <div class="items">
        <button
          v-for="item in ITEMS"
          :key="item.key"
          type="button"
          class="item"
          :class="{ 'is-on': s.display.showItems[item.key] }"
          @click="toggleItem(item.key)"
        >
          <span class="item__box"><AppIcon v-if="s.display.showItems[item.key]" name="check" :size="12" :stroke-width="3" /></span>
          {{ item.label }}
        </button>
      </div>
    </div>

    <div class="card">
      <h3 class="card__title">{{ t('float.behaviorTitle') }}</h3>
      <AppField :label="t('float.refresh')" :hint="t('float.refreshHint')">
        <AppSlider v-model="refreshSeconds" :min="1" :max="60" :step="1">
          <template #value="{ value }">{{ t('float.refreshValue', { n: value }) }}</template>
        </AppSlider>
      </AppField>
      <AppField :label="t('float.goldHighlight')" :hint="t('float.goldHighlightHint')">
        <AppToggle v-model="goldHighlight" />
      </AppField>
    </div>

    <div class="card">
      <h3 class="card__title">{{ t('float.quotesTitle') }}</h3>
      <AppField :label="t('float.quotes')" :hint="t('float.quotesHint')">
        <AppToggle v-model="quotesEnabled" />
      </AppField>
      <template v-if="s.display.quotes.enabled">
        <AppField :label="t('float.quotesBuiltin')">
          <AppToggle v-model="includeBuiltin" />
        </AppField>
        <AppField :label="t('float.quotesInterval')">
          <AppSlider v-model="intervalMinutes" :min="1" :max="120" :step="1">
            <template #value="{ value }">{{ t('float.quotesIntervalValue', { n: value }) }}</template>
          </AppSlider>
        </AppField>
        <div class="field">
          <div class="field__text">
            <span class="field__label">{{ t('float.quotesCustom') }}</span>
            <span class="field__hint">{{ t('float.quotesCustomHint') }}</span>
          </div>
        </div>
        <AppTagInput v-model="customQuotes" :placeholder="t('float.quotesPlaceholder')" />
      </template>
    </div>
  </section>
</template>

<style scoped>
.items {
  display: flex;
  flex-wrap: wrap;
  gap: 0.375rem;
}

.item {
  display: inline-flex;
  align-items: center;
  gap: 0.375rem;
  padding: 0.3125rem 0.6875rem 0.3125rem 0.375rem;
  border: 1px solid var(--line);
  border-radius: var(--radius-pill);
  background: var(--bg-0);
  color: var(--text-2);
  font-size: 0.8125rem;
  transition:
    border-color var(--dur-fast) var(--ease-out),
    background var(--dur-fast) var(--ease-out),
    color var(--dur-fast) var(--ease-out);
}

.item:hover {
  border-color: var(--line-strong);
  color: var(--text-1);
}

.item.is-on {
  border-color: color-mix(in srgb, var(--accent) 60%, transparent);
  background: var(--accent-soft);
  color: var(--text-1);
}

.item__box {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 0.875rem;
  height: 0.875rem;
  border: 1px solid var(--line-strong);
  border-radius: 0.25rem;
  color: var(--on-accent);
}

.item.is-on .item__box {
  border-color: var(--accent);
  background: var(--accent);
}
</style>
