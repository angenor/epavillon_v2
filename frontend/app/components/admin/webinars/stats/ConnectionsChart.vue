<script setup lang="ts">
import type { ApexOptions } from 'apexcharts'
import type { ChartSeries } from '~/composables/useChartTheme'
import type { WebinarSessionStats } from '~/types/admin-webinars'
import type { TimeZoneName } from '~/types/shared'

/**
 * Personnes connectées minute par minute (Zoom), une seule série en aire.
 * L'axe des heures est écrit dans le fuseau de la séance, pas celui du
 * navigateur : l'abscisse est numérique et chaque libellé passe par `useDateTime`.
 */
const props = defineProps<{
  connections: NonNullable<WebinarSessionStats['connections']>
  peak: WebinarSessionStats['peak']
  timezone: TimeZoneName
}>()

const { t, locale } = useI18n()
const { time, timeWithZone } = useDateTime()
const { palette, baseOptions, fontFamily } = useChartTheme()
const k = (key: string) => `admin.webinars.stats.session.${key}`
const nf = computed(() => new Intl.NumberFormat(locale.value))

const series = computed<ChartSeries[]>(() => [
  { name: t(k('connected')), data: props.connections.map((c): [number, number] => [Date.parse(c.at), c.count]) },
])

/** Graduations au quart d'heure rond, depuis la première minute. */
const QUARTER = 15 * 60_000
const range = computed(() => {
  const times = props.connections.map((c) => Date.parse(c.at))
  const min = Math.min(...times)
  const quarters = Math.max(1, Math.ceil((Math.max(...times) - min) / QUARTER))
  return { min, max: min + quarters * QUARTER, ticks: quarters }
})

const options = computed<ApexOptions>(() => {
  const base = baseOptions()
  const p = palette.value
  const peak = props.peak
  return {
    ...base,
    chart: { ...base.chart, type: 'area' },
    colors: [p?.chartMeasure ?? ''],
    fill: { type: 'solid', colors: [p?.chartTotal ?? ''], opacity: 1 },
    stroke: { curve: 'straight', width: 2, lineCap: 'round' },
    markers: { size: 0, hover: { size: 5 }, strokeColors: p?.surface },
    xaxis: {
      type: 'numeric',
      min: range.value.min,
      max: range.value.max,
      tickAmount: range.value.ticks <= 8 ? range.value.ticks : Math.ceil(range.value.ticks / 2),
      axisTicks: { show: false },
      labels: { formatter: (v: string) => time(Number(v), props.timezone) },
      tooltip: { enabled: false },
    },
    yaxis: { min: 0, tickAmount: 4, labels: { formatter: (v: number) => nf.value.format(Math.round(v)) } },
    annotations: peak
      ? {
          points: [{
            x: Date.parse(peak.at),
            y: peak.count,
            marker: { size: 5, fillColor: p?.chartMeasure, strokeColor: p?.surface, strokeWidth: 2 },
            label: {
              text: t(k('peak'), { count: nf.value.format(peak.count), time: time(peak.at, props.timezone) }),
              borderWidth: 0,
              offsetY: -4,
              style: { background: 'transparent', color: p?.text, fontSize: '13px', fontWeight: 700, fontFamily: fontFamily.value },
            },
          }],
        }
      : {},
    tooltip: {
      ...base.tooltip,
      x: { formatter: (v: number) => timeWithZone(v, props.timezone) },
      y: { formatter: (v: number) => nf.value.format(v) },
    },
  }
})

const summary = computed(() => {
  if (props.peak) {
    return t(k('connectionsSummary'), {
      count: nf.value.format(props.peak.count),
      time: timeWithZone(props.peak.at, props.timezone),
    })
  }
  return t(k('connectionsSummaryFlat'), { count: nf.value.format(Math.max(0, ...props.connections.map((c) => c.count))) })
})
</script>

<template>
  <UiChart type="area" :series="series" :options="options" :height="270" :summary="summary" />
</template>
