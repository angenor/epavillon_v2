<script setup lang="ts">
import type {
  CreateWebinarPayload,
  TeamsRegistrationMode,
  WebinarConnectionSettings,
  WebinarKind,
  WebinarOccurrence,
  WebinarProvider,
  WebinarRecurrence,
  WebinarSchedule,
  ZoomFormat,
} from '~/types/admin-webinars'
import type { EffectivePermission } from '~/types/identity'
import type { IsoDate, TimeZoneName } from '~/types/shared'
import { ruleSummary } from '~/utils/webinar-rule'

/**
 * CRÉER UN WEBINAIRE : `/admin/webinaires/nouveau`. Maquette :
 * docs/maquettes/webinaires/back-office.html, écran « creation ».
 *
 * Quatre étapes sur une page : type, calendrier (avec l'aperçu des séances que
 * l'API calcule), connexion, titre. Le reste se complète dans l'espace du webinaire.
 */

definePageMeta({
  layout: 'admin',
  middleware: ['auth'],
  breadcrumb: [{ labelKey: 'nav.admin.webinars', to: '/admin/webinaires' }, { labelKey: 'admin.webinars.create.breadcrumb' }],
})

const { t } = useI18n()
const api = useApi()
const auth = useAuthStore()
const localePath = useLocalePath()
const k = (key: string, params: Record<string, unknown> = {}): string => t(`admin.webinars.create.${key}`, params)

useHead(() => ({ title: k('title') }))

const { data: granted, status: permissionStatus } = await useAsyncData<EffectivePermission[]>(
  'admin-webinars-create-permissions',
  async () => (auth.person ? api.identity.permissions(auth.person.id) : []),
  { default: () => [], lazy: true },
)
const canManage = computed(() =>
  granted.value.some((entry) => entry.permission_code === 'event.webinar.manage' && (entry.scope_type === 'global' || entry.scope_type === 'webinars')),
)
const checking = computed(() => permissionStatus.value === 'pending' || permissionStatus.value === 'idle')

// ---------------------------------------------------------------------------
// Formulaire
// ---------------------------------------------------------------------------

const today = new Date().toISOString().slice(0, 10)
const inFiveMonths = (() => {
  const date = new Date(`${today}T00:00:00Z`)
  date.setUTCMonth(date.getUTCMonth() + 5)
  return date.toISOString().slice(0, 10)
})()

const kind = ref<WebinarKind>('cycle')
const cycleRule = ref<WebinarRecurrence>({
  kind: 'monthly_last_weekday',
  weekday: 4,
  week_interval: 1,
  month_rank: null,
  first_date: today,
  last_date: inFiveMonths,
  occurrence_count: null,
  dates: [],
})
const singleDate = ref<IsoDate>('')
const localStart = ref('10:00')
const duration = ref(90)
const timezone = ref<TimeZoneName>('Europe/Paris')
const removed = ref<IsoDate[]>([])

const provider = ref<WebinarProvider>('zoom')
const zoomFormat = ref<ZoomFormat>('meeting')
const waitlist = ref(true)
const recordsToCloud = ref(true)
const reminders = ref(true)
const teamsMode = ref<TeamsRegistrationMode>('gateway')
const joinUrl = ref('')
const registrationUrl = ref('')

const titleFr = ref('')
const titleEn = ref('')

const startValid = computed(() => /^([01]?\d|2[0-3]):[0-5]\d$/.test(localStart.value.trim()))
const normalizedStart = computed(() => (startValid.value ? localStart.value.trim().padStart(5, '0') : localStart.value))

const rule = computed<WebinarRecurrence>(() =>
  kind.value === 'cycle'
    ? cycleRule.value
    : { kind: 'dates', weekday: null, week_interval: 1, month_rank: null, first_date: null, last_date: null, occurrence_count: null, dates: singleDate.value ? [singleDate.value] : [] },
)
const schedule = computed<WebinarSchedule>(() => ({
  rule: rule.value,
  local_start: normalizedStart.value,
  duration_minutes: duration.value,
  timezone: timezone.value,
}))

const isHttpUrl = (value: string): boolean => /^https?:\/\/\S+\.\S+$/.test(value.trim())
const joinUrlInvalid = computed(() => joinUrl.value.trim() !== '' && !isHttpUrl(joinUrl.value))
const registrationUrlInvalid = computed(() => registrationUrl.value.trim() !== '' && !isHttpUrl(registrationUrl.value))

// ---------------------------------------------------------------------------
// Aperçu des séances : l'API applique la règle, avec un léger délai de frappe
// ---------------------------------------------------------------------------

const occurrences = ref<WebinarOccurrence[]>([])
const previewing = ref(false)
const previewError = ref<string | null>(null)
let previewTimer: ReturnType<typeof setTimeout> | null = null
let previewRequest = 0

const ruleComplete = computed(() => {
  const summary = ruleSummary(rule.value)
  if (summary.kind === 'incomplete') return false
  if (summary.kind === 'single') return true
  if (summary.kind === 'dates') return summary.count > 0
  const current = rule.value
  if (current.kind === 'weekly') return Boolean(current.occurrence_count && current.occurrence_count > 0)
  return Boolean(current.last_date && current.first_date && current.last_date >= current.first_date)
})

async function loadPreview(): Promise<void> {
  const request = ++previewRequest
  if (!ruleComplete.value || !startValid.value) {
    occurrences.value = []
    previewing.value = false
    return
  }
  previewing.value = true
  try {
    const rows = await api.adminWebinars.preview(schedule.value)
    if (request !== previewRequest) return
    occurrences.value = rows
    previewError.value = null
    const dates = new Set(rows.map((row) => row.original_date))
    removed.value = removed.value.filter((date) => dates.has(date))
  } catch (caught) {
    if (request === previewRequest) previewError.value = apiErrorMessage(caught, t)
  } finally {
    if (request === previewRequest) previewing.value = false
  }
}

onMounted(() => {
  watch(
    schedule,
    () => {
      if (previewTimer) clearTimeout(previewTimer)
      previewTimer = setTimeout(() => void loadPreview(), 300)
    },
    { deep: true, immediate: true },
  )
})
onBeforeUnmount(() => {
  if (previewTimer) clearTimeout(previewTimer)
})

const activeCount = computed(() =>
  occurrences.value.filter((row) => !row.is_removed && (kind.value === 'standalone' || !removed.value.includes(row.original_date))).length,
)

// ---------------------------------------------------------------------------
// Barre d'enregistrement
// ---------------------------------------------------------------------------

const missing = computed(() => {
  const items: string[] = []
  if (kind.value === 'standalone' && !singleDate.value) items.push('date')
  else if (!ruleComplete.value) items.push('rule')
  if (!startValid.value) items.push('start')
  else if (ruleComplete.value && !previewing.value && activeCount.value === 0) items.push('sessions')
  if (provider.value === 'teams') {
    if (teamsMode.value === 'gateway' ? !isHttpUrl(joinUrl.value) : joinUrlInvalid.value) items.push('joinUrl')
    if (teamsMode.value === 'external' && !isHttpUrl(registrationUrl.value)) items.push('registrationUrl')
  }
  if (!titleFr.value.trim()) items.push('titleFr')
  return items.length ? k('bar.missing', { list: items.map((item) => k(`bar.missingItems.${item}`)).join(', ') }) : null
})

const barMessage = computed(() => {
  if (provider.value === 'teams') return k('bar.teams')
  const format = zoomFormat.value === 'webinar' ? 'Webinar' : 'Meeting'
  if (kind.value === 'standalone') return k(`bar.zoom${format}`)
  return t(`admin.webinars.create.bar.zoom${format}Cycle`, { count: activeCount.value }, activeCount.value)
})

const submitting = ref(false)
const submitError = ref<string | null>(null)

function connection(): WebinarConnectionSettings {
  if (provider.value === 'zoom') {
    return { provider: 'zoom', zoom_format: zoomFormat.value, records_to_cloud: recordsToCloud.value }
  }
  const optional = (value: string): string | null => value.trim() || null
  return {
    provider: 'teams',
    teams_mode: teamsMode.value,
    teams_join_url: optional(joinUrl.value),
    teams_registration_url: teamsMode.value === 'external' ? optional(registrationUrl.value) : null,
  }
}

async function create(): Promise<void> {
  if (missing.value || submitting.value) return
  submitting.value = true
  submitError.value = null
  const zoom = provider.value === 'zoom'
  const payload: CreateWebinarPayload = {
    kind: kind.value,
    title: { fr: titleFr.value.trim(), ...(titleEn.value.trim() ? { en: titleEn.value.trim() } : {}) },
    schedule: schedule.value,
    removed_dates: kind.value === 'cycle' ? removed.value : [],
    connection: connection(),
    // Teams ne connaît ni plafond ni lien personnel : ces deux réglages ne valent que pour Zoom.
    waitlist_enabled: zoom && waitlist.value,
    with_reminders: zoom && reminders.value,
  }
  try {
    const created = await api.adminWebinars.create(payload)
    await navigateTo(localePath(`/admin/webinaires/${created.event_id}`))
  } catch (caught) {
    submitError.value = apiErrorMessage(caught, t)
    submitting.value = false
  }
}
</script>

<template>
  <div data-direction="condensee" class="-mx-4 -mt-6 sm:-mx-6 sm:-mt-8">
    <AdminWebinarsBand :title="k('band.title')" :accent="k('band.accent')">
      <template #meta>
        <span>{{ k('band.meta') }}</span>
      </template>
    </AdminWebinarsBand>

    <div v-if="checking" class="mx-auto grid max-w-[62rem] gap-6 px-4 py-6 sm:px-6" :aria-label="t('common.a11y.loading')">
      <UiSkeletonLoader v-for="n in 3" :key="n" height="12rem" />
    </div>

    <UiForbiddenState
      v-else-if="!canManage"
      class="px-4 py-8 sm:px-6"
      :required-scope="k('forbidden')"
      :action-to="localePath('/admin')"
      :action-label="t('nav.admin.dashboard')"
    />

    <div v-else class="mx-auto grid max-w-[62rem] gap-6 px-4 pt-6 pb-4 sm:px-6">
      <AdminWebinarsCreateType v-model="kind" />
      <AdminWebinarsCreateCalendar
        v-model:rule="cycleRule"
        v-model:single-date="singleDate"
        v-model:local-start="localStart"
        v-model:duration="duration"
        v-model:timezone="timezone"
        v-model:removed="removed"
        :kind="kind"
        :schedule="schedule"
        :occurrences="occurrences"
        :loading="previewing"
        :start-valid="startValid"
      />
      <UiAlert v-if="previewError" intent="danger" live compact :message="previewError" />
      <AdminWebinarsCreateConnection
        v-model:provider="provider"
        v-model:zoom-format="zoomFormat"
        v-model:waitlist="waitlist"
        v-model:records-to-cloud="recordsToCloud"
        v-model:reminders="reminders"
        v-model:teams-mode="teamsMode"
        v-model:join-url="joinUrl"
        v-model:registration-url="registrationUrl"
        :kind="kind"
        :join-url-invalid="joinUrlInvalid"
        :registration-url-invalid="registrationUrlInvalid"
      />
      <AdminWebinarsCreateTitle v-model:fr="titleFr" v-model:en="titleEn" />
      <AdminWebinarsCreateSaveBar
        :message="barMessage"
        :missing="missing"
        :error="submitError"
        :submitting="submitting"
        @create="create"
      />
    </div>
  </div>
</template>
