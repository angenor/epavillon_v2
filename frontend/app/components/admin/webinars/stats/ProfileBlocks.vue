<script setup lang="ts">
import type { WebinarProfileStats, WebinarStatSlice } from '~/types/admin-webinars'
import type { BreakdownSlice } from '~/types/admin-dashboard'

/**
 * Qui s'inscrit : genre, âge, situation, pays et régions, organisations,
 * origine. Commun au cycle et à la séance. « Non renseigné » et « autres »
 * prennent le gris de contexte : ils ne sont pas une catégorie de plus.
 */
const props = defineProps<{
  profile: WebinarProfileStats
  /** Libellés des deux colonnes du tableau des organisations. */
  organizationColumns: [string, string | null]
}>()

const { t, locale } = useI18n()
const { tr } = useI18nText()
const { palette } = useChartTheme()
const k = (key: string) => `admin.webinars.stats.profile.${key}`
const nf = computed(() => new Intl.NumberFormat(locale.value))
const percent = (part: number, whole: number) =>
  t('common.formats.percent', { value: nf.value.format(Math.round((part / (whole || 1)) * 100)) })

const sum = (list: WebinarStatSlice[]) => list.reduce((total, slice) => total + slice.count, 0)

function toBreakdown(list: WebinarStatSlice[], whole = sum(list)): BreakdownSlice[] {
  return list.map((slice) => ({
    key: slice.code,
    label: slice.label,
    color: slice.kind === 'value' ? null : (palette.value?.chartContextSoft ?? null),
    count: slice.count,
    share: slice.count / (whole || 1),
  }))
}

/** « Salarié en tête : 60 % des réponses. 41 sans réponse. » */
function answersNote(list: WebinarStatSlice[]): string {
  const answers = list.filter((slice) => slice.kind === 'value')
  const top = [...answers].sort((a, b) => b.count - a.count)[0]
  if (!top) return ''
  const missing = sum(list.filter((slice) => slice.kind === 'unknown'))
  const lead = t(k('lead'), { label: tr(top.label), share: percent(top.count, sum(answers)) })
  return missing > 0 ? `${lead} ${t(k('noAnswer'), { count: nf.value.format(missing) }, missing)}` : lead
}

const dimensions = computed(() => [
  { key: 'gender', title: t(k('gender')), list: props.profile.gender },
  { key: 'age', title: t(k('age')), list: props.profile.age_range },
  { key: 'status', title: t(k('status')), list: props.profile.professional_status },
])

const countryValues = computed(() => props.profile.countries.filter((slice) => slice.kind !== 'others'))
const countryOthers = computed(() => props.profile.countries.filter((slice) => slice.kind === 'others'))
const countriesNote = computed(() => {
  const whole = sum(props.profile.countries)
  const note = t(k('countriesNote'), {
    count: nf.value.format(props.profile.country_count),
    top: nf.value.format(countryValues.value.length),
    share: percent(sum(countryValues.value), whole),
  })
  const others = countryOthers.value[0]
  return others
    ? `${note} ${t(k('countriesOthers'), { label: tr(others.label), count: nf.value.format(others.count) })}`
    : note
})

const originLead = computed(() => {
  const origins = props.profile.origins
  if (!origins) return ''
  const top = [...origins].filter((slice) => slice.kind === 'value').sort((a, b) => b.count - a.count)[0]
  return top ? t(k('originLead'), { label: tr(top.label), share: percent(top.count, sum(origins)) }) : t(k('originTitle'))
})
</script>

<template>
  <div class="grid gap-5">
    <AdminWebinarsPanel :title="t(k('title'))">
      <div class="grid gap-6 lg:grid-cols-3">
        <AdminBreakdown
          v-for="dimension in dimensions"
          :key="dimension.key"
          :title="dimension.title"
          :note="answersNote(dimension.list)"
          :slices="toBreakdown(dimension.list)"
        />
      </div>
    </AdminWebinarsPanel>

    <div class="grid gap-5 xl:grid-cols-2">
      <AdminWebinarsPanel :title="t(k('countriesTitle'))">
        <div class="grid gap-6">
          <AdminBreakdown
            :title="t(k('countries'))"
            :note="countriesNote"
            :slices="toBreakdown(countryValues, sum(props.profile.countries))"
          />
          <AdminBreakdown :title="t(k('regions'))" :slices="toBreakdown(props.profile.regions)" />
        </div>
      </AdminWebinarsPanel>

      <div class="grid content-start gap-5">
        <AdminWebinarsStatsOrganizations
          :organizations="props.profile.organizations"
          :first-label="props.organizationColumns[0]"
          :second-label="props.organizationColumns[1]"
        />
        <AdminWebinarsPanel :title="t(k('originTitle'))">
          <AdminBreakdown
            v-if="props.profile.origins"
            :title="originLead"
            :note="t(k('originNote'))"
            :slices="toBreakdown(props.profile.origins)"
          />
          <p v-else class="text-sm text-text-muted">{{ t(k('originUnknown')) }}</p>
        </AdminWebinarsPanel>
      </div>
    </div>
  </div>
</template>
