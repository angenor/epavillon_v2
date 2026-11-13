<script setup lang="ts">
import type { WebinarDetail, WebinarSessionDetail, WebinarSessionRow } from '~/types/admin-webinars'

/** « Prochaine séance », dessin du panneau de la régie : bande, vignette, heure en grand, visages, jauge, gestes. */
interface Props {
  detail: WebinarDetail
  row: WebinarSessionRow
  /** La fiche de la séance : visages et état de la réunion ; nulle pendant son chargement. */
  session: WebinarSessionDetail | null
  nowMs: number
  hostBusy?: boolean
}

const props = withDefaults(defineProps<Props>(), { hostBusy: false })
const emit = defineEmits<{ host: [] }>()

const { t } = useI18n()
const { tr } = useI18nText()
const dt = useDateTime()
const localePath = useLocalePath()
const k = (key: string, params: Record<string, unknown> = {}, plural?: number): string =>
  plural === undefined ? t(`admin.webinars.space.next.${key}`, params) : t(`admin.webinars.space.next.${key}`, params, plural)

const tz = computed(() => props.detail.timezone)
const days = computed(() => {
  const target = Date.parse(`${dayKeyInZone(props.row.starts_at, tz.value)}T00:00:00Z`)
  const today = Date.parse(`${dayKeyInZone(props.nowMs, tz.value)}T00:00:00Z`)
  return Math.round((target - today) / 86_400_000)
})
const band = computed(() => {
  const day = new Intl.DateTimeFormat(dt.intlLocale.value, { weekday: 'short', day: 'numeric', month: 'short', timeZone: tz.value }).format(new Date(props.row.starts_at))
  if (days.value <= 0) return k('today', { day })
  return k('inDays', { day, count: days.value }, days.value)
})
const until = computed(() => k('until', { end: dt.time(props.row.ends_at, tz.value), zone: dt.zoneLabel(tz.value) }))
const cover = computed(() => props.detail.banner)
const link = computed(() => localePath(`/admin/webinaires/${props.detail.event_id}/seances/${props.row.session_id}`))
const isZoom = computed(() => props.row.provider === 'zoom')
const hostReady = computed(() => props.session?.connection.provider === 'zoom' && ['synced', 'queued'].includes(props.session.connection.sync))
</script>

<template>
  <section class="overflow-hidden rounded-lg border border-border-subtle bg-surface-raised shadow-sm" aria-labelledby="webinar-next">
    <div class="flex flex-wrap items-center gap-x-4 gap-y-1 bg-accent-surface px-4 py-2.5 font-condensed text-[1.05rem] font-bold tracking-[0.05em] text-accent uppercase sm:px-5">
      <h2 id="webinar-next">{{ k('title') }}</h2>
      <span class="ml-auto font-semibold text-text-secondary">{{ band }}</span>
    </div>

    <div class="grid gap-5 p-4 sm:p-5 md:grid-cols-[13.75rem_minmax(0,1fr)]">
      <div class="hidden aspect-video overflow-hidden rounded-md bg-surface-sunken md:block">
        <img v-if="cover" :src="cover.sources.thumb?.url ?? cover.url" :alt="tr(cover.alt_text)" class="size-full object-cover">
      </div>
      <div class="min-w-0">
        <p class="font-condensed">
          <b class="text-[2.4rem] leading-[0.9] font-bold tabular-nums">{{ dt.time(props.row.starts_at, tz) }}</b>
          <span class="ml-2 text-base font-semibold tracking-[0.04em] text-text-secondary uppercase">{{ until }}</span>
        </p>
        <h3 class="mt-2 font-condensed text-[1.6rem] leading-[1.1] font-semibold text-balance" :class="!props.row.title && 'text-text-muted italic'">
          {{ props.row.title ? tr(props.row.title) : t('admin.webinars.space.slot.untitled') }}
        </h3>
        <AdminWebinarsSpeakersFaces v-if="props.session" class="mt-2" :speakers="props.session.speakers" :max="5" />
        <UiSkeletonLoader v-else class="mt-2" variant="text" width="12rem" />
        <UiCapacityMeter class="mt-3 max-w-md" :registered="props.row.registrations" :capacity="props.detail.capacity" :waitlist-enabled="props.detail.waitlist_enabled" />
      </div>
    </div>

    <div class="flex flex-wrap items-center gap-2.5 px-4 pb-4 sm:px-5 sm:pb-5">
      <UiButton :to="link">{{ k('open') }}</UiButton>
      <AdminWebinarsMailingsWriteButton :event-id="props.detail.event_id" :session-id="props.row.session_id" variant="secondary" />
      <UiButton v-if="isZoom" variant="ghost" icon="external-link" :loading="props.hostBusy" :disabled="!hostReady" @click="emit('host')">{{ k('host') }}</UiButton>
    </div>
  </section>
</template>
