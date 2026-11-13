<script setup lang="ts">
import type { WebinarDetail, WebinarSessionRow } from '~/types/admin-webinars'
import type { IsoDate, TimeZoneName } from '~/types/shared'
import { dstShift, endLocalTime, equivalentTimes, REFERENCE_ZONES } from '~/utils/webinar-rule'

/** « Règle du cycle » : rythme, horaire, l'heure vue d'ailleurs, le passage à l'heure d'été, la plateforme. */
interface Props {
  detail: WebinarDetail
  sessions: WebinarSessionRow[]
  removedDates: IsoDate[]
  nowMs: number
}

const props = defineProps<Props>()
const { t, te } = useI18n()
const dt = useDateTime()
const k = (key: string, params: Record<string, unknown> = {}, plural?: number): string =>
  plural === undefined ? t(`admin.webinars.space.${key}`, params) : t(`admin.webinars.space.${key}`, params, plural)

const tz = computed<TimeZoneName>(() => props.detail.timezone)
const city = (zone: TimeZoneName): string => {
  const key = `admin.webinars.space.cities.${zone}`
  return te(key) ? t(key) : timeZoneCityLabel(zone)
}
const hour = (time: string): string => time.replace(/^0(\d)/, '$1')
const civilDate = (date: IsoDate): string =>
  new Intl.DateTimeFormat(dt.intlLocale.value, { day: 'numeric', month: 'short', year: 'numeric', timeZone: 'UTC' }).format(new Date(`${date}T12:00:00Z`))

const range = computed(() => {
  const first = props.sessions[0]?.local_date
  const last = props.sessions.at(-1)?.local_date
  return first && last && first !== last ? k('rule.range', { first: civilDate(first), last: civilDate(last) }) : ''
})

const hours = computed(() => {
  const s = props.detail.schedule
  return k('rule.hours', { start: hour(s.local_start), end: hour(endLocalTime(s.local_start, s.duration_minutes)), zone: dt.zoneLabel(tz.value, city(tz.value)) })
})

const reference = computed(() => props.sessions.find((row) => Date.parse(row.starts_at) > props.nowMs) ?? props.sessions[0] ?? null)

const elsewhere = computed(() => {
  const instant = reference.value?.starts_at
  if (!instant) return null
  const list = equivalentTimes(instant, REFERENCE_ZONES.filter((zone) => zone !== tz.value), tz.value)
    .map((entry) => k(entry.day_offset === 0 ? 'rule.at' : entry.day_offset < 0 ? 'rule.atPrevious' : 'rule.atNext', { time: hour(entry.local_time), city: city(entry.timezone) }))
    .join(', ')
  const year = instant.slice(0, 4)
  const winter = dt.zoneOffset(tz.value, `${year}-01-15T12:00:00Z`)
  const summer = dt.zoneOffset(tz.value, `${year}-07-15T12:00:00Z`)
  const term = winter === summer ? k('rule.elsewhere') : dt.zoneOffset(tz.value, instant) === winter ? k('rule.elsewhereWinter') : k('rule.elsewhereSummer')
  return { term, list }
})

/** Les séances passées ne comptent plus : le changement d'heure annoncé est le prochain. */
const skipped = computed(() => [...props.removedDates, ...props.sessions.filter((row) => Date.parse(row.starts_at) <= props.nowMs).map((row) => row.local_date)])

const shift = computed(() => {
  const shifts = REFERENCE_ZONES.filter((zone) => zone !== tz.value)
    .flatMap((zone) => {
      const found = dstShift(props.detail.schedule, zone, skipped.value)
      return found ? [{ zone, ...found }] : []
    })
    .sort((a, b) => a.local_date.localeCompare(b.local_date))
  const first = shifts[0]
  if (!first) return null
  return k('rule.dst', {
    date: civilDate(first.local_date),
    time: hour(props.detail.schedule.local_start),
    zone: city(tz.value),
    after: hour(first.after),
    city: city(first.zone),
  })
})

const platform = computed(() => {
  const c = props.detail.connection
  const name = c.provider === 'zoom' ? k('provider.zoom') : k(`provider.teams_${c.teams_mode}`)
  return props.detail.capacity !== null ? k('rule.platformSeats', { name, count: props.detail.capacity }) : name
})
</script>

<template>
  <AdminWebinarsPanel :title="k('rule.title')">
    <dl class="grid grid-cols-[minmax(0,7.5rem)_minmax(0,1fr)] gap-x-4 gap-y-2.5 text-sm">
      <dt class="font-semibold text-text-muted">{{ k('rule.rhythm') }}</dt>
      <dd><AdminWebinarsSessionsRuleText :rule="props.detail.schedule.rule" />{{ range }}</dd>
      <dt class="font-semibold text-text-muted">{{ k('rule.schedule') }}</dt>
      <dd>{{ hours }}</dd>
      <template v-if="elsewhere && elsewhere.list">
        <dt class="font-semibold text-text-muted">{{ elsewhere.term }}</dt>
        <dd>{{ elsewhere.list }}</dd>
      </template>
      <template v-if="shift">
        <dt class="font-semibold text-text-muted">{{ k('rule.dstTerm') }}</dt>
        <dd>{{ shift }}</dd>
      </template>
      <dt class="font-semibold text-text-muted">{{ k('rule.platform') }}</dt>
      <dd>{{ platform }}</dd>
    </dl>
  </AdminWebinarsPanel>
</template>
