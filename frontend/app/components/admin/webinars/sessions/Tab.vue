<script setup lang="ts">
import type { WebinarAlert, WebinarDetail, WebinarOccurrence, WebinarSessionDetail, WebinarSessionRow } from '~/types/admin-webinars'
import type { IsoDate } from '~/types/shared'

/**
 * L'onglet Séances d'un cycle : la prochaine en grand, toutes les séances (et
 * les dates retirées), la règle, ce qui est à surveiller, le journal Zoom.
 * Chaque geste part tout de suite ; la page relit ensuite (`changed`).
 */
interface Props {
  detail: WebinarDetail
  sessions: WebinarSessionRow[]
  nowMs: number
}

const props = defineProps<Props>()
const emit = defineEmits<{ changed: [] }>()

const { t } = useI18n()
const { tr } = useI18nText()
const api = useApi()
const toast = useToast()
const dt = useDateTime()
const k = (key: string, params: Record<string, unknown> = {}): string => t(`admin.webinars.space.${key}`, params)

const eventId = computed(() => props.detail.event_id)
const tz = computed(() => props.detail.timezone)

const { data: occurrences, refresh: refreshOccurrences } = useAsyncData<WebinarOccurrence[]>(
  `admin-webinar-occurrences-${eventId.value}`,
  () => api.adminWebinars.occurrences(eventId.value),
  { lazy: true, default: () => [] },
)
const removedDates = computed<IsoDate[]>(() => occurrences.value.filter((o) => o.is_removed).map((o) => o.original_date))

const focusRow = computed(() => props.sessions.find((row) => row.session_id === props.detail.focus_session_id) ?? null)
const { data: focus, refresh: refreshFocus } = useAsyncData<WebinarSessionDetail | null>(
  `admin-webinar-focus-${eventId.value}`,
  async () => (props.detail.focus_session_id ? api.adminWebinars.session(props.detail.focus_session_id) : null),
  { lazy: true, watch: [() => props.detail.focus_session_id] },
)

async function reload(): Promise<void> {
  emit('changed')
  await Promise.all([refreshOccurrences(), refreshFocus()])
}

// ---------------------------------------------------------------------------
// Gestes
// ---------------------------------------------------------------------------

const busy = ref<string | null>(null)
const dialogError = ref<string | null>(null)

async function run<T>(key: string, action: () => Promise<T>, success: string, inDialog = false): Promise<T | null> {
  busy.value = key
  dialogError.value = null
  try {
    const result = await action()
    toast.success(success)
    await reload()
    return result
  } catch (caught) {
    const message = apiErrorMessage(caught, t)
    if (inDialog) dialogError.value = message
    else toast.error(message)
    return null
  } finally {
    busy.value = null
  }
}

const dateMode = ref<'move' | 'add'>('move')
const dateOpen = ref(false)
const moving = ref<WebinarSessionRow | null>(null)

function openMove(row: WebinarSessionRow): void {
  moving.value = row
  dateMode.value = 'move'
  dialogError.value = null
  dateOpen.value = true
}
function openAdd(): void {
  moving.value = null
  dateMode.value = 'add'
  dialogError.value = null
  dateOpen.value = true
}

async function submitDate(payload: { local_date: IsoDate; local_start: string; notify_registrants: boolean }): Promise<void> {
  const row = moving.value
  const done = dateMode.value === 'move' && row
    ? await run('date', () => api.adminWebinars.reschedule(row.session_id, payload), k('toast.moved'), true)
    : await run('date', () => api.adminWebinars.addSession(eventId.value, { local_date: payload.local_date, local_start: payload.local_start }), k('toast.added'), true)
  if (done) dateOpen.value = false
}

const withdrawing = ref<WebinarSessionRow | null>(null)
const withdrawOpen = computed({
  get: () => withdrawing.value !== null,
  set: (value: boolean) => {
    if (!value) withdrawing.value = null
  },
})
const withdrawDay = computed(() => (withdrawing.value ? journalShortDay(withdrawing.value.starts_at, tz.value, dt.intlLocale.value) : ''))

async function confirmWithdraw(): Promise<void> {
  const row = withdrawing.value
  if (!row) return
  if (await run('withdraw', () => api.adminWebinars.withdraw(row.session_id), k('toast.withdrawn'))) withdrawing.value = null
}

const restoring = ref<string | null>(null)
async function restore(occurrence: WebinarOccurrence): Promise<void> {
  restoring.value = occurrence.original_date
  await run(`restore:${occurrence.original_date}`, () => api.adminWebinars.restoreOccurrence(eventId.value, occurrence.original_date), k('toast.restored'))
  restoring.value = null
}

async function relaunch(alert: WebinarAlert): Promise<void> {
  const id = alert.session_id
  if (!id) return
  await run(`relaunch:${id}`, () => api.meetings.sync(id, { external_id: null }), k('toast.relaunched'))
}

/** L'onglet s'ouvre au clic, avant l'appel : ouvert après, un bloqueur de fenêtres le refuserait. */
async function openHost(): Promise<void> {
  const id = focusRow.value?.session_id
  if (!id) return
  const popup = window.open('', '_blank')
  busy.value = 'host'
  try {
    const link = await api.meetings.hostLink(id)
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

const relaunchingId = computed(() => (busy.value?.startsWith('relaunch:') ? busy.value.slice(9) : null))
const showNext = computed(() => focusRow.value !== null && ['next', 'upcoming', 'postponed', 'draft'].includes(focusRow.value.phase))
</script>

<template>
  <div class="grid items-start gap-6 xl:grid-cols-[minmax(0,1fr)_25rem]">
    <div class="grid min-w-0 gap-6">
      <AdminWebinarsSessionsNextPanel
        v-if="showNext && focusRow"
        :detail="props.detail"
        :row="focusRow"
        :session="focus ?? null"
        :now-ms="props.nowMs"
        :host-busy="busy === 'host'"
        @host="openHost"
      />
      <AdminWebinarsSessionsList
        :event-id="eventId"
        :sessions="props.sessions"
        :occurrences="occurrences"
        :timezone="tz"
        :restoring="restoring"
        @move="openMove"
        @withdraw="(row) => (withdrawing = row)"
        @restore="restore"
        @add="openAdd"
      />
    </div>

    <aside class="grid min-w-0 gap-6" :aria-label="k('side')">
      <AdminWebinarsSessionsRulePanel :detail="props.detail" :sessions="props.sessions" :removed-dates="removedDates" :now-ms="props.nowMs" />
      <AdminWebinarsListAlerts :alerts="props.detail.alerts" :busy-session-id="relaunchingId" @relaunch="relaunch" />
      <AdminWebinarsSessionJournal
        v-if="props.detail.connection.provider === 'zoom' || props.detail.journal.length"
        :entries="props.detail.journal"
        :timezone="tz"
        :now-ms="props.nowMs"
        :scope="k('journal.cycle')"
      />
    </aside>

    <AdminWebinarsSessionsDateDialog
      v-model:open="dateOpen"
      :mode="dateMode"
      :row="moving"
      :timezone="tz"
      :provider="props.detail.connection.provider"
      :default-start="props.detail.schedule.local_start"
      :submitting="busy === 'date'"
      :error="dialogError"
      @submit="submitDate"
    />
    <UiModal
      v-model:open="withdrawOpen"
      :title="k('withdraw.title', { date: withdrawDay })"
      :description="withdrawing?.title ? tr(withdrawing.title) : undefined"
      size="sm"
    >
      <p class="text-sm">{{ k(props.detail.connection.provider === 'zoom' ? 'withdraw.bodyZoom' : 'withdraw.body') }}</p>
      <p v-if="withdrawing && withdrawing.registrations > 0" class="mt-2 text-sm font-semibold text-warning">
        {{ t('admin.webinars.space.withdraw.registrants', { count: withdrawing.registrations }, withdrawing.registrations) }}
      </p>
      <template #footer>
        <div class="flex flex-wrap justify-end gap-2">
          <UiButton variant="ghost" :disabled="busy === 'withdraw'" @click="withdrawing = null">{{ k('withdraw.keep') }}</UiButton>
          <UiButton variant="danger" :loading="busy === 'withdraw'" @click="confirmWithdraw">{{ k('withdraw.confirm') }}</UiButton>
        </div>
      </template>
    </UiModal>
  </div>
</template>
