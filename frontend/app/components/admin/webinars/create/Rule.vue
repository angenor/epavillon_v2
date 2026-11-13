<script setup lang="ts">
import type { IsoWeekday, WebinarRecurrence } from '~/types/admin-webinars'
import type { IsoDate } from '~/types/shared'
import { occurrenceDates } from '~/utils/webinar-rule'

/** La règle d'un cycle, écrite comme une phrase : « Le dernier jeudi du mois, du … au … ». */
type Cadence = 'weekly' | 'monthly' | 'dates'

const { t } = useI18n()
const dt = useDateTime()
const rule = defineModel<WebinarRecurrence>({ required: true })
const k = (key: string, params: Record<string, unknown> = {}): string => t(`admin.webinars.create.calendar.${key}`, params)

const patch = (changes: Partial<WebinarRecurrence>): void => {
  rule.value = { ...rule.value, ...changes }
}

function addMonths(date: IsoDate, months: number): IsoDate {
  const [y, m, d] = date.split('-').map(Number) as [number, number, number]
  return new Date(Date.UTC(y, m - 1 + months, d)).toISOString().slice(0, 10)
}

const cadence = computed<Cadence>({
  get: () => (rule.value.kind === 'weekly' ? 'weekly' : rule.value.kind === 'dates' ? 'dates' : 'monthly'),
  set: (value) => {
    const current = rule.value
    const weekday = current.weekday ?? 4
    const first = current.first_date ?? current.dates[0] ?? new Date().toISOString().slice(0, 10)
    const base = { weekday, week_interval: 1, month_rank: null, first_date: first, dates: [] }
    if (value === 'weekly') rule.value = { ...base, kind: 'weekly', last_date: null, occurrence_count: 4 }
    else if (value === 'monthly') rule.value = { ...base, kind: 'monthly_last_weekday', last_date: addMonths(first, 5), occurrence_count: null }
    // Les dates de la règle quittée deviennent les dates choisies : on part de ce qu'on voyait.
    else rule.value = { ...base, kind: 'dates', weekday: null, first_date: null, last_date: null, occurrence_count: null, dates: occurrenceDates(current) }
  },
})

const cadenceOptions = computed(() => (['weekly', 'monthly', 'dates'] as const).map((value) => ({ value, label: k(value) })))

const weekdayFormat = computed(() => new Intl.DateTimeFormat(dt.intlLocale.value, { weekday: 'long', timeZone: 'UTC' }))
// Le 1er janvier 2024 est un lundi : le jour ISO n tombe le n janvier.
const weekdayOptions = computed(() =>
  [1, 2, 3, 4, 5, 6, 7].map((day) => ({ value: String(day), label: weekdayFormat.value.format(Date.UTC(2024, 0, day)) })),
)
const rankOptions = computed(() => ['1', '2', '3', '4', 'last'].map((value) => ({ value, label: k(`ranks.${value}`) })))
const intervalOptions = computed(() => [1, 2].map((count) => ({ value: String(count), label: t('admin.webinars.create.calendar.intervalOption', { count }, count) })))

const rank = computed({
  get: () => (rule.value.kind === 'monthly_nth_weekday' && rule.value.month_rank ? String(rule.value.month_rank) : 'last'),
  set: (value: string) => {
    if (value === 'last') patch({ kind: 'monthly_last_weekday', month_rank: null })
    else patch({ kind: 'monthly_nth_weekday', month_rank: Number(value) as 1 | 2 | 3 | 4 })
  },
})

const lastBeforeFirst = computed(() =>
  Boolean(rule.value.kind !== 'weekly' && rule.value.first_date && rule.value.last_date && rule.value.last_date < rule.value.first_date),
)

const shortDay = computed(() => new Intl.DateTimeFormat(dt.intlLocale.value, { weekday: 'short', day: 'numeric', month: 'short', year: 'numeric', timeZone: 'UTC' }))
const dayLabel = (date: IsoDate): string => shortDay.value.format(Date.parse(`${date}T00:00:00Z`))
const sortedDates = computed(() => [...rule.value.dates].sort())

const newDate = ref('')
function addDate(): void {
  if (!/^\d{4}-\d{2}-\d{2}$/.test(newDate.value)) return
  if (!rule.value.dates.includes(newDate.value)) patch({ dates: [...rule.value.dates, newDate.value].sort() })
  newDate.value = ''
}
const removeDate = (date: IsoDate): void => patch({ dates: rule.value.dates.filter((value) => value !== date) })
</script>

<template>
  <div class="grid gap-4">
    <AdminWebinarsCreateSegmented v-model="cadence" :options="cadenceOptions" :label="k('cadence')" />

    <div v-if="cadence === 'monthly'" class="flex flex-wrap items-center gap-2">
      <span>{{ k('monthlyLead') }}</span>
      <div class="w-36"><UiSelect v-model="rank" :options="rankOptions" :label="k('rank')" hide-label hide-optional /></div>
      <div class="w-36"><UiSelect :model-value="String(rule.weekday ?? '')" :options="weekdayOptions" :label="k('weekday')" hide-label hide-optional @update:model-value="patch({ weekday: Number($event) as IsoWeekday })" /></div>
      <span>{{ k('monthlyMiddle') }}</span>
      <div class="w-44 [&_label]:sr-only"><UiDatePicker :model-value="rule.first_date" :label="k('firstDate')" @update:model-value="patch({ first_date: $event || null })" /></div>
      <span>{{ k('monthlyTo') }}</span>
      <div class="w-44 [&_label]:sr-only"><UiDatePicker :model-value="rule.last_date" :min="rule.first_date ?? undefined" :label="k('lastDate')" @update:model-value="patch({ last_date: $event || null })" /></div>
    </div>

    <div v-else-if="cadence === 'weekly'" class="flex flex-wrap items-center gap-2">
      <span>{{ k('weeklyLead') }}</span>
      <div class="w-36"><UiSelect :model-value="String(rule.weekday ?? '')" :options="weekdayOptions" :label="k('weekday')" hide-label hide-optional @update:model-value="patch({ weekday: Number($event) as IsoWeekday })" /></div>
      <span>{{ k('weeklyEvery') }}</span>
      <div class="w-36"><UiSelect :model-value="String(rule.week_interval)" :options="intervalOptions" :label="k('interval')" hide-label hide-optional @update:model-value="patch({ week_interval: Number($event) })" /></div>
      <div class="w-20"><UiInput :model-value="rule.occurrence_count" type="number" inputmode="numeric" :min="1" :max="52" :label="k('sessionCount')" hide-label hide-optional @update:model-value="patch({ occurrence_count: $event === '' ? null : Number($event) })" /></div>
      <span>{{ k('weeklyFrom') }}</span>
      <div class="w-44 [&_label]:sr-only"><UiDatePicker :model-value="rule.first_date" :label="k('firstDate')" @update:model-value="patch({ first_date: $event || null })" /></div>
    </div>

    <div v-else class="grid gap-3">
      <ul v-if="sortedDates.length" class="flex flex-wrap gap-2">
        <li v-for="date in sortedDates" :key="date" class="inline-flex min-h-(--target-min) items-center gap-1 rounded-full border border-border-strong pl-3.5 text-sm">
          {{ dayLabel(date) }}
          <UiButton variant="ghost" icon="close" icon-only class="rounded-full" :label="k('removeDate', { date: dayLabel(date) })" @click="removeDate(date)" />
        </li>
      </ul>
      <p v-else class="text-sm text-text-muted">{{ k('noDates') }}</p>
      <form class="flex flex-wrap items-center gap-2" @submit.prevent="addDate">
        <div class="w-48 [&_label]:sr-only"><UiDatePicker v-model="newDate" :label="k('newDate')" /></div>
        <UiButton type="submit" variant="secondary" icon="plus" :disabled="!newDate">{{ k('addDate') }}</UiButton>
      </form>
    </div>

    <p v-if="lastBeforeFirst" role="alert" class="text-sm font-bold text-danger">{{ k('firstAfterLast') }}</p>
  </div>
</template>
