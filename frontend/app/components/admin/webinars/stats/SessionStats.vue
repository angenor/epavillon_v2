<script setup lang="ts">
import type { WebinarSessionStats } from '~/types/admin-webinars'

/**
 * Statistiques d'une séance (ou d'un ponctuel). Quatre états : mesurée (Zoom,
 * ou rapport Teams importé : pas de pic ni de courbe), tenue sans mesure
 * (Teams sans rapport : « Indisponible », jamais 0), à venir (« Après la
 * séance »), formulaire externe (ce que la page montrera).
 */
const props = defineProps<{
  stats: WebinarSessionStats
  cycleLink: string | null
  isStandalone: boolean
}>()
const emit = defineEmits<{ 'import-report': [] }>()

const { t, locale } = useI18n()
const { tr } = useI18nText()
const { timeWithZone, zoneLabel } = useDateTime()
const s = (key: string) => `admin.webinars.stats.${key}`
const nf = computed(() => new Intl.NumberFormat(locale.value))
const plural = (key: string, n: number) => t(s(key), { count: nf.value.format(n) }, n)
const percent = (part: number, whole: number) =>
  t('common.formats.percent', { value: nf.value.format(Math.round((part / (whole || 1)) * 100)) })
const minutes = (n: number) => t(s('minutes'), { value: nf.value.format(n) })

const st = computed(() => props.stats)
const teams = computed(() => st.value.provider === 'teams')
const state = computed<'external' | 'measured' | 'missing' | 'upcoming'>(() => {
  if (st.value.external_registration) return 'external'
  if (st.value.phase !== 'held') return 'upcoming'
  return st.value.present === null ? 'missing' : 'measured'
})

const registrantsText = computed(() => plural('count.registrants', st.value.registrations))
const presenceGap = computed(() => {
  const gap = st.value.lead_vs_previous
  if (gap === null || gap === 0 || props.isStandalone) return null
  return gap > 0 ? plural('session.leadAhead', gap) : plural('session.leadBehind', -gap)
})

const unavailable = computed(() => t(s('unavailable')))
const missingHint = computed(() => t(s(teams.value ? 'hint.reportMissing' : 'hint.notMeasured')))

const ruler = computed(() => {
  const x = st.value
  const registrants = {
    key: 'registrants',
    value: nf.value.format(x.registrations),
    label: t(s('ruler.registrants')),
    hint: state.value === 'upcoming'
      ? x.capacity ? plural('hint.capacity', x.capacity) : null
      : props.isStandalone ? null : x.returning > 0 ? plural('hint.returningOf', x.returning) : t(s('hint.firstSession')),
  }
  const countries = { key: 'countries', value: nf.value.format(x.profile.country_count), label: t(s('ruler.countries')), hint: state.value === 'upcoming' ? t(s('hint.soFar')) : null }
  const replay = x.replay_views !== null
    ? { key: 'replay', value: nf.value.format(x.replay_views), label: t(s('ruler.replayViewsOne')), hint: x.replay_absentee_views ? plural('hint.absentees', x.replay_absentee_views) : null }
    : { key: 'replay', value: t(s('after')), label: t(s('ruler.replayViewsOne')), hint: t(s('hint.replayPending')), muted: true }

  if (state.value === 'upcoming') {
    const returning = { key: 'returning', value: nf.value.format(x.returning), label: t(s('ruler.returning')), hint: t(s('hint.shareOfRegistrants'), { value: percent(x.returning, x.registrations) }) }
    const questions = { key: 'questions', value: nf.value.format(x.questions), label: t(s('ruler.questions')), hint: t(s('hint.forPanelists')) }
    const presence = { key: 'presence', value: t(s('after')), label: t(s('ruler.presence')), hint: t(s(teams.value ? 'hint.measuredByTeams' : 'hint.measuredByZoom')), muted: true }
    return props.isStandalone ? [registrants, countries, questions, presence] : [registrants, returning, countries, questions, presence]
  }
  if (state.value === 'missing') {
    return [
      registrants,
      { key: 'present', value: unavailable.value, label: t(s('ruler.present')), hint: missingHint.value, muted: true },
      { key: 'average', value: unavailable.value, label: t(s('ruler.average')), hint: missingHint.value, muted: true },
      countries,
      replay,
    ]
  }
  const present = x.present ?? 0
  const share = t(s('hint.shareOfRegistrants'), { value: percent(present, x.registrations) })
  return [
    registrants,
    {
      key: 'present',
      value: nf.value.format(present),
      label: t(s(teams.value ? 'ruler.presentRegistered' : 'ruler.present')),
      hint: x.walk_ins ? t(s('hint.walkIns'), { share, count: nf.value.format(x.walk_ins) }, x.walk_ins) : share,
    },
    x.average_minutes !== null
      ? { key: 'average', value: minutes(x.average_minutes), label: t(s('ruler.average')), hint: t(s(teams.value ? 'hint.outOfReport' : 'hint.outOf'), { duration: nf.value.format(x.duration_minutes) }) }
      : { key: 'average', value: unavailable.value, label: t(s('ruler.average')), hint: t(s('hint.notMeasured')), muted: true },
    x.peak
      ? { key: 'peak', value: nf.value.format(x.peak.count), label: t(s('ruler.peak')), hint: timeWithZone(x.peak.at, x.timezone) }
      : { key: 'peak', value: unavailable.value, label: t(s('ruler.peak')), hint: t(s(teams.value ? 'hint.teamsNoPeak' : 'hint.notMeasured')), muted: true },
    replay,
  ]
})

const durationLead = computed(() => {
  const buckets = st.value.duration_buckets ?? []
  const last = buckets.at(-1)
  const whole = buckets.reduce((sum, b) => sum + b.count, 0)
  return last ? t(s('session.durationLead'), { label: tr(last.label), count: plural('count.present', last.count), share: percent(last.count, whole) }) : ''
})
const durationSlices = computed(() => {
  const buckets = st.value.duration_buckets ?? []
  const whole = buckets.reduce((sum, b) => sum + b.count, 0)
  return buckets.map((b) => ({ key: b.code, label: b.label, color: null, count: b.count, share: b.count / (whole || 1) }))
})

const paceLines = computed(() => [{ key: 'session', name: '', role: 'current' as const, points: st.value.pace }])
const paceSummary = computed(() => {
  const last = st.value.pace.at(-1)
  if (!last) return ''
  const day = last.day === 0 ? t(s('pace.dayZero')) : t(s('pace.day'), { day: nf.value.format(last.day) })
  return t(s('pace.summary'), { list: plural('count.registrants', last.cumulative) + ', ' + day })
})

const presenceRows = computed(() =>
  (st.value.presence_by_status ?? []).map((row, index) => ({
    key: String(index),
    label: tr(row.label),
    ratio: row.present / (row.total || 1),
    value: percent(row.present, row.total),
    detail: t(s('session.presenceOf'), { present: nf.value.format(row.present), total: nf.value.format(row.total) }),
  })),
)

/** Placeholder des blocs qui attendent la présence. */
const waiting = computed(() =>
  state.value === 'missing'
    ? { kind: 'unavailable' as const, text: teams.value ? t(s('session.waitingReport')) : null }
    : { kind: 'later' as const, text: null },
)
const connectionsWaiting = computed(() => {
  if (teams.value) return { kind: 'unavailable' as const, text: t(s('session.connectionsTeams')) }
  if (state.value === 'upcoming') return { kind: 'later' as const, text: t(s('session.connectionsLater')) }
  return { kind: 'unavailable' as const, text: t(s('session.connectionsMissing')) }
})
</script>

<template>
  <div class="grid gap-5">
    <p v-if="props.cycleLink" class="max-w-[70ch] text-[0.95rem] text-text-secondary">
      {{ t(s('session.intro')) }}
      <NuxtLink :to="props.cycleLink" class="font-semibold text-accent underline-offset-2 hover:underline">{{ t(s('session.compare')) }}</NuxtLink>.
    </p>

    <template v-if="state === 'external'">
      <p class="max-w-[48rem] font-condensed text-[1.6rem] leading-[1.12] font-semibold text-pretty">{{ t(s('coverage.leadExternal')) }}</p>
      <AdminWebinarsStatsCoverage :stats="props.stats" />
    </template>

    <template v-else>
      <div class="grid items-end gap-5 py-1 xl:grid-cols-[minmax(0,24rem)_minmax(0,1fr)] xl:gap-9">
        <AdminWebinarsStatsSessionLead :stats="props.stats" :state="state" :is-standalone="props.isStandalone" :gap="presenceGap" />
        <AdminWebinarsStatsRuler :items="ruler" />
      </div>

      <UiAlert v-if="state === 'missing' && teams" intent="warning" :title="t(s('session.importTitle'))" :message="t(s('session.importText'))">
        <template #actions>
          <UiButton variant="secondary" size="sm" icon="upload" @click="emit('import-report')">{{ t(s('session.importAction')) }}</UiButton>
        </template>
      </UiAlert>

      <div class="grid gap-5 xl:grid-cols-[minmax(0,1.5fr)_minmax(0,1fr)]">
        <AdminWebinarsPanel :title="t(s('session.connections'))">
          <p class="mb-3 text-sm text-text-muted">{{ t(s('session.connectionsHelp'), { zone: zoneLabel(st.timezone) }) }}</p>
          <AdminWebinarsStatsConnectionsChart v-if="st.connections?.length" :connections="st.connections" :peak="st.peak" :timezone="st.timezone" />
          <AdminWebinarsStatsPlaceholder v-else :kind="connectionsWaiting.kind" :text="connectionsWaiting.text" />
        </AdminWebinarsPanel>
        <AdminWebinarsPanel :title="t(s('session.duration'))">
          <AdminBreakdown
            v-if="st.duration_buckets"
            :title="durationLead"
            :note="t(s('session.durationHelp'), { duration: nf.format(st.duration_minutes) })"
            :slices="durationSlices"
          />
          <AdminWebinarsStatsPlaceholder v-else :kind="waiting.kind" :text="waiting.text" />
        </AdminWebinarsPanel>
      </div>

      <div class="grid gap-5 xl:grid-cols-2">
        <AdminWebinarsPanel :title="t(s('pace.title'))">
          <p class="mb-3 text-sm text-text-muted">{{ t(s('pace.helpSession')) }}</p>
          <AdminWebinarsStatsPaceChart :lines="paceLines" :marks="st.pace_marks" :summary="paceSummary" :height="240" />
        </AdminWebinarsPanel>
        <AdminWebinarsPanel :title="t(s('session.presenceByProfile'))">
          <p class="mb-3 text-sm text-text-muted">{{ t(s('session.presenceByProfileHelp')) }}</p>
          <AdminWebinarsStatsBars v-if="presenceRows.length" :rows="presenceRows" :label="t(s('session.presenceByProfile'))" />
          <AdminWebinarsStatsPlaceholder v-else :kind="waiting.kind" :text="waiting.text" />
        </AdminWebinarsPanel>
      </div>

      <AdminWebinarsStatsProfileBlocks
        :profile="st.profile"
        :organization-columns="[t(s('organizations.registrants')), st.present !== null ? t(s('organizations.present')) : null]"
      />
    </template>
  </div>
</template>
