<script setup lang="ts">
// 摸鱼统计的设置：开关、名单、手动模式
import { computed, onMounted, ref, watch } from 'vue'

import { api } from '../../api'
import type { ManualMode } from '../../api/types'
import AppBtn from '../../components/ui/AppBtn.vue'
import AppField from '../../components/ui/AppField.vue'
import AppIcon from '../../components/ui/AppIcon.vue'
import AppSegmented from '../../components/ui/AppSegmented.vue'
import AppTagInput from '../../components/ui/AppTagInput.vue'
import AppToggle from '../../components/ui/AppToggle.vue'
import { model } from '../../composables/model'
import { t } from '../../i18n'
import { useLiveStore } from '../../stores/live'
import { usePanelStore } from '../../stores/panel'
import { useSettingsStore } from '../../stores/settings'

const settings = useSettingsStore()
const live = useLiveStore()
const panel = usePanelStore()
const s = computed(() => settings.settings!)

const MANUAL = computed(() => [
  { value: 'auto' as const, label: t('monitor.manual.auto') },
  { value: 'work' as const, label: t('monitor.manual.work') },
  { value: 'fish' as const, label: t('monitor.manual.fish') },
])

const enabled = model(() => s.value.monitor.enabled, (v) => void settings.patch('monitor', { enabled: v }))
const manual = model<ManualMode>(() => s.value.monitor.manual, (v) =>
  void settings.patch('monitor', { manual: v }),
)
const fishApps = model<string[]>(() => s.value.monitor.fishApps, (v) =>
  void settings.patch('monitor', { fishApps: v }),
)
const workApps = model<string[]>(() => s.value.monitor.workApps, (v) =>
  void settings.patch('monitor', { workApps: v }),
)

/** 今天检测到过的进程名：点一下就能归类，不用手敲 */
const observed = ref<string[]>([])

async function loadObserved(): Promise<void> {
  const today = live.snap?.date
  if (!today) return
  try {
    observed.value = (await api.getAppUsage(today)).map((item) => item.process)
  } catch {
    observed.value = []
  }
}

onMounted(loadObserved)
watch(
  () => live.snap?.date,
  () => void loadObserved(),
)
</script>

<template>
  <section>
    <h2 class="section-title">{{ t('settings.sections.monitor') }}</h2>
    <p class="section-desc">{{ t('monitor.desc') }}</p>

    <div class="card">
      <AppField :label="t('monitor.enabled')" :hint="t('monitor.enabledHint')">
        <AppToggle v-model="enabled" />
      </AppField>
      <p class="privacy">
        <AppIcon name="shield" :size="14" />
        <span>{{ t('monitor.privacy') }}</span>
      </p>
    </div>

    <template v-if="s.monitor.enabled">
      <div class="card">
        <h3 class="card__title">{{ t('monitor.manualTitle') }}</h3>
        <p class="card__desc">{{ t('monitor.manualHint') }}</p>
        <AppField :label="t('monitor.manualLabel')">
          <AppSegmented v-model="manual" :options="MANUAL" />
        </AppField>
      </div>

      <div class="card">
        <h3 class="card__title">{{ t('monitor.listsTitle') }}</h3>
        <p class="card__desc">{{ t('monitor.listsHint') }}</p>
        <div class="list">
          <span class="list__label">{{ t('monitor.cat.work') }}</span>
          <AppTagInput v-model="workApps" normalize="process" :placeholder="t('monitor.listPlaceholder')" :suggestions="observed" />
        </div>
        <div class="list">
          <span class="list__label list__label--fish">{{ t('monitor.cat.fish') }}</span>
          <AppTagInput v-model="fishApps" normalize="process" variant="fish" :placeholder="t('monitor.listPlaceholder')" :suggestions="observed" />
        </div>
        <p v-if="!observed.length" class="faint list__tip">{{ t('monitor.noObserved') }}</p>
        <AppBtn size="sm" variant="ghost" @click="panel.go('monitor')">{{ t('monitor.openReport') }}</AppBtn>
      </div>
    </template>
  </section>
</template>

<style scoped>
.privacy {
  display: flex;
  gap: 0.375rem;
  padding: 0.625rem 0.75rem;
  border-radius: var(--radius-sm);
  background: var(--accent-soft);
  color: var(--text-2);
  font-size: 0.8125rem;
}

.privacy :deep(.icon) {
  flex: none;
  margin-top: 0.125rem;
  color: var(--accent);
}

.list {
  display: grid;
  gap: 0.375rem;
  padding: 0.625rem 0;
}

.list + .list {
  border-top: 1px solid var(--line);
}

.list__label {
  color: var(--accent);
  font-size: 0.8125rem;
  font-weight: 600;
}

.list__label--fish {
  color: var(--info);
}

.list__tip {
  font-size: 0.75rem;
}
</style>
