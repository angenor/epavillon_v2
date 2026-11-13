<script setup lang="ts">
import type { WebinarSessionRow } from '~/types/admin-webinars'
import type { TimeZoneName } from '~/types/shared'
import type { MenuItem } from '~/types/ui'

/** Une séance du cycle, dessin des créneaux de la régie : date en grand, rang, titre, drapeaux, état, gestes. */
interface Props {
  row: WebinarSessionRow
  eventId: string
  timezone: TimeZoneName
  /** La prochaine : liseré d'accent. */
  isNext?: boolean
}

const props = withDefaults(defineProps<Props>(), { isNext: false })
const emit = defineEmits<{ move: []; withdraw: [] }>()

const { t } = useI18n()
const { tr } = useI18nText()
const dt = useDateTime()
const localePath = useLocalePath()
const k = (key: string, params: Record<string, unknown> = {}, plural?: number): string =>
  plural === undefined ? t(`admin.webinars.space.slot.${key}`, params) : t(`admin.webinars.space.slot.${key}`, params, plural)

const r = computed(() => props.row)
const fmt = (options: Intl.DateTimeFormatOptions, iso: string): string =>
  new Intl.DateTimeFormat(dt.intlLocale.value, { ...options, timeZone: props.timezone }).format(new Date(iso))
const day = computed(() => fmt({ day: 'numeric', month: 'short' }, r.value.starts_at))
const when = computed(() => k('when', { weekday: fmt({ weekday: 'short' }, r.value.starts_at), range: dt.timeRange(r.value.starts_at, r.value.ends_at, props.timezone) }))
const movedFrom = computed(() => (r.value.moved_from ? k('movedFrom', { date: fmt({ weekday: 'short', day: 'numeric', month: 'short' }, r.value.moved_from) }) : null))
const isHeld = computed(() => r.value.phase === 'held')
const isClosed = computed(() => isHeld.value || r.value.phase === 'cancelled')

const base = computed(() => `/admin/webinaires/${props.eventId}/seances/${r.value.session_id}`)
const link = (tab?: string): string => localePath(tab ? `${base.value}?onglet=${tab}` : base.value)

type Tone = 'ok' | 'warn' | 'ko' | 'plain'
const TONES: Record<Tone, string> = { ok: 'text-success', warn: 'font-semibold text-warning', ko: 'font-semibold text-danger', plain: 'text-text-secondary' }

const flags = computed(() => {
  const s = r.value
  const list: { tone: Tone; text: string; icon?: string }[] = []
  if (s.provider === 'teams') list.push({ tone: 'plain', icon: 'video', text: k('teams') })
  else if (s.meeting_sync === 'failed') list.push({ tone: 'ko', icon: 'warning', text: k('zoomFailed') })
  else if (s.meeting_sync === 'queued') list.push({ tone: 'warn', icon: 'clock', text: k('zoomQueued') })
  else if (s.meeting_sync === 'missing') list.push({ tone: 'warn', icon: 'warning', text: k('zoomMissing') })
  else list.push({ tone: 'ok', icon: 'check', text: k(isHeld.value ? 'zoom' : 'zoomReady') })

  if (s.present !== null && s.registrations > 0) {
    const rate = Math.round((s.present / s.registrations) * 100)
    list.push({ tone: 'plain', text: k('attended', { count: s.registrations, present: s.present, rate }) })
  } else if (s.registrations > 0) list.push({ tone: 'plain', text: k('registrations', { count: s.registrations }, s.registrations) })
  else if (!s.registrations_open && !isClosed.value) list.push({ tone: 'plain', text: k('notOpen') })

  if (s.attendance_report_missing) list.push({ tone: 'warn', icon: 'document', text: k('reportMissing') })
  if (s.links_failed > 0) list.push({ tone: 'ko', text: k('linksFailed', { count: s.links_failed }, s.links_failed) })
  if (!isClosed.value) {
    if (s.speakers > 0) list.push({ tone: 'plain', text: k('speakers', { count: s.speakers }, s.speakers) })
    else list.push({ tone: 'warn', text: k('noSpeakers') })
    if (s.speaker_links_pending > 0) list.push({ tone: 'warn', text: k('speakerLinks', { count: s.speaker_links_pending }, s.speaker_links_pending) })
  }
  if (s.replay_published) list.push({ tone: 'ok', text: k('replay') })
  return list
})

const showStats = computed(() => isHeld.value)
const menu = computed<MenuItem[]>(() => {
  const items: MenuItem[] = []
  if (!showStats.value) items.push({ value: 'stats', label: k('stats'), icon: 'chart' })
  items.push({ value: 'registrants', label: k('registrantsTab'), icon: 'users' })
  if (!isClosed.value) items.push({ value: 'withdraw', label: k('withdraw'), icon: 'trash', destructive: true, separatorBefore: true })
  return items
})

function onMenu(value: string): void {
  if (value === 'withdraw') emit('withdraw')
  else navigateTo(link(value === 'stats' ? 'stats' : 'inscrits'))
}
</script>

<template>
  <li
    class="grid grid-cols-[4.75rem_minmax(0,1fr)] items-center gap-x-4 gap-y-2.5 border-b border-border-subtle px-4 py-3.5 last:border-b-0 sm:px-5 md:grid-cols-[7rem_minmax(0,1fr)_auto] md:gap-x-5"
    :class="[props.isNext && 'shadow-[inset_4px_0_0_var(--color-accent-solid)]', isHeld && 'bg-surface']"
  >
    <div class="self-start font-condensed uppercase md:self-center">
      <b class="block text-[1.45rem] leading-[0.95] font-bold tabular-nums md:text-[1.8rem]" :class="isHeld ? 'text-text-secondary' : 'text-text'">{{ day }}</b>
      <span class="mt-1 block font-sans text-xs text-text-muted normal-case">{{ when }}</span>
    </div>

    <div class="min-w-0">
      <p v-if="r.rank" class="mb-0.5 text-[0.72rem] font-bold tracking-[0.06em] text-text-muted uppercase">{{ k('rank', { rank: r.rank }) }}</p>
      <h3 class="font-condensed text-[1.2rem] leading-[1.15] font-semibold">
        <NuxtLink
          :to="link()"
          class="underline-offset-[3px] hover:text-accent hover:underline hover:decoration-2"
          :class="r.title ? (isHeld ? 'text-text-secondary' : 'text-text') : 'text-text-muted italic'"
        >
          {{ r.title ? tr(r.title) : k('untitled') }}
        </NuxtLink>
      </h3>
      <p v-if="movedFrom" class="mt-1 text-[0.88rem] text-postponed">{{ movedFrom }}</p>
      <div class="mt-1.5 flex flex-wrap items-center gap-x-3.5 gap-y-1.5 text-[0.8rem]">
        <span v-for="flag in flags" :key="flag.text" class="inline-flex items-center gap-1.5" :class="TONES[flag.tone]">
          <UiIcon v-if="flag.icon" :name="flag.icon" size="0.95rem" class="shrink-0" />
          {{ flag.text }}
        </span>
      </div>
    </div>

    <div class="col-span-full flex flex-wrap items-center gap-2 md:col-span-1 md:justify-end">
      <AdminWebinarsSessionsPhaseBadge :phase="r.phase" />
      <UiButton v-if="r.title" size="sm" variant="secondary" class="max-lg:min-h-(--target-min)" :to="link()">{{ k('open') }}</UiButton>
      <UiButton v-else size="sm" variant="secondary" class="max-lg:min-h-(--target-min)" :to="link('contenu')">{{ k('complete') }}</UiButton>
      <UiButton v-if="showStats" size="sm" variant="ghost" class="max-lg:min-h-(--target-min)" :to="link('stats')">{{ k('stats') }}</UiButton>
      <UiButton v-if="!isClosed" size="sm" variant="ghost" class="max-lg:min-h-(--target-min)" @click="emit('move')">{{ k('move') }}</UiButton>
      <UiContextMenu class="slot-menu" :items="menu" :label="k('menu', { rank: r.rank ?? '' })" align="end" @select="onMenu" />
    </div>
  </li>
</template>

<style scoped>
/* Le menu commun dessine un déclencheur de 32 px : 44 px, comme les créneaux de la régie. */
.slot-menu :deep(button[aria-haspopup='menu']) {
  width: var(--target-min);
  height: var(--target-min);
  border-color: var(--color-border);
}
</style>
