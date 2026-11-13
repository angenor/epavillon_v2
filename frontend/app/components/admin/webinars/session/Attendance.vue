<script setup lang="ts">
import type { AttendanceState, WebinarSessionDetail } from '~/types/admin-webinars'
import type { TimeZoneName } from '~/types/shared'

/**
 * « Présence » : mesurée par Zoom, automatique à venir, ou, pour Teams, le
 * rapport à importer puis importé. `importNonce` ouvre le dépôt depuis ailleurs
 * (« Importer le rapport » des statistiques).
 */
interface Props {
  session: WebinarSessionDetail
  timezone: TimeZoneName
  importNonce?: number
}

const props = withDefaults(defineProps<Props>(), { importNonce: 0 })
const emit = defineEmits<{ imported: [] }>()
const { t, locale } = useI18n()
const dt = useDateTime()
const k = (key: string, params: Record<string, unknown> = {}, plural?: number): string =>
  plural === undefined ? t(`admin.webinars.space.attendance.${key}`, params) : t(`admin.webinars.space.attendance.${key}`, params, plural)
const nf = computed(() => new Intl.NumberFormat(locale.value))

const a = computed(() => props.session.attendance)
const replacing = ref(false)
const root = ref<HTMLElement | null>(null)

watch(() => props.importNonce, (value) => {
  if (!value) return
  if (a.value.state === 'measured') replacing.value = true
  void nextTick(() => root.value?.scrollIntoView({ behavior: 'smooth', block: 'center' }))
}, { immediate: true })

const TAGS: Record<AttendanceState, string> = {
  measured: 'border-success-border bg-success-surface text-success',
  report_missing: 'border-warning-border bg-warning-surface text-warning',
  automatic_pending: 'border-info-border bg-info-surface text-info',
  after_meeting: 'border-info-border bg-info-surface text-info',
}

const figures = computed(() => {
  const s = a.value
  const list: { value: string; label: string }[] = []
  if (s.present !== null) list.push({ value: nf.value.format(s.present), label: k('present', { count: nf.value.format(s.registrants) }) })
  if (s.average_minutes !== null) list.push({ value: k('minutesValue', { count: s.average_minutes }), label: k('average', { count: s.duration_minutes }) })
  if (s.peak) list.push({ value: nf.value.format(s.peak.count), label: k('peak', { time: dt.timeWithZone(s.peak.at, props.timezone) }) })
  if (s.replay_views !== null) list.push({ value: nf.value.format(s.replay_views), label: k('replayViews') })
  return list
})

const report = computed(() => a.value.report)
const reportFigures = computed(() => {
  const r = report.value
  if (!r) return []
  return [
    { value: nf.value.format(r.rows_read), label: k('rowsRead') },
    { value: nf.value.format(r.matched), label: k('matched') },
    { value: nf.value.format(r.walk_ins), label: k('walkIns') },
    { value: nf.value.format(r.ignored), label: k('ignored') },
  ]
})
const reportLine = computed(() => {
  const r = report.value
  if (!r) return ''
  const when = k('reportAt', { date: dt.date(r.imported_at, props.timezone), time: dt.timeWithZone(r.imported_at, props.timezone) })
  return r.imported_by ? k('reportBy', { when, name: r.imported_by }) : k('reportNoBy', { when })
})
const canImport = computed(() => props.session.connection.provider === 'teams' && props.session.phase === 'held')

function imported(): void {
  replacing.value = false
  emit('imported')
}
</script>

<template>
  <div ref="root">
    <AdminWebinarsPanel :title="k('title')">
      <template #actions>
        <span class="inline-flex items-center rounded-sm border px-2 py-0.5 text-[0.6875rem] font-bold tracking-(--tracking-caps) uppercase" :class="TAGS[a.state]">
          {{ k(`tag.${a.state}`) }}
        </span>
      </template>

      <div class="grid gap-4 text-sm">
        <template v-if="a.state === 'measured'">
          <p v-if="report">{{ reportLine }}</p>
          <dl class="grid grid-cols-[repeat(auto-fit,minmax(8.5rem,1fr))] gap-4">
            <div v-for="figure in report ? reportFigures : figures" :key="figure.label">
              <dt class="sr-only">{{ figure.label }}</dt>
              <dd>
                <b class="block font-condensed text-[2.1rem] leading-none font-bold tabular-nums">{{ figure.value }}</b>
                <span class="text-[0.8rem] text-text-muted">{{ figure.label }}</span>
              </dd>
            </div>
          </dl>
          <div v-if="canImport && !replacing">
            <UiButton size="sm" variant="secondary" icon="upload" class="max-lg:min-h-(--target-min)" @click="replacing = true">{{ k(report ? 'replace' : 'importAgain') }}</UiButton>
          </div>
        </template>
        <p v-else-if="a.state === 'automatic_pending' || props.session.connection.provider === 'zoom'">{{ k('automatic') }}</p>
        <p v-else-if="a.state === 'after_meeting'">{{ k('afterMeeting') }}</p>
        <p v-else>{{ k('missing') }}</p>

        <AdminWebinarsSessionReportImport
          v-if="canImport && (a.state === 'report_missing' || replacing)"
          :session-id="props.session.session_id"
          :timezone="props.timezone"
          @imported="imported"
        />
      </div>
    </AdminWebinarsPanel>
  </div>
</template>
