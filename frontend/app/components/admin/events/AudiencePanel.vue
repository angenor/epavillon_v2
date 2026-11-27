<script setup lang="ts">
import type { ActivityAudience } from '~/types/audience'
import type { TimeZoneName } from '~/types/shared'
import type { SelectOption, TableColumn } from '~/types/ui'
import type { AudiencePeriodChoice } from '~/utils/audience'

/**
 * Onglet « Audience » de la fiche d'édition : vues et visiteurs distincts de
 * chaque activité publiée, cumulés, et leur total. Une activité ouverte montre
 * sa série jour par jour dans un tiroir.
 *
 * Tout chiffre qui comprend une estimation le dit : sur sa carte, sur sa ligne
 * (« est. ») et dans l'export. Une ligne copiée ne doit pas perdre l'information.
 */
const props = defineProps<{
  eventId: string
  timezone: TimeZoneName
  editionSlug: string
  city: string | null
}>()

const { t, locale } = useI18n()
const { tr } = useI18nText()
const { date, dateTime, time } = useDateTime()
const localePath = useLocalePath()
const api = useApi()
const k = (key: string, params: Record<string, unknown> = {}, plural?: number) =>
  plural === undefined ? t(`admin.event.audience.${key}`, params) : t(`admin.event.audience.${key}`, params, plural)
const nf = computed(() => new Intl.NumberFormat(locale.value))
const n = (value: number) => nf.value.format(value)

const choice = ref<AudiencePeriodChoice>('all')
const custom = reactive<{ from: string | null; to: string | null }>({ from: null, to: null })
const period = computed(() => audiencePeriod(choice.value, props.timezone, custom))
const periodOptions = computed<SelectOption[]>(() =>
  (['all', 'last7', 'today', 'custom'] as const).map((value) => ({ value, label: k(`period.${value}`) })),
)

const { data, status, error, refresh } = useAsyncData(
  () => `admin-audience-${props.eventId}-${period.value.from ?? ''}-${period.value.to ?? ''}`,
  () => api.audience.edition(props.eventId, period.value),
  { lazy: true, watch: [period] },
)

const query = ref('')
const rows = computed(() => {
  const all = data.value?.activities ?? []
  const q = query.value.trim().toLocaleLowerCase(locale.value)
  if (!q) return all
  return all.filter((a) => `${tr(a.title)} ${a.organization_name ?? ''}`.toLocaleLowerCase(locale.value).includes(q))
})

const totals = computed(() => data.value?.totals ?? null)
const estimated = computed(() => (totals.value ? hasEstimate(totals.value) : false))
const viewed = computed(() => (data.value?.activities ?? []).filter((a) => a.count.views > 0).length)
const total = computed(() => data.value?.activities.length ?? 0)
const share = (a: ActivityAudience) => (totals.value && totals.value.views > 0 ? a.count.views / totals.value.views : 0)
const percent = (ratio: number) => t('common.formats.percent', { value: n(Math.round(ratio * 100)) })
const visitorsOf = (value: number | null) => (value === null ? k('table.unknown') : n(value))

const cards = computed(() => {
  const c = totals.value
  const d = data.value
  if (!c || !d) return []
  return [
    {
      key: 'views',
      label: k('cards.views'),
      value: n(c.views),
      hint: hasEstimate(c) ? k('cards.estimatedViews', { count: n(c.estimated_views) }) : k('cards.allActivities'),
      icon: 'chart',
      tone: hasEstimate(c) ? ('warning' as const) : ('neutral' as const),
    },
    {
      key: 'visitors',
      label: k('cards.visitors'),
      value: c.visitors === null ? k('table.unknown') : n(c.visitors),
      hint:
        c.visitors === null
          ? k('cards.visitorsUnknown', { count: n(c.measured_visitors) })
          : hasEstimate(c)
            ? k('cards.estimatedVisitors', { count: n(c.estimated_visitors ?? 0) })
            : k('cards.allActivities'),
      icon: 'users',
      tone: hasEstimate(c) ? ('warning' as const) : ('neutral' as const),
    },
    {
      key: 'activities',
      label: k('cards.activities'),
      value: n(viewed.value),
      unit: k('cards.activitiesOf', { total: n(total.value) }),
      hint: hasEstimate(c)
        ? k('cards.estimatedActivities')
        : k('cards.neverOpened', { count: n(total.value - viewed.value) }, total.value - viewed.value),
      icon: 'calendar',
      tone: hasEstimate(c) ? ('warning' as const) : ('neutral' as const),
    },
    {
      key: 'since',
      label: k('cards.since'),
      value: d.measured_since ? date(d.measured_since, props.timezone) : '—',
      hint: hasEstimate(c)
        ? k('cards.estimatedActivities')
        : d.last_view_at
          ? k('cards.lastView', { date: dateTime(d.last_view_at, props.timezone) })
          : k('cards.notYet'),
      icon: 'clock',
      tone: hasEstimate(c) ? ('warning' as const) : ('neutral' as const),
    },
  ]
})

const columns = computed<TableColumn[]>(() => [
  { key: 'activity', label: k('table.activity') },
  { key: 'date', label: k('table.date'), hideOnMobile: true },
  { key: 'views', label: k('table.views'), align: 'end' },
  { key: 'visitors', label: k('table.visitors'), align: 'end' },
  { key: 'share', label: k('table.share'), hideOnMobile: true },
  { key: 'last', label: k('table.last'), hideBelow: 'lg' },
])

const opened = ref<ActivityAudience | null>(null)
const publicTo = (a: ActivityAudience) =>
  localePath({ name: 'activity-edition-session', params: { edition: props.editionSlug, session: a.slug } })

function exportCsv(): void {
  const d = data.value
  if (!d) return
  const lines: Array<Array<string | number | null>> = [
    [
      k('table.activity'),
      k('csv.organization'),
      k('table.date'),
      k('table.views'),
      k('csv.estimated'),
      k('table.visitors'),
      k('csv.estimatedVisitors'),
      k('csv.liveViews'),
      k('table.last'),
    ],
    ...rows.value.map((a) => [
      tr(a.title),
      a.organization_name,
      dateTime(a.starts_at, a.timezone),
      a.count.views,
      a.count.estimated_views,
      a.count.visitors ?? k('table.unknown'),
      a.count.estimated_visitors ?? k('table.unknown'),
      a.live_views,
      a.last_view_at ? dateTime(a.last_view_at, props.timezone) : null,
    ]),
  ]
  if (d.estimate_basis) lines.push([], [k('estimate.badge'), d.estimate_basis])
  const blob = new Blob([audienceCsv(lines)], { type: 'text/csv;charset=utf-8' })
  const link = document.createElement('a')
  link.href = URL.createObjectURL(blob)
  link.download = k('csv.file', { edition: props.editionSlug })
  link.click()
  URL.revokeObjectURL(link.href)
}
</script>

<template>
  <section class="flex flex-col gap-5">
    <div class="flex flex-wrap items-end gap-3">
      <UiSelect v-model="choice" class="w-full sm:w-64" :label="k('period.label')" :options="periodOptions" />
      <template v-if="choice === 'custom'">
        <UiDatePicker v-model="custom.from" class="w-full sm:w-44" :label="k('period.from')" :max="custom.to ?? undefined" />
        <UiDatePicker v-model="custom.to" class="w-full sm:w-44" :label="k('period.to')" :min="custom.from ?? undefined" />
      </template>
      <UiSearchInput v-model="query" class="min-w-0 flex-1 basis-56" :placeholder="k('search')" :result-count="query ? rows.length : null" />
      <UiButton variant="secondary" icon="download" :label="k('export')" :disabled="!data?.activities.length" @click="exportCsv" />
    </div>

    <UiErrorState v-if="error" :retry-label="t('common.actions.retry')" @retry="refresh()" />

    <template v-else>
      <UiAlert v-if="estimated && data?.estimate_basis" intent="warning" :title="k('estimate.title')" :message="k('estimate.message', { basis: data.estimate_basis })" />

      <div class="grid grid-cols-1 gap-3 sm:grid-cols-2 xl:grid-cols-4">
        <template v-if="status === 'pending' && !data">
          <UiSkeletonLoader v-for="i in 4" :key="i" class="h-28 rounded-lg" />
        </template>
        <AdminStatCard
          v-for="card in cards"
          v-else
          :key="card.key"
          class="h-full"
          :label="card.label"
          :value="card.value"
          :unit="card.unit"
          :hint="card.hint"
          :icon="card.icon"
          :tone="card.tone"
        />
      </div>
      <p class="text-xs text-text-muted">{{ k('sumNote') }}</p>

      <UiEmptyState v-if="data && !data.activities.some((a) => a.count.views > 0)" :title="k('empty.title')" :description="k('empty.description')" compact />

      <UiTable
        :columns="columns"
        :rows="rows"
        row-key="session_id"
        :caption="k('table.caption')"
        visually-hidden-caption
        :loading="status === 'pending' && !data"
        dense
        @row-click="(row: ActivityAudience) => (opened = row)"
      >
        <template #cell-activity="{ row }">
          <button type="button" class="cursor-pointer text-start font-semibold text-text-link hover:underline" @click.stop="opened = row">
            {{ tr(row.title) }}
          </button>
          <span v-if="row.organization_name" class="block text-xs text-text-muted">{{ row.organization_name }}</span>
        </template>
        <template #cell-date="{ row }">
          {{ date(row.starts_at, row.timezone) }}
          <span class="block text-xs text-text-muted">{{ time(row.starts_at, row.timezone) }}</span>
        </template>
        <template #cell-views="{ row }">
          <span class="font-semibold tabular-nums" :class="{ 'text-text-muted': row.count.views === 0 }">{{ n(row.count.views) }}</span>
          <span
            v-if="hasEstimate(row.count)"
            class="ms-1 rounded-sm bg-warning-surface px-1 text-xs font-semibold text-warning"
            :title="k('table.estimatedTitle', { count: n(row.count.estimated_views) })"
          >{{ k('table.estimatedMark') }}</span>
        </template>
        <template #cell-visitors="{ row }">
          <span class="tabular-nums" :class="{ 'text-text-muted': !row.count.visitors }">{{ visitorsOf(row.count.visitors) }}</span>
        </template>
        <template #cell-share="{ row }">
          <span class="flex items-center gap-2">
            <span class="h-2 rounded-full bg-accent" :style="{ width: `${Math.round(share(row) * 96)}px` }" />
            <span class="text-xs whitespace-nowrap text-text-secondary">{{ percent(share(row)) }}</span>
          </span>
        </template>
        <template #cell-last="{ row }">
          <span v-if="row.last_view_at">{{ dateTime(row.last_view_at, props.timezone) }}</span>
          <span v-else class="text-text-muted">{{ row.count.views ? '—' : k('table.never') }}</span>
        </template>
        <template #empty>
          <UiEmptyState :title="k('empty.search')" compact filtered />
        </template>
      </UiTable>

      <p v-if="totals" class="flex flex-wrap justify-end gap-x-6 text-sm font-semibold tabular-nums">
        <span>{{ k('table.total', { count: n(total) }, total) }}</span>
        <span>{{ n(totals.views) }} {{ k('table.views').toLocaleLowerCase(locale) }}</span>
        <span>{{ visitorsOf(totals.visitors) }} {{ k('table.visitors').toLocaleLowerCase(locale) }}</span>
        <span v-if="estimated" class="rounded-sm bg-warning-surface px-1 text-xs text-warning">{{ k('estimate.badge') }}</span>
      </p>
    </template>

    <UiDrawer
      :open="opened !== null"
      :title="opened ? tr(opened.title) : ''"
      :description="opened?.organization_name ?? undefined"
      width="46rem"
      @update:open="(value: boolean) => { if (!value) opened = null }"
    >
      <AdminEventsAudienceDetail
        v-if="opened"
        :session-id="opened.session_id"
        :period="period"
        :timezone="props.timezone"
        :public-to="publicTo(opened)"
      />
    </UiDrawer>
  </section>
</template>
