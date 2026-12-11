<script setup lang="ts">
// 设置页：左侧分区导航 + 右侧表单。各分区同时挂载、按需显示，切换时不丢输入状态。
import AppIcon from '../../components/ui/AppIcon.vue'
import { t } from '../../i18n'
import { usePanelStore, type Section } from '../../stores/panel'
import { useSettingsStore } from '../../stores/settings'
import AboutSection from '../settings/AboutSection.vue'
import FloatSection from '../settings/FloatSection.vue'
import MonitorSection from '../settings/MonitorSection.vue'
import PaySection from '../settings/PaySection.vue'
import PaydaySection from '../settings/PaydaySection.vue'
import PetSection from '../settings/PetSection.vue'
import PrivacySection from '../settings/PrivacySection.vue'
import ReminderSection from '../settings/ReminderSection.vue'
import ScheduleSection from '../settings/ScheduleSection.vue'
import SystemSection from '../settings/SystemSection.vue'
import ThemeSection from '../settings/ThemeSection.vue'

const panel = usePanelStore()
const settings = useSettingsStore()

const SECTIONS: { key: Section; icon: string }[] = [
  { key: 'pay', icon: 'coins' },
  { key: 'schedule', icon: 'clock' },
  { key: 'payday', icon: 'wallet' },
  { key: 'float', icon: 'appWindow' },
  { key: 'pet', icon: 'cat' },
  { key: 'theme', icon: 'palette' },
  { key: 'reminder', icon: 'bell' },
  { key: 'privacy', icon: 'lock' },
  { key: 'monitor', icon: 'fish' },
  { key: 'system', icon: 'database' },
  { key: 'about', icon: 'info' },
]
</script>

<template>
  <div class="settings">
    <aside class="settings__nav">
      <button
        v-for="item in SECTIONS"
        :key="item.key"
        type="button"
        class="snav"
        :class="{ 'is-active': panel.settingsSection === item.key }"
        @click="panel.settingsSection = item.key"
      >
        <AppIcon :name="item.icon" :size="16" />
        <span>{{ t(`settings.sections.${item.key}`) }}</span>
      </button>
    </aside>

    <div v-if="settings.ready" class="settings__body">
      <PaySection v-show="panel.settingsSection === 'pay'" />
      <ScheduleSection v-show="panel.settingsSection === 'schedule'" />
      <PaydaySection v-show="panel.settingsSection === 'payday'" />
      <FloatSection v-show="panel.settingsSection === 'float'" />
      <PetSection v-show="panel.settingsSection === 'pet'" />
      <ThemeSection v-show="panel.settingsSection === 'theme'" />
      <ReminderSection v-show="panel.settingsSection === 'reminder'" />
      <PrivacySection v-show="panel.settingsSection === 'privacy'" />
      <MonitorSection v-show="panel.settingsSection === 'monitor'" />
      <SystemSection v-show="panel.settingsSection === 'system'" />
      <AboutSection v-show="panel.settingsSection === 'about'" />
    </div>
    <div v-else class="settings__loading faint">
      <template v-if="settings.loadError">{{ settings.loadError }}</template>
      <template v-else>{{ t('common.loading') }}</template>
    </div>
  </div>
</template>

<style scoped>
.settings {
  display: flex;
  height: 100%;
}

.settings__nav {
  display: flex;
  flex: none;
  flex-direction: column;
  gap: 0.125rem;
  width: 176px;
  padding: 1.25rem 0.625rem;
  border-right: 1px solid var(--line);
}

.snav {
  display: flex;
  white-space: nowrap;
  align-items: center;
  gap: 0.5rem;
  padding: 0.4375rem 0.625rem;
  border: 0;
  border-radius: var(--radius-sm);
  background: transparent;
  color: var(--text-2);
  font-size: 0.8125rem;
  text-align: left;
  transition:
    background var(--dur-fast) var(--ease-out),
    color var(--dur-fast) var(--ease-out);
}

.snav:hover {
  background: var(--bg-2);
  color: var(--text-1);
}

.snav.is-active {
  background: var(--bg-2);
  color: var(--text-1);
  font-weight: 600;
}

.snav.is-active :deep(.icon) {
  color: var(--accent);
}

.settings__body,
.settings__loading {
  flex: 1;
  min-width: 0;
  padding: 1.25rem 1.75rem 2rem;
  overflow: auto;
}

.settings__body > :deep(*) {
  max-width: 46rem;
}

.settings__loading {
  display: grid;
  place-items: center;
}
</style>
