<script setup lang="ts">
import type { WebinarDetail, WebinarSessionDetail } from '~/types/admin-webinars'

/**
 * La vue d'ensemble d'une séance (ou d'un ponctuel) : connexion, présence,
 * replay ; à côté, les panélistes, le journal Zoom et l'accès aux statistiques.
 */
interface Props {
  webinar: WebinarDetail
  session: WebinarSessionDetail
  nowMs: number
  /** Lien d'un onglet de la même fiche. */
  tabLink: (tab: string) => string
  /** Lien des statistiques du cycle ; nul pour un ponctuel. */
  cycleStatsLink: string | null
  importNonce?: number
}

const props = withDefaults(defineProps<Props>(), { importNonce: 0 })
const emit = defineEmits<{ changed: [] }>()

const { t } = useI18n()
const dt = useDateTime()
const api = useApi()
const toast = useToast()
const k = (key: string, params: Record<string, unknown> = {}): string => t(`admin.webinars.space.overview.${key}`, params)

const tz = computed(() => props.session.timezone)
const s = computed(() => props.session)
const busy = ref<string | null>(null)

async function run(key: string, action: () => Promise<unknown>, success: string): Promise<boolean> {
  busy.value = key
  try {
    await action()
    toast.success(success)
    emit('changed')
    return true
  } catch (caught) {
    toast.error(apiErrorMessage(caught, t))
    return false
  } finally {
    busy.value = null
  }
}

const relaunch = (): Promise<boolean> =>
  run('relaunch', () => api.meetings.sync(s.value.session_id, { external_id: null }), t('admin.webinars.space.toast.relaunched'))

function revert(): void {
  const c = s.value.connection
  if (c.provider !== 'zoom' || !c.remote_start) return
  const payload = { local_date: dayKeyInZone(c.remote_start, tz.value), local_start: dt.time(c.remote_start, tz.value), notify_registrants: false }
  void run('revert', () => api.adminWebinars.reschedule(s.value.session_id, payload), t('admin.webinars.space.toast.reverted'))
}

/** L'onglet s'ouvre au clic, avant l'appel : ouvert après, un bloqueur de fenêtres le refuserait. */
async function host(): Promise<void> {
  const popup = window.open('', '_blank')
  busy.value = 'host'
  try {
    const link = await api.meetings.hostLink(s.value.session_id)
    if (popup) {
      popup.opener = null
      popup.location.href = link.url
    } else window.open(link.url, '_blank', 'noopener')
  } catch (caught) {
    popup?.close()
    toast.error(apiErrorMessage(caught, t))
  } finally {
    busy.value = null
  }
}

const teamsOpen = ref(false)
const teamsError = ref<string | null>(null)
const currentTeams = computed(() => (s.value.connection.provider === 'teams' ? s.value.connection.teams_join_url : null))
async function saveTeams(url: string): Promise<void> {
  busy.value = 'teams'
  teamsError.value = null
  try {
    await api.adminWebinars.setTeamsLink(s.value.session_id, { teams_join_url: url })
    toast.success(t('admin.webinars.space.toast.teamsSaved'))
    teamsOpen.value = false
    emit('changed')
  } catch (caught) {
    teamsError.value = apiErrorMessage(caught, t)
  } finally {
    busy.value = null
  }
}

const replay = computed(() => s.value.replay)
const showReplay = computed(() => s.value.phase === 'held' || replay.value.state !== 'none')
const REPLAY_TAGS = {
  published: 'border-success-border bg-success-surface text-success',
  pending: 'border-warning-border bg-warning-surface text-warning',
  none: 'border-neutral-border bg-neutral-surface text-neutral',
} as const
const replayText = computed(() => {
  const r = replay.value
  if (r.state === 'published' && r.published_at) {
    const base = k('replay.published', { date: dt.date(r.published_at, tz.value) })
    return r.absentees_notified ? `${base} ${t('admin.webinars.space.overview.replay.absentees', { count: r.absentees_notified }, r.absentees_notified)}` : base
  }
  return k(r.state === 'pending' ? 'replay.pending' : 'replay.none')
})
const isZoom = computed(() => s.value.connection.provider === 'zoom')
const isStandalone = computed(() => s.value.webinar_kind === 'standalone')
</script>

<template>
  <div class="grid items-start gap-6 xl:grid-cols-[minmax(0,1fr)_25rem]">
    <div class="grid min-w-0 gap-6">
      <AdminWebinarsSessionConnection
        :session="s"
        :timezone="tz"
        :busy="busy"
        :registrants-link="props.tabLink('inscrits')"
        @relaunch="relaunch"
        @revert="revert"
        @host="host"
        @change-teams="teamsOpen = true"
      />
      <AdminWebinarsSessionAttendance :session="s" :timezone="tz" :import-nonce="props.importNonce" @imported="emit('changed')" />
      <AdminWebinarsPanel v-if="showReplay" :title="k('replay.title')">
        <template #actions>
          <span class="inline-flex items-center rounded-sm border px-2 py-0.5 text-[0.6875rem] font-bold tracking-(--tracking-caps) uppercase" :class="REPLAY_TAGS[replay.state]">
            {{ k(`replay.tag.${replay.state}`) }}
          </span>
        </template>
        <p class="text-sm">{{ replayText }}</p>
      </AdminWebinarsPanel>
    </div>

    <aside class="grid min-w-0 gap-6" :aria-label="k('side')">
      <AdminWebinarsPanel :title="k('speakers.title')" flush>
        <template #actions>
          <UiButton size="sm" variant="ghost" class="max-lg:min-h-(--target-min)" :to="props.tabLink('panelistes')">{{ k('speakers.manage') }}</UiButton>
        </template>
        <ul v-if="s.speakers.length" class="m-0 list-none p-0">
          <li v-for="speaker in s.speakers" :key="speaker.speaker_id" class="flex items-center gap-3 border-b border-border-subtle px-4 py-2.5 last:border-b-0 sm:px-5">
            <AdminWebinarsSpeakersAvatar :name="speaker.display_name" :photo="speaker.photo" :size="2.25" />
            <span class="min-w-0 text-sm">
              <b class="block font-semibold">{{ speaker.display_name }}</b>
              <small class="block text-xs text-text-muted">
                {{ t(`admin.webinars.edit.speakers.roles.${speaker.role === 'moderator' ? 'moderator' : 'speaker'}`) }}<template v-if="!speaker.photo">{{ k('speakers.separator') }}<span class="font-semibold text-warning">{{ k('speakers.noPhoto') }}</span></template>
              </small>
            </span>
          </li>
        </ul>
        <p v-else class="px-4 py-4 text-sm text-text-muted sm:px-5">{{ k('speakers.empty') }}</p>
      </AdminWebinarsPanel>

      <AdminWebinarsSessionJournal v-if="isZoom" :entries="s.journal" :timezone="tz" :now-ms="props.nowMs" />

      <AdminWebinarsPanel :title="k('stats.title')">
        <template #actions>
          <UiButton size="sm" variant="ghost" class="max-lg:min-h-(--target-min)" :to="props.tabLink('stats')">{{ k('stats.open') }}</UiButton>
        </template>
        <p class="text-sm text-text-secondary">
          {{ k(isStandalone ? 'stats.standalone' : 'stats.session') }}
          <template v-if="props.cycleStatsLink">
            <i18n-t keypath="admin.webinars.space.overview.stats.compare" tag="span" scope="global">
              <template #link>
                <NuxtLink :to="props.cycleStatsLink" class="font-semibold text-accent underline-offset-2 hover:underline">{{ k('stats.cycleLink') }}</NuxtLink>
              </template>
            </i18n-t>
          </template>
        </p>
      </AdminWebinarsPanel>
    </aside>

    <AdminWebinarsSessionTeamsLinkDialog v-model:open="teamsOpen" :current="currentTeams" :submitting="busy === 'teams'" :error="teamsError" @submit="saveTeams" />
  </div>
</template>
