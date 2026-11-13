<script setup lang="ts">
import type { WebinarDetail, WebinarSessionDetail } from '~/types/admin-webinars'

/** Le contenu des onglets d'une séance : partagé par la fiche d'une séance de cycle et l'espace d'un ponctuel. */
interface Props {
  webinar: WebinarDetail
  session: WebinarSessionDetail
  tab: string
  nowMs: number
  tabLink: (tab: string) => string
  cycleStatsLink: string | null
  importNonce?: number
}

const props = withDefaults(defineProps<Props>(), { importNonce: 0 })
const emit = defineEmits<{ changed: []; 'import-report': [] }>()
const { t } = useI18n()
const { tr } = useI18nText()
const dt = useDateTime()
const k = (key: string, params: Record<string, unknown> = {}): string => t(`admin.webinars.space.${key}`, params)

const isStandalone = computed(() => props.session.webinar_kind === 'standalone')
const subject = computed(() => (props.session.title ? tr(props.session.title) : k('slot.untitled')))
const sessionLabel = computed(() => k('speakers.sessionLabel', { date: journalShortDay(props.session.starts_at, props.session.timezone, dt.intlLocale.value), title: subject.value }))
const registrationUrl = computed(() => (props.session.connection.provider === 'teams' ? props.session.connection.teams_registration_url : null))
const durationMinutes = computed(() => Math.round((Date.parse(props.session.ends_at) - Date.parse(props.session.starts_at)) / 60_000))
</script>

<template>
  <AdminWebinarsSessionOverview
    v-if="props.tab === 'apercu'"
    :webinar="props.webinar"
    :session="props.session"
    :now-ms="props.nowMs"
    :tab-link="props.tabLink"
    :cycle-stats-link="props.cycleStatsLink"
    :import-nonce="props.importNonce"
    @changed="emit('changed')"
  />
  <div v-else-if="props.tab === 'contenu'" class="grid gap-6">
    <AdminWebinarsContentSession
      :session-id="props.session.session_id"
      :webinar="props.webinar"
      :starts-at="props.session.starts_at"
      :ends-at="props.session.ends_at"
      @saved="emit('changed')"
    />
    <AdminWebinarsContentWebinar v-if="isStandalone" :detail="props.webinar" :parts="['partners', 'settings']" @saved="emit('changed')" />
  </div>
  <AdminWebinarsSessionSpeakers
    v-else-if="props.tab === 'panelistes'"
    :session-id="props.session.session_id"
    :provider="props.session.connection.provider"
    :timezone="props.session.timezone"
    :title="k(isStandalone ? 'speakers.standaloneTitle' : 'speakers.sessionTitle')"
    :subject="subject"
    :session-label="sessionLabel"
    @changed="emit('changed')"
  />
  <AdminWebinarsSessionRegistrants
    v-else-if="props.tab === 'inscrits'"
    :session-id="props.session.session_id"
    :timezone="props.session.timezone"
    :duration-minutes="durationMinutes"
    :registration-url="registrationUrl"
  />
  <AdminWebinarsSessionStats
    v-else-if="props.tab === 'stats'"
    :session-id="props.session.session_id"
    :cycle-link="props.cycleStatsLink"
    :is-standalone="isStandalone"
    @import-report="emit('import-report')"
  />
  <AdminWebinarsMailingsPanel
    v-else-if="props.tab === 'courriels'"
    :event-id="props.webinar.event_id"
    :session-id="props.session.session_id"
    :title="k(isStandalone ? 'mailings.titleStandalone' : 'mailings.titleSession')"
    :note="isStandalone ? null : k('mailings.sessionNote')"
  />
</template>
