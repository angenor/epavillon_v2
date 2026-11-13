<script setup lang="ts">
import type { WebinarAlert, WebinarAlertKind } from '~/types/admin-webinars'

/**
 * « À surveiller » : ce qui demande un geste, chacun avec le sien. La relance
 * Zoom se fait sur place (`relaunch`) ; le reste mène à la séance concernée.
 */
interface Props {
  alerts: WebinarAlert[]
  /** Séance dont la relance est en cours. */
  busySessionId?: string | null
  title?: string | null
}

const props = withDefaults(defineProps<Props>(), { busySessionId: null, title: null })
const emit = defineEmits<{ relaunch: [alert: WebinarAlert] }>()

const { t } = useI18n()
const { tr } = useI18nText()
const dt = useDateTime()
const localePath = useLocalePath()
const k = (key: string, params: Record<string, unknown> = {}, plural?: number): string =>
  plural === undefined ? t(`admin.webinars.list.alerts.${key}`, params) : t(`admin.webinars.list.alerts.${key}`, params, plural)

const ICONS: Record<WebinarAlertKind, string> = {
  meeting_failed: 'warning',
  meeting_queued: 'clock',
  attendance_report_missing: 'document',
  links_failed: 'mail',
  speaker_photo_missing: 'users',
  speaker_link_pending: 'mail',
}

/** Onglet de la séance qui règle l'alerte ; `null` : la fiche elle-même. */
const TABS: Partial<Record<WebinarAlertKind, string>> = {
  links_failed: 'inscrits',
  speaker_photo_missing: 'panelistes',
  speaker_link_pending: 'panelistes',
}

function subject(alert: WebinarAlert): string {
  const title = tr(alert.webinar_title)
  if (!alert.session_starts_at) return title
  const day = new Intl.DateTimeFormat(dt.intlLocale.value, { day: 'numeric', month: 'short', timeZone: alert.timezone }).format(
    new Date(alert.session_starts_at),
  )
  return k('subject', { title, date: day })
}

function text(alert: WebinarAlert): string {
  const name = alert.person_name ?? k('someone')
  switch (alert.kind) {
    case 'meeting_failed':
      return alert.at
        ? k('meeting_failed', { count: alert.count, time: dt.timeWithZone(alert.at, alert.timezone) }, alert.count)
        : k('meeting_failedBare')
    case 'meeting_queued':
      return k('meeting_queued', { count: alert.count }, alert.count)
    case 'links_failed':
      return k('links_failed', { count: alert.count }, alert.count)
    case 'speaker_photo_missing':
    case 'speaker_link_pending':
      return k(alert.kind, { name })
    default:
      return k(alert.kind)
  }
}

function link(alert: WebinarAlert): string {
  const base = `/admin/webinaires/${alert.event_id}`
  if (!alert.session_id) return localePath(base)
  const tab = TABS[alert.kind]
  return localePath(`${base}/seances/${alert.session_id}${tab ? `?onglet=${tab}` : ''}`)
}

/** L'échec d'abord, ce qui attend un geste ensuite, les compléments en dernier. */
const ORDER: WebinarAlertKind[] = ['meeting_failed', 'attendance_report_missing', 'links_failed', 'meeting_queued', 'speaker_link_pending', 'speaker_photo_missing']

const rows = computed(() =>
  [...props.alerts].sort((a, b) => ORDER.indexOf(a.kind) - ORDER.indexOf(b.kind)).map((alert, index) => ({
    key: `${alert.kind}:${alert.session_id ?? alert.event_id}:${index}`,
    alert,
    icon: ICONS[alert.kind],
    isFailure: alert.kind === 'meeting_failed',
    subject: subject(alert),
    text: text(alert),
    action: alert.kind === 'meeting_failed' && alert.session_id ? null : alert.kind === 'attendance_report_missing' ? k('actions.import') : k('actions.view'),
    to: link(alert),
  })),
)
</script>

<template>
  <AdminWebinarsPanel :title="props.title ?? k('title')" :count="rows.length ? String(rows.length) : null" flush>
    <p v-if="!rows.length" class="px-4 py-4 text-sm text-text-muted sm:px-5">{{ k('empty') }}</p>
    <ul v-else class="m-0 list-none px-4 pb-2 sm:px-5">
      <li
        v-for="row in rows"
        :key="row.key"
        class="flex gap-2.5 border-b border-dashed border-border-subtle py-3 text-[0.86rem] leading-[1.45] last:border-b-0"
      >
        <UiIcon :name="row.icon" size="1rem" class="mt-0.5 shrink-0" :class="row.isFailure ? 'text-danger' : 'text-warning'" />
        <span class="min-w-0">
          <i18n-t keypath="admin.webinars.list.alerts.line" tag="span" scope="global">
            <template #subject><b class="font-semibold">{{ row.subject }}</b></template>
            <template #text>{{ row.text }}</template>
          </i18n-t>
          {{ ' ' }}
          <button
            v-if="!row.action"
            type="button"
            class="hit relative cursor-pointer font-semibold text-accent underline underline-offset-2 hover:decoration-2 disabled:cursor-wait disabled:opacity-60"
            :disabled="props.busySessionId === row.alert.session_id"
            :aria-busy="props.busySessionId === row.alert.session_id ? 'true' : undefined"
            @click="emit('relaunch', row.alert)"
          >
            {{ k('actions.relaunch') }}
          </button>
          <NuxtLink v-else :to="row.to" class="hit relative font-semibold text-accent underline underline-offset-2 hover:decoration-2">
            {{ row.action }}
          </NuxtLink>
        </span>
      </li>
    </ul>
  </AdminWebinarsPanel>
</template>

<style scoped>
/* Lien dans la phrase, comme la maquette ; la zone de clic atteint quand même 44 px. */
.hit::after {
  content: '';
  position: absolute;
  inset: calc((var(--target-min) - 100%) / -2) -0.5rem;
}
</style>
