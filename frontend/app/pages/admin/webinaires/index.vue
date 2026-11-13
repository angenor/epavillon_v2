<script setup lang="ts">
import type { WebinarAlert, WebinarListRow, WebinarListScreen } from '~/types/admin-webinars'
import type { EffectivePermission } from '~/types/identity'

/**
 * LISTE DES WEBINAIRES : `/admin/webinaires`. Maquette :
 * docs/maquettes/webinaires/back-office.html, écran « liste ».
 *
 * Filtres dans l'adresse (`?type=cycle|ponctuel&periode=termines&q=`) : une vue
 * filtrée se partage et survit au retour arrière.
 */

definePageMeta({
  layout: 'admin',
  middleware: ['auth'],
  breadcrumb: [{ labelKey: 'nav.admin.webinars' }],
})

type TypeFilter = 'all' | 'cycle' | 'standalone'
type PeriodFilter = 'upcoming' | 'past'

const { t } = useI18n()
const { tr } = useI18nText()
const dt = useDateTime()
const api = useApi()
const auth = useAuthStore()
const route = useRoute()
const router = useRouter()
const toast = useToast()
const localePath = useLocalePath()
const k = (key: string, params: Record<string, unknown> = {}, plural?: number): string =>
  plural === undefined ? t(`admin.webinars.list.${key}`, params) : t(`admin.webinars.list.${key}`, params, plural)

useHead(() => ({ title: k('title') }))

const { data: granted, status: permissionStatus } = await useAsyncData<EffectivePermission[]>(
  'admin-webinars-list-permissions',
  async () => (auth.person ? api.identity.permissions(auth.person.id) : []),
  { default: () => [], lazy: true },
)
const canManage = computed(() =>
  granted.value.some((entry) => entry.permission_code === 'event.webinar.manage' && (entry.scope_type === 'global' || entry.scope_type === 'webinars')),
)
const checking = computed(() => permissionStatus.value === 'pending' || permissionStatus.value === 'idle')

const { data: screen, status, error, refresh } = await useAsyncData<WebinarListScreen>('admin-webinars-list', () => api.adminWebinars.list(), {
  lazy: true,
})
const isForbidden = computed(() => (!checking.value && !canManage.value) || isForbiddenError(error.value))
const loadMessage = computed(() => (error.value ? apiErrorMessage(error.value, t) : undefined))

// L'horloge du bandeau. Partagée avec le rendu serveur pour que l'hydratation lise la même minute.
const now = useState('admin-webinars-now', () => Date.now())
let ticker: ReturnType<typeof setInterval> | null = null
onMounted(() => {
  now.value = Date.now()
  ticker = setInterval(() => (now.value = Date.now()), 15_000)
})
onBeforeUnmount(() => {
  if (ticker) clearInterval(ticker)
})

const timezone = computed(() => screen.value?.timezone ?? 'Europe/Paris')
const clock = computed(() => dt.time(now.value, timezone.value))
const clockLabel = computed(() =>
  k('band.clock', { zone: dt.zoneLabel(timezone.value), offset: dt.zoneOffsetShort(timezone.value, now.value) }),
)

// ---------------------------------------------------------------------------
// Filtres, dans l'adresse
// ---------------------------------------------------------------------------

const queryOf = (key: string): string => (typeof route.query[key] === 'string' ? (route.query[key] as string) : '')
const typeFilter = ref<TypeFilter>(queryOf('type') === 'cycle' ? 'cycle' : queryOf('type') === 'ponctuel' ? 'standalone' : 'all')
const periodFilter = ref<PeriodFilter>(['termines', 'terminés'].includes(queryOf('periode')) ? 'past' : 'upcoming')
const search = ref(queryOf('q'))

// Une seule écriture de l'adresse pour les trois filtres : deux `replace` successifs liraient la même adresse de départ.
watch([typeFilter, periodFilter, search], ([type, period, q]) => {
  const query: Record<string, string> = {}
  if (type !== 'all') query.type = type === 'cycle' ? 'cycle' : 'ponctuel'
  if (period === 'past') query.periode = 'termines'
  if (q.trim()) query.q = q.trim()
  void router.replace({ query })
})

function resetFilters(): void {
  typeFilter.value = 'all'
  search.value = ''
}

const fold = (value: string): string => value.normalize('NFD').replace(/\p{Diacritic}/gu, '').toLocaleLowerCase()

const rows = computed(() => screen.value?.rows ?? [])
const isPast = (row: WebinarListRow): boolean => Date.parse(row.ends_at) <= now.value
const anchorMs = (row: WebinarListRow): number => Date.parse(row.focus_session?.starts_at ?? row.ends_at)

const filtered = computed(() => {
  const needle = fold(search.value.trim())
  return rows.value.filter((row) => {
    if (typeFilter.value !== 'all' && row.kind !== typeFilter.value) return false
    if (!needle) return true
    return [row.title.fr, row.title.en, tr(row.title)].some((value) => value && fold(value).includes(needle))
  })
})
const upcoming = computed(() => filtered.value.filter((row) => !isPast(row)).sort((a, b) => anchorMs(a) - anchorMs(b)))
const finished = computed(() => filtered.value.filter(isPast).sort((a, b) => anchorMs(b) - anchorMs(a)))
const RECENT = 3
const recent = computed(() => finished.value.slice(0, RECENT))
const nextId = computed(() => upcoming.value[0]?.event_id ?? null)
const isFiltered = computed(() => typeFilter.value !== 'all' || search.value.trim() !== '')

const bandMeta = computed(() => {
  const cycles = rows.value.filter((row) => row.kind === 'cycle').length
  const standalones = rows.value.length - cycles
  const providers = new Set(rows.value.map((row) => row.provider))
  const parts = [k('band.cycles', { count: cycles }, cycles), k('band.standalones', { count: standalones }, standalones)]
  if (providers.size) parts.push(k(`band.providers.${providers.size > 1 ? 'both' : [...providers][0]}`))
  return parts
})

const typeOptions = computed(() => [
  { value: 'all' as const, label: k('filters.all') },
  { value: 'cycle' as const, label: k('filters.cycles') },
  { value: 'standalone' as const, label: k('filters.standalones') },
])
const periodOptions = computed(() => [
  { value: 'upcoming' as const, label: k('filters.upcoming') },
  { value: 'past' as const, label: k('filters.past') },
])

// ---------------------------------------------------------------------------
// Relancer une réunion Zoom (route de la régie), puis relire
// ---------------------------------------------------------------------------

const relaunching = ref<string | null>(null)

async function relaunch(sessionId: string): Promise<void> {
  if (relaunching.value) return
  relaunching.value = sessionId
  try {
    await api.meetings.sync(sessionId, { external_id: null })
    toast.success(k('relaunched'))
    await refresh()
  } catch (caught) {
    toast.error(apiErrorMessage(caught, t))
  } finally {
    relaunching.value = null
  }
}

const onAlertRelaunch = (alert: WebinarAlert): void => {
  if (alert.session_id) void relaunch(alert.session_id)
}
</script>

<template>
  <div data-direction="condensee" class="-mx-4 -mt-6 sm:-mx-6 sm:-mt-8">
    <AdminWebinarsBand :title="k('band.title')" :accent="k('band.accent')" :figure="clock" :figure-label="clockLabel">
      <template v-if="!isForbidden && screen && rows.length" #meta>
        <span v-for="part in bandMeta" :key="part">{{ part }}</span>
      </template>
      <template v-if="canManage" #end>
        <UiButton variant="on-inverse" icon="plus" :to="localePath('/admin/webinaires/nouveau')">{{ k('band.create') }}</UiButton>
      </template>
    </AdminWebinarsBand>

    <div v-if="isForbidden" class="mx-auto max-w-[44rem] px-4 py-6 sm:px-6">
      <UiForbiddenState
        :title="k('forbidden.title')"
        :description="k('forbidden.description')"
        :action-to="localePath('/admin')"
        :action-label="t('nav.admin.dashboard')"
      />
    </div>

    <div
      v-else-if="checking || (!screen && status !== 'error')"
      class="mx-auto grid max-w-[90rem] items-start gap-6 px-4 py-6 sm:px-6 xl:grid-cols-[minmax(0,1fr)_25rem]"
      :aria-label="t('common.a11y.loading')"
      aria-busy="true"
    >
      <AdminWebinarsPanel :title="k('panels.upcoming')" flush>
        <div v-for="n in 3" :key="n" class="grid grid-cols-[4.75rem_minmax(0,1fr)] gap-4 border-b border-border-subtle px-4 py-4 last:border-b-0 sm:px-5 md:grid-cols-[7rem_minmax(0,1fr)]">
          <UiSkeletonLoader height="2rem" />
          <div class="grid gap-2">
            <UiSkeletonLoader variant="text" width="40%" />
            <UiSkeletonLoader variant="text" width="70%" />
            <UiSkeletonLoader variant="text" width="55%" />
          </div>
        </div>
      </AdminWebinarsPanel>
      <AdminWebinarsPanel :title="k('alerts.title')">
        <UiSkeletonLoader variant="text" :lines="4" />
      </AdminWebinarsPanel>
    </div>

    <div v-else-if="!screen" class="mx-auto max-w-[90rem] px-4 py-6 sm:px-6">
      <UiErrorState
        :description="loadMessage"
        :retry-label="t('common.actions.retry')"
        :retrying="status === 'pending'"
        @retry="refresh()"
      />
    </div>

    <div v-else-if="!rows.length" class="mx-auto max-w-[90rem] px-4 py-6 sm:px-6">
      <UiEmptyState
        icon="video"
        :title="k('empty.title')"
        :description="k('empty.description')"
        :action-label="k('band.create')"
        :action-to="localePath('/admin/webinaires/nouveau')"
      />
    </div>

    <div v-else class="mx-auto grid max-w-[90rem] items-start gap-6 px-4 py-6 sm:px-6 xl:grid-cols-[minmax(0,1fr)_25rem]">
      <div class="grid min-w-0 gap-6">
        <div class="flex flex-wrap items-center gap-2.5">
          <AdminWebinarsCreateSegmented v-model="typeFilter" :options="typeOptions" :label="k('filters.type')" class="w-full sm:w-fit" />
          <AdminWebinarsCreateSegmented v-model="periodFilter" :options="periodOptions" :label="k('filters.period')" class="w-full sm:w-fit" />
          <UiSearchInput
            v-model="search"
            class="w-full sm:w-72"
            :label="k('filters.search')"
            hide-label
            :placeholder="k('filters.search')"
            :debounce="0"
            :result-count="isFiltered ? filtered.length : null"
          />
        </div>

        <template v-if="periodFilter === 'upcoming'">
          <AdminWebinarsPanel :title="k('panels.upcoming')" :count="k('panels.count', { count: upcoming.length }, upcoming.length)" flush>
            <ol v-if="upcoming.length" class="m-0 list-none p-0">
              <AdminWebinarsListRow
                v-for="row in upcoming"
                :key="row.event_id"
                :row="row"
                :now-ms="now"
                :is-next="row.event_id === nextId"
                :relaunching="relaunching !== null && relaunching === row.focus_session?.session_id"
                @relaunch="relaunch"
              />
            </ol>
            <UiEmptyState
              v-else
              compact
              class="m-4 sm:m-5"
              :filtered="isFiltered"
              :title="k(isFiltered ? 'empty.filtered' : 'empty.noUpcoming')"
              :action-label="isFiltered ? k('empty.reset') : k('band.create')"
              :action-to="isFiltered ? undefined : localePath('/admin/webinaires/nouveau')"
              @action="resetFilters"
            />
          </AdminWebinarsPanel>

          <AdminWebinarsPanel v-if="recent.length" :title="k('panels.recent')" :count="String(recent.length)" flush>
            <ol class="m-0 list-none p-0">
              <AdminWebinarsListRow v-for="row in recent" :key="row.event_id" :row="row" :now-ms="now" />
            </ol>
            <template v-if="finished.length > recent.length" #footer>
              <UiButton size="sm" variant="ghost" class="max-lg:min-h-(--target-min)" @click="periodFilter = 'past'">
                {{ k('panels.allPast', { count: finished.length }, finished.length) }}
              </UiButton>
            </template>
          </AdminWebinarsPanel>
        </template>

        <AdminWebinarsPanel v-else :title="k('panels.past')" :count="k('panels.count', { count: finished.length }, finished.length)" flush>
          <ol v-if="finished.length" class="m-0 list-none p-0">
            <AdminWebinarsListRow v-for="row in finished" :key="row.event_id" :row="row" :now-ms="now" />
          </ol>
          <UiEmptyState
            v-else
            compact
            class="m-4 sm:m-5"
            :filtered="isFiltered"
            :title="k(isFiltered ? 'empty.filtered' : 'empty.noPast')"
            :action-label="isFiltered ? k('empty.reset') : undefined"
            @action="resetFilters"
          />
        </AdminWebinarsPanel>
      </div>

      <aside class="grid min-w-0 gap-6" :aria-label="k('alerts.title')">
        <AdminWebinarsListAlerts :alerts="screen.alerts" :busy-session-id="relaunching" @relaunch="onAlertRelaunch" />
      </aside>
    </div>
  </div>
</template>
