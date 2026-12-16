<script setup lang="ts">
import { computed } from 'vue'

import { PET_CHARACTERS, type PetCharacter } from '../../api/types'
import AppField from '../../components/ui/AppField.vue'
import AppIcon from '../../components/ui/AppIcon.vue'
import AppSelect from '../../components/ui/AppSelect.vue'
import AppToggle from '../../components/ui/AppToggle.vue'
import { model } from '../../composables/model'
import { t } from '../../i18n'
import { useSettingsStore } from '../../stores/settings'

const settings = useSettingsStore()
const s = computed(() => settings.settings!)

const petEnabled = model(() => s.value.display.petEnabled, (v) =>
  void settings.patch('display', { petEnabled: v }),
)
const petCharacter = model<PetCharacter>(() => s.value.display.petCharacter, (v) =>
  void settings.patch('display', { petCharacter: v }),
)
const characters = computed(() =>
  PET_CHARACTERS.map((value) => ({ value, label: t(`petWindow.character.${value}`) })),
)
</script>

<template>
  <section>
    <h2 class="section-title">{{ t('settings.sections.pet') }}</h2>
    <p class="section-desc">{{ t('petWindow.desc') }}</p>

    <div class="card">
      <h3 class="card__title">{{ t('petWindow.title') }}</h3>
      <AppField :label="t('petWindow.enable')" :hint="t('petWindow.enableHint')">
        <AppToggle v-model="petEnabled" />
      </AppField>
      <AppField :label="t('petWindow.character')">
        <AppSelect v-model="petCharacter" :label="t('petWindow.character')" :options="characters" />
      </AppField>
      <AppField :label="t('petWindow.drag')" :hint="t('petWindow.dragHint')">
        <span class="note"><AppIcon name="mousePointerClick" :size="14" />{{ t('petWindow.dragNote') }}</span>
      </AppField>
    </div>

    <div class="card">
      <h3 class="card__title">{{ t('petWindow.moodTitle') }}</h3>
      <p class="card__desc">{{ t('petWindow.moodHint') }}</p>
      <ul class="moods">
        <li>
          <span class="moods__key">{{ t('petWindow.mood.work') }}</span>
          <span class="moods__val">{{ t('petWindow.mood.workText') }}</span>
        </li>
        <li>
          <span class="moods__key">{{ t('petWindow.mood.break') }}</span>
          <span class="moods__val">{{ t('petWindow.mood.breakText') }}</span>
        </li>
        <li>
          <span class="moods__key">{{ t('petWindow.mood.rest') }}</span>
          <span class="moods__val">{{ t('petWindow.mood.restText') }}</span>
        </li>
      </ul>
    </div>
  </section>
</template>

<style scoped>
.note {
  display: inline-flex;
  align-items: center;
  gap: 0.375rem;
  color: var(--text-3);
  font-size: 0.8125rem;
}

.moods {
  display: flex;
  flex-direction: column;
  gap: 0.375rem;
  margin: 0;
  padding: 0;
  list-style: none;
  font-size: 0.8125rem;
}

.moods li {
  display: flex;
  gap: 0.75rem;
}

.moods__key {
  width: 7rem;
  flex: none;
  color: var(--text-2);
}

.moods__val {
  color: var(--text-3);
}
</style>
