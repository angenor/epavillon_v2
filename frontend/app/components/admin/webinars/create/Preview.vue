<script setup lang="ts">
import type { WebinarOccurrence } from '~/types/admin-webinars'
import type { IsoDate, TimeZoneName } from '~/types/shared'

/** Les séances que la règle produit ; on en retire avant de créer, on rétablit d'un geste. */
interface Props {
  occurrences: WebinarOccurrence[]
  timezone: TimeZoneName
  /** « heure de Paris » */
  zoneLabel: string
  loading?: boolean
}

const props = defineProps<Props>()
const removed = defineModel<IsoDate[]>('removed', { required: true })

const { t } = useI18n()
const dt = useDateTime()
const k = (key: string, params: Record<string, unknown> = {}): string => t(`admin.webinars.create.preview.${key}`, params)

const shortDay = computed(() => new Intl.DateTimeFormat(dt.intlLocale.value, { weekday: 'short', day: 'numeric', month: 'short', year: 'numeric', timeZone: 'UTC' }))
const dayLabel = (date: IsoDate): string => shortDay.value.format(Date.parse(`${date}T00:00:00Z`))

const rows = computed(() =>
  props.occurrences.map((occurrence) => ({
    date: occurrence.original_date,
    day: dayLabel(occurrence.local_date),
    slot: k('slot', {
      start: dt.time(occurrence.starts_at, props.timezone),
      end: dt.time(occurrence.ends_at, props.timezone),
      zone: props.zoneLabel,
    }),
    isRemoved: occurrence.is_removed || removed.value.includes(occurrence.original_date),
  })),
)
const activeCount = computed(() => rows.value.filter((row) => !row.isRemoved).length)

const toggle = (date: IsoDate): void => {
  removed.value = removed.value.includes(date) ? removed.value.filter((value) => value !== date) : [...removed.value, date]
}
</script>

<template>
  <div class="grid gap-2" aria-live="polite">
    <p class="flex flex-wrap items-center gap-3 text-xs font-bold tracking-[0.06em] text-text-muted uppercase">
      {{ k('label', { count: activeCount }) }}
      <span v-if="rows.length" class="inline-flex flex-wrap items-center gap-1" role="img" :aria-label="k('timeline')">
        <i
          v-for="row in rows"
          :key="row.date"
          class="size-2.5 rounded-[2px] border-[1.5px]"
          :class="row.isRemoved ? 'border-border opacity-50' : 'border-accent-solid'"
        />
      </span>
    </p>

    <div v-if="loading && !rows.length" class="grid gap-1" role="status" :aria-label="k('loading')">
      <UiSkeletonLoader v-for="n in 3" :key="n" height="3rem" />
    </div>
    <p v-else-if="!rows.length" class="rounded-md border border-border-subtle px-3.5 py-3 text-sm text-text-muted">{{ k('empty') }}</p>

    <ul v-else class="rounded-md border border-border-subtle" :class="loading && 'opacity-60'">
      <li
        v-for="row in rows"
        :key="row.date"
        class="grid min-h-12 grid-cols-[minmax(0,1fr)_auto] items-center gap-x-3 border-b border-border-subtle py-0.5 pr-1 pl-3.5 text-sm last:border-b-0 sm:grid-cols-[10rem_minmax(0,1fr)_auto]"
      >
        <b :class="row.isRemoved && 'text-text-muted line-through'">{{ row.day }}</b>
        <span class="col-start-1 row-start-2 text-text-muted sm:col-start-auto sm:row-start-auto" :class="row.isRemoved && 'line-through'">
          {{ row.slot }}
        </span>
        <UiButton
          v-if="row.isRemoved"
          variant="ghost"
          icon="refresh"
          class="row-span-2 sm:row-span-1"
          :aria-label="k('restoreDate', { date: row.day })"
          @click="toggle(row.date)"
        >
          {{ k('restore') }}
        </UiButton>
        <UiButton
          v-else
          variant="ghost"
          icon="close"
          icon-only
          class="row-span-2 sm:row-span-1"
          :label="k('removeDate', { date: row.day })"
          @click="toggle(row.date)"
        />
      </li>
    </ul>
  </div>
</template>
