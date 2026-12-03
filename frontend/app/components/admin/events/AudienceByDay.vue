<script setup lang="ts">
import type { ApexFormatterOpts, ApexOptions } from 'apexcharts'
import type { ChartSeries } from '~/composables/useChartTheme'
import type { ActivityAudience } from '~/types/audience'
import type { TimeZoneName } from '~/types/shared'

/**
 * Participations regroupées par journée du programme : le jour où l'activité
 * se tient, pas celui où sa page a été ouverte.
 */
const props = defineProps<{
  activities: ActivityAudience[]
  timezone: TimeZoneName
}>()

const { t, locale } = useI18n()
const { palette, baseOptions, fontFamily } = useChartTheme()
const k = (key: string, params: Record<string, unknown> = {}, plural?: number) =>
  plural === undefined ? t(`admin.event.audience.byDay.${key}`, params) : t(`admin.event.audience.byDay.${key}`, params, plural)
const nf = computed(() => new Intl.NumberFormat(locale.value))
const n = (value: number) => nf.value.format(value)

const days = computed(() => {
  const byDay = new Map<string, { views: number; activities: number }>()
  for (const a of props.activities) {
    const day = civilDay(new Date(a.starts_at), props.timezone)
    const entry = byDay.get(day) ?? { views: 0, activities: 0 }
    entry.views += a.count.views
    entry.activities += 1
    byDay.set(day, entry)
  }
  const label = new Intl.DateTimeFormat(locale.value, { weekday: 'short', day: 'numeric', month: 'short', timeZone: 'UTC' })
  return [...byDay.entries()]
    .sort(([a], [b]) => a.localeCompare(b))
    .map(([day, entry]) => ({ day, label: label.format(new Date(`${day}T12:00:00Z`)), ...entry }))
})

const series = computed<ChartSeries[]>(() => [
  { name: k('series'), data: days.value.map((d) => ({ x: d.label, y: d.views })) },
])

const options = computed<ApexOptions>(() => {
  const base = baseOptions()
  const p = palette.value
  return {
    ...base,
    chart: { ...base.chart, type: 'bar' },
    colors: [p?.chartMeasure ?? ''],
    plotOptions: { bar: { columnWidth: '62%', borderRadius: 4, borderRadiusApplication: 'end', dataLabels: { position: 'top' } } },
    dataLabels: {
      enabled: true,
      offsetY: -20,
      style: { fontSize: '12px', fontWeight: 700, fontFamily: fontFamily.value, colors: [p?.text ?? ''] },
      formatter: (value: string | number | number[]) => (typeof value === 'number' ? n(value) : ''),
    },
    xaxis: { axisTicks: { show: false }, labels: { rotate: -45, hideOverlappingLabels: true } },
    yaxis: { min: 0, tickAmount: 4, labels: { formatter: (v: number) => n(Math.round(v)) } },
    tooltip: {
      ...base.tooltip,
      y: {
        formatter: (_v: number, opts?: ApexFormatterOpts) => {
          const d = days.value[opts?.dataPointIndex ?? -1]
          return d ? k('tooltip', { views: n(d.views), activities: k('activities', { count: n(d.activities) }, d.activities) }) : ''
        },
      },
    },
  }
})

const summary = computed(() =>
  k('summary', { list: days.value.map((d) => k('summaryItem', { day: d.label, views: n(d.views) })).join(' ; ') }),
)
</script>

<template>
  <section v-if="days.length" class="rounded-lg border border-border p-4">
    <h3 class="text-base font-semibold">{{ k('title') }}</h3>
    <p class="mb-3 text-sm text-text-muted">{{ k('help') }}</p>
    <UiChart type="bar" :series="series" :options="options" :height="280" :summary="summary" />
  </section>
</template>
