<script setup lang="ts">
import type { WebinarOccurrence, WebinarSessionRow } from '~/types/admin-webinars'
import type { TimeZoneName } from '~/types/shared'

/** « Les séances » : celles du cycle et les dates que la règle produisait puis qu'on a retirées, dans l'ordre. */
interface Props {
  eventId: string
  sessions: WebinarSessionRow[]
  occurrences: WebinarOccurrence[]
  timezone: TimeZoneName
  /** Date retirée en cours de rétablissement. */
  restoring?: string | null
}

const props = withDefaults(defineProps<Props>(), { restoring: null })
const emit = defineEmits<{ move: [row: WebinarSessionRow]; withdraw: [row: WebinarSessionRow]; restore: [occurrence: WebinarOccurrence]; add: [] }>()

const { t } = useI18n()
const dt = useDateTime()
const k = (key: string, params: Record<string, unknown> = {}, plural?: number): string =>
  plural === undefined ? t(`admin.webinars.space.sessions.${key}`, params) : t(`admin.webinars.space.sessions.${key}`, params, plural)

const removed = computed(() => props.occurrences.filter((o) => o.is_removed))
type Line = { key: string; date: string; row: WebinarSessionRow | null; occurrence: WebinarOccurrence | null }
const lines = computed<Line[]>(() =>
  [
    ...props.sessions.map((row) => ({ key: row.session_id, date: row.local_date, row, occurrence: null })),
    ...removed.value.map((occurrence) => ({ key: `removed-${occurrence.original_date}`, date: occurrence.local_date, row: null, occurrence })),
  ].sort((a, b) => a.date.localeCompare(b.date)),
)

const civil = (date: string, options: Intl.DateTimeFormatOptions): string =>
  new Intl.DateTimeFormat(dt.intlLocale.value, { ...options, timeZone: 'UTC' }).format(new Date(`${date}T12:00:00Z`))

const count = computed(() => {
  const held = props.sessions.filter((row) => row.phase === 'held').length
  const parts = [k('count', { count: props.sessions.length }, props.sessions.length)]
  if (held) parts.push(k('countHeld', { count: held }, held))
  const head = parts.join(k('countJoin'))
  return removed.value.length ? k('countRemoved', { head, count: removed.value.length }, removed.value.length) : head
})
const nextId = computed(() => props.sessions.find((row) => row.phase === 'next')?.session_id ?? null)
</script>

<template>
  <AdminWebinarsPanel :title="k('title')" :count="count" flush>
    <ol v-if="lines.length" class="m-0 list-none p-0">
      <template v-for="line in lines" :key="line.key">
        <AdminWebinarsSessionsRow
          v-if="line.row"
          :row="line.row"
          :event-id="props.eventId"
          :timezone="props.timezone"
          :is-next="line.row.session_id === nextId"
          @move="line.row && emit('move', line.row)"
          @withdraw="line.row && emit('withdraw', line.row)"
        />
        <li
          v-else-if="line.occurrence"
          class="grid grid-cols-[4.75rem_minmax(0,1fr)] items-center gap-x-4 gap-y-2.5 border-b border-border-subtle bg-surface px-4 py-3.5 last:border-b-0 sm:px-5 md:grid-cols-[7rem_minmax(0,1fr)_auto] md:gap-x-5"
        >
          <div class="self-start font-condensed uppercase md:self-center">
            <b class="block text-[1.45rem] leading-[0.95] font-bold text-text-muted tabular-nums line-through decoration-[1.5px] md:text-[1.8rem]">
              {{ civil(line.occurrence.local_date, { day: 'numeric', month: 'short' }) }}
            </b>
            <span class="mt-1 block font-sans text-xs text-text-muted normal-case">{{ civil(line.occurrence.local_date, { weekday: 'short', year: 'numeric' }) }}</span>
          </div>
          <div class="min-w-0">
            <h3 class="font-condensed text-[1.2rem] leading-[1.15] font-semibold text-text-muted line-through decoration-[1.5px]">{{ k('removedTitle') }}</h3>
            <p class="mt-1 text-[0.88rem] text-text-secondary">{{ k('removedHint') }}</p>
          </div>
          <div class="col-span-full flex flex-wrap items-center gap-2 md:col-span-1 md:justify-end">
            <AdminWebinarsSessionsPhaseBadge phase="removed" />
            <UiButton
              size="sm"
              variant="secondary"
              icon="refresh"
              class="max-lg:min-h-(--target-min)"
              :loading="props.restoring === line.occurrence.original_date"
              @click="line.occurrence && emit('restore', line.occurrence)"
            >
              {{ k('restore') }}
            </UiButton>
          </div>
        </li>
      </template>
    </ol>
    <UiEmptyState v-else compact class="m-4 sm:m-5" icon="calendar" :title="k('empty')" />
    <template #footer>
      <UiButton size="sm" variant="ghost" icon="plus" class="max-lg:min-h-(--target-min)" @click="emit('add')">{{ k('add') }}</UiButton>
    </template>
  </AdminWebinarsPanel>
</template>
