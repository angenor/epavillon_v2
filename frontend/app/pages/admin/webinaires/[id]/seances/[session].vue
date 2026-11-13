<script setup lang="ts">
import type { WebinarDetail, WebinarSessionDetail } from '~/types/admin-webinars'
import type { EffectivePermission } from '~/types/identity'
import type { TabItem } from '~/types/ui'

/**
 * LA FICHE D'UNE SÉANCE DE CYCLE : `/admin/webinaires/[id]/seances/[session]`.
 * Maquette : docs/maquettes/webinaires/back-office.html, écran « séance ».
 *
 * Onglets partagés avec l'espace d'un ponctuel (`components/admin/webinars/session/`).
 * La séance d'un ponctuel n'a pas de fiche à elle : l'adresse renvoie à l'espace du webinaire.
 */

definePageMeta({
  layout: 'admin',
  middleware: ['auth'],
  breadcrumb: [{ labelKey: 'nav.admin.webinars', to: '/admin/webinaires' }, { labelKey: 'admin.webinars.space.crumbSession' }],
})

const { t } = useI18n()
const { tr } = useI18nText()
const api = useApi()
const auth = useAuthStore()
const route = useRoute()
const router = useRouter()
const localePath = useLocalePath()
const k = (key: string, params: Record<string, unknown> = {}): string => t(`admin.webinars.space.${key}`, params)

const eventId = computed(() => String(route.params.id))
const sessionId = computed(() => String(route.params.session))

const { data: granted, status: permissionStatus } = await useAsyncData<EffectivePermission[]>(
  'admin-webinars-space-permissions',
  async () => (auth.person ? api.identity.permissions(auth.person.id) : []),
  { default: () => [], lazy: true },
)
const canManage = computed(() =>
  granted.value.some((entry) => entry.permission_code === 'event.webinar.manage' && (entry.scope_type === 'global' || entry.scope_type === 'webinars')),
)
const checking = computed(() => permissionStatus.value === 'pending' || permissionStatus.value === 'idle')

const { data: webinar, refresh: refreshWebinar } = await useAsyncData<WebinarDetail>(
  () => `admin-webinar-${eventId.value}`,
  () => api.adminWebinars.detail(eventId.value),
  { lazy: true },
)
const { data: session, status, error, refresh } = await useAsyncData<WebinarSessionDetail>(
  () => `admin-webinar-session-${sessionId.value}`,
  () => api.adminWebinars.session(sessionId.value),
  { lazy: true },
)

const TABS = ['apercu', 'contenu', 'panelistes', 'inscrits', 'stats', 'courriels'] as const
const tab = computed<string>(() => {
  const asked = typeof route.query.onglet === 'string' ? route.query.onglet : ''
  return (TABS as readonly string[]).includes(asked) ? asked : 'apercu'
})
const tabLink = (value: string): string => `${route.path}?onglet=${value}`

watch(session, (value) => {
  if (value?.webinar_kind === 'standalone') {
    void navigateTo(localePath(`/admin/webinaires/${value.event_id}?onglet=${tab.value}`), { replace: true })
  }
}, { immediate: true })

useHead(() => ({ title: session.value ? k('sessionTitle', { title: session.value.title ? tr(session.value.title) : tr(session.value.webinar_title) }) : k('crumbSession') }))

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
  await Promise.all([refresh(), refreshWebinar()])
}

const tabs = computed<TabItem[]>(() => {
  const s = session.value
  const external = s?.connection.provider === 'teams' && s.connection.teams_mode === 'external'
  return TABS.map((value) => ({
    value,
    label: k(`tabs.${value}`),
    count: value === 'panelistes' && s ? s.speakers.length : value === 'inscrits' && s && !external ? s.registrations : undefined,
  }))
})

const importNonce = ref(0)
watch(tab, (value) => {
  if (value !== 'apercu') importNonce.value = 0
})
function importReport(): void {
  importNonce.value = Date.now()
  void router.push(tabLink('apercu'))
}

const cycleStatsLink = computed(() => localePath(`/admin/webinaires/${eventId.value}?onglet=stats`))
const neighbour = (id: string | null): string | undefined =>
  id ? localePath(`/admin/webinaires/${eventId.value}/seances/${id}${tab.value === 'apercu' ? '' : `?onglet=${tab.value}`}`) : undefined
</script>

<template>
  <div data-direction="condensee" class="-mx-4 -mt-6 sm:-mx-6 sm:-mt-8">
    <div v-if="isForbidden" class="mx-auto max-w-[44rem] px-4 py-6 sm:px-6">
      <UiForbiddenState :title="k('forbidden.title')" :description="k('forbidden.description')" :action-to="localePath('/admin')" :action-label="t('nav.admin.dashboard')" />
    </div>

    <div v-else-if="checking || ((!session || !webinar) && status !== 'error')" class="grid gap-6" :aria-label="t('common.a11y.loading')" aria-busy="true">
      <UiSkeletonLoader height="9rem" rounded="0" />
      <div class="mx-auto grid w-full max-w-[90rem] items-start gap-6 px-4 sm:px-6 xl:grid-cols-[minmax(0,1fr)_25rem]">
        <div class="grid gap-6">
          <UiSkeletonLoader height="12rem" />
          <UiSkeletonLoader height="12rem" />
        </div>
        <UiSkeletonLoader height="20rem" />
      </div>
    </div>

    <div v-else-if="!session || !webinar" class="mx-auto max-w-[90rem] px-4 py-6 sm:px-6">
      <UiErrorState :description="loadMessage" :retry-label="t('common.actions.retry')" :retrying="status === 'pending'" @retry="reload()" />
    </div>

    <template v-else>
      <AdminWebinarsSessionBand :webinar="webinar" :session="session" :now-ms="now">
        <template #end>
          <nav class="flex gap-2" :aria-label="k('neighbours')">
            <UiButton
              variant="on-inverse"
              icon="chevron-left"
              icon-only
              :label="k('neighbour.previous')"
              class="size-(--target-min)"
              :to="neighbour(session.previous_session_id)"
              :disabled="!session.previous_session_id"
            />
            <UiButton
              variant="on-inverse"
              icon="chevron-right"
              icon-only
              :label="k('neighbour.next')"
              class="size-(--target-min)"
              :to="neighbour(session.next_session_id)"
              :disabled="!session.next_session_id"
            />
          </nav>
        </template>
      </AdminWebinarsSessionBand>

      <div class="mx-auto max-w-[90rem] px-4 pt-2 sm:px-6">
        <UiTabs :items="tabs" :model-value="tab" :label="k('tabs.sessionLabel')" :to="(item) => tabLink(item.value)" />
      </div>

      <div class="mx-auto max-w-[90rem] px-4 py-6 sm:px-6">
        <AdminWebinarsSessionSpace
          :key="session.session_id"
          :webinar="webinar"
          :session="session"
          :tab="tab"
          :now-ms="now"
          :tab-link="tabLink"
          :cycle-stats-link="cycleStatsLink"
          :import-nonce="importNonce"
          @changed="reload"
          @import-report="importReport"
        />
      </div>
    </template>
  </div>
</template>
