<script setup lang="ts">
import type { WebinarCycleStats } from '~/types/admin-webinars'

/**
 * Fidélité : une barre segmentée proportionnelle, en rampe ordinale d'une
 * teinte (plus foncé = plus de séances), et sa légende chiffrée qui porte
 * seule l'information pour qui ne voit pas les teintes.
 */
const props = defineProps<{
  loyalty: WebinarCycleStats['loyalty']
  returningNext: WebinarCycleStats['returning_next']
  people: number
}>()

const { t, locale } = useI18n()
const k = (key: string) => `admin.webinars.stats.loyalty.${key}`
const nf = computed(() => new Intl.NumberFormat(locale.value))
const total = computed(() => props.loyalty.one + props.loyalty.two + props.loyalty.three_plus)
const plural = (key: string, n: number) => t(key, { count: nf.value.format(n) }, n)
const percent = (n: number) =>
  t('common.formats.percent', { value: nf.value.format(Math.round((n / (total.value || 1)) * 100)) })

const segments = computed(() => [
  { key: 'one', count: props.loyalty.one, color: 'bg-chart-ord-1', label: t(k('one')), hint: t(k('oneHint')) },
  { key: 'two', count: props.loyalty.two, color: 'bg-chart-ord-2', label: t(k('two')), hint: t(k('twoHint')) },
  { key: 'three', count: props.loyalty.three_plus, color: 'bg-chart-ord-3', label: t(k('threePlus')), hint: t(k('threePlusHint')) },
])

const summary = computed(() =>
  t(k('summary'), {
    one: nf.value.format(props.loyalty.one),
    two: nf.value.format(props.loyalty.two),
    three: nf.value.format(props.loyalty.three_plus),
  }),
)
</script>

<template>
  <AdminWebinarsPanel :title="t(k('title'))">
    <p class="mb-3 max-w-[70ch] text-sm text-text-muted">
      {{ t(k('help'), { people: plural('admin.webinars.stats.count.people', props.people) }) }}
    </p>
    <div class="flex h-10 gap-0.5 overflow-hidden rounded" role="img" :aria-label="summary">
      <i
        v-for="segment in segments.filter((s) => s.count > 0)"
        :key="segment.key"
        :class="segment.color"
        :style="{ flexGrow: segment.count, flexBasis: 0 }"
        :title="`${segment.label}, ${nf.format(segment.count)} (${percent(segment.count)})`"
      />
    </div>
    <ul class="my-3 grid gap-1.5">
      <li v-for="segment in segments" :key="segment.key" class="grid grid-cols-[12px_minmax(0,1fr)_auto] items-center gap-2.5 text-sm">
        <i class="size-3 rounded-[3px]" :class="segment.color" aria-hidden="true" />
        <span>{{ segment.label }} <small class="text-text-muted">{{ segment.hint }}</small></span>
        <span class="tabular-nums">
          <b class="font-condensed text-lg">{{ nf.format(segment.count) }}</b>
          <span class="ml-1.5 text-xs text-text-muted">{{ percent(segment.count) }}</span>
        </span>
      </li>
    </ul>
    <i18n-t v-if="props.returningNext" :keypath="k('returning')" tag="p" class="text-sm" scope="global">
      <template #registrants>{{ plural('admin.webinars.stats.count.registrants', props.returningNext.registrations) }}</template>
      <template #returning>
        <b>{{ plural(k('returningCount'), props.returningNext.returning) }}</b>
      </template>
    </i18n-t>
  </AdminWebinarsPanel>
</template>
