<script setup lang="ts">
import type { WebinarCycleStats } from '~/types/admin-webinars'
import type { TimeZoneName } from '~/types/shared'

/**
 * Statistiques d'un cycle : la phrase clé et sa réglette, séance par séance,
 * rythme des inscriptions, fidélité, profils, replays.
 */
const props = defineProps<{
  stats: WebinarCycleStats
  timezone: TimeZoneName
  sessionLink: (sessionId: string) => string
}>()

const { t, locale } = useI18n()
const { intlLocale } = useDateTime()
const s = (key: string) => `admin.webinars.stats.${key}`
const nf = computed(() => new Intl.NumberFormat(locale.value))
const plural = (key: string, n: number) => t(s(key), { count: nf.value.format(n) }, n)
const percent = (ratio: number) => t('common.formats.percent', { value: nf.value.format(Math.round(ratio * 100)) })
const shortDay = (iso: string) => journalShortDay(iso, props.timezone, intlLocale.value)

const current = computed(() => props.stats.pace.find((line) => line.is_current) ?? null)

const lead = computed(() => {
  const gap = props.stats.lead_vs_previous
  if (gap === null || !current.value) return null
  const date = shortDay(current.value.starts_at)
  if (gap === 0) return { key: 'cycle.even', date, gap: '' }
  return gap > 0
    ? { key: 'cycle.ahead', date, gap: plural('cycle.aheadGap', gap) }
    : { key: 'cycle.behind', date, gap: plural('cycle.behindGap', -gap) }
})

const ruler = computed(() => {
  const st = props.stats
  const measured = st.last_measured
  const unknownCount = st.sessions.filter((x) => x.phase === 'held' && x.registrations !== null && x.present === null).length
  const unavailable = t(s('unavailable'))
  const rateHint = measured
    ? [t(s('hint.rateOf'), { date: shortDay(measured.starts_at) }), unknownCount ? plural('hint.unmeasured', unknownCount) : '']
        .filter(Boolean)
        .join(' ; ')
    : t(s('hint.noMeasure'))
  return [
    { key: 'registrations', value: nf.value.format(st.registrations), label: t(s('ruler.registrations')), hint: plural('count.people', st.people) },
    { key: 'rate', value: measured ? percent(measured.rate) : unavailable, label: t(s('ruler.rate')), hint: rateHint, muted: !measured },
    {
      key: 'average',
      value: measured ? t(s('minutes'), { value: nf.value.format(measured.average_minutes) }) : unavailable,
      label: t(s('ruler.average')),
      hint: measured
        ? t(s('hint.averageOf'), { duration: nf.value.format(measured.duration_minutes), date: shortDay(measured.starts_at) })
        : t(s('hint.noMeasure')),
      muted: !measured,
    },
    { key: 'countries', value: nf.value.format(st.country_count), label: t(s('ruler.countries')), hint: plural('hint.oifMembers', st.oif_member_countries) },
    { key: 'replays', value: nf.value.format(st.replay_views), label: t(s('ruler.replayViews')), hint: plural('hint.replaysPublished', st.replays_published) },
  ]
})

const paceLines = computed(() => {
  const byRecency = [...props.stats.pace].sort((a, b) => b.starts_at.localeCompare(a.starts_at))
  let recentTaken = false
  return byRecency.map((line) => {
    let role: 'current' | 'recent' | 'older' = 'older'
    if (line.is_current) role = 'current'
    else if (!recentTaken) {
      role = 'recent'
      recentTaken = true
    }
    return { key: line.session_id, name: shortDay(line.starts_at), role, points: line.points }
  })
})

const dayLabel = (day: number) => t(s('pace.day'), { day: day === 0 ? '' : nf.value.format(day) })

const paceSummary = computed(() =>
  t(s('pace.summary'), {
    list: paceLines.value
      .map((line) => {
        const last = line.points.at(-1)
        return last ? t(s('pace.summaryItem'), { date: line.name, count: nf.value.format(last.cumulative), day: dayLabel(last.day) }) : ''
      })
      .filter(Boolean)
      .join(' ; '),
  }),
)

const currentHelp = computed(() => {
  const last = current.value?.points.at(-1)
  if (!current.value || !last) return ''
  return t(s('pace.helpCurrent'), { date: shortDay(current.value.starts_at), day: dayLabel(last.day) })
})

const replayRows = computed(() => {
  const withViews = props.stats.sessions.filter((x) => x.replay_views !== null)
  const max = Math.max(1, ...withViews.map((x) => x.replay_views ?? 0))
  return withViews.map((x) => ({
    key: x.session_id,
    label: t(s('replays.row'), { rank: x.rank, date: shortDay(x.starts_at) }),
    ratio: (x.replay_views ?? 0) / max,
    value: plural('count.views', x.replay_views ?? 0),
  }))
})
</script>

<template>
  <div class="grid gap-5">
    <div class="grid items-end gap-5 py-1 xl:grid-cols-[minmax(0,24rem)_minmax(0,1fr)] xl:gap-9">
      <div class="font-condensed text-[1.6rem] leading-[1.12] font-semibold text-pretty text-text">
        <i18n-t :keypath="s('cycle.lead')" tag="p" scope="global">
          <template #people><b class="font-bold text-accent">{{ plural('cycle.leadPeople', props.stats.people) }}</b></template>
          <template #countries>{{ plural('count.countries', props.stats.country_count) }}</template>
        </i18n-t>
        <i18n-t v-if="lead" :keypath="s(lead.key)" tag="p" scope="global">
          <template #date>{{ lead.date }}</template>
          <template #gap><b class="font-bold text-accent">{{ lead.gap }}</b></template>
        </i18n-t>
      </div>
      <AdminWebinarsStatsRuler :items="ruler" />
    </div>

    <AdminWebinarsStatsSessionsChart :sessions="props.stats.sessions" :timezone="props.timezone" :session-link="props.sessionLink" />

    <div class="grid gap-5 xl:grid-cols-[minmax(0,1.5fr)_minmax(0,1fr)]">
      <AdminWebinarsPanel :title="t(s('pace.title'))">
        <p class="mb-3 max-w-[70ch] text-sm text-text-muted">{{ t(s('pace.helpCycle')) }} {{ currentHelp }}</p>
        <AdminWebinarsStatsPaceChart :lines="paceLines" :summary="paceSummary" />
      </AdminWebinarsPanel>
      <AdminWebinarsStatsLoyalty :loyalty="props.stats.loyalty" :returning-next="props.stats.returning_next" :people="props.stats.people" />
    </div>

    <AdminWebinarsStatsProfileBlocks
      :profile="props.stats.profile"
      :organization-columns="[t(s('organizations.people')), t(s('organizations.registrations'))]"
    />

    <AdminWebinarsPanel :title="t(s('replays.title'))">
      <AdminWebinarsStatsBars v-if="replayRows.length" :rows="replayRows" :label="t(s('replays.title'))" />
      <p v-else class="text-sm text-text-muted">{{ t(s('replays.none')) }}</p>
      <p v-if="props.stats.replay_absentee_views" class="mt-3 text-sm text-text-muted">
        {{ plural('replays.absentees', props.stats.replay_absentee_views) }}
      </p>
    </AdminWebinarsPanel>
  </div>
</template>
