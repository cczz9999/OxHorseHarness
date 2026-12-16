<script setup lang="ts">
// 主题与背景：明暗、配色、三层透明度、界面缩放、悬浮窗背景
import { computed, ref } from 'vue'

import { api } from '../../api'
import type { BackgroundKind, Palette, Theme } from '../../api/types'
import AppBtn from '../../components/ui/AppBtn.vue'
import AppField from '../../components/ui/AppField.vue'
import AppIcon from '../../components/ui/AppIcon.vue'
import AppSegmented from '../../components/ui/AppSegmented.vue'
import AppSlider from '../../components/ui/AppSlider.vue'
import AppToggle from '../../components/ui/AppToggle.vue'
import { model } from '../../composables/model'
import { t } from '../../i18n'
import { useFeedbackStore } from '../../stores/feedback'
import { useSettingsStore } from '../../stores/settings'

const settings = useSettingsStore()
const feedback = useFeedbackStore()
const s = computed(() => settings.settings!)

const THEMES = computed(() => [
  { value: 'dark' as const, label: t('theme.dark') },
  { value: 'light' as const, label: t('theme.light') },
  { value: 'system' as const, label: t('theme.system') },
])

const PALETTES = computed(() => [
  { value: 'default' as const, label: t('theme.palette.default') },
  { value: 'cyber' as const, label: t('theme.palette.cyber') },
  { value: 'gold' as const, label: t('theme.palette.gold') },
])

const BACKGROUNDS = computed(() => [
  { value: 'none' as const, label: t('theme.bg.none') },
  { value: 'gradient' as const, label: t('theme.bg.gradient') },
  { value: 'image' as const, label: t('theme.bg.image') },
  { value: 'video' as const, label: t('theme.bg.video') },
])

const theme = model<Theme>(() => s.value.display.theme, (v) => void settings.patch('display', { theme: v }))
const palette = model<Palette>(() => s.value.display.palette, (v) =>
  void settings.patch('display', { palette: v }),
)
const bgOpacity = model(() => s.value.display.opacity.bg, (v) =>
  void settings.save((draft) => {
    draft.display.opacity.bg = Math.round(v)
  }),
)
const cardOpacity = model(() => s.value.display.opacity.card, (v) =>
  void settings.save((draft) => {
    draft.display.opacity.card = Math.round(v)
  }),
)
const globalOpacity = model(() => s.value.display.opacity.global, (v) =>
  void settings.save((draft) => {
    draft.display.opacity.global = Math.max(10, Math.round(v))
  }),
)
const scale = model(() => s.value.display.scale, (v) =>
  void settings.save((draft) => {
    draft.display.scale = Math.round(v * 100) / 100
  }),
)

const picking = ref(false)

const backgroundKind = computed<BackgroundKind>(() => s.value.display.background.kind)
const hasFile = computed(() => !!s.value.display.background.file)
const pauseWhenOff = model(
  () => s.value.display.background.pauseWhenOff ?? true,
  (v) =>
    void settings.save((draft) => {
      draft.display.background.pauseWhenOff = v
    }),
)

async function pickBackgroundFile(kind: 'image' | 'video'): Promise<void> {
  picking.value = true
  const source = await api
    .pickOpenPath([
      {
        name: kind === 'video' ? t('theme.bg.videoFiles') : t('theme.bg.imageFiles'),
        extensions: kind === 'video' ? ['mp4', 'webm', 'm4v'] : ['png', 'jpg', 'jpeg', 'webp', 'gif', 'avif', 'bmp'],
      },
    ])
    .catch(() => null)
  picking.value = false
  if (!source) return
  try {
    await api.pickBackground(source)
    feedback.push(t('theme.bg.done'), 'success')
  } catch (error) {
    feedback.push(String(error), 'error')
  }
}

async function clearBackground(): Promise<void> {
  await api.clearBackground().catch((error) => feedback.push(String(error), 'error'))
}

/** 选"图片 / 视频"会直接弹出选文件的对话框 */
async function setBackground(kind: BackgroundKind): Promise<void> {
  if (kind === 'none') {
    await clearBackground()
    return
  }
  if (kind === 'gradient') {
    await settings.save((draft) => {
      draft.display.background.kind = 'gradient'
    })
    return
  }
  await pickBackgroundFile(kind)
}
</script>

<template>
  <section>
    <h2 class="section-title">{{ t('settings.sections.theme') }}</h2>
    <p class="section-desc">{{ t('theme.desc') }}</p>

    <div class="card">
      <AppField :label="t('theme.themeLabel')">
        <AppSegmented v-model="theme" :options="THEMES" />
      </AppField>
      <AppField stack :label="t('theme.paletteLabel')" :hint="t('theme.paletteHint')">
        <div class="palettes">
          <button
            v-for="item in PALETTES"
            :key="item.value"
            type="button"
            class="palette"
            :class="[`palette--${item.value}`, { 'is-active': palette === item.value }]"
            @click="palette = item.value"
          >
            <span class="palette__swatches"><i /><i /><i /></span>
            <span>{{ item.label }}</span>
          </button>
        </div>
      </AppField>
    </div>

    <div class="card">
      <h3 class="card__title">{{ t('theme.opacityTitle') }}</h3>
      <p class="card__desc">{{ t('theme.opacityHint') }}</p>
      <AppField :label="t('theme.opacityBg')">
        <AppSlider v-model="bgOpacity" :min="10" :max="100" :step="1">
          <template #value="{ value }">{{ value }}%</template>
        </AppSlider>
      </AppField>
      <AppField :label="t('theme.opacityCard')">
        <AppSlider v-model="cardOpacity" :min="10" :max="100" :step="1">
          <template #value="{ value }">{{ value }}%</template>
        </AppSlider>
      </AppField>
      <AppField :label="t('theme.opacityGlobal')">
        <AppSlider v-model="globalOpacity" :min="10" :max="100" :step="1">
          <template #value="{ value }">{{ value }}%</template>
        </AppSlider>
      </AppField>
      <AppField :label="t('theme.scale')" :hint="t('theme.scaleHint')">
        <AppSlider v-model="scale" :min="0.5" :max="1.5" :step="0.05">
          <template #value="{ value }">{{ Math.round(value * 100) }}%</template>
        </AppSlider>
      </AppField>
    </div>

    <div class="card">
      <h3 class="card__title">{{ t('theme.bgTitle') }}</h3>
      <p class="card__desc">{{ t('theme.bgHint') }}</p>
      <AppField :label="t('theme.bgLabel')">
        <AppSegmented :model-value="backgroundKind" :options="BACKGROUNDS" @update:model-value="setBackground" />
      </AppField>
      <AppField
        v-if="backgroundKind === 'image' || backgroundKind === 'video'"
        :label="t('theme.bg.file')"
        :hint="t('theme.bg.fileHint')"
      >
        <AppBtn
          size="sm"
          :disabled="picking"
          @click="pickBackgroundFile(backgroundKind === 'video' ? 'video' : 'image')"
        >
          <AppIcon name="image" :size="14" />
          {{ t('theme.bg.pick') }}
        </AppBtn>
        <AppBtn v-if="hasFile" size="sm" variant="ghost" @click="clearBackground">
          {{ t('theme.bg.clear') }}
        </AppBtn>
      </AppField>
      <AppField
        v-if="backgroundKind === 'video'"
        :label="t('theme.bg.pauseWhenOff')"
        :hint="t('theme.bg.pauseWhenOffHint')"
      >
        <AppToggle v-model="pauseWhenOff" />
      </AppField>
    </div>
  </section>
</template>

<style scoped>
.palettes {
  display: flex;
  gap: 0.5rem;
}

.palette {
  display: grid;
  justify-items: center;
  gap: 0.375rem;
  padding: 0.5rem 0.75rem 0.4375rem;
  border: 1px solid var(--line);
  border-radius: var(--radius-md);
  background: var(--bg-0);
  color: var(--text-2);
  font-size: 0.75rem;
  transition:
    border-color var(--dur-fast) var(--ease-out),
    color var(--dur-fast) var(--ease-out);
}

.palette:hover {
  border-color: var(--line-strong);
  color: var(--text-1);
}

.palette.is-active {
  border-color: var(--accent);
  color: var(--text-1);
}

.palette__swatches {
  display: inline-flex;
  gap: 0.25rem;
}

.palette__swatches i {
  width: 0.875rem;
  height: 0.875rem;
  border-radius: 50%;
}

.palette--default i:nth-child(1) {
  background: #1d1a22;
}

.palette--default i:nth-child(2) {
  background: #f5b942;
}

.palette--default i:nth-child(3) {
  background: #4ade80;
}

.palette--cyber i:nth-child(1) {
  background: #101830;
}

.palette--cyber i:nth-child(2) {
  background: #22d3ee;
}

.palette--cyber i:nth-child(3) {
  background: #fb7185;
}

.palette--gold i:nth-child(1) {
  background: #221b12;
}

.palette--gold i:nth-child(2) {
  background: #e3b458;
}

.palette--gold i:nth-child(3) {
  background: #f6ebd6;
}
</style>
