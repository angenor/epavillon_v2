<script setup lang="ts">
import type { ApexOptions } from 'apexcharts'
import type { ChartSeries } from '~/composables/useChartTheme'
import type { AudiencePeriod } from '~/types/audience'
import type { TimeZoneName } from '~/types/shared'
import type { TableColumn } from '~/types/ui'

/**
 * L'audience d'une activité : ses chiffres, la courbe des cumuls, puis les
 * jours, le plus récent d'abord. Les jours estimés portent leur marque.
 */
const props = defineProps<{
  sessionId: string
  period: AudiencePeriod
  timezone: TimeZoneName
  publicTo: string
}>()

const { t, locale } = useI18n()
const api = useApi()
const { palette, baseOptions } = useChartTheme()
const k = (key: string, params: Record<string, unknown> = {}) => t(`admin.event.audience.${key}`, params)
const nf = computed(() => new Intl.NumberFormat(locale.value))
const n = (value: number) => nf.value.format(value)
const visitorsOf = (value: number | null) => (value === null ? k('table.unknown') : n(value))
/** Un jour civil de la série : déjà dans le fuseau de l'édition, on ne le recale pas. */
const dayLabel = (day: string) =>
  new Intl.DateTimeFormat(locale.value, { day: '2-digit', month: '2-digit', timeZone: 'UTC' }).format(new Date(`${day}T12:00:00Z`))

const { data, status, error, refresh } = useAsyncData(
  () => `admin-audience-session-${props.sessionId}-${props.period.from ?? ''}-${props.period.to ?? ''}`,
  () => api.audience.activity(props.sessionId, props.period),
  { lazy: true, watch: [() => props.sessionId, () => props.period] },
)

const best = computed(() => {
  const days = data.value?.days ?? []
  return days.reduce<(typeof days)[number] | null>((top, d) => (d.views > (top?.views ?? 0) ? d : top), null)
})

const tiles = computed(() => {
  const d = data.value
  if (!d) return []
  const c = d.activity.count
  const ratio = c.visitors ? c.views / c.visitors : null
  return [
    {
      key: 'views',
      label: k('cards.views'),
      value: n(c.views),
      hint: hasEstimate(c) ? k('cards.estimatedViews', { count: n(c.estimated_views) }) : k('detail.liveViews', { count: n(d.activity.live_views) }),
      estimated: hasEstimate(c),
    },
    {
      key: 'visitors',
      label: k('cards.visitors'),
      value: visitorsOf(c.visitors),
      hint:
        c.visitors === null
          ? k('cards.visitorsUnknown', { count: n(c.measured_visitors) })
          : ratio === null
            ? ''
            : k('detail.perVisitor', { value: new Intl.NumberFormat(locale.value, { maximumFractionDigits: 1 }).format(ratio) }),
      estimated: hasEstimate(c),
    },
    {
      key: 'best',
      label: k('detail.best'),
      value: best.value ? k('detail.bestValue', { count: n(best.value.views) }) : '—',
      hint: best.value ? k('detail.bestOn', { date: dayLabel(best.value.day) }) : '',
      estimated: best.value?.estimated ?? false,
    },
    {
      key: 'rank',
      label: k('detail.rank'),
      value: k('detail.rankValue', { rank: n(d.rank), total: n(d.ranked_of) }),
      hint: d.share === null ? '' : k('detail.share', { value: t('common.formats.percent', { value: n(Math.round(d.share * 100)) }) }),
      estimated: hasEstimate(c),
    },
  ]
})

const series = computed<ChartSeries[]>(() => {
  const days = data.value?.days ?? []
  const lines: ChartSeries[] = [{ name: k('detail.chartViews'), data: days.map((d) => d.cumulative_views) }]
  if (days.every((d) => d.cumulative_visitors !== null)) {
    lines.push({ name: k('detail.chartVisitors'), data: days.map((d) => d.cumulative_visitors ?? 0) })
  }
  return lines
})

const options = computed<ApexOptions>(() => {
  const base = baseOptions()
  const p = palette.value
  return {
    ...base,
    chart: { ...base.chart, type: 'line' },
    colors: [p?.chartMeasure ?? '', p?.chartContext ?? ''],
    stroke: { curve: 'straight', width: [3, 2], dashArray: [0, 5] },
    markers: { size: 0, hover: { size: 5 } },
    legend: { show: true, position: 'top', horizontalAlign: 'left' },
    xaxis: {
      categories: (data.value?.days ?? []).map((d) => dayLabel(d.day)),
      tickAmount: 6,
      axisTicks: { show: false },
      tooltip: { enabled: false },
    },
    yaxis: { min: 0, tickAmount: 4, labels: { formatter: (v: number) => n(Math.round(v)) } },
  }
})

const summary = computed(() => {
  const days = data.value?.days ?? []
  if (!days.length) return ''
  return k('detail.chartSummary', { from: dayLabel(days[0]!.day), to: dayLabel(days.at(-1)!.day), views: n(days.at(-1)!.cumulative_views) })
})

const columns = computed<TableColumn[]>(() => [
  { key: 'day', label: k('detail.day') },
  { key: 'views', label: k('detail.dayViews'), align: 'end' },
  { key: 'visitors', label: k('detail.dayVisitors'), align: 'end' },
  { key: 'cumulative_views', label: k('detail.cumulativeViews'), align: 'end' },
  { key: 'cumulative_visitors', label: k('detail.cumulativeVisitors'), align: 'end', hideOnMobile: true },
])
const newestFirst = computed(() => [...(data.value?.days ?? [])].reverse())
</script>

<template>
  <div class="flex flex-col gap-6">
    <UiButton class="self-start" variant="ghost" size="sm" icon="external-link" :href="publicTo" :label="k('detail.publicPage')" />

    <UiErrorState v-if="error" compact :retry-label="t('common.actions.retry')" @retry="refresh()" />
    <UiLoadingState v-else-if="status === 'pending' && !data" />

    <template v-else-if="data">
      <UiAlert v-if="data.estimate_basis" intent="warning" compact :title="k('estimate.title')" :message="k('estimate.message', { basis: data.estimate_basis })" />

      <dl class="grid grid-cols-2 gap-3">
        <div v-for="tile in tiles" :key="tile.key" class="rounded-lg border border-border p-3" :class="{ 'border-warning-border bg-warning-surface': tile.estimated }">
          <dt class="flex items-center gap-2 text-sm text-text-secondary">
            {{ tile.label }}
            <span v-if="tile.estimated" class="rounded-sm bg-warning-surface px-1 text-xs font-semibold text-warning">{{ k('estimate.badge') }}</span>
          </dt>
          <dd class="mt-1 text-2xl font-semibold tabular-nums">{{ tile.value }}</dd>
          <dd v-if="tile.hint" class="text-xs text-text-muted">{{ tile.hint }}</dd>
        </div>
      </dl>

      <section v-if="data.days.length">
        <h3 class="mb-2 text-base font-semibold">{{ k('detail.chartTitle') }}</h3>
        <UiChart type="line" :series="series" :options="options" :height="240" :summary="summary" />
      </section>

      <section>
        <h3 class="mb-2 text-base font-semibold">{{ k('detail.daysTitle') }}</h3>
        <UiTable :columns="columns" :rows="newestFirst" row-key="day" :caption="k('detail.daysTitle')" visually-hidden-caption dense :hoverable="false">
          <template #cell-day="{ row }">
            {{ dayLabel(row.day) }}
            <span v-if="row.estimated" class="ms-1 rounded-sm bg-warning-surface px-1 text-xs font-semibold text-warning">{{ k('table.estimatedMark') }}</span>
          </template>
          <template #cell-views="{ row }"><span class="tabular-nums">{{ n(row.views) }}</span></template>
          <template #cell-visitors="{ row }"><span class="tabular-nums">{{ visitorsOf(row.visitors) }}</span></template>
          <template #cell-cumulative_views="{ row }"><span class="font-semibold tabular-nums">{{ n(row.cumulative_views) }}</span></template>
          <template #cell-cumulative_visitors="{ row }"><span class="tabular-nums">{{ visitorsOf(row.cumulative_visitors) }}</span></template>
          <template #empty>
            <UiEmptyState :title="k('detail.noDays')" compact />
          </template>
        </UiTable>
      </section>
    </template>
  </div>
</template>
