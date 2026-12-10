<script setup lang="ts">
// 关于：版本、隐私承诺、用到的开源项目
import { computed, onMounted, ref } from 'vue'

import { api } from '../../api'
import type { AppInfo } from '../../api/types'
import { t } from '../../i18n'
import { useSettingsStore } from '../../stores/settings'
import AppIcon from '../../components/ui/AppIcon.vue'

const settings = useSettingsStore()

const info = ref<AppInfo | null>(null)

onMounted(async () => {
  info.value = await api.appInfo().catch(() => null)
})

const versionText = computed(() => {
  const current = info.value
  if (!current) return ''
  const tags = [current.portable ? t('about.portable') : '', current.dev ? 'dev' : ''].filter(Boolean)
  return tags.length ? `${current.version} · ${tags.join(' · ')}` : current.version
})

const repo = computed(() => settings.settings?.system.updateRepo ?? '')
const repoUrl = computed(() => (repo.value ? `https://github.com/${repo.value}` : ''))

async function open(url: string): Promise<void> {
  await api.openExternal(url).catch(() => {})
}

// 与 About 文案里的"开源"承诺对应：这里如实列出用到的库
const LIBRARIES = computed(() => [
  { name: 'Tauri 2', license: 'MIT / Apache-2.0', url: 'https://tauri.app' },
  { name: 'Vue 3', license: 'MIT', url: 'https://vuejs.org' },
  { name: 'Pinia', license: 'MIT', url: 'https://pinia.vuejs.org' },
  { name: 'Lucide Icons', license: 'ISC', url: 'https://lucide.dev' },
  { name: 'lunar-typescript', license: 'MIT', url: 'https://6tail.cn/calendar-api.html' },
  { name: 'SQLite (rusqlite)', license: 'MIT', url: 'https://sqlite.org' },
  { name: 'chrono', license: 'MIT / Apache-2.0', url: 'https://chrono.haxoff.in' },
])
</script>

<template>
  <section>
    <h2 class="section-title">{{ t('settings.sections.about') }}</h2>

    <div class="card about">
      <span class="about__mark"><AppIcon name="yen" :size="40" :stroke-width="1.5" /></span>
      <div>
        <h3 class="about__name">牛马搭子 OxHorseHarness</h3>
        <p class="about__slogan">{{ t('app.slogan') }}</p>
        <p class="about__version num">{{ versionText }}</p>
      </div>
    </div>

    <div class="card">
      <h3 class="card__title">{{ t('about.promises') }}</h3>
      <ul class="promises">
        <li>{{ t('about.promise.local') }}</li>
        <li>{{ t('about.promise.network') }}</li>
        <li>{{ t('about.promise.recalc') }}</li>
        <li>{{ t('about.promise.monitor') }}</li>
      </ul>
    </div>

    <div v-if="repoUrl" class="card">
      <h3 class="card__title">{{ t('about.project') }}</h3>
      <p class="card__desc">{{ t('about.projectHint') }}</p>
      <button type="button" class="link selectable" @click="open(repoUrl)">{{ repoUrl }}</button>
    </div>

    <div class="card">
      <h3 class="card__title">{{ t('about.libs') }}</h3>
      <ul class="libs">
        <li v-for="lib in LIBRARIES" :key="lib.name">
          <button type="button" class="link" @click="open(lib.url)">{{ lib.name }}</button>
          <span class="faint">{{ lib.license }}</span>
        </li>
      </ul>
    </div>
  </section>
</template>

<style scoped>
.about {
  display: flex;
  align-items: center;
  gap: 1rem;
}

.about__mark {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 4.5rem;
  height: 4.5rem;
  border-radius: 1.125rem;
  background: color-mix(in srgb, var(--accent) 16%, transparent);
  color: var(--accent);
}

.about__name {
  color: var(--text-1);
  font-size: 1.25rem;
  font-weight: 700;
}

.about__slogan {
  color: var(--text-2);
  font-size: 0.875rem;
}

.about__version {
  margin-top: 0.125rem;
  color: var(--text-3);
  font-size: 0.75rem;
}

.promises {
  display: grid;
  gap: 0.375rem;
  margin: 0;
  padding: 0 0 0 1.125rem;
  color: var(--text-2);
  font-size: 0.8125rem;
}

.libs {
  display: grid;
  gap: 0.25rem;
  margin: 0;
  padding: 0;
  list-style: none;
  font-size: 0.8125rem;
}

.libs li {
  display: flex;
  justify-content: space-between;
  gap: 1rem;
}

.link {
  padding: 0;
  border: 0;
  background: transparent;
  color: var(--accent);
  font-size: 0.8125rem;
  text-align: left;
}

.link:hover {
  color: var(--accent-strong);
  text-decoration: underline;
}
</style>
