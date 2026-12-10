<script setup lang="ts">
// 隐私与热键：防窥模式、鼠标穿透、截图隐藏、全局热键
import { computed, ref } from 'vue'

import type { HideMode } from '../../api/types'
import AppField from '../../components/ui/AppField.vue'
import AppIcon from '../../components/ui/AppIcon.vue'
import AppSegmented from '../../components/ui/AppSegmented.vue'
import AppToggle from '../../components/ui/AppToggle.vue'
import HotkeyInput from '../../components/ui/HotkeyInput.vue'
import MoneyText from '../../components/MoneyText.vue'
import { model } from '../../composables/model'
import { t } from '../../i18n'
import { useSettingsStore } from '../../stores/settings'

const settings = useSettingsStore()
const s = computed(() => settings.settings!)

const HIDE = computed(() => [
  { value: 'none' as const, label: t('privacy.hide.off') },
  { value: 'mask' as const, label: t('privacy.hide.mask') },
  { value: 'emoji' as const, label: t('privacy.hide.emoji') },
  { value: 'blur' as const, label: t('privacy.hide.blur') },
])

const hideMode = model<HideMode>(() => s.value.privacy.hideMode, (v) =>
  void settings.patch('privacy', { hideMode: v }),
)
const clickThrough = model(() => s.value.privacy.clickThrough, (v) =>
  void settings.patch('privacy', { clickThrough: v }),
)
const excludeScreenshot = model(() => s.value.privacy.excludeScreenshot, (v) =>
  void settings.patch('privacy', { excludeScreenshot: v }),
)
const hotkeysEnabled = model(() => s.value.hotkeys.enabled, (v) =>
  void settings.patch('hotkeys', { enabled: v }),
)

// 防窥预览用的假数字，和真实工资无关
const sample = 1234.56

const askClickThrough = ref(false)

function requestClickThrough(value: boolean): void {
  // 开启后悬浮窗就点不到了，先提醒一句怎么关回来
  if (value) {
    askClickThrough.value = true
    return
  }
  clickThrough.value = false
}

function toggleWindowHotkey(value: string): void {
  void settings.patch('hotkeys', { toggleWindow: value })
}

function toggleHideHotkey(value: string): void {
  void settings.patch('hotkeys', { toggleHide: value })
}

function toggleClickHotkey(value: string): void {
  void settings.patch('hotkeys', { toggleClickThrough: value })
}
</script>

<template>
  <section>
    <h2 class="section-title">{{ t('settings.sections.privacy') }}</h2>
    <p class="section-desc">{{ t('privacy.desc') }}</p>

    <div class="card">
      <h3 class="card__title">{{ t('privacy.hideTitle') }}</h3>
      <AppField :label="t('privacy.hideLabel')" :hint="t('privacy.hideHint')">
        <AppSegmented v-model="hideMode" :options="HIDE" />
      </AppField>
      <div class="preview" :class="`preview--${hideMode}`">
        <span class="preview__caption">{{ t('privacy.preview') }}</span>
        <MoneyText
          class="preview__money"
          :value="sample"
          currency="¥"
          :decimals="2"
          :hide-mode="hideMode"
        />
      </div>
    </div>

    <div class="card">
      <AppField :label="t('privacy.clickThrough')" :hint="t('privacy.clickThroughHint')">
        <AppToggle :model-value="clickThrough" @update:model-value="requestClickThrough" />
      </AppField>
      <AppField v-if="askClickThrough" :label="t('privacy.clickThroughConfirmTitle')" class="preview__ask">
        <template #default>
          <span class="preview__askText">
            <AppIcon name="alert" :size="14" />
            {{ t('privacy.clickThroughWarn') }}
          </span>
          <button type="button" class="btn btn--danger btn--sm" @click="clickThrough = true; askClickThrough = false">
            {{ t('privacy.clickThroughConfirm') }}
          </button>
          <button type="button" class="btn btn--ghost btn--sm" @click="askClickThrough = false">
            {{ t('common.cancel') }}
          </button>
        </template>
      </AppField>
      <AppField :label="t('privacy.excludeScreenshot')" :hint="t('privacy.excludeScreenshotHint')">
        <AppToggle v-model="excludeScreenshot" />
      </AppField>
    </div>

    <div class="card">
      <h3 class="card__title">{{ t('privacy.hotkeyTitle') }}</h3>
      <p class="card__desc">{{ t('privacy.hotkeyHint') }}</p>
      <AppField :label="t('privacy.hotkeysEnabled')">
        <AppToggle v-model="hotkeysEnabled" />
      </AppField>
      <template v-if="s.hotkeys.enabled">
        <AppField :label="t('privacy.hotkeyWindow')">
          <HotkeyInput :model-value="s.hotkeys.toggleWindow" @update:model-value="toggleWindowHotkey" />
        </AppField>
        <AppField :label="t('privacy.hotkeyHide')">
          <HotkeyInput :model-value="s.hotkeys.toggleHide" @update:model-value="toggleHideHotkey" />
        </AppField>
        <AppField :label="t('privacy.hotkeyClick')">
          <HotkeyInput :model-value="s.hotkeys.toggleClickThrough" @update:model-value="toggleClickHotkey" />
        </AppField>
      </template>
    </div>
  </section>
</template>

<style scoped>
.preview {
  display: grid;
  justify-items: end;
  gap: 0.125rem;
  padding: 0.75rem;
  margin-top: 0.5rem;
  border: 1px dashed var(--line-strong);
  border-radius: var(--radius-md);
}

.preview__caption {
  color: var(--text-3);
  font-size: 0.6875rem;
}

.preview__money {
  font-size: 1.75rem;
  font-weight: 600;
}

.preview--mask .preview__money {
  color: var(--text-2);
  letter-spacing: 0.12em;
}

.preview__ask {
  flex-wrap: wrap;
}

.preview__askText {
  display: inline-flex;
  align-items: center;
  gap: 0.375rem;
  color: var(--warn);
  font-size: 0.8125rem;
}

.preview__askText :deep(.icon) {
  color: var(--warn);
}
</style>
