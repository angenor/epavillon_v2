<script setup lang="ts">
import type { RegistrantFilter, RegistrantLinkState, WebinarRegistrant, WebinarRegistrantPage } from '~/types/admin-webinars'
import type { TimeZoneName } from '~/types/shared'
import type { TableColumn } from '~/types/ui'

/** Les inscrits d'une séance : lien personnel (ou du ePavillon), présence, renvoi. */
interface Props {
  sessionId: string
  timezone: TimeZoneName
  durationMinutes: number
  /** Teams à formulaire externe : le lien du formulaire, pour le dire. */
  registrationUrl?: string | null
}

const props = withDefaults(defineProps<Props>(), { registrationUrl: null })
const { t, locale } = useI18n()
const { tr } = useI18nText()
const dt = useDateTime()
const api = useApi()
const toast = useToast()
const k = (key: string, params: Record<string, unknown> = {}, plural?: number): string =>
  plural === undefined ? t(`admin.webinars.space.registrants.${key}`, params) : t(`admin.webinars.space.registrants.${key}`, params, plural)
const nf = computed(() => new Intl.NumberFormat(locale.value))

const filter = ref<RegistrantFilter>('all')
const search = ref('')
const query = ref('')
const page = ref(1)
watch([filter, query], () => (page.value = 1))

const { data, status, error, refresh } = useAsyncData<WebinarRegistrantPage>(
  `admin-webinar-registrants-${props.sessionId}`,
  () => api.adminWebinars.registrants(props.sessionId, filter.value, query.value, page.value),
  { lazy: true, watch: [filter, query, page, () => props.sessionId] },
)

const gateway = computed(() => data.value?.link_kind === 'gateway')
const columns = computed<TableColumn[]>(() => [
  { key: 'name', label: k('columns.person') },
  { key: 'organization', label: k('columns.organization'), hideOnMobile: true },
  { key: 'country', label: k('columns.country'), hideOnMobile: true },
  { key: 'registered_at', label: k('columns.registered') },
  { key: 'origin', label: k('columns.origin'), hideOnMobile: true },
  { key: 'link', label: k(gateway.value ? 'columns.gatewayLink' : 'columns.link') },
  { key: 'presence', label: k('columns.presence') },
  { key: 'actions', label: k('columns.actions'), align: 'end' },
])
const filters = computed(() => (data.value?.filters ?? []).map((f) => ({ value: f.key, label: k(`filters.${f.key}`), count: f.count })))
const total = computed(() => {
  const d = data.value
  if (!d) return 0
  if (!query.value) return filters.value.find((f) => f.value === filter.value)?.count ?? d.total
  return (d.page - 1) * d.per_page + d.rows.length + (d.rows.length === d.per_page ? 1 : 0)
})

const LINK_TONES: Record<RegistrantLinkState, string> = {
  opened: 'text-success before:bg-current',
  sent: 'text-info before:bg-current',
  failed: 'text-danger before:bg-current',
  joined_page: 'text-success before:bg-current',
  no_click: 'text-text-muted before:border-[1.5px] before:border-current',
}

const registered = (iso: string): string =>
  new Intl.DateTimeFormat(dt.intlLocale.value, { day: 'numeric', month: 'short', year: 'numeric', timeZone: props.timezone }).format(new Date(iso))
const duration = (minutes: number): string =>
  minutes < 60 ? k('minutes', { count: minutes }) : k('hours', { hours: Math.floor(minutes / 60), minutes: String(minutes % 60).padStart(2, '0') })
const share = (minutes: number): string => `${Math.min(100, Math.round((minutes / Math.max(1, props.durationMinutes)) * 100))}%`

const sending = ref<string | null>(null)
async function resend(row: WebinarRegistrant): Promise<void> {
  if (!row.resend) return
  sending.value = row.registration_id
  try {
    await api.adminWebinars.resend(props.sessionId, row.registration_id, { what: row.resend })
    toast.success(k(row.resend === 'link' ? 'linkSent' : 'replaySent', { name: row.name }))
  } catch (caught) {
    toast.error(apiErrorMessage(caught, t))
  } finally {
    sending.value = null
  }
}

const emptyText = computed(() => {
  if (filter.value === 'waitlist' && data.value?.remaining !== null && data.value?.remaining !== undefined) return k('emptyWaitlist', { count: data.value.remaining }, data.value.remaining)
  if (filter.value === 'walk_in') return k('emptyWalkIn')
  return k(filter.value !== 'all' || query.value ? 'emptyFiltered' : 'empty')
})
</script>

<template>
  <section class="grid gap-3" :aria-label="k('title')">
    <UiForbiddenState v-if="isForbiddenError(error)" compact />
    <UiErrorState v-else-if="error && !data" compact :description="apiErrorMessage(error, t)" :on-retry="() => refresh()" />
    <AdminWebinarsPanel v-else-if="data?.external" :title="k('externalTitle')">
      <UiEmptyState compact icon="document" :title="k('externalTitle')" :description="k('externalBody')" />
      <p v-if="props.registrationUrl" class="mt-3 text-center text-sm">
        <a :href="props.registrationUrl" target="_blank" rel="noopener noreferrer" class="font-mono break-all text-accent underline underline-offset-2">{{ props.registrationUrl }}</a>
      </p>
    </AdminWebinarsPanel>
    <template v-else>
      <div class="flex flex-wrap items-baseline gap-x-3 gap-y-1">
        <h2 class="heading-condensed mr-auto text-[1.35rem]">{{ k('title') }}</h2>
        <span v-if="data" class="text-sm text-text-muted">{{ k('count', { count: nf.format(data.total) }, data.total) }}</span>
      </div>
      <UiTable
        :columns="columns"
        :rows="data?.rows ?? []"
        row-key="registration_id"
        row-label-key="name"
        :caption="k('title')"
        visually-hidden-caption
        :loading="status === 'pending' && !data"
        dense
        :hoverable="false"
      >
        <template #toolbar>
          <UiSearchInput v-model="search" class="w-full sm:w-72" :label="k('search')" hide-label :placeholder="k('search')" @search="(value: string) => (query = value)" />
          <AdminWebinarsRegistrantsChips v-if="filters.length > 1" v-model="filter" :options="filters" :label="k('filterLabel')" />
          <AdminWebinarsRegistrantsExportButton class="sm:ml-auto" :load="() => api.adminWebinars.registrantsCsv(props.sessionId)" />
        </template>
        <template #cell-name="{ row }">
          <b class="block font-semibold">{{ row.name }}</b>
          <span class="block text-xs text-text-muted">{{ row.email }}</span>
        </template>
        <template #cell-organization="{ row }">{{ row.organization ?? '' }}</template>
        <template #cell-country="{ row }">{{ row.country_name ? tr(row.country_name) : '' }}</template>
        <template #cell-registered_at="{ row }"><span class="whitespace-nowrap tabular-nums">{{ registered(row.registered_at) }}</span></template>
        <template #cell-origin="{ row }">{{ row.origin ? tr(row.origin) : k('originUnknown') }}</template>
        <template #cell-link="{ row }">
          <span class="inline-flex items-center gap-1.5 font-semibold whitespace-nowrap before:size-2 before:rounded-full before:content-['']" :class="LINK_TONES[row.link_state]">
            {{ k(`link.${row.link_state}`) }}
          </span>
          <span v-if="row.link_error" class="block text-xs text-text-muted">{{ row.link_error }}</span>
        </template>
        <template #cell-presence="{ row }">
          <span v-if="row.attendance.state === 'present' && row.attendance.minutes !== null" class="inline-flex items-center gap-2 whitespace-nowrap tabular-nums">
            <span class="relative h-1.5 w-14 overflow-hidden rounded-full bg-surface-sunken" aria-hidden="true">
              <i class="absolute inset-y-0 left-0 rounded-full bg-success-solid" :style="{ width: share(row.attendance.minutes) }" />
            </span>
            {{ duration(row.attendance.minutes) }}
          </span>
          <span v-else class="whitespace-nowrap text-text-muted">{{ k(`presence.${row.attendance.state}`) }}</span>
        </template>
        <template #cell-actions="{ row }">
          <UiButton
            v-if="row.resend"
            size="sm"
            variant="ghost"
            icon="mail"
            class="whitespace-nowrap max-lg:min-h-(--target-min)"
            :loading="sending === row.registration_id"
            @click="resend(row)"
          >
            {{ k(row.resend === 'link' ? 'resendLink' : 'sendReplay') }}
          </UiButton>
        </template>
        <template #empty>
          <UiEmptyState compact icon="users" :filtered="filter !== 'all' || query !== ''" :title="emptyText" />
        </template>
      </UiTable>
      <div v-if="data && total > data.per_page" class="flex justify-end">
        <UiPagination v-model:page="page" :per-page="data.per_page" :total="total" />
      </div>
    </template>
  </section>
</template>
