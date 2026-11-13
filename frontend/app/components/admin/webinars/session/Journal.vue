<script setup lang="ts">
import type { WebinarSyncEntry } from '~/types/admin-webinars'
import type { TimeZoneName } from '~/types/shared'

/** « Échanges avec Zoom », dessin du journal de la régie : heure du jour, sinon la date. */
interface Props {
  entries: WebinarSyncEntry[]
  timezone: TimeZoneName
  nowMs: number
  /** « cycle » : ce que couvre le journal. */
  scope?: string | null
}

const props = withDefaults(defineProps<Props>(), { scope: null })
const { t } = useI18n()
const dt = useDateTime()
const k = (key: string, params: Record<string, unknown> = {}, plural?: number): string =>
  plural === undefined ? t(`admin.webinars.space.journal.${key}`, params) : t(`admin.webinars.space.journal.${key}`, params, plural)

const shortDay = (iso: string): string => journalShortDay(iso, props.timezone, dt.intlLocale.value)
const isToday = (iso: string): boolean => dayKeyInZone(iso, props.timezone) === dayKeyInZone(props.nowMs, props.timezone)

function label(entry: WebinarSyncEntry): string {
  const date = entry.session_starts_at ? shortDay(entry.session_starts_at) : ''
  const count = entry.count ?? 0
  switch (entry.kind) {
    case 'checked':
      return entry.count !== null ? k('checkedCount', { count }, count) : k('checked')
    case 'created':
      return entry.count !== null && entry.count > 1 ? k('createdCount', { count }) : k('created')
    case 'failed':
      return entry.count ? k('failedCount', { count }) : k('failed')
    case 'ended':
      return entry.count !== null ? k('endedCount', { count }, count) : k('ended')
    case 'moved':
    case 'queued':
    case 'removed':
      return date ? k(`${entry.kind}At`, { date }) : k(entry.kind)
    default:
      return k(entry.kind)
  }
}

const rows = computed(() =>
  props.entries.map((entry) => {
    const today = isToday(entry.at)
    const detail = [
      entry.actor_name ? k('by', { name: entry.actor_name }) : '',
      entry.notified !== null ? k('notified', { count: entry.notified }, entry.notified) : '',
    ].filter(Boolean)
    if (!detail.length && today) detail.push(dt.zoneLabel(props.timezone))
    return { entry, when: today ? dt.time(entry.at, props.timezone) : shortDay(entry.at), label: label(entry), detail: detail.join(k('separator')) }
  }),
)
</script>

<template>
  <AdminWebinarsPanel :title="k('title')" :count="props.scope" flush>
    <p v-if="!rows.length" class="px-4 py-4 text-sm text-text-muted sm:px-5">{{ k('empty') }}</p>
    <ul v-else class="m-0 list-none p-0">
      <li
        v-for="row in rows"
        :key="row.entry.id"
        class="grid grid-cols-[3.75rem_minmax(0,1fr)] items-baseline gap-2.5 border-b border-border-subtle px-4 py-2.5 text-sm last:border-b-0 sm:px-5"
      >
        <time :datetime="row.entry.at" class="font-condensed text-[1.05rem] font-bold tabular-nums">{{ row.when }}</time>
        <span class="min-w-0" :class="row.entry.kind === 'failed' && 'font-semibold text-danger'">
          {{ row.label }}
          <small v-if="row.detail" class="block text-xs font-normal text-text-muted">{{ row.detail }}</small>
        </span>
      </li>
    </ul>
  </AdminWebinarsPanel>
</template>
