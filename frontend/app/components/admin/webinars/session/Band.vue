<script setup lang="ts">
import type { WebinarDetail, WebinarSessionDetail } from '~/types/admin-webinars'

/**
 * Le bandeau d'une séance de cycle ou d'un ponctuel : date en titre (ou le titre
 * du ponctuel), date complète avec fuseau, plateforme, état, et le chiffre qui
 * compte à ce moment (J-14, taux de présence, « ? » sans rapport Teams).
 */
interface Props {
  webinar: WebinarDetail
  session: WebinarSessionDetail
  nowMs: number
}

const props = defineProps<Props>()
const { t, locale } = useI18n()
const { tr } = useI18nText()
const dt = useDateTime()
const localePath = useLocalePath()
const k = (key: string, params: Record<string, unknown> = {}, plural?: number): string =>
  plural === undefined ? t(`admin.webinars.space.band.${key}`, params) : t(`admin.webinars.space.band.${key}`, params, plural)
const nf = computed(() => new Intl.NumberFormat(locale.value))

const s = computed(() => props.session)
const tz = computed(() => s.value.timezone)
const isStandalone = computed(() => s.value.webinar_kind === 'standalone')

const fullDate = computed(() => {
  const day = new Intl.DateTimeFormat(dt.intlLocale.value, { weekday: 'long', day: 'numeric', month: 'long', year: 'numeric', timeZone: tz.value }).format(new Date(s.value.starts_at))
  return k('when', { day: day.charAt(0).toLocaleUpperCase(locale.value) + day.slice(1), range: dt.timeRange(s.value.starts_at, s.value.ends_at, tz.value) })
})
const shortDay = computed(() => journalShortDay(s.value.starts_at, tz.value, dt.intlLocale.value))

const titleParts = computed(() => {
  if (!isStandalone.value) return { title: k('sessionOf'), accent: shortDay.value }
  const words = tr(props.webinar.title).split(' ')
  const cut = words.length > 3 ? words.length - 2 : Math.max(1, words.length - 1)
  return { title: words.slice(0, cut).join(' '), accent: words.slice(cut).join(' ') }
})

const provider = computed(() => {
  const c = s.value.connection
  return c.provider === 'zoom' ? t('admin.webinars.space.provider.zoom') : t(`admin.webinars.space.provider.teams_${c.teams_mode}`)
})
const external = computed(() => s.value.connection.provider === 'teams' && s.value.connection.teams_mode === 'external')

const days = computed(() => {
  const target = Date.parse(`${dayKeyInZone(s.value.starts_at, tz.value)}T00:00:00Z`)
  const today = Date.parse(`${dayKeyInZone(props.nowMs, tz.value)}T00:00:00Z`)
  return Math.round((target - today) / 86_400_000)
})

const figure = computed<{ value: string; label: string } | null>(() => {
  const phase = s.value.phase
  if (phase === 'removed' || phase === 'cancelled') return null
  if (phase === 'held' || Date.parse(s.value.ends_at) <= props.nowMs) {
    const present = s.value.attendance.present
    if (present !== null && s.value.registrations > 0) {
      return { value: t('common.formats.percent', { value: nf.value.format(Math.round((present / s.value.registrations) * 100)) }), label: k('presentRate') }
    }
    return { value: '?', label: k('presenceUnknown') }
  }
  const value = days.value > 0 ? k('daysLeft', { count: days.value }) : k('today')
  if (external.value) return { value, label: k('external') }
  const count = nf.value.format(s.value.registrations)
  return { value, label: s.value.capacity !== null ? k('registrationsOf', { count, capacity: nf.value.format(s.value.capacity) }) : k('registrations', { count }, s.value.registrations) }
})

const cycleLink = computed(() => localePath(`/admin/webinaires/${s.value.event_id}`))
const status = computed(() => {
  const value = props.webinar.status
  const key = value === 'announced' || value === 'ongoing' ? 'published' : value === 'completed' || value === 'cancelled' || value === 'suspended' ? value : 'draft'
  return t(`admin.webinars.space.status.${key}`)
})
</script>

<template>
  <AdminWebinarsBand
    :title="titleParts.title"
    :accent="titleParts.accent"
    :subject="isStandalone ? undefined : (s.title ? tr(s.title) : t('admin.webinars.space.slot.untitled'))"
    :figure="figure?.value ?? null"
    :figure-label="figure?.label ?? null"
  >
    <template #kicker>
      <template v-if="isStandalone">{{ k(props.webinar.is_listed ? 'standalone' : 'standaloneUnlisted') }}</template>
      <template v-else>
        <NuxtLink :to="cycleLink" class="text-text-on-inverse underline-offset-2 hover:underline">{{ tr(props.webinar.title) }}</NuxtLink>
        <template v-if="s.rank">{{ k('rank', { rank: s.rank, count: s.session_count }) }}</template>
      </template>
    </template>
    <template #meta>
      <span class="inline-flex items-center gap-1.5"><UiIcon name="calendar" size="1rem" />{{ fullDate }}</span>
      <span class="inline-flex items-center gap-1.5"><UiIcon name="video" size="1rem" />{{ provider }}</span>
      <AdminWebinarsSessionsPhaseBadge v-if="!isStandalone" :phase="s.phase" />
      <span v-else class="inline-flex items-center rounded-sm bg-surface-raised px-2 py-0.5 text-[0.6875rem] font-bold tracking-(--tracking-caps) text-text uppercase">{{ status }}</span>
    </template>
    <template #end><slot name="end" /></template>
  </AdminWebinarsBand>
</template>
