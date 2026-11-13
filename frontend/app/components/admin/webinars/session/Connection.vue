<script setup lang="ts">
import type { WebinarSessionDetail } from '~/types/admin-webinars'
import type { TimeZoneName } from '~/types/shared'

/**
 * « Connexion » : où en est la réunion. Zoom : à jour, en file, en échec (avec
 * relance et retour à l'heure que Zoom garde), terminée. Teams : le lien caché
 * au public, ou le formulaire externe.
 */
interface Props {
  session: WebinarSessionDetail
  timezone: TimeZoneName
  /** Geste en cours : `relaunch`, `revert`, `host`. */
  busy?: string | null
  registrantsLink: string
}

const props = withDefaults(defineProps<Props>(), { busy: null })
const emit = defineEmits<{ relaunch: []; revert: []; host: []; 'change-teams': [] }>()

const { t } = useI18n()
const dt = useDateTime()
const k = (key: string, params: Record<string, unknown> = {}, plural?: number): string =>
  plural === undefined ? t(`admin.webinars.space.connection.${key}`, params) : t(`admin.webinars.space.connection.${key}`, params, plural)

const c = computed(() => props.session.connection)
const time = (iso: string | null): string => dt.time(iso, props.timezone)
const withZone = (iso: string | null): string => dt.timeWithZone(iso, props.timezone)
const zone = computed(() => dt.zoneLabel(props.timezone))

const tag = computed<{ label: string; tone: string }>(() => {
  const conn = c.value
  if (conn.provider === 'teams') {
    return conn.teams_join_url
      ? { label: k('tag.teams'), tone: 'border-neutral-border bg-neutral-surface text-neutral' }
      : { label: k('tag.teamsMissing'), tone: 'border-warning-border bg-warning-surface text-warning' }
  }
  switch (conn.sync) {
    case 'queued':
      return { label: k('tag.queued'), tone: 'border-warning-border bg-warning-surface text-warning' }
    case 'failed':
      return { label: k('tag.failed'), tone: 'border-danger-border bg-danger-surface text-danger' }
    case 'missing':
      return { label: k('tag.missing'), tone: 'border-warning-border bg-warning-surface text-warning' }
    case 'ended':
      return { label: k('tag.ended'), tone: 'border-neutral-border bg-neutral-surface text-neutral' }
    default:
      return { label: k('tag.synced'), tone: 'border-success-border bg-success-surface text-success' }
  }
})

const reminders = computed(() => {
  const conn = c.value
  if (conn.provider !== 'zoom' || !conn.reminders.length) return null
  const fmt = (iso: string): string =>
    k('reminderAt', { day: new Intl.DateTimeFormat(dt.intlLocale.value, { weekday: 'short', day: 'numeric', month: 'short', timeZone: props.timezone }).format(new Date(iso)), time: time(iso) })
  return k('reminders', { list: conn.reminders.map(fmt).join(k('and')), zone: zone.value })
})
const shortUrl = (url: string): string => url.replace(/^https?:\/\//, '')
</script>

<template>
  <AdminWebinarsPanel :title="k('title')">
    <template #actions>
      <span class="inline-flex items-center rounded-sm border px-2 py-0.5 text-[0.6875rem] font-bold tracking-(--tracking-caps) uppercase" :class="tag.tone">{{ tag.label }}</span>
    </template>

    <div class="grid gap-3.5 text-sm">
      <template v-if="c.provider === 'zoom'">
        <p v-if="c.sync === 'ended'"><b>{{ k('ended', { time: withZone(c.ended_at) }) }}</b> {{ k('endedHint') }}</p>
        <p v-else-if="c.sync === 'synced'"><b>{{ k('synced') }}</b> {{ k('syncedHint', { time: withZone(c.checked_at) }) }}</p>
        <p v-else-if="c.sync === 'queued'">
          <b>{{ k(c.requested_start ? 'queued' : 'queuedCreate') }}</b>
          {{ c.requested_start ? k('queuedHint', { start: time(c.requested_start), at: withZone(c.requested_at) }) : k('queuedCreateHint') }}
        </p>
        <p v-else-if="c.sync === 'failed'" class="text-danger">
          <b>{{ k(c.requested_start ? 'failed' : 'failedCreate') }}</b>
          {{
            c.requested_start && c.remote_start
              ? k('failedHint', { start: time(c.requested_start), remote: time(c.remote_start), count: c.attempts, at: withZone(c.last_attempt_at) }, c.attempts)
              : k('failedCreateHint', { count: c.attempts, at: withZone(c.last_attempt_at) }, c.attempts)
          }}
        </p>
        <p v-else><b>{{ k('missing') }}</b> {{ k('missingHint') }}</p>

        <dl v-if="c.meeting_number || c.links.sent" class="grid gap-y-1 sm:grid-cols-[minmax(0,8.5rem)_minmax(0,1fr)] sm:gap-x-4 sm:gap-y-2">
          <template v-if="c.meeting_number">
            <dt class="font-semibold text-text-muted">{{ k('meeting') }}</dt>
            <dd class="font-mono tabular-nums">{{ k('meetingId', { id: c.meeting_number }) }}</dd>
          </template>
          <template v-if="c.links.sent">
            <dt class="font-semibold text-text-muted">{{ k('links') }}</dt>
            <dd>
              {{ k('linksSent', { sent: c.links.sent, delivered: c.links.delivered }) }}<template v-if="c.links.failed">{{ k('separator') }}<NuxtLink :to="props.registrantsLink" class="font-semibold text-danger underline underline-offset-2">{{ k('linksFailed', { count: c.links.failed }, c.links.failed) }}</NuxtLink></template>
            </dd>
          </template>
          <template v-if="reminders">
            <dt class="font-semibold text-text-muted">{{ k('remindersTerm') }}</dt>
            <dd>{{ reminders }}</dd>
          </template>
        </dl>

        <div v-if="c.sync === 'failed' || c.sync === 'missing'" class="flex flex-wrap items-center gap-2.5">
          <UiButton size="sm" icon="refresh" class="max-lg:min-h-(--target-min)" :loading="props.busy === 'relaunch'" @click="emit('relaunch')">
            {{ k(c.sync === 'missing' ? 'create' : 'relaunch') }}
          </UiButton>
          <UiButton v-if="c.remote_start" size="sm" variant="secondary" class="max-lg:min-h-(--target-min)" :loading="props.busy === 'revert'" @click="emit('revert')">
            {{ k('revert', { time: time(c.remote_start) }) }}
          </UiButton>
        </div>
        <details v-if="c.failure_detail" class="text-sm">
          <summary class="inline-flex min-h-(--target-min) cursor-pointer items-center font-semibold text-accent">{{ k('technical') }}</summary>
          <p class="rounded-md bg-surface-sunken p-3 font-mono text-xs break-all">{{ c.failure_detail }}</p>
        </details>
        <div v-if="c.sync === 'synced' || c.sync === 'queued'">
          <UiButton size="sm" variant="secondary" icon="external-link" class="max-lg:min-h-(--target-min)" :loading="props.busy === 'host'" @click="emit('host')">{{ k('host') }}</UiButton>
        </div>
      </template>

      <template v-else>
        <p v-if="c.teams_mode === 'gateway'"><b>{{ k('teamsHidden') }}</b> {{ k('teamsHiddenHint') }}</p>
        <dl class="grid gap-y-1 sm:grid-cols-[minmax(0,8.5rem)_minmax(0,1fr)] sm:gap-x-4 sm:gap-y-2">
          <dt class="font-semibold text-text-muted">{{ k('teamsLink') }}</dt>
          <dd class="flex min-w-0 flex-wrap items-center gap-2">
            <template v-if="c.teams_join_url">
              <span class="min-w-0 truncate font-mono text-xs" :title="c.teams_join_url">{{ shortUrl(c.teams_join_url) }}</span>
              <UiCopyButton :text="c.teams_join_url" :label="k('copy')" :label-copied="k('copied')" variant="ghost" size="sm" />
            </template>
            <span v-else class="text-warning">{{ k('teamsNone') }}</span>
          </dd>
          <template v-if="c.teams_mode === 'gateway'">
            <dt class="font-semibold text-text-muted">{{ k('gatewayLinks') }}</dt>
            <dd>{{ k('gatewaySent', { sent: c.links_sent, joined: c.joined_page }, c.joined_page) }}</dd>
          </template>
          <template v-else>
            <dt class="font-semibold text-text-muted">{{ k('registration') }}</dt>
            <dd>
              {{ k('external') }}
              <span v-if="c.teams_registration_url" class="block font-mono text-xs break-all">{{ shortUrl(c.teams_registration_url) }}</span>
              {{ k('externalHint') }}
            </dd>
          </template>
        </dl>
        <div>
          <UiButton size="sm" variant="secondary" class="max-lg:min-h-(--target-min)" @click="emit('change-teams')">{{ k(c.teams_join_url ? 'changeTeams' : 'setTeams') }}</UiButton>
        </div>
      </template>
    </div>
  </AdminWebinarsPanel>
</template>
