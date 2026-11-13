<script setup lang="ts">
import type { WebinarSessionStats } from '~/types/admin-webinars'

/** La phrase clé d'une séance : ce qu'on retient avant de lire un chiffre. */
const props = defineProps<{
  stats: WebinarSessionStats
  state: 'measured' | 'missing' | 'upcoming'
  isStandalone: boolean
  /** « Soit 44 de plus que la précédente au même stade. », déjà composée. */
  gap: string | null
}>()

const { t, locale } = useI18n()
const s = (key: string) => `admin.webinars.stats.${key}`
const nf = computed(() => new Intl.NumberFormat(locale.value))
const plural = (key: string, n: number) => t(s(key), { count: nf.value.format(n) }, n)

const registrants = computed(() => plural('count.registrants', props.stats.registrations))

const keypath = computed(() => {
  const x = props.stats
  if (props.state === 'missing') return 'session.leadMissing'
  if (props.state === 'measured') {
    if (x.provider === 'teams') return x.walk_ins ? 'session.leadReportWalkIns' : 'session.leadReport'
    return x.average_minutes !== null ? 'session.leadMeasured' : 'session.leadMeasuredShort'
  }
  if (x.days_left === null) return 'session.leadCount'
  if (x.days_left <= 0) return 'session.leadUpcomingToday'
  return props.isStandalone ? 'session.leadStandalone' : 'session.leadUpcoming'
})

/** vue-i18n choisit la forme plurielle sur `plural` : seule la variante « venus sans s'inscrire » en a. */
const pluralCount = computed(() => (keypath.value === 'session.leadReportWalkIns' ? (props.stats.walk_ins ?? 0) : undefined))
</script>

<template>
  <div class="font-condensed text-[1.6rem] leading-[1.12] font-semibold text-pretty text-text">
    <i18n-t :keypath="s(keypath)" :plural="pluralCount" tag="p" scope="global">
      <template #share>
        <b class="font-bold text-accent">{{ t(s('session.leadMeasuredShare'), { present: nf.format(props.stats.present ?? 0), registrants: registrants }) }}</b>
      </template>
      <template #registrants><b class="font-bold text-accent">{{ registrants }}</b></template>
      <template #average>{{ nf.format(props.stats.average_minutes ?? 0) }}</template>
      <template #duration>{{ t(s('minutes'), { value: nf.format(props.stats.duration_minutes) }) }}</template>
      <template #count>{{ nf.format(props.stats.walk_ins ?? 0) }}</template>
      <template #days>{{ plural('session.days', props.stats.days_left ?? 0) }}</template>
      <template #countries>{{ plural('count.countries', props.stats.profile.country_count) }}</template>
    </i18n-t>
    <p v-if="props.gap && props.state === 'upcoming'" class="mt-1">{{ props.gap }}</p>
  </div>
</template>
