<script setup lang="ts">
import type { BreakdownSlice } from '~/types/admin-dashboard'
import type { ActivityAudience } from '~/types/audience'
import type { TimeZoneName } from '~/types/shared'
import type { SelectOption, TableColumn } from '~/types/ui'
import type { AudiencePeriodChoice } from '~/utils/audience'

/**
 * Onglet « Audience » de la fiche d'édition : participations cumulées de
 * chaque activité publiée et leur total. Une activité ouverte montre sa série
 * jour par jour dans un tiroir.
 */
const props = defineProps<{
  eventId: string
  timezone: TimeZoneName
  editionSlug: string
  city: string | null
  startsAt: string
  endsAt: string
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

const choice = ref<AudiencePeriodChoice | 'edition'>('all')
const custom = reactive<{ from: string | null; to: string | null }>({ from: null, to: null })
const edition = computed(() => editionPeriod(props.startsAt, props.endsAt, props.timezone))
const period = computed(() =>
  choice.value === 'edition' ? edition.value : audiencePeriod(choice.value, props.timezone, custom),
)
const shortDay = (day: string) =>
  new Intl.DateTimeFormat(locale.value, { day: 'numeric', month: 'short', timeZone: 'UTC' }).format(new Date(`${day}T12:00:00Z`))
const periodOptions = computed<SelectOption[]>(() => [
  { value: 'edition', label: k('period.edition', { from: shortDay(edition.value.from!), to: shortDay(edition.value.to!) }) },
  ...(['all', 'last7', 'today', 'custom'] as const).map((value) => ({ value, label: k(`period.${value}`) })),
])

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
const viewed = computed(() => (data.value?.activities ?? []).filter((a) => a.count.views > 0).length)
const total = computed(() => data.value?.activities.length ?? 0)
const share = (a: ActivityAudience) => (totals.value && totals.value.views > 0 ? a.count.views / totals.value.views : 0)
const percent = (ratio: number) => t('common.formats.percent', { value: n(Math.round(ratio * 100)) })

const cards = computed(() => {
  const c = totals.value
  const d = data.value
  if (!c || !d) return []
  return [
    {
      key: 'views',
      label: k('cards.views'),
      value: n(c.views),
      hint: k('cards.allActivities'),
      icon: 'chart',
    },
    {
      key: 'average',
      label: k('cards.average'),
      // Tronquée, comme la plateforme de suivi dont viennent les chiffres de la COP31.
      value: viewed.value ? n(Math.floor(c.views / viewed.value)) : '—',
      hint: k('cards.averageHint', { count: n(viewed.value) }, viewed.value),
      icon: 'chart',
    },
    {
      key: 'activities',
      label: k('cards.activities'),
      value: n(viewed.value),
      unit: k('cards.activitiesOf', { total: n(total.value) }),
      hint: k('cards.neverOpened', { count: n(total.value - viewed.value) }, total.value - viewed.value),
      icon: 'calendar',
    },
    {
      key: 'since',
      label: k('cards.since'),
      value: d.measured_since ? date(d.measured_since, props.timezone) : '—',
      hint: d.last_view_at ? k('cards.lastView', { date: dateTime(d.last_view_at, props.timezone) }) : k('cards.notYet'),
      icon: 'clock',
    },
  ]
})

const trackSlices = computed<BreakdownSlice[]>(() => {
  const d = data.value
  if (!d) return []
  const views = new Map(d.activities.map((a) => [a.session_id, a.count.views]))
  return d.tracks
    .filter((track) => track.session_ids.length > 0)
    .map((track) => {
      const count = track.session_ids.reduce((sum, id) => sum + (views.get(id) ?? 0), 0)
      return { key: track.track_id, label: track.title, color: track.color_hex, count, share: d.totals.views ? count / d.totals.views : 0 }
    })
    .sort((a, b) => b.count - a.count)
})

const columns = computed<TableColumn[]>(() => [
  { key: 'activity', label: k('table.activity') },
  { key: 'date', label: k('table.date'), hideOnMobile: true },
  { key: 'views', label: k('table.views'), align: 'end' },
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
      k('csv.liveViews'),
      k('table.last'),
    ],
    ...rows.value.map((a) => [
      tr(a.title),
      a.organization_name,
      dateTime(a.starts_at, a.timezone),
      a.count.views,
      a.live_views,
      a.last_view_at ? dateTime(a.last_view_at, props.timezone) : null,
    ]),
  ]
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
      <UiSelect v-model="choice" class="w-full sm:w-72" :label="k('period.label')" :options="periodOptions" />
      <UiButton v-if="choice !== 'edition'" variant="secondary" icon="calendar" :label="k('period.backToEdition')" @click="choice = 'edition'" />
      <template v-if="choice === 'custom'">
        <UiDatePicker v-model="custom.from" class="w-full sm:w-44" :label="k('period.from')" :max="custom.to ?? undefined" />
        <UiDatePicker v-model="custom.to" class="w-full sm:w-44" :label="k('period.to')" :min="custom.from ?? undefined" />
      </template>
      <UiSearchInput v-model="query" class="min-w-0 flex-1 basis-56" :placeholder="k('search')" :result-count="query ? rows.length : null" />
      <UiButton variant="secondary" icon="download" :label="k('export')" :disabled="!data?.activities.length" @click="exportCsv" />
    </div>

    <UiErrorState v-if="error" :retry-label="t('common.actions.retry')" @retry="refresh()" />

    <template v-else>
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
        />
      </div>

      <UiEmptyState v-if="data && !data.activities.some((a) => a.count.views > 0)" :title="k('empty.title')" :description="k('empty.description')" compact />
      <div v-else-if="data" class="grid grid-cols-1 gap-4 xl:grid-cols-2">
        <AdminEventsAudienceByDay :activities="data.activities" :timezone="props.timezone" />
        <div v-if="trackSlices.length" class="rounded-lg border border-border p-4">
          <AdminBreakdown :title="k('byTrack.title')" :note="k('byTrack.note')" :slices="trackSlices" />
        </div>
      </div>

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
