<script setup lang="ts">
import type { WebinarKind, WebinarOccurrence, WebinarRecurrence, WebinarSchedule } from '~/types/admin-webinars'
import type { IsoDate, TimeZoneName } from '~/types/shared'
import { dstShift, endLocalTime, equivalentTimes, REFERENCE_ZONES } from '~/utils/webinar-rule'

interface Props {
  kind: WebinarKind
  schedule: WebinarSchedule
  occurrences: WebinarOccurrence[]
  loading?: boolean
  startValid: boolean
}

const props = defineProps<Props>()
const rule = defineModel<WebinarRecurrence>('rule', { required: true })
const singleDate = defineModel<IsoDate>('singleDate', { required: true })
const localStart = defineModel<string>('localStart', { required: true })
const duration = defineModel<number>('duration', { required: true })
const timezone = defineModel<TimeZoneName>('timezone', { required: true })
const removed = defineModel<IsoDate[]>('removed', { required: true })

const { t } = useI18n()
const dt = useDateTime()
const k = (key: string, params: Record<string, unknown> = {}): string => t(`admin.webinars.create.calendar.${key}`, params)

const WEBINAR_ZONES: TimeZoneName[] = ['Europe/Paris', 'Africa/Dakar', 'America/Montreal', 'Africa/Kinshasa', 'Indian/Mauritius']
const city = (zone: TimeZoneName): string => k(`cities.${zone}`)
const zoneLabel = computed(() => dt.zoneLabel(timezone.value, city(timezone.value)))
const zoneOptions = computed(() =>
  WEBINAR_ZONES.map((zone) => ({ value: zone, label: k('zoneOption', { zone, label: dt.zoneLabel(zone, city(zone)) }) })),
)
const durationOptions = computed(() => [60, 90, 120].map((count) => ({ value: String(count), label: k('durationOption', { count }) })))

const endTime = computed(() => (props.startValid ? endLocalTime(localStart.value, duration.value) : ''))

const shortDay = computed(() => new Intl.DateTimeFormat(dt.intlLocale.value, { weekday: 'short', day: 'numeric', month: 'short', timeZone: 'UTC' }))
const firstActive = computed(() =>
  props.occurrences.find((occurrence) => occurrence.starts_at && !occurrence.is_removed && !removed.value.includes(occurrence.original_date)),
)
const hourLabel = (time: string): string => time.replace(/^0(\d)/, '$1')

/** « Soit 9:00 à Dakar, 10:00 à Kinshasa, 4:00 à Montréal, en hiver. » : lu à la première séance. */
const equivalence = computed(() => {
  const instant = firstActive.value?.starts_at
  if (!instant) return ''
  const zones = REFERENCE_ZONES.filter((zone) => zone !== timezone.value)
  const list = equivalentTimes(instant, zones, timezone.value)
    .map((entry) => {
      const key = entry.day_offset === -1 ? 'previousDay' : entry.day_offset === 1 ? 'nextDay' : 'equivalentAt'
      return k(key, { time: hourLabel(entry.local_time), city: city(entry.timezone) })
    })
    .join(', ')
  const year = instant.slice(0, 4)
  const winter = dt.zoneOffset(timezone.value, `${year}-01-15T12:00:00Z`)
  const summer = dt.zoneOffset(timezone.value, `${year}-07-15T12:00:00Z`)
  if (winter === summer) return k('equivalent', { list })
  const season = dt.zoneOffset(timezone.value, instant) === winter ? k('winter') : k('summer')
  return k('equivalentSeason', { list, season })
})

/** Un passage à l'heure d'été d'un côté seulement déplace l'heure vue d'ailleurs. */
const shift = computed(() => {
  if (props.kind !== 'cycle' || !props.startValid) return ''
  const dates = REFERENCE_ZONES.flatMap((zone) => dstShift(props.schedule, zone, removed.value)?.local_date ?? [])
  const first = dates.sort()[0]
  return first ? k('dstShift', { date: shortDay.value.format(Date.parse(`${first}T00:00:00Z`)) }) : ''
})
const zoneHint = computed(() => [equivalence.value, shift.value].filter(Boolean).join(' '))
</script>

<template>
  <AdminWebinarsPanel :title="k('title')" :count="k('count')">
    <div class="grid gap-5">
      <AdminWebinarsCreateRule v-if="props.kind === 'cycle'" v-model="rule" />

      <div class="grid gap-4 min-[560px]:grid-cols-2 min-[960px]:grid-cols-4">
        <UiDatePicker v-if="props.kind === 'standalone'" v-model="singleDate" :label="k('date')" required />
        <UiInput
          v-model="localStart"
          :label="k('start')"
          inputmode="numeric"
          :maxlength="5"
          required
          :hint="props.startValid ? undefined : k('startHint')"
          :error="localStart && !props.startValid ? k('startInvalid') : undefined"
        />
        <UiSelect
          :model-value="String(duration)"
          :options="durationOptions"
          :label="k('duration')"
          :hint="endTime ? k('endsAt', { time: endTime }) : undefined"
          required
          @update:model-value="duration = Number($event)"
        />
        <div class="min-[960px]:col-span-2">
          <UiSelect
            :model-value="timezone"
            :options="zoneOptions"
            :label="k('timezone')"
            :hint="zoneHint || undefined"
            required
            @update:model-value="timezone = $event"
          />
        </div>
      </div>

      <AdminWebinarsCreatePreview
        v-if="props.kind === 'cycle'"
        v-model:removed="removed"
        :occurrences="props.occurrences"
        :timezone="timezone"
        :zone-label="zoneLabel"
        :loading="props.loading"
      />
    </div>
  </AdminWebinarsPanel>
</template>
