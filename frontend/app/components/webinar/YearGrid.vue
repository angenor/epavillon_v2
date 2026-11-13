<script setup lang="ts">
import type { WebinarTimelineItem } from '~/types/webinar'

/**
 * L'ANNÉE DU CYCLE, un mois une case : tenue (replay), prochaine, prévue, ou
 * rien. La périodicité se lit d'un coup d'œil, comme les trous du calendrier.
 */

interface Props {
  timeline: WebinarTimelineItem[]
  year: string
  cycleSlug: string
  /** La prochaine séance, mise à la couleur du cycle. */
  nextSlug: string | null
}

const props = defineProps<Props>()

const { t } = useI18n()
const { tr } = useI18nText()
const { intlLocale } = useDateTime()
const localePath = useLocalePath()

const months = computed(() =>
  yearGrid(props.timeline, props.year).map((item, month) => {
    const label = new Intl.DateTimeFormat(intlLocale.value, { month: 'short', timeZone: 'UTC' }).format(new Date(Date.UTC(Number(props.year), month, 15)))
    if (!item) return { key: month, label, item: null, kind: 'off' as const, to: null, day: '', short: '' }
    const kind = item.slug === props.nextSlug ? ('next' as const) : item.has_replay ? ('past' as const) : ('later' as const)
    return {
      key: month,
      label,
      item,
      kind,
      to: item.slug ? localePath({ name: 'webinar-cycle-session', params: { cycle: props.cycleSlug, session: item.slug } }) : null,
      day: new Intl.DateTimeFormat(intlLocale.value, { day: 'numeric', timeZone: item.timezone }).format(new Date(item.starts_at)),
      // Une occurrence prévue n'a pas de titre : « Séance n° 2 » plutôt que le nom du cycle.
      short: item.session_id ? tr(item.short_title) : t('webinar.strip.planned', { n: timelineRank(props.timeline, item) }),
    }
  }),
)

const NuxtLink = resolveComponent('NuxtLink')
const tone = {
  past: 'border-surface-inverse bg-surface-inverse text-text-on-inverse-muted hover:bg-surface-inverse-raised',
  next: 'border-(--color-day-solid) bg-(--color-day-solid) text-(--color-day-on-solid)',
  later: 'border-dashed border-border-subtle bg-surface-raised text-text-secondary',
  off: 'border-dashed border-border-subtle bg-transparent text-text-muted',
}
</script>

<template>
  <section aria-labelledby="annee-titre">
    <h2 id="annee-titre" class="heading-condensed text-[clamp(1.8rem,3.4vw,2.3rem)] text-heading">{{ t('webinar.cycle.year', { year: props.year }) }}</h2>
    <p class="mt-1.5 mb-4.5 text-sm text-text-muted">{{ t('webinar.cycle.yearHint') }}</p>
    <ol class="grid grid-cols-4 gap-x-1.5 gap-y-3.5 sm:grid-cols-6 lg:grid-cols-12">
      <li v-for="month in months" :key="month.key" class="flex min-w-0 flex-col gap-1.5">
        <span class="font-condensed text-[0.95rem] font-semibold tracking-[0.04em] uppercase" :class="month.kind === 'next' ? 'text-(--color-day)' : 'text-text-muted'">{{ month.label }}</span>
        <component
          :is="month.to ? NuxtLink : 'span'"
          :to="month.to ?? undefined"
          class="flex min-h-16 flex-1 flex-col justify-between overflow-hidden rounded-md border p-2 text-[0.74rem] leading-tight no-underline sm:min-h-23"
          :class="tone[month.kind]"
        >
          <b class="font-condensed text-[1.35rem] leading-none font-bold sm:text-[1.6rem]" :class="month.kind === 'past' ? 'text-text-on-inverse' : month.kind === 'next' ? '' : 'text-heading'">
            {{ month.day || ' ' }}
          </b>
          <span class="line-clamp-2 max-sm:hidden">{{ month.item ? month.short : t('webinar.cycle.noSession') }}</span>
          <span v-if="month.item && month.item.session_id" class="sr-only">{{ tr(month.item.title) }}</span>
        </component>
      </li>
    </ol>
    <p class="mt-3 flex flex-wrap gap-x-5 gap-y-1.5 text-[0.82rem] text-text-muted">
      <span class="inline-flex items-center gap-2"><i class="size-3.5 rounded-xs bg-surface-inverse" />{{ t('webinar.cycle.legend.past') }}</span>
      <span class="inline-flex items-center gap-2"><i class="size-3.5 rounded-xs bg-(--color-day-solid)" />{{ t('webinar.cycle.legend.next') }}</span>
      <span class="inline-flex items-center gap-2"><i class="size-3.5 rounded-xs border border-dashed border-border" />{{ t('webinar.cycle.legend.off') }}</span>
    </p>
  </section>
</template>
