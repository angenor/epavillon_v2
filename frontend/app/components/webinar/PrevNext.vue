<script setup lang="ts">
import type { WebinarSessionLink } from '~/types/webinar'

/** Séance précédente, séance suivante du cycle, sous le replay. Une case vide garde sa place. */

interface Props {
  cycleSlug: string
  previous: WebinarSessionLink | null
  next: WebinarSessionLink | null
}

const props = defineProps<Props>()

const { t } = useI18n()
const { tr } = useI18nText()
const { date } = useDateTime()
const localePath = useLocalePath()

const NuxtLink = resolveComponent('NuxtLink')

const cards = computed(() =>
  (['previous', 'next'] as const).map((side) => {
    const target = props[side]
    return {
      side,
      target,
      to: target?.slug ? localePath({ name: 'webinar-cycle-session', params: { cycle: props.cycleSlug, session: target.slug } }) : null,
      when: target ? `${date(target.starts_at, target.timezone)}${target.registration_open ? `, ${t('webinar.session.registrationOpen')}` : ''}` : '',
    }
  }),
)
</script>

<template>
  <nav class="grid grid-cols-1 gap-3 sm:grid-cols-2" :aria-label="t('webinar.session.neighbours')">
    <template v-for="card in cards" :key="card.side">
      <component
        :is="card.to ? NuxtLink : 'div'"
        :to="card.to ?? undefined"
        class="group flex min-h-22 flex-col gap-1 rounded-lg border px-4 py-3.5 no-underline"
        :class="[
          card.to ? 'border-border-subtle bg-surface-raised hover:border-(--color-day-solid)' : 'border-dashed border-border-subtle',
          card.side === 'next' ? 'sm:items-end sm:text-right' : '',
        ]"
      >
        <small class="inline-flex items-center gap-1.5 font-condensed text-[0.95rem] font-semibold tracking-[0.04em] text-(--color-day) uppercase">
          <UiIcon v-if="card.side === 'previous'" name="arrow-left" />
          {{ t(`webinar.session.${card.side}`) }}
          <UiIcon v-if="card.side === 'next'" name="arrow-right" />
        </small>
        <template v-if="card.target">
          <b class="font-condensed text-[1.2rem] leading-[1.12] font-semibold text-heading group-hover:text-accent group-hover:underline">{{ tr(card.target.title) }}</b>
          <span class="text-[0.82rem] text-text-muted">{{ card.when }}</span>
        </template>
        <span v-else class="text-[0.82rem] text-text-muted">{{ t(`webinar.session.${card.side}None`) }}</span>
      </component>
    </template>
  </nav>
</template>
