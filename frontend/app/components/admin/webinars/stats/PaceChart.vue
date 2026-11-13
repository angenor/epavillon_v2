<script setup lang="ts">
import type { ApexOptions } from 'apexcharts'
import type { ChartSeries } from '~/composables/useChartTheme'

/**
 * Inscriptions cumulées, en jours avant la séance (J). La séance en cours
 * porte l'accent ; les précédentes passent en gris, plus clair quand plus
 * ancien : elles servent de repère, pas de sujet. Chaque courbe finit sur son
 * chiffre ; les envois qui ont déclenché des inscriptions sont des repères verticaux.
 */
interface PaceLine {
  key: string
  name: string
  role: 'current' | 'recent' | 'older'
  points: { day: number; cumulative: number }[]
}

const props = withDefaults(
  defineProps<{
    lines: PaceLine[]
    marks?: { day: number; label: string }[]
    summary: string
    height?: number
  }>(),
  { marks: () => [], height: 270 },
)

const { t, locale } = useI18n()
const { palette, baseOptions, fontFamily } = useChartTheme()
const nf = computed(() => new Intl.NumberFormat(locale.value))

const ROLE_SWATCH: Record<PaceLine['role'], string> = {
  current: 'bg-chart-measure h-[3px]',
  recent: 'bg-chart-context h-0.5',
  older: 'bg-chart-context-soft h-0.5',
}

const color = (role: PaceLine['role']): string => {
  const p = palette.value
  if (!p) return ''
  return role === 'current' ? p.chartMeasure : role === 'recent' ? p.chartContext : p.chartContextSoft
}

/** Le plus ancien d'abord : la séance en cours se dessine par-dessus. */
const ordered = computed(() => {
  const rank = { older: 0, recent: 1, current: 2 }
  return [...props.lines].sort((a, b) => rank[a.role] - rank[b.role])
})

const series = computed<ChartSeries[]>(() =>
  ordered.value.map((line) => ({ name: line.name, data: line.points.map((pt): [number, number] => [pt.day, pt.cumulative]) })),
)

const minDay = computed(() => Math.min(0, ...props.lines.flatMap((line) => line.points.map((pt) => pt.day))))
const tickAmount = computed(() => {
  const range = -minDay.value
  return [8, 7, 6, 5, 4, 3, 2].find((n) => range % n === 0) ?? 4
})

/** Seuls les envois déjà partis : la courbe en cours s'arrête à aujourd'hui. */
const pastMarks = computed(() => {
  const today = Math.max(...props.lines.map((line) => line.points.at(-1)?.day ?? 0))
  return props.marks.filter((mark) => mark.day <= today)
})

const dayLabel = (day: number) => t('admin.webinars.stats.pace.day', { day: day === 0 ? '' : nf.value.format(Math.round(day)) })

const options = computed<ApexOptions>(() => {
  const base = baseOptions()
  const p = palette.value
  return {
    ...base,
    chart: { ...base.chart, type: 'line' },
    grid: { ...base.grid, padding: { ...base.grid?.padding, right: 28 } },
    colors: ordered.value.map((line) => color(line.role)),
    stroke: { curve: 'straight', lineCap: 'round', width: ordered.value.map((line) => (line.role === 'current' ? 3 : 2)) },
    markers: { size: 0, hover: { size: 5 }, strokeColors: p?.surface },
    xaxis: {
      type: 'numeric',
      min: minDay.value,
      max: 0,
      tickAmount: tickAmount.value,
      axisTicks: { show: false },
      labels: { formatter: (v: string) => dayLabel(Number(v)) },
      tooltip: { enabled: false },
    },
    yaxis: { min: 0, tickAmount: 4, labels: { formatter: (v: number) => nf.value.format(Math.round(v)) } },
    annotations: {
      xaxis: pastMarks.value.map((mark, index) => ({
        x: mark.day,
        borderColor: p?.border,
        strokeDashArray: 3,
        label: {
          text: mark.label,
          orientation: 'horizontal',
          position: 'top',
          // Un repère proche du jour J écrit son libellé à gauche, sinon il sort du cadre.
          textAnchor: mark.day > minDay.value * 0.2 ? 'end' : 'start',
          borderWidth: 0,
          // En quinconce : deux envois rapprochés ne superposent pas leurs libellés.
          offsetY: (index % 2) * 14,
          style: { background: 'transparent', color: p?.textMuted, fontSize: '11px', fontFamily: fontFamily.value },
        },
      })),
      points: ordered.value.flatMap((line) => {
        const last = line.points.at(-1)
        if (!last) return []
        return [{
          x: last.day,
          y: last.cumulative,
          marker: { size: line.role === 'current' ? 5 : 0, fillColor: color(line.role), strokeColor: p?.surface, strokeWidth: 2 },
          label: {
            text: nf.value.format(last.cumulative),
            borderWidth: 0,
            offsetY: -4,
            style: {
              background: 'transparent',
              color: line.role === 'current' ? p?.text : p?.textMuted,
              fontSize: '13px',
              fontWeight: line.role === 'current' ? 700 : 500,
              fontFamily: fontFamily.value,
            },
          },
        }]
      }),
    },
    tooltip: {
      ...base.tooltip,
      shared: true,
      intersect: false,
      x: { formatter: (v: number) => (v === 0 ? t('admin.webinars.stats.pace.dayZero') : dayLabel(v)) },
      y: { formatter: (v: number) => nf.value.format(v) },
    },
  }
})
</script>

<template>
  <div>
    <UiChart type="line" :series="series" :options="options" :height="props.height" :summary="props.summary" />
    <ul v-if="props.lines.length > 1" class="mt-3 flex flex-wrap gap-x-4 gap-y-1 text-[0.82rem] text-text-secondary">
      <li v-for="line in props.lines" :key="line.key" class="inline-flex items-center gap-1.5">
        <i class="w-4 rounded-sm" :class="ROLE_SWATCH[line.role]" aria-hidden="true" />{{ line.name }}
      </li>
    </ul>
  </div>
</template>
