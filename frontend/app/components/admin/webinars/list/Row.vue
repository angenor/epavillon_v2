<script setup lang="ts">
import type { IsoWeekday, WebinarListRow, WebinarRecurrence, WebinarSessionPhase } from '~/types/admin-webinars'
import { ruleSummary } from '~/utils/webinar-rule'

/** Une ligne de la liste, dessin des créneaux de la régie : date en grand, genre, titre, drapeaux, état. */
interface Props {
  row: WebinarListRow
  nowMs: number
  /** La plus proche des lignes à venir : liseré d'accent. */
  isNext?: boolean
  /** Une relance Zoom de cette ligne est en cours. */
  relaunching?: boolean
}

const props = withDefaults(defineProps<Props>(), { isNext: false, relaunching: false })
const emit = defineEmits<{ relaunch: [sessionId: string] }>()

const { t } = useI18n()
const { tr } = useI18nText()
const dt = useDateTime()
const localePath = useLocalePath()
const k = (key: string, params: Record<string, unknown> = {}, plural?: number): string =>
  plural === undefined ? t(`admin.webinars.list.row.${key}`, params) : t(`admin.webinars.list.row.${key}`, params, plural)

const row = computed(() => props.row)
const isCycle = computed(() => row.value.kind === 'cycle')
const isPast = computed(() => Date.parse(row.value.ends_at) <= props.nowMs)
const focus = computed(() => row.value.focus_session)
const anchor = computed(() => focus.value?.starts_at ?? row.value.ends_at)

const dayLabel = computed(() =>
  new Intl.DateTimeFormat(dt.intlLocale.value, { day: 'numeric', month: 'short', timeZone: row.value.timezone }).format(new Date(anchor.value)),
)
const whenLabel = computed(() =>
  k('when', {
    weekday: new Intl.DateTimeFormat(dt.intlLocale.value, { weekday: 'short', timeZone: row.value.timezone }).format(new Date(anchor.value)),
    time: dt.timeWithZone(anchor.value, row.value.timezone),
  }),
)

const weekdayName = (day: IsoWeekday): string =>
  new Intl.DateTimeFormat(dt.intlLocale.value, { weekday: 'long', timeZone: 'UTC' }).format(new Date(Date.UTC(2024, 0, day)))

function rulePhrase(rule: WebinarRecurrence): string | null {
  const summary = ruleSummary(rule)
  switch (summary.kind) {
    case 'weekly':
      return summary.week_interval > 1
        ? k('rule.weeklyEvery', { weekday: weekdayName(summary.weekday), count: summary.week_interval })
        : k('rule.weekly', { weekday: weekdayName(summary.weekday) })
    case 'monthly_last_weekday':
      return k('rule.monthlyLast', { weekday: weekdayName(summary.weekday) })
    case 'monthly_nth_weekday':
      return k('rule.monthlyNth', { weekday: weekdayName(summary.weekday), rank: k(`rule.ranks.${summary.month_rank}`) })
    case 'dates':
      return k('rule.dates', { count: summary.count }, summary.count)
    default:
      return null
  }
}

const genre = computed(() => {
  if (!isCycle.value) return k(row.value.is_listed ? 'genre.standalone' : 'genre.standaloneUnlisted')
  const phrase = row.value.rule ? rulePhrase(row.value.rule) : null
  if (!phrase) return k('genre.cycleBare')
  // Une règle bornée par un nombre de séances le dit ; bornée par une date, la frise suffit.
  return row.value.rule?.occurrence_count
    ? k('genre.cycleCount', { rule: phrase, count: row.value.session_count })
    : k('genre.cycle', { rule: phrase })
})

const subline = computed(() => {
  const title = focus.value?.title ? tr(focus.value.title) : ''
  if (!isCycle.value || !title) return null
  return k(isPast.value ? 'last' : 'next', { title })
})

type Tone = 'ok' | 'warn' | 'ko' | 'plain'
interface Flag { tone: Tone; text: string; icon?: string }

const flags = computed<Flag[]>(() => {
  const r = row.value
  const list: Flag[] = []
  const count = isCycle.value ? r.session_count : 1
  if (r.provider === 'zoom' && !isPast.value) {
    if (r.meeting_sync === 'synced') list.push({ tone: 'ok', icon: 'check', text: k('zoom.synced', { count }, count) })
    else if (r.meeting_sync === 'queued') list.push({ tone: 'warn', icon: 'clock', text: k('zoom.queued', { count }, count) })
    else if (r.meeting_sync === 'failed') {
      list.push({ tone: 'ko', icon: 'warning', text: k('zoom.failed') })
      list.push({ tone: 'plain', text: k('zoom.failedHint') })
    } else if (r.meeting_sync === 'missing') list.push({ tone: 'warn', icon: 'warning', text: k('zoom.missing') })
  }
  if (r.provider === 'teams' && !isPast.value) {
    list.push({ tone: 'plain', icon: 'video', text: k('teams.label') })
    if (r.teams_mode) list.push({ tone: 'plain', text: k(`teams.${r.teams_mode}`) })
  }
  if (isPast.value) {
    if (r.attended_total !== null) list.push({ tone: 'plain', text: k('registrations.past', { count: r.people_total, present: r.attended_total }) })
    else if (r.people_total > 0) list.push({ tone: 'plain', text: k('registrations.single', { count: r.people_total }, r.people_total) })
  } else if (isCycle.value && focus.value && r.people_total > 0) {
    list.push({ tone: 'plain', text: k('registrations.cycle', { next: focus.value.registrations, total: r.people_total }) })
  } else if (focus.value && focus.value.registrations > 0) {
    list.push({ tone: 'plain', text: k('registrations.single', { count: focus.value.registrations }, focus.value.registrations) })
  }
  if (r.attendance_report_missing > 0) {
    list.push({ tone: 'warn', icon: 'document', text: k('report.missing', { count: r.attendance_report_missing }, r.attendance_report_missing) })
  } else if (isPast.value && r.provider === 'teams' && r.attended_total !== null) {
    list.push({ tone: 'ok', icon: 'check', text: k('report.imported') })
  }
  if (isPast.value && r.replay_published) list.push({ tone: 'ok', text: k('replay') })
  return list
})

const FLAG_TONES: Record<Tone, string> = {
  ok: 'text-success',
  warn: 'font-semibold text-warning',
  ko: 'font-semibold text-danger',
  plain: 'text-text-secondary',
}

const PHASE_ORDER: WebinarSessionPhase[] = ['held', 'next', 'upcoming', 'postponed', 'draft', 'removed', 'cancelled']
const timelineLabel = computed(() => {
  const phases = row.value.timeline
  const detail = PHASE_ORDER.flatMap((phase) => {
    const n = phases.filter((p) => p === phase).length
    return n ? [k(`timeline.${phase}`, { count: n }, n)] : []
  }).join(', ')
  return k('timeline.label', { count: phases.length, detail }, phases.length)
})

const status = computed(() => {
  switch (row.value.status) {
    case 'announced':
    case 'ongoing':
      return { label: k('status.published'), tone: 'border-success-border bg-success-surface text-success' }
    case 'completed':
      return { label: k('status.completed'), tone: 'border-neutral-border bg-neutral-surface text-neutral' }
    case 'cancelled':
      return { label: k('status.cancelled'), tone: 'border-danger-border bg-danger-surface text-danger' }
    case 'suspended':
      return { label: k('status.suspended'), tone: 'border-warning-border bg-warning-surface text-warning' }
    default:
      return { label: k('status.draft'), tone: 'border-neutral-border bg-neutral-surface text-neutral' }
  }
})

const webinarLink = computed(() => localePath(`/admin/webinaires/${row.value.event_id}`))
const statsLink = computed(() =>
  isCycle.value || !focus.value
    ? localePath(`/admin/webinaires/${row.value.event_id}?onglet=stats`)
    : localePath(`/admin/webinaires/${row.value.event_id}/seances/${focus.value.session_id}?onglet=stats`),
)
const canRelaunch = computed(() => !isCycle.value && row.value.meeting_sync === 'failed' && focus.value !== null && !isPast.value)
const title = computed(() => tr(row.value.title))
</script>

<template>
  <li
    class="grid grid-cols-[4.75rem_minmax(0,1fr)] items-center gap-x-4 gap-y-2.5 border-b border-border-subtle px-4 py-3.5 last:border-b-0 sm:px-5 md:grid-cols-[7rem_minmax(0,1fr)_auto] md:gap-x-5"
    :class="props.isNext && 'shadow-[inset_4px_0_0_var(--color-accent-solid)]'"
  >
    <div class="self-start font-condensed uppercase md:self-center">
      <b class="block text-[1.45rem] leading-[0.95] font-bold tabular-nums md:text-[1.8rem]" :class="isPast ? 'text-text-secondary' : 'text-text'">
        {{ dayLabel }}
      </b>
      <span class="mt-1 block font-sans text-xs text-text-muted normal-case">{{ whenLabel }}</span>
    </div>

    <div class="min-w-0">
      <p class="mb-0.5 text-[0.72rem] font-bold tracking-[0.06em] text-text-muted uppercase">{{ genre }}</p>
      <h3 class="font-condensed text-[1.2rem] leading-[1.15] font-semibold">
        <NuxtLink
          :to="webinarLink"
          class="underline-offset-[3px] hover:text-accent hover:underline hover:decoration-2"
          :class="isPast ? 'text-text-secondary' : 'text-text'"
        >
          {{ title }}
        </NuxtLink>
      </h3>
      <p v-if="subline" class="mt-1.5 text-[0.88rem] text-text-secondary">{{ subline }}</p>
      <div v-if="flags.length || isCycle" class="mt-1.5 flex flex-wrap items-center gap-x-3.5 gap-y-1.5 text-[0.8rem]">
        <span v-for="flag in flags" :key="flag.text" class="inline-flex items-center gap-1.5" :class="FLAG_TONES[flag.tone]">
          <UiIcon v-if="flag.icon" :name="flag.icon" size="0.95rem" class="shrink-0" />
          {{ flag.text }}
        </span>
        <AdminWebinarsListTimeline v-if="isCycle && row.timeline.length" :phases="row.timeline" :label="timelineLabel" />
      </div>
    </div>

    <div class="col-span-full flex flex-wrap items-center gap-2 md:col-span-1 md:justify-end">
      <span
        class="inline-flex items-center rounded-sm border px-2 py-0.5 text-[0.6875rem] font-bold tracking-(--tracking-caps) uppercase"
        :class="status.tone"
      >
        {{ status.label }}
      </span>
      <UiButton
        v-if="canRelaunch && focus"
        size="sm"
        icon="refresh"
        class="max-lg:min-h-(--target-min)"
        :loading="props.relaunching"
        @click="emit('relaunch', focus.session_id)"
      >
        {{ k('relaunch') }}
      </UiButton>
      <UiButton v-else-if="isPast" size="sm" variant="ghost" class="max-lg:min-h-(--target-min)" :to="statsLink">
        {{ k('stats') }}
      </UiButton>
      <UiButton v-else size="sm" variant="secondary" class="max-lg:min-h-(--target-min)" :to="webinarLink" :aria-label="k('openLabel', { title })">
        {{ k('open') }}
      </UiButton>
    </div>
  </li>
</template>
