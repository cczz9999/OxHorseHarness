<script setup lang="ts">
// 提醒中心：每一条都可以单独开关，另有一段免打扰时段
import { computed } from 'vue'

import type { HealthReminder, Reminder } from '../../api/types'
import AppField from '../../components/ui/AppField.vue'
import AppNumber from '../../components/ui/AppNumber.vue'
import AppTimeInput from '../../components/ui/AppTimeInput.vue'
import AppToggle from '../../components/ui/AppToggle.vue'
import { t } from '../../i18n'
import { useSettingsStore } from '../../stores/settings'

const settings = useSettingsStore()
const s = computed(() => settings.settings!)

/** 改 reminder 下的某个字段 */
function setReminder<K extends keyof Reminder>(key: K, value: Reminder[K]): void {
  void settings.save((draft) => {
    draft.reminder[key] = value
  })
}

function setCelebrate(key: 'offWork' | 'payday' | 'milestone', value: boolean): void {
  void settings.save((draft) => {
    draft.reminder.celebrate[key] = value
  })
}

// ─────────────── 健康提醒 ───────────────
type HealthKey = 'sit' | 'eye' | 'water'

const HEALTH: { key: HealthKey }[] = [{ key: 'sit' }, { key: 'eye' }, { key: 'water' }]

function setHealth<K extends keyof HealthReminder>(key: HealthKey, field: K, value: HealthReminder[K]): void {
  void settings.save((draft) => {
    draft.reminder.health[key][field] = value
  })
}
</script>

<template>
  <section>
    <h2 class="section-title">{{ t('settings.sections.reminder') }}</h2>
    <p class="section-desc">{{ t('reminder.desc') }}</p>

    <div class="card">
      <h3 class="card__title">{{ t('reminder.notifyTitle') }}</h3>
      <AppField :label="t('reminder.workStart')" :hint="t('reminder.workStartHint')">
        <AppToggle
          :model-value="s.reminder.workStart"
          @update:model-value="setReminder('workStart', $event)"
        />
      </AppField>
      <AppField :label="t('reminder.beforeOff')">
        <AppNumber
          :model-value="s.reminder.beforeOffMinutes"
          :min="1"
          :max="180"
          :step="1"
          width="5.5rem"
          :disabled="!s.reminder.beforeOff"
          :suffix="t('common.minutesShort')"
          @update:model-value="setReminder('beforeOffMinutes', Math.round($event))"
        />
        <AppToggle
          :model-value="s.reminder.beforeOff"
          @update:model-value="setReminder('beforeOff', $event)"
        />
      </AppField>
      <AppField :label="t('reminder.offWork')" :hint="t('reminder.offWorkHint')">
        <AppToggle :model-value="s.reminder.offWork" @update:model-value="setReminder('offWork', $event)" />
      </AppField>
      <AppField :label="t('reminder.restDay')" :hint="t('reminder.restDayHint')">
        <AppToggle :model-value="s.reminder.restDay" @update:model-value="setReminder('restDay', $event)" />
      </AppField>
    </div>

    <div class="card">
      <h3 class="card__title">{{ t('reminder.healthTitle') }}</h3>
      <p class="card__desc">{{ t('reminder.healthHint') }}</p>
      <AppField
        v-for="item in HEALTH"
        :key="item.key"
        :label="t(`reminder.health.${item.key}`)"
        :hint="t(`reminder.health.${item.key}Hint`)"
      >
        <AppNumber
          :model-value="s.reminder.health[item.key].minutes"
          :min="1"
          :max="180"
          :step="5"
          width="5.5rem"
          :disabled="!s.reminder.health[item.key].enabled"
          :suffix="t('common.minutesShort')"
          @update:model-value="setHealth(item.key, 'minutes', Math.round($event))"
        />
        <AppToggle
          :model-value="s.reminder.health[item.key].enabled"
          @update:model-value="setHealth(item.key, 'enabled', $event)"
        />
      </AppField>
    </div>

    <div class="card">
      <h3 class="card__title">{{ t('reminder.moneyTitle') }}</h3>
      <AppField :label="t('reminder.milestone')" :hint="t('reminder.milestoneHint')">
        <AppNumber
          :model-value="s.reminder.milestoneStep"
          :min="1"
          :max="1000000"
          :step="10"
          :disabled="!s.reminder.milestone"
          :suffix="s.salary.currency"
          @update:model-value="setReminder('milestoneStep', $event)"
        />
        <AppToggle :model-value="s.reminder.milestone" @update:model-value="setReminder('milestone', $event)" />
      </AppField>
      <AppField :label="t('reminder.overtimeWarn')" :hint="t('reminder.overtimeWarnHint')">
        <AppToggle :model-value="s.reminder.overtimeWarn" @update:model-value="setReminder('overtimeWarn', $event)" />
      </AppField>
    </div>

    <div class="card">
      <h3 class="card__title">{{ t('reminder.celebrateTitle') }}</h3>
      <p class="card__desc">{{ t('reminder.celebrateHint') }}</p>
      <AppField :label="t('reminder.celebrateOff')">
        <AppToggle :model-value="s.reminder.celebrate.offWork" @update:model-value="setCelebrate('offWork', $event)" />
      </AppField>
      <AppField :label="t('reminder.celebratePayday')">
        <AppToggle :model-value="s.reminder.celebrate.payday" @update:model-value="setCelebrate('payday', $event)" />
      </AppField>
      <AppField :label="t('reminder.celebrateMilestone')">
        <AppToggle :model-value="s.reminder.celebrate.milestone" @update:model-value="setCelebrate('milestone', $event)" />
      </AppField>
    </div>

    <div class="card">
      <h3 class="card__title">{{ t('reminder.dndTitle') }}</h3>
      <AppField :label="t('reminder.dnd')" :hint="t('reminder.dndHint')">
        <AppToggle :model-value="s.reminder.dnd.enabled" @update:model-value="setReminder('dnd', { ...s.reminder.dnd, enabled: $event })" />
      </AppField>
      <AppField v-if="s.reminder.dnd.enabled" :label="t('reminder.dndTime')">
        <AppTimeInput
          :model-value="s.reminder.dnd.start"
          @update:model-value="setReminder('dnd', { ...s.reminder.dnd, start: $event })"
        />
        <span class="faint">–</span>
        <AppTimeInput
          :model-value="s.reminder.dnd.end"
          @update:model-value="setReminder('dnd', { ...s.reminder.dnd, end: $event })"
        />
      </AppField>
    </div>
  </section>
</template>
