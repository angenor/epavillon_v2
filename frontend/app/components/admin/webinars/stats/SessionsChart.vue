<script setup lang="ts">
import type { ApexChartEventOpts, ApexFormatterOpts, ApexOptions } from 'apexcharts'
import type { ChartSeries } from '~/composables/useChartTheme'
import type { WebinarCycleSessionStat } from '~/types/admin-webinars'
import type { TimeZoneName } from '~/types/shared'

/**
 * Séance par séance : deux colonnes par séance, inscrits (aplat pâle cerné)
 * puis présents (accent). Trois cas sans présence, distincts à l'œil et dans
 * la légende : inconnue (séance tenue sans mesure, colonne grise marquée « ? »),
 * inscriptions en cours (inscrits creux), pas encore ouvertes (rien, et le dit).
 * Le tableau des mêmes chiffres se déplie sous le graphique.
 */
const props = defineProps<{
  sessions: WebinarCycleSessionStat[]
  timezone: TimeZoneName
  sessionLink: (sessionId: string) => string
}>()

const { t, locale } = useI18n()
const { intlLocale } = useDateTime()
const { palette, baseOptions, fontFamily } = useChartTheme()
const k = (key: string) => `admin.webinars.stats.sessions.${key}`
const nf = computed(() => new Intl.NumberFormat(locale.value))
const plural = (key: string, n: number) => t(key, { count: nf.value.format(n) }, n)
const rate = (present: number, total: number) =>
  t('common.formats.percent', { value: nf.value.format(Math.round((present / (total || 1)) * 100)) })

/** Sous 560 px, une colonne n'a plus la place de deux étiquettes ni d'un libellé long. */
const frame = ref<HTMLElement | null>(null)
const compact = ref(false)
onMounted(() => {
  if (!frame.value) return
  const observer = new ResizeObserver(([entry]) => {
    compact.value = (entry?.contentRect.width ?? 0) < 560
  })
  observer.observe(frame.value)
  onScopeDispose(() => observer.disconnect())
})

const showTable = ref(false)
const tableId = useId()

const rows = computed(() =>
  [...props.sessions]
    .sort((a, b) => a.rank - b.rank)
    .map((s) => ({
      ...s,
      date: journalShortDay(s.starts_at, props.timezone, intlLocale.value),
      held: s.phase === 'held',
      isOpen: s.registrations !== null,
      unknown: s.phase === 'held' && s.registrations !== null && s.present === null,
    })),
)
type Row = (typeof rows.value)[number]

const name = (row: Row) => t(k('category'), { rank: row.rank, date: row.date })
const provider = (row: Row) => t(`admin.webinars.stats.provider.${row.provider}`)

const category = (row: Row) =>
  compact.value ? [String(row.rank)] : [name(row), row.isOpen ? provider(row) : t(k('notOpen'))]

const series = computed<ChartSeries[]>(() => {
  const p = palette.value
  if (!p) return []
  return [
    {
      name: t(k('registrants')),
      data: rows.value.map((row) => ({
        x: category(row),
        y: row.registrations,
        fillColor: row.held ? p.chartTotal : p.surface,
        strokeColor: p.chartTotalLine,
      })),
    },
    {
      name: t(k('present')),
      data: rows.value.map((row) => ({
        x: category(row),
        y: row.unknown ? row.registrations : row.present,
        fillColor: row.unknown ? p.surfaceSunken : p.chartMeasure,
        strokeColor: row.unknown ? p.chartHatch : p.chartMeasure,
      })),
    },
  ]
})

function label(seriesIndex: number, index: number): string {
  const row = rows.value[index]
  if (!row || row.registrations === null) return ''
  // Serré : une étiquette par séance, le taux (ou « ? ») quand elle est tenue, les inscrits sinon.
  if (compact.value && seriesIndex === 0 && row.held) return ''
  if (seriesIndex === 0) return nf.value.format(row.registrations)
  if (row.unknown) return '?'
  return row.present === null ? '' : rate(row.present, row.registrations)
}

function tooltipValue(seriesIndex: number, index: number): string {
  const row = rows.value[index]
  if (!row || row.registrations === null) return t(k('tipNotOpen'))
  if (seriesIndex === 0) return row.held ? nf.value.format(row.registrations) : `${nf.value.format(row.registrations)} ${t(k('tipRunning'))}`
  if (row.unknown) return t(k('tipUnknown'))
  return row.present === null ? '' : `${nf.value.format(row.present)} (${rate(row.present, row.registrations)})`
}

function open(index: number): void {
  const row = rows.value[index]
  if (row?.isOpen) void navigateTo(props.sessionLink(row.session_id))
}

const options = computed<ApexOptions>(() => {
  const base = baseOptions()
  const p = palette.value
  return {
    ...base,
    chart: {
      ...base.chart,
      type: 'bar',
      events: {
        dataPointSelection: (_e: MouseEvent, _c: unknown, opts?: ApexChartEventOpts) => open(opts?.dataPointIndex ?? -1),
        xAxisLabelClick: (_e: MouseEvent, _c: unknown, opts?: ApexChartEventOpts) => {
          const index: unknown = opts?.['labelIndex']
          open(typeof index === 'number' ? index : -1)
        },
      },
    },
    plotOptions: { bar: { columnWidth: compact.value ? '80%' : '64%', borderRadius: 4, borderRadiusApplication: 'end', dataLabels: { position: 'top' } } },
    stroke: { show: true, width: 1.5, colors: [p?.chartTotalLine ?? '', p?.chartMeasure ?? ''] },
    dataLabels: {
      enabled: true,
      offsetY: -20,
      style: { fontSize: compact.value ? '11px' : '13px', fontWeight: 700, fontFamily: fontFamily.value, colors: [p?.text ?? ''] },
      formatter: (_v: string | number | number[], opts?: ApexFormatterOpts) => label(opts?.seriesIndex ?? 0, opts?.dataPointIndex ?? -1),
    },
    xaxis: {
      axisTicks: { show: false },
      labels: { style: { fontSize: '12px' }, rotate: 0, hideOverlappingLabels: false },
    },
    yaxis: { min: 0, tickAmount: 4, labels: { formatter: (v: number) => nf.value.format(Math.round(v)) } },
    tooltip: {
      ...base.tooltip,
      shared: true,
      intersect: false,
      y: { formatter: (_v: number, opts?: ApexFormatterOpts) => tooltipValue(opts?.seriesIndex ?? 0, opts?.dataPointIndex ?? -1) },
    },
  }
})

const summary = computed(() =>
  t(k('summary'), {
    list: rows.value
      .map((row) => {
        if (row.registrations === null) return t(k('summaryNotOpen'), { session: name(row) })
        const presence = row.unknown
          ? t(k('summaryUnknown'))
          : row.present === null
            ? ''
            : t(k('summaryPresent'), { count: nf.value.format(row.present), rate: rate(row.present, row.registrations) })
        return t(k('summaryItem'), {
          session: name(row),
          registrants: plural('admin.webinars.stats.count.registrants', row.registrations),
          presence,
        })
      })
      .join(' ; '),
  }),
)

const legend = computed(() => [
  { key: 'registrants', label: t(k('registrants')), swatch: 'bg-chart-total border border-chart-total-line' },
  { key: 'present', label: t(k('present')), swatch: 'bg-chart-measure' },
  { key: 'unknown', label: t(k('unknown')), swatch: 'bg-surface-sunken border border-chart-hatch' },
  { key: 'running', label: t(k('running')), swatch: 'bg-surface-raised border border-chart-total-line' },
])

const tb = (key: string) => t(k(`table.${key}`))
const minutes = (n: number) => t('admin.webinars.stats.minutes', { value: nf.value.format(n) })
</script>

<template>
  <AdminWebinarsPanel :title="t(k('title'))">
    <template #actions>
      <UiButton variant="ghost" size="sm" :aria-expanded="showTable" :aria-controls="tableId" @click="showTable = !showTable">
        {{ showTable ? t(k('hideTable')) : t(k('showTable')) }}
      </UiButton>
    </template>

    <p class="mb-3 max-w-[70ch] text-sm text-text-muted">{{ t(k('help')) }}</p>
    <div ref="frame" class="min-w-0">
      <UiChart class="cursor-pointer" type="bar" :series="series" :options="options" :height="300" :summary="summary" />
    </div>
    <ul class="mt-3 flex flex-wrap gap-x-4 gap-y-1 text-[0.82rem] text-text-secondary">
      <li v-for="item in legend" :key="item.key" class="inline-flex items-center gap-1.5">
        <i class="size-3 rounded-[3px]" :class="item.swatch" aria-hidden="true" />{{ item.label }}
      </li>
    </ul>

    <div v-show="showTable" :id="tableId" class="mt-4 overflow-x-auto">
      <table class="w-full border-collapse text-sm">
        <caption class="sr-only">{{ tb('caption') }}</caption>
        <thead>
          <tr class="border-b border-border-subtle text-xs tracking-[0.05em] text-text-muted uppercase">
            <th scope="col" class="py-2 pr-3 text-left font-semibold">{{ tb('session') }}</th>
            <th scope="col" class="px-3 py-2 text-right font-semibold">{{ tb('registrants') }}</th>
            <th scope="col" class="px-3 py-2 text-right font-semibold">{{ tb('present') }}</th>
            <th scope="col" class="px-3 py-2 text-right font-semibold">{{ tb('rate') }}</th>
            <th scope="col" class="px-3 py-2 text-right font-semibold">{{ tb('average') }}</th>
            <th scope="col" class="py-2 pl-3 text-right font-semibold">{{ tb('replay') }}</th>
          </tr>
        </thead>
        <tbody class="tabular-nums">
          <tr v-for="row in rows" :key="row.session_id" class="border-b border-border-subtle last:border-b-0">
            <th scope="row" class="py-2 pr-3 text-left font-normal whitespace-nowrap">
              {{ t(k('table.row'), { rank: row.rank, date: row.date, provider: provider(row) }) }}
            </th>
            <td class="px-3 py-2 text-right whitespace-nowrap" :class="!row.isOpen && 'text-text-muted'">
              <template v-if="row.registrations === null">{{ tb('notOpen') }}</template>
              <template v-else-if="row.held">{{ nf.format(row.registrations) }}</template>
              <template v-else>{{ t(k('table.soFar'), { count: nf.format(row.registrations) }) }}</template>
            </td>
            <td class="px-3 py-2 text-right" :class="row.present === null && 'text-text-muted'">
              <template v-if="row.present !== null">{{ nf.format(row.present) }}</template>
              <template v-else-if="row.unknown">{{ tb('unknown') }}</template>
              <template v-else-if="row.isOpen">{{ tb('upcoming') }}</template>
            </td>
            <td class="px-3 py-2 text-right">
              <template v-if="row.present !== null && row.registrations">{{ rate(row.present, row.registrations) }}</template>
            </td>
            <td class="px-3 py-2 text-right">
              <template v-if="row.average_minutes !== null">{{ minutes(row.average_minutes) }}</template>
            </td>
            <td class="py-2 pl-3 text-right whitespace-nowrap">
              <template v-if="row.replay_views !== null">{{ plural('admin.webinars.stats.count.views', row.replay_views) }}</template>
            </td>
          </tr>
        </tbody>
      </table>
    </div>

    <template #footer>
      <nav class="flex flex-wrap items-center gap-x-3.5 gap-y-2" :aria-label="t(k('links'))">
        <span class="text-xs font-bold tracking-[0.06em] text-text-muted uppercase">{{ t(k('links')) }}</span>
        <NuxtLink
          v-for="row in rows.filter((r) => r.isOpen)"
          :key="row.session_id"
          :to="props.sessionLink(row.session_id)"
          class="inline-flex min-h-11 items-center rounded-md border border-accent-solid px-3 font-condensed font-semibold tracking-[0.05em] text-accent uppercase no-underline hover:bg-accent-solid hover:text-accent-contrast"
        >
          {{ row.date }}
        </NuxtLink>
      </nav>
    </template>
  </AdminWebinarsPanel>
</template>
