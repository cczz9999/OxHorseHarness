<script setup lang="ts">
// 系统：开机自启、更新检查、网络校时、加密备份、诊断日志、重置
import { computed, onMounted, onUnmounted, reactive, ref } from 'vue'

import { api } from '../../api'
import type { ReleaseInfo, SyncResult, UpdateProgress } from '../../api/types'
import AppBtn from '../../components/ui/AppBtn.vue'
import AppField from '../../components/ui/AppField.vue'
import AppIcon from '../../components/ui/AppIcon.vue'
import AppModal from '../../components/ui/AppModal.vue'
import AppSegmented from '../../components/ui/AppSegmented.vue'
import AppToggle from '../../components/ui/AppToggle.vue'
import { model } from '../../composables/model'
import { t } from '../../i18n'
import { formatBytes } from '../../lib/format'
import { useFeedbackStore } from '../../stores/feedback'
import { useLiveStore } from '../../stores/live'
import { useSettingsStore } from '../../stores/settings'

const settings = useSettingsStore()
const live = useLiveStore()
const feedback = useFeedbackStore()
const s = computed(() => settings.settings!)

// ─────────────── 界面语言 ───────────────
const LANGUAGES = computed(() => [
  { value: 'zh-CN', label: t('system.language.zh-CN') },
  { value: 'en-US', label: t('system.language.en-US') },
  { value: 'system', label: t('system.language.system') },
])
const language = model(() => s.value.system.language, (v) =>
  void settings.patch('system', { language: v }),
)

const autostart = model(() => s.value.system.autostart, (v) =>
  void settings.patch('system', { autostart: v }),
)
const checkUpdate = model(() => s.value.system.checkUpdate, (v) =>
  void settings.patch('system', { checkUpdate: v }),
)
const updateRepo = model(() => s.value.system.updateRepo, (v) =>
  void settings.patch('system', { updateRepo: v }),
)
const timeSync = model(() => s.value.system.timeSync, (v) =>
  void settings.patch('system', { timeSync: v }),
)

// ─────────────── 更新 ───────────────
const checking = ref(false)
const installing = ref(false)
const release = ref<ReleaseInfo | null>(null)
const updateError = ref('')
const progress = ref<UpdateProgress | null>(null)
let stopProgress: (() => void) | null = null

onMounted(async () => {
  stopProgress = await api.onUpdateProgress((next) => {
    progress.value = next
  })
})

onUnmounted(() => stopProgress?.())

const progressText = computed(() => {
  const current = progress.value
  if (!current) return ''
  switch (current.stage) {
    case 'checking':
      return t('system.updateChecking')
    case 'downloading':
      return t('system.updateDownloading', { percent: Math.round(current.percent) })
    case 'verifying':
      return t('system.updateVerifying')
    case 'installing':
      return t('system.updateInstalling')
    default:
      return ''
  }
})

async function checkNow(): Promise<void> {
  checking.value = true
  release.value = null
  updateError.value = ''
  try {
    release.value = await api.checkUpdateNow()
  } catch (error) {
    updateError.value = String(error)
  } finally {
    checking.value = false
  }
}

async function installNow(): Promise<void> {
  installing.value = true
  updateError.value = ''
  progress.value = null
  try {
    installing.value = await api.installUpdateNow()
    if (!installing.value) await checkNow()
  } catch (error) {
    installing.value = false
    updateError.value = String(error)
  }
}

async function openRelease(url: string): Promise<void> {
  await api.openExternal(url).catch((error) => feedback.push(String(error), 'error'))
}

// ─────────────── 校时 ───────────────
const syncing = ref(false)
const syncResult = ref<SyncResult | null>(null)
const syncError = ref('')

async function syncNow(): Promise<void> {
  syncing.value = true
  syncResult.value = null
  syncError.value = ''
  try {
    syncResult.value = await api.syncTimeNow()
  } catch (error) {
    syncError.value = String(error)
  } finally {
    syncing.value = false
  }
}

const syncText = computed(() => {
  const result = syncResult.value
  if (!result) return ''
  const seconds = (Math.abs(result.offsetMs) / 1000).toFixed(1)
  const sign = result.offsetMs >= 0 ? '+' : '-'
  return result.applied
    ? t('system.syncApplied', { diff: `${sign}${seconds}` })
    : t('system.syncOk', { diff: `${sign}${seconds}` })
})

// ─────────────── 备份 ───────────────
const backup = reactive({
  open: false,
  mode: 'export' as 'export' | 'import',
  path: '',
  password: '',
  confirm: '',
  error: '',
  busy: false,
})

function stamp(): string {
  const date = live.snap?.date ?? new Date().toISOString().slice(0, 10)
  return date.replace(/-/g, '')
}

async function startExport(): Promise<void> {
  const path = await api.pickSavePath([{ name: 'OxHorseHarness', extensions: ['oxhorse'] }], `oxhorse-backup-${stamp()}.oxhorse`)
  if (!path) return
  Object.assign(backup, { mode: 'export', path, password: '', confirm: '', error: '' })
  backup.open = true
}

async function startImport(): Promise<void> {
  const path = await api.pickOpenPath([{ name: 'OxHorseHarness', extensions: ['oxhorse'] }])
  if (!path) return
  Object.assign(backup, { mode: 'import', path, password: '', confirm: '', error: '' })
  backup.open = true
}

async function runBackup(): Promise<void> {
  if (backup.password.length < 4) {
    backup.error = t('system.backupShortPassword')
    return
  }
  if (backup.mode === 'export' && backup.password !== backup.confirm) {
    backup.error = t('system.backupMismatch')
    return
  }
  backup.busy = true
  backup.error = ''
  try {
    if (backup.mode === 'export') {
      const size = await api.exportBackup(backup.path, backup.password)
      feedback.push(t('system.backupExported', { size: formatBytes(size) }), 'success')
    } else {
      const summary = await api.importBackup(backup.path, backup.password)
      feedback.push(t('system.backupImported', { days: summary.days }), 'success')
    }
    backup.open = false
  } catch (error) {
    backup.error = String(error)
  } finally {
    backup.busy = false
  }
}

// ─────────────── 日志 ───────────────
const logs = reactive({ open: false, text: '' })

async function openLogs(): Promise<void> {
  logs.text = await api.readLogTail().catch(() => '')
  logs.open = true
}

async function openLogDir(): Promise<void> {
  await api.openLogDir().catch((error) => feedback.push(String(error), 'error'))
}

// ─────────────── 重置 ───────────────
const confirmReset = ref(false)

async function resetAll(): Promise<void> {
  try {
    settings.settings = await api.resetSettings()
    feedback.push(t('system.resetDone'), 'success')
  } catch (error) {
    feedback.push(String(error), 'error')
  }
  confirmReset.value = false
}
</script>

<template>
  <section>
    <h2 class="section-title">{{ t('settings.sections.system') }}</h2>
    <p class="section-desc">{{ t('system.desc') }}</p>

    <div class="card">
      <h3 class="card__title">{{ t('system.languageTitle') }}</h3>
      <p class="card__desc">{{ t('system.languageHint') }}</p>
      <AppSegmented v-model="language" :options="LANGUAGES" />
    </div>

    <div class="card">
      <AppField :label="t('system.autostart')" :hint="t('system.autostartHint')">
        <AppToggle v-model="autostart" />
      </AppField>
    </div>

    <div class="card">
      <h3 class="card__title">{{ t('system.updateTitle') }}</h3>
      <p class="card__desc">{{ t('system.updateHint') }}</p>
      <AppField :label="t('system.checkUpdate')">
        <AppToggle v-model="checkUpdate" />
      </AppField>
      <AppField :label="t('system.updateRepo')" :hint="t('system.updateRepoHint')">
        <input v-model="updateRepo" class="input repo" :placeholder="t('system.updateRepoPlaceholder')" />
        <AppBtn size="sm" :disabled="checking || !s.system.updateRepo" @click="checkNow">
          <AppIcon name="refresh" :size="14" />
          {{ t('system.checkNow') }}
        </AppBtn>
      </AppField>
      <div v-if="updateError" class="result result--error selectable">{{ updateError }}</div>
      <div v-else-if="release" class="result">
        <template v-if="release.newer">
          <div class="result__line">
            <AppIcon name="download" :size="16" />
            <span>{{ t('system.updateAvailable', { tag: release.tag }) }}</span>
          </div>
          <ul class="assets">
            <li v-for="asset in release.assets" :key="asset.name">
              <button type="button" class="assets__link" @click="openRelease(asset.url)">{{ asset.name }}</button>
              <span class="faint num">{{ formatBytes(asset.size) }}</span>
              <span v-if="asset.digest" class="faint num selectable assets__digest">{{ asset.digest }}</span>
            </li>
          </ul>
          <button type="button" class="assets__link" @click="openRelease(release.url)">
            {{ t('system.releaseNotes') }}
          </button>
          <div class="actions">
            <AppBtn variant="primary" :disabled="installing" @click="installNow">
              <AppIcon name="download" :size="14" />
              {{ installing ? t('system.updating') : t('system.installNow') }}
            </AppBtn>
          </div>
          <p v-if="installing && progressText" class="progress">{{ progressText }}</p>
        </template>
        <template v-else>{{ t('system.upToDate', { tag: release.tag }) }}</template>
      </div>
    </div>

    <div class="card">
      <h3 class="card__title">{{ t('system.syncTitle') }}</h3>
      <AppField :label="t('system.timeSync')" :hint="t('system.timeSyncHint')">
        <AppToggle v-model="timeSync" />
      </AppField>
      <AppField :label="t('system.syncNow')">
        <AppBtn size="sm" :disabled="syncing" @click="syncNow">
          <AppIcon name="clock" :size="14" />
          {{ t('system.syncButton') }}
        </AppBtn>
      </AppField>
      <div v-if="syncError" class="result result--error selectable">{{ syncError }}</div>
      <div v-else-if="syncText" class="result">{{ syncText }}</div>
    </div>

    <div class="card">
      <h3 class="card__title">{{ t('system.backupTitle') }}</h3>
      <p class="card__desc">{{ t('system.backupHint') }}</p>
      <div class="actions">
        <AppBtn size="sm" @click="startExport"><AppIcon name="fileDown" :size="14" />{{ t('system.backupExport') }}</AppBtn>
        <AppBtn size="sm" @click="startImport"><AppIcon name="fileUp" :size="14" />{{ t('system.backupImport') }}</AppBtn>
      </div>
    </div>

    <div class="card">
      <h3 class="card__title">{{ t('system.logsTitle') }}</h3>
      <p class="card__desc">{{ t('system.logsHint') }}</p>
      <div class="actions">
        <AppBtn size="sm" @click="openLogs"><AppIcon name="fileDown" :size="14" />{{ t('system.logsView') }}</AppBtn>
        <AppBtn size="sm" @click="openLogDir"><AppIcon name="external" :size="14" />{{ t('system.logsOpen') }}</AppBtn>
      </div>
    </div>

    <div class="card card--danger">
      <AppField :label="t('system.reset')" :hint="t('system.resetHint')">
        <AppBtn v-if="!confirmReset" size="sm" variant="danger" @click="confirmReset = true">
          {{ t('system.resetButton') }}
        </AppBtn>
        <template v-else>
          <AppBtn size="sm" variant="danger" @click="resetAll">{{ t('common.confirm') }}</AppBtn>
          <AppBtn size="sm" variant="ghost" @click="confirmReset = false">{{ t('common.cancel') }}</AppBtn>
        </template>
      </AppField>
    </div>

    <AppModal :open="backup.open" :title="backup.mode === 'export' ? t('system.backupExport') : t('system.backupImport')" width="26rem" @close="backup.open = false">
      <form class="backup" @submit.prevent="runBackup">
        <p class="backup__path selectable faint">{{ backup.path }}</p>
        <label class="backup__field">
          <span>{{ t('system.backupPassword') }}</span>
          <input v-model="backup.password" class="input" type="password" autocomplete="new-password" />
        </label>
        <label v-if="backup.mode === 'export'" class="backup__field">
          <span>{{ t('system.backupPassword2') }}</span>
          <input v-model="backup.confirm" class="input" type="password" autocomplete="new-password" />
        </label>
        <p class="backup__note">{{ t('system.backupNote') }}</p>
        <p v-if="backup.error" class="result result--error">{{ backup.error }}</p>
      </form>
      <template #foot>
        <AppBtn variant="ghost" @click="backup.open = false">{{ t('common.cancel') }}</AppBtn>
        <AppBtn variant="primary" :disabled="backup.busy" @click="runBackup">
          {{ backup.mode === 'export' ? t('system.backupExport') : t('system.backupImport') }}
        </AppBtn>
      </template>
    </AppModal>

    <AppModal :open="logs.open" :title="t('system.logsTitle')" width="44rem" @close="logs.open = false">
      <pre class="logs selectable">{{ logs.text || t('system.logsEmpty') }}</pre>
      <template #foot>
        <AppBtn @click="logs.open = false">{{ t('common.close') }}</AppBtn>
      </template>
    </AppModal>
  </section>
</template>

<style scoped>
.repo {
  width: 12rem;
}

.result {
  padding: 0.625rem 0.75rem;
  border-radius: var(--radius-sm);
  background: var(--bg-0);
  color: var(--text-2);
  font-size: 0.8125rem;
}

.result--error {
  color: var(--danger);
}

.result__line {
  display: flex;
  align-items: center;
  gap: 0.4375rem;
  margin-bottom: 0.375rem;
  color: var(--text-1);
}

.result__line :deep(.icon) {
  color: var(--accent);
}

.assets {
  display: grid;
  gap: 0.25rem;
  margin: 0;
  padding: 0;
  list-style: none;
  font-size: 0.8125rem;
}

.assets li {
  display: flex;
  flex-wrap: wrap;
  gap: 0.625rem;
}

.assets__link {
  padding: 0;
  border: 0;
  background: transparent;
  color: var(--accent);
  font-size: 0.8125rem;
  text-align: left;
}

.assets__link:hover {
  color: var(--accent-strong);
  text-decoration: underline;
}

.assets__digest {
  font-size: 0.6875rem;
  word-break: break-all;
}

.actions {
  display: flex;
  flex-wrap: wrap;
  gap: 0.5rem;
  padding: 0.5rem 0;
}

.progress {
  margin: 0;
  color: var(--text-2);
  font-size: 0.8125rem;
}

.card--danger {
  border-color: color-mix(in srgb, var(--danger) 35%, transparent);
}

.backup {
  display: grid;
  gap: 0.75rem;
}

.backup__path {
  font-size: 0.75rem;
  word-break: break-all;
}

.backup__field {
  display: grid;
  gap: 0.25rem;
  color: var(--text-2);
  font-size: 0.8125rem;
}

.backup__note {
  color: var(--text-3);
  font-size: 0.75rem;
}

.logs {
  max-height: 22rem;
  margin: 0;
  padding: 0.75rem;
  overflow: auto;
  border-radius: var(--radius-sm);
  background: var(--bg-0);
  color: var(--text-2);
  font-family: var(--font-num);
  font-size: 0.75rem;
  line-height: 1.6;
  white-space: pre-wrap;
}
</style>
