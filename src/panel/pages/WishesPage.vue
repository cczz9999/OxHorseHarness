<script setup lang="ts">
// 心愿单 / 等价换算 / 抽签 / 今日战绩分享卡
import { computed, reactive, ref } from 'vue'

import { api } from '../../api'
import type { Equivalent, Wish, WishBasis } from '../../api/types'
import AppBtn from '../../components/ui/AppBtn.vue'
import AppField from '../../components/ui/AppField.vue'
import AppIcon from '../../components/ui/AppIcon.vue'
import AppModal from '../../components/ui/AppModal.vue'
import AppNumber from '../../components/ui/AppNumber.vue'
import AppProgress from '../../components/ui/AppProgress.vue'
import AppSegmented from '../../components/ui/AppSegmented.vue'
import { t } from '../../i18n'
import { formatDateShort, formatMoney, uid, weekdayName } from '../../lib/format'
import { drawShareCard } from '../../lib/shareCard'
import { useFeedbackStore } from '../../stores/feedback'
import { useLiveStore } from '../../stores/live'
import { useSettingsStore } from '../../stores/settings'
import fortunes from '../../data/fortunes.json'

interface Fortune {
  level: string
  title: string
  text: string
}

const settings = useSettingsStore()
const live = useLiveStore()
const feedback = useFeedbackStore()

const snap = computed(() => live.snap)
const s = computed(() => settings.settings!)
const salary = computed(() => s.value.salary)

const money = (value: number) =>
  formatMoney(value, salary.value.currency, salary.value.decimals)

// ─────────────── 心愿单 ───────────────
const BASIS = computed(() => [
  { value: 'today' as const, label: t('wishes.basis.today') },
  { value: 'month' as const, label: t('wishes.basis.month') },
])

const emptyDraft = (): Wish => ({ id: '', name: '', price: 100, basis: 'today' })
const draft = reactive<Wish>(emptyDraft())
const editing = ref(false)

const progressById = computed(
  () => new Map((snap.value?.wishes ?? []).map((item) => [item.id, item])),
)

const sortedWishes = computed(() =>
  [...s.value.wish.items].sort((a, b) => {
    const pa = progressById.value.get(a.id)?.progress ?? 0
    const pb = progressById.value.get(b.id)?.progress ?? 0
    if (pa >= 1 !== pb >= 1) return pa >= 1 ? 1 : -1
    return b.price - a.price
  }),
)

function submit(): void {
  const name = draft.name.trim()
  if (!name || !(draft.price > 0)) {
    feedback.push(t('wishes.formError'), 'error')
    return
  }
  const item: Wish = { id: draft.id || uid(), name, price: draft.price, basis: draft.basis }
  void settings.save((target) => {
    const index = target.wish.items.findIndex((w) => w.id === item.id)
    if (index >= 0) target.wish.items[index] = item
    else target.wish.items.push(item)
  })
  cancel()
}

function edit(wish: Wish): void {
  Object.assign(draft, wish)
  editing.value = true
}

function cancel(): void {
  Object.assign(draft, emptyDraft())
  editing.value = false
}

function remove(id: string): void {
  void settings.save((target) => {
    target.wish.items = target.wish.items.filter((w) => w.id !== id)
  })
}

function setBasis(id: string, basis: WishBasis): void {
  void settings.save((target) => {
    const wish = target.wish.items.find((w) => w.id === id)
    if (wish) wish.basis = basis
  })
}

function etaText(id: string, progress: number): string {
  if (progress >= 1) return t('wishes.done')
  const eta = progressById.value.get(id)?.eta
  return eta ? t('wishes.eta', { date: formatDateShort(eta) }) : ''
}

// ─────────────── 等价换算 ───────────────
function addEquivalent(): void {
  void settings.save((target) => {
    target.wish.equivalents.push({ name: t('wishes.itemDefault'), unit: t('wishes.unitDefault'), price: 10 })
  })
}

function removeEquivalent(index: number): void {
  void settings.save((target) => {
    target.wish.equivalents.splice(index, 1)
  })
}

function setEquivalent(index: number, patch: Partial<Equivalent>): void {
  void settings.save((target) => {
    const item = target.wish.equivalents[index]
    if (item) Object.assign(item, patch)
  })
}

/** 今天赚的钱最够换的那一件：优先挑已经换得到的、数量最多的 */
const bestEquivalent = computed(() => {
  const current = snap.value
  if (!current || current.earned <= 0) return null
  const affordable = current.equivalents.filter((item) => item.count >= 1)
  const list = affordable.length ? affordable : current.equivalents
  const best = [...list].sort((a, b) => b.count - a.count)[0]
  if (!best) return null
  return {
    count: best.count >= 10 ? Math.round(best.count) : Math.round(best.count * 10) / 10,
    unit: best.unit,
    name: best.name,
  }
})

const equivalentText = computed(() => {
  const best = bestEquivalent.value
  return best ? t('float.equivalent', best) : ''
})

// ─────────────── 抽签 ───────────────
const fortune = ref<Fortune | null>(null)
const drawing = ref(false)
const rollingTitle = ref('')
let roller = 0

function drawFortune(): void {
  if (drawing.value) return
  drawing.value = true
  fortune.value = null
  roller = window.setInterval(() => {
    rollingTitle.value = fortunes[Math.floor(Math.random() * fortunes.length)].title
  }, 70)
  window.setTimeout(() => {
    window.clearInterval(roller)
    fortune.value = fortunes[Math.floor(Math.random() * fortunes.length)]
    drawing.value = false
  }, 900)
}

// ─────────────── 分享卡 ───────────────
const cardOpen = ref(false)
const cardUrl = ref('')
const cardBusy = ref(false)
let cardBlob: Blob | null = null

async function makeCard(): Promise<void> {
  const current = snap.value
  if (!current) return
  cardBusy.value = true
  try {
    const blob = await drawShareCard({
      date: current.date,
      weekday: weekdayName(current.date),
      amount: formatMoney(current.earned, '', salary.value.decimals),
      currency: salary.value.currency,
      stateText: t(`state.${current.state}`),
      targetText: t('wishes.cardTarget', { target: money(current.dayTarget) }),
      worked: `${(current.workSeconds / 3600).toFixed(1)}h`,
      planned: `${(current.plannedSeconds / 3600).toFixed(1)}h`,
      overtimeText: `${(current.overtimeSeconds / 3600).toFixed(1)}h`,
      progress: current.progress,
      monthText: money(current.monthEarned),
      // 格子上方已经写了"相当于"，这里只写数量和物品
      equivalentText: bestEquivalent.value ? t('wishes.cardEquivalent', bestEquivalent.value) : '',
      quote: current.quote,
    })
    if (!blob) throw new Error(t('wishes.cardFailed'))
    cardBlob = blob
    if (cardUrl.value) URL.revokeObjectURL(cardUrl.value)
    cardUrl.value = URL.createObjectURL(blob)
    cardOpen.value = true
  } catch (error) {
    feedback.push(String(error), 'error')
  } finally {
    cardBusy.value = false
  }
}

async function saveCard(): Promise<void> {
  if (!cardBlob || !snap.value) return
  const path = await api.pickSavePath([{ name: 'PNG', extensions: ['png'] }], `oxhorse-${snap.value.date}.png`)
  if (!path) return
  const bytes = Array.from(new Uint8Array(await cardBlob.arrayBuffer()))
  await api
    .writeBinaryFile(path, bytes)
    .then(() => feedback.push(t('wishes.cardSaved'), 'success'))
    .catch((error) => feedback.push(String(error), 'error'))
}
</script>

<template>
  <div class="wishes">
    <h2 class="section-title">{{ t('nav.wishes') }}</h2>
    <p class="section-desc">{{ t('wishes.desc') }}</p>

    <div class="card">
      <h3 class="card__title">{{ t('wishes.listTitle') }}</h3>

      <ul v-if="sortedWishes.length" class="wishlist">
        <li v-for="wish in sortedWishes" :key="wish.id" class="wish" :class="{ 'wish--done': (progressById.get(wish.id)?.progress ?? 0) >= 1 }">
          <div class="wish__row">
            <span class="wish__name">
              <AppIcon name="heart" :size="15" />
              {{ wish.name }}
            </span>
            <span class="wish__price num">{{ money(wish.price) }}</span>
          </div>
          <AppProgress :value="progressById.get(wish.id)?.progress ?? 0" class="wish__bar" />
          <div class="wish__meta">
            <span class="num">{{ Math.floor((progressById.get(wish.id)?.progress ?? 0) * 100) }}%</span>
            <span class="faint">{{ etaText(wish.id, progressById.get(wish.id)?.progress ?? 0) }}</span>
            <span class="wish__actions">
              <button type="button" class="icon-btn" :title="t('common.edit')" @click="edit(wish)">
                <AppIcon name="pencil" :size="14" />
              </button>
              <button type="button" class="icon-btn" :title="t('common.delete')" @click="remove(wish.id)">
                <AppIcon name="trash" :size="14" />
              </button>
            </span>
          </div>
          <div class="wish__basis">
            <span class="faint">{{ t('wishes.basisLabel') }}</span>
            <AppSegmented
              :options="BASIS"
              :model-value="wish.basis"
              @update:model-value="setBasis(wish.id, $event)"
            />
          </div>
        </li>
      </ul>
      <p v-else class="faint wishlist__empty">{{ t('wishes.empty') }}</p>

      <form class="wishform" @submit.prevent="submit">
        <input v-model="draft.name" class="input wishform__name" :placeholder="t('wishes.namePlaceholder')" maxlength="40" />
        <AppNumber v-model="draft.price" :min="1" :max="100000000" :step="10" :suffix="salary.currency" />
        <AppSegmented v-model="draft.basis" :options="BASIS" />
        <AppBtn variant="primary" type="submit">{{ editing ? t('common.save') : t('common.add') }}</AppBtn>
        <AppBtn v-if="editing" variant="ghost" @click="cancel">{{ t('common.cancel') }}</AppBtn>
      </form>
    </div>

    <div class="card">
      <h3 class="card__title">{{ t('wishes.equivalentsTitle') }}</h3>
      <p class="card__desc">{{ t('wishes.equivalentsHint') }}</p>
      <p v-if="equivalentText" class="wishes__now">
        <AppIcon name="sparkles" :size="16" />
        {{ equivalentText }}
      </p>
      <div v-for="(item, index) in s.wish.equivalents" :key="index" class="eq">
        <input
          class="input eq__unit"
          :value="item.unit"
          maxlength="4"
          :aria-label="t('wishes.unitLabel')"
          @change="setEquivalent(index, { unit: ($event.target as HTMLInputElement).value })"
        />
        <input
          class="input eq__name"
          :value="item.name"
          maxlength="12"
          :aria-label="t('wishes.nameLabel')"
          @change="setEquivalent(index, { name: ($event.target as HTMLInputElement).value })"
        />
        <AppNumber
          :model-value="item.price"
          :min="0.01"
          :max="1000000"
          :step="1"
          :suffix="salary.currency"
          @update:model-value="setEquivalent(index, { price: $event })"
        />
        <button type="button" class="icon-btn" :title="t('common.delete')" @click="removeEquivalent(index)">
          <AppIcon name="trash" :size="14" />
        </button>
      </div>
      <AppBtn size="sm" variant="ghost" @click="addEquivalent">
        <AppIcon name="plus" :size="14" />
        {{ t('common.add') }}
      </AppBtn>
    </div>

    <div class="card card--fortune">
      <div>
        <h3 class="card__title">{{ t('wishes.fortuneTitle') }}</h3>
        <p class="card__desc">{{ t('wishes.fortuneHint') }}</p>
      </div>
      <div class="fortune" :class="{ 'fortune--rolling': drawing, 'fortune--done': !!fortune }">
        <template v-if="fortune">
          <span class="fortune__level">{{ fortune.level }}</span>
          <span class="fortune__title">{{ fortune.title }}</span>
          <span class="fortune__text">{{ fortune.text }}</span>
        </template>
        <template v-else-if="drawing">
          <span class="fortune__level">{{ t('wishes.fortuneRolling') }}</span>
          <span class="fortune__title num">{{ rollingTitle }}</span>
        </template>
        <span v-else class="faint">{{ t('wishes.fortuneIdle') }}</span>
      </div>
      <AppBtn variant="primary" :disabled="drawing" @click="drawFortune">
        <AppIcon name="wand" :size="16" />
        {{ t('wishes.draw') }}
      </AppBtn>
    </div>

    <div class="card">
      <h3 class="card__title">{{ t('wishes.cardTitle') }}</h3>
      <p class="card__desc">{{ t('wishes.cardHint') }}</p>
      <AppField :label="t('wishes.cardLabel')">
        <AppBtn :disabled="cardBusy" @click="makeCard">
          <AppIcon name="image" :size="15" />
          {{ t('wishes.cardMake') }}
        </AppBtn>
      </AppField>
    </div>

    <AppModal :open="cardOpen" :title="t('wishes.cardTitle')" width="27rem" @close="cardOpen = false">
      <img v-if="cardUrl" class="share selectable" :src="cardUrl" alt="" />
      <template #foot>
        <AppBtn variant="ghost" @click="cardOpen = false">{{ t('common.close') }}</AppBtn>
        <AppBtn variant="primary" @click="saveCard">
          <AppIcon name="download" :size="15" />
          {{ t('wishes.cardSave') }}
        </AppBtn>
      </template>
    </AppModal>
  </div>
</template>

<style scoped>
.wishes {
  display: grid;
  gap: 0.875rem;
  max-width: 48rem;
  padding: 1.25rem 1.75rem 2rem;
}

.wishlist {
  display: grid;
  gap: 0.5rem;
  margin: 0 0 0.875rem;
  padding: 0;
  list-style: none;
}

.wishlist__empty {
  margin-bottom: 0.875rem;
  font-size: 0.8125rem;
}

.wish {
  display: grid;
  gap: 0.4375rem;
  padding: 0.75rem 0.875rem;
  border: 1px solid var(--line);
  border-radius: var(--radius-sm);
  background: var(--bg-0);
}

.wish--done {
  opacity: 0.6;
}

.wish__row,
.wish__meta {
  display: flex;
  align-items: center;
  gap: 0.625rem;
  font-size: 0.875rem;
}

.wish__row {
  /* 名字折成多行时，价格留在第一行 */
  align-items: flex-start;
}

.wish__name {
  display: inline-flex;
  align-items: center;
  gap: 0.375rem;
  min-width: 0;
  color: var(--text-1);
  font-weight: 600;
  overflow-wrap: anywhere;
}

.wish__name :deep(.icon) {
  color: var(--danger);
}

.wish__price {
  flex: none;
  margin-left: auto;
  color: var(--text-2);
}

.wish__bar {
  --state: var(--danger);
}

.wish__meta {
  color: var(--text-2);
  font-size: 0.75rem;
}

.wish__actions {
  display: inline-flex;
  margin-left: auto;
}

.wish__basis {
  display: flex;
  align-items: center;
  gap: 0.625rem;
  font-size: 0.75rem;
}

.wish__basis :deep(.segmented) {
  padding: 0.0625rem;
}

.wish__basis :deep(.segmented__item) {
  padding: 0.125rem 0.5rem;
  font-size: 0.6875rem;
}

.wishform {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 0.5rem;
  padding-top: 0.75rem;
  border-top: 1px solid var(--line);
}

.wishform__name {
  flex: 1;
  min-width: 9rem;
}

.wishes__now {
  display: flex;
  align-items: center;
  gap: 0.4375rem;
  margin-bottom: 0.75rem;
  color: var(--accent);
  font-size: 0.9375rem;
  font-weight: 600;
}

.eq {
  /* 四样东西挤不下一行时，价格和删除按钮自动换到下一行；名称至少给 9rem */
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 0.375rem 0.5rem;
  padding: 0.25rem 0;
}

/* 量词最多 4 个字，宽度要留够输入框的内边距 */
.eq__unit {
  flex: none;
  width: 4.75rem;
}

.eq__name {
  flex: 1 1 9rem;
}

.eq + .eq {
  border-top: 1px solid var(--line);
}

.eq .number {
  flex: none;
  margin-left: auto;
}

.card--fortune {
  display: grid;
  grid-template-columns: 1fr auto;
  align-items: center;
  gap: 0.75rem 1.25rem;
}

.card--fortune .card__title {
  margin-bottom: 0.125rem;
}

.card--fortune .card__desc {
  margin-bottom: 0;
}

.fortune {
  grid-column: 1 / -1;
  display: grid;
  gap: 0.25rem;
  min-height: 5.5rem;
  padding: 0.875rem 1rem;
  border: 1px dashed var(--line-strong);
  border-radius: var(--radius-sm);
  font-size: 0.875rem;
}

.fortune--done {
  border-style: solid;
  border-color: color-mix(in srgb, var(--accent) 45%, transparent);
  background: var(--accent-soft);
}

.fortune__level {
  color: var(--accent);
  font-size: 0.75rem;
  font-weight: 700;
  letter-spacing: 0.08em;
}

.fortune__title {
  color: var(--text-1);
  font-size: 1rem;
  font-weight: 600;
}

.fortune--rolling .fortune__title {
  color: var(--text-2);
}

.fortune__text {
  color: var(--text-2);
}

.share {
  display: block;
  width: 100%;
  border-radius: var(--radius-sm);
}
</style>
