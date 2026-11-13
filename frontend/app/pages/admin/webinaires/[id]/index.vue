<script setup lang="ts">
import type { WebinarDetail, WebinarSessionDetail, WebinarSessionRow } from '~/types/admin-webinars'
import type { EffectivePermission } from '~/types/identity'
import type { TabItem } from '~/types/ui'

/**
 * L'ESPACE D'UN WEBINAIRE : `/admin/webinaires/[id]`. Maquette :
 * docs/maquettes/webinaires/back-office.html, écrans « cycle » et « ponctuel ».
 *
 * Un cycle : Séances, Contenu, Panélistes, Inscrits, Statistiques, Courriels.
 * Un ponctuel n'a qu'une séance : ses onglets sont ceux de la fiche d'une
 * séance (`components/admin/webinars/session/`). L'onglet vit dans l'adresse.
 */

definePageMeta({
  layout: 'admin',
  middleware: ['auth'],
  breadcrumb: [{ labelKey: 'nav.admin.webinars', to: '/admin/webinaires' }, { labelKey: 'admin.webinars.space.crumb' }],
})

const { t } = useI18n()
const { tr } = useI18nText()
const dt = useDateTime()
const api = useApi()
const auth = useAuthStore()
const route = useRoute()
const router = useRouter()
const localePath = useLocalePath()
const k = (key: string, params: Record<string, unknown> = {}, plural?: number): string =>
  plural === undefined ? t(`admin.webinars.space.${key}`, params) : t(`admin.webinars.space.${key}`, params, plural)

const eventId = computed(() => String(route.params.id))

const { data: granted, status: permissionStatus } = await useAsyncData<EffectivePermission[]>(
  'admin-webinars-space-permissions',
  async () => (auth.person ? api.identity.permissions(auth.person.id) : []),
  { default: () => [], lazy: true },
)
const canManage = computed(() =>
  granted.value.some((entry) => entry.permission_code === 'event.webinar.manage' && (entry.scope_type === 'global' || entry.scope_type === 'webinars')),
)
const checking = computed(() => permissionStatus.value === 'pending' || permissionStatus.value === 'idle')

const { data: detail, status, error, refresh } = await useAsyncData<WebinarDetail>(
  () => `admin-webinar-${eventId.value}`,
  () => api.adminWebinars.detail(eventId.value),
  { lazy: true },
)
const { data: sessions, refresh: refreshSessions } = await useAsyncData<WebinarSessionRow[]>(
  () => `admin-webinar-sessions-${eventId.value}`,
  () => api.adminWebinars.sessions(eventId.value),
  { lazy: true, default: () => [] },
)
const isCycle = computed(() => detail.value?.kind === 'cycle')
const standaloneId = computed(() => (detail.value?.kind === 'standalone' ? detail.value.focus_session_id : null))
const { data: single, refresh: refreshSingle } = await useAsyncData<WebinarSessionDetail | null>(
  () => `admin-webinar-single-${eventId.value}`,
  async () => (standaloneId.value ? api.adminWebinars.session(standaloneId.value) : null),
  { lazy: true, watch: [standaloneId] },
)

useHead(() => ({ title: detail.value ? tr(detail.value.title) : k('crumb') }))

const isForbidden = computed(() => (!checking.value && !canManage.value) || isForbiddenError(error.value))
const loadMessage = computed(() => (error.value ? apiErrorMessage(error.value, t) : undefined))

const now = useState('admin-webinar-space-now', () => Date.now())
let ticker: ReturnType<typeof setInterval> | null = null
onMounted(() => {
  now.value = Date.now()
  ticker = setInterval(() => (now.value = Date.now()), 60_000)
})
onBeforeUnmount(() => {
  if (ticker) clearInterval(ticker)
})

async function reload(): Promise<void> {
  await Promise.all([refresh(), refreshSessions(), standaloneId.value ? refreshSingle() : Promise.resolve()])
}

// ---------------------------------------------------------------------------
// Onglets, dans l'adresse
// ---------------------------------------------------------------------------

const CYCLE_TABS = ['seances', 'contenu', 'panelistes', 'inscrits', 'stats', 'courriels'] as const
const SESSION_TABS = ['apercu', 'contenu', 'panelistes', 'inscrits', 'stats', 'courriels'] as const
const tabKeys = computed<readonly string[]>(() => (isCycle.value ? CYCLE_TABS : SESSION_TABS))
const tab = computed(() => {
  const asked = typeof route.query.onglet === 'string' ? route.query.onglet : ''
  return tabKeys.value.includes(asked) ? asked : (tabKeys.value[0] ?? 'seances')
})
const tabLink = (value: string): string => `${route.path}?onglet=${value}`

const tabs = computed<TabItem[]>(() => {
  const d = detail.value
  if (!d) return []
  if (isCycle.value) {
    return CYCLE_TABS.map((value) => ({
      value,
      label: k(`tabs.${value}`),
      count: value === 'seances' ? d.counts.sessions : value === 'panelistes' ? d.counts.speakers : value === 'inscrits' ? d.counts.people : undefined,
    }))
  }
  const s = single.value
  const external = s?.connection.provider === 'teams' && s.connection.teams_mode === 'external'
  return SESSION_TABS.map((value) => ({
    value,
    label: k(`tabs.${value}`),
    count: value === 'panelistes' && s ? s.speakers.length : value === 'inscrits' && s && !external ? s.registrations : undefined,
  }))
})
const dots = computed<Record<string, string>>(() => {
  const d = detail.value
  const list: Record<string, string> = {}
  if (d?.counts.missing_translations) list.contenu = k('tabs.missingTranslations', { count: d.counts.missing_translations }, d.counts.missing_translations)
  if (d?.counts.failed_mailings) list.courriels = k('tabs.failedMailings', { count: d.counts.failed_mailings }, d.counts.failed_mailings)
  return list
})

/** « Importer le rapport » des statistiques ouvre le dépôt de la vue d'ensemble. */
const importNonce = ref(0)
watch(tab, (value) => {
  if (value !== 'apercu') importNonce.value = 0
})
function importReport(): void {
  importNonce.value = Date.now()
  void router.push(tabLink('apercu'))
}

// ---------------------------------------------------------------------------
// Bandeau d'un cycle
// ---------------------------------------------------------------------------

const titleParts = computed(() => {
  const words = detail.value ? tr(detail.value.title).split(' ') : []
  const cut = words.length > 3 ? words.length - 2 : Math.max(1, words.length - 1)
  return { title: words.slice(0, cut).join(' '), accent: words.slice(cut).join(' ') }
})
const hours = computed(() => {
  const d = detail.value
  const first = sessions.value[0]
  return d && first ? dt.timeRange(first.starts_at, first.ends_at, d.timezone) : ''
})
const provider = computed(() => {
  const c = detail.value?.connection
  if (!c) return ''
  return c.provider === 'zoom' ? k('provider.zoom') : k(`provider.teams_${c.teams_mode}`)
})
const statusLabel = computed(() => {
  const value = detail.value?.status
  const key = value === 'announced' || value === 'ongoing' ? 'published' : value === 'completed' || value === 'cancelled' || value === 'suspended' ? value : 'draft'
  return k(`status.${key}`)
})
const focusRow = computed(() => sessions.value.find((row) => row.session_id === detail.value?.focus_session_id) ?? null)
const figure = computed<{ value: string; label: string } | null>(() => {
  const d = detail.value
  if (!d) return null
  const row = focusRow.value
  if (!row) return { value: `${d.counts.held}/${d.counts.sessions}`, label: k('band.held') }
  const days = Math.round((Date.parse(`${dayKeyInZone(row.starts_at, d.timezone)}T00:00:00Z`) - Date.parse(`${dayKeyInZone(now.value, d.timezone)}T00:00:00Z`)) / 86_400_000)
  const day = new Intl.DateTimeFormat(dt.intlLocale.value, { weekday: 'short', day: 'numeric', month: 'short', timeZone: d.timezone }).format(new Date(row.starts_at))
  return {
    value: days > 0 ? k('band.daysLeft', { count: days }) : k('band.today'),
    label: row.rank ? k('band.beforeRank', { rank: row.rank, day }) : k('band.before', { day }),
  }
})
</script>

<template>
  <div data-direction="condensee" class="-mx-4 -mt-6 sm:-mx-6 sm:-mt-8">
    <div v-if="isForbidden" class="mx-auto max-w-[44rem] px-4 py-6 sm:px-6">
      <UiForbiddenState :title="k('forbidden.title')" :description="k('forbidden.description')" :action-to="localePath('/admin')" :action-label="t('nav.admin.dashboard')" />
    </div>

    <div v-else-if="checking || (!detail && status !== 'error')" class="grid gap-6" :aria-label="t('common.a11y.loading')" aria-busy="true">
      <UiSkeletonLoader height="7.5rem" rounded="0" />
      <div class="mx-auto grid w-full max-w-[90rem] items-start gap-6 px-4 sm:px-6 xl:grid-cols-[minmax(0,1fr)_25rem]">
        <div class="grid gap-6">
          <UiSkeletonLoader height="14rem" />
          <UiSkeletonLoader height="24rem" />
        </div>
        <UiSkeletonLoader height="20rem" />
      </div>
    </div>

    <div v-else-if="!detail" class="mx-auto max-w-[90rem] px-4 py-6 sm:px-6">
      <UiErrorState :description="loadMessage" :retry-label="t('common.actions.retry')" :retrying="status === 'pending'" @retry="refresh()" />
    </div>

    <template v-else>
      <AdminWebinarsSessionBand v-if="!isCycle && single" :webinar="detail" :session="single" :now-ms="now" />
      <AdminWebinarsBand
        v-else
        :kicker="k(isCycle ? 'band.cycle' : (detail.is_listed ? 'band.standalone' : 'band.standaloneUnlisted'))"
        :title="titleParts.title"
        :accent="titleParts.accent"
        :figure="isCycle ? (figure?.value ?? null) : null"
        :figure-label="isCycle ? (figure?.label ?? null) : null"
      >
        <template #meta>
          <span class="inline-flex items-center gap-1.5">
            <UiIcon name="calendar" size="1rem" />
            <span><AdminWebinarsSessionsRuleText :rule="detail.schedule.rule" />{{ hours ? k('band.hours', { hours }) : '' }}</span>
          </span>
          <span class="inline-flex items-center gap-1.5"><UiIcon name="video" size="1rem" />{{ provider }}</span>
          <span class="inline-flex items-center rounded-sm bg-surface-raised px-2 py-0.5 text-[0.6875rem] font-bold tracking-(--tracking-caps) text-text uppercase">{{ statusLabel }}</span>
        </template>
      </AdminWebinarsBand>

      <div class="mx-auto max-w-[90rem] px-4 pt-2 sm:px-6">
        <UiTabs :items="tabs" :model-value="tab" :label="k('tabs.label')" :to="(item) => tabLink(item.value)">
          <template #tab="{ item }">
            <span>{{ item.label }}</span>
            <UiCounter v-if="item.count !== undefined" :value="item.count" tone="accent" />
            <span v-if="dots[item.value]" class="relative size-2 rounded-full" :class="item.value === 'courriels' ? 'bg-danger-solid' : 'bg-warning-solid'" :title="dots[item.value]">
              <span class="sr-only">{{ dots[item.value] }}</span>
            </span>
          </template>
        </UiTabs>
      </div>

      <div class="mx-auto max-w-[90rem] px-4 py-6 sm:px-6">
        <template v-if="isCycle">
          <AdminWebinarsSessionsTab v-if="tab === 'seances'" :detail="detail" :sessions="sessions" :now-ms="now" @changed="reload" />
          <AdminWebinarsContentWebinar v-else-if="tab === 'contenu'" :detail="detail" :parts="['header', 'audience', 'partners', 'settings']" @saved="reload" />
          <AdminWebinarsSessionsSpeakers v-else-if="tab === 'panelistes'" :detail="detail" @changed="reload" />
          <AdminWebinarsRegistrantsCyclePeople v-else-if="tab === 'inscrits'" :event-id="detail.event_id" :timezone="detail.timezone" />
          <AdminWebinarsSessionsStats v-else-if="tab === 'stats'" :detail="detail" />
          <AdminWebinarsMailingsPanel v-else-if="tab === 'courriels'" :event-id="detail.event_id" :title="k('mailings.titleCycle')" />
        </template>
        <AdminWebinarsSessionSpace
          v-else-if="single"
          :webinar="detail"
          :session="single"
          :tab="tab"
          :now-ms="now"
          :tab-link="tabLink"
          :cycle-stats-link="null"
          :import-nonce="importNonce"
          @changed="reload"
          @import-report="importReport"
        />
        <div v-else class="grid gap-6" aria-busy="true" :aria-label="t('common.a11y.loading')">
          <UiSkeletonLoader height="14rem" />
          <UiSkeletonLoader height="10rem" />
        </div>
      </div>
    </template>
  </div>
</template>
