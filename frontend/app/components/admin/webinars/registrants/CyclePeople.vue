<script setup lang="ts">
import type { CyclePeopleFilter, WebinarCyclePeoplePage } from '~/types/admin-webinars'
import type { TimeZoneName } from '~/types/shared'
import type { TableColumn } from '~/types/ui'

/** Les personnes inscrites au cycle : une ligne par personne, une colonne par séance ouverte aux inscriptions. */
interface Props {
  eventId: string
  timezone: TimeZoneName
}

const props = defineProps<Props>()
const { t, locale } = useI18n()
const { tr } = useI18nText()
const dt = useDateTime()
const api = useApi()
const k = (key: string, params: Record<string, unknown> = {}, plural?: number): string =>
  plural === undefined ? t(`admin.webinars.space.people.${key}`, params) : t(`admin.webinars.space.people.${key}`, params, plural)
const nf = computed(() => new Intl.NumberFormat(locale.value))

const filter = ref<CyclePeopleFilter>('all')
const search = ref('')
const query = ref('')
const page = ref(1)
watch([filter, query], () => (page.value = 1))

const { data, status, error, refresh } = useAsyncData<WebinarCyclePeoplePage>(
  `admin-webinar-people-${props.eventId}`,
  () => api.adminWebinars.people(props.eventId, filter.value, query.value, page.value),
  { lazy: true, watch: [filter, query, page] },
)

type Person = WebinarCyclePeoplePage['rows'][number]
const sessions = computed(() => data.value?.sessions ?? [])
const columns = computed<TableColumn[]>(() => [
  { key: 'name', label: k('columns.person') },
  { key: 'organization', label: k('columns.organization'), hideOnMobile: true },
  { key: 'country', label: k('columns.country'), hideOnMobile: true },
  ...sessions.value.map((s, index) => ({ key: `s${index}`, label: journalShortDay(s.starts_at, props.timezone, dt.intlLocale.value), align: 'center' as const })),
  { key: 'measured', label: k('columns.presence'), align: 'end' },
])
const sessionKeys = computed(() => sessions.value.map((_, index) => `s${index}`))

function measured(row: Person): string {
  const present = row.marks.filter((m) => m === 'present').length
  const total = row.marks.filter((m) => m === 'present' || m === 'absent').length
  return total ? k('measured', { present, count: total }, total) : k('noneMeasured')
}

const filters = computed(() => (data.value?.filters ?? []).map((f) => ({ value: f.key, label: k(`filters.${f.key}`), count: f.count })))
const count = computed(() => (data.value ? k('count', { people: nf.value.format(data.value.people), registrations: nf.value.format(data.value.registrations) }) : null))
/** Le contrat ne compte pas les lignes d'une recherche : sans terme, le compte de la puce ; avec, au moins ce qui est vu. */
const total = computed(() => {
  const d = data.value
  if (!d) return 0
  if (!query.value) return filters.value.find((f) => f.value === filter.value)?.count ?? d.people
  return (d.page - 1) * d.per_page + d.rows.length + (d.rows.length === d.per_page ? 1 : 0)
})
const MARKS = ['present', 'absent', 'unknown', 'upcoming', 'none'] as const
</script>

<template>
  <section class="grid gap-3" :aria-label="k('title')">
    <div class="flex flex-wrap items-baseline gap-x-3 gap-y-1">
      <h2 class="heading-condensed mr-auto text-[1.35rem]">{{ k('title') }}</h2>
      <span v-if="count" class="text-sm text-text-muted">{{ count }}</span>
    </div>

    <UiForbiddenState v-if="isForbiddenError(error)" compact />
    <UiErrorState v-else-if="error && !data" compact :description="apiErrorMessage(error, t)" :on-retry="() => refresh()" />
    <template v-else>
      <UiTable
        :columns="columns"
        :rows="data?.rows ?? []"
        row-key="person_key"
        row-label-key="name"
        :caption="k('title')"
        visually-hidden-caption
        :loading="status === 'pending' && !data"
        dense
        :hoverable="false"
      >
        <template #toolbar>
          <UiSearchInput v-model="search" class="w-full sm:w-72" :label="k('search')" hide-label :placeholder="k('search')" @search="(value: string) => (query = value)" />
          <AdminWebinarsRegistrantsChips v-if="filters.length" v-model="filter" :options="filters" :label="k('filterLabel')" />
          <AdminWebinarsRegistrantsExportButton class="sm:ml-auto" :load="() => api.adminWebinars.peopleCsv(props.eventId)" />
        </template>
        <template #cell-name="{ row }">
          <b class="block font-semibold">{{ row.name }}</b>
          <span class="block text-xs text-text-muted">{{ row.email }}</span>
        </template>
        <template #cell-organization="{ row }">{{ row.organization ?? '' }}</template>
        <template #cell-country="{ row }">{{ row.country_name ? tr(row.country_name) : '' }}</template>
        <template v-for="(key, index) in sessionKeys" #[`cell-${key}`]="{ row }" :key="key">
          <AdminWebinarsRegistrantsMark :mark="row.marks[index] ?? 'none'" />
        </template>
        <template #cell-measured="{ row }">
          <span class="whitespace-nowrap tabular-nums" :class="row.marks.some((m) => m === 'present' || m === 'absent') ? '' : 'text-text-muted'">{{ measured(row) }}</span>
        </template>
        <template #empty>
          <UiEmptyState compact icon="users" :filtered="filter !== 'all' || query !== ''" :title="k(filter !== 'all' || query ? 'emptyFiltered' : 'empty')" />
        </template>
      </UiTable>

      <div class="flex flex-wrap items-center justify-between gap-x-5 gap-y-3">
        <ul class="flex flex-wrap gap-x-4 gap-y-1.5 text-xs text-text-secondary" :aria-label="k('legend')">
          <li v-for="mark in MARKS" :key="mark" class="inline-flex items-center gap-1.5">
            <AdminWebinarsRegistrantsMark :mark="mark" aria-hidden="true" />
            {{ k(`marks.${mark}`) }}
          </li>
        </ul>
        <UiPagination v-if="data && total > data.per_page" v-model:page="page" :per-page="data.per_page" :total="total" />
      </div>
    </template>
  </section>
</template>
