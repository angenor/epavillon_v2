<script setup lang="ts">
import type { I18nText } from '~/types/shared'

/**
 * Objectif général et public cible côte à côte (maquette, variante C retenue) :
 * le public se lit près de ce qu'on lui promet, sans seconde masse sombre.
 */

interface Props {
  goal: I18nText | null
  audience: I18nText[]
}

const props = defineProps<Props>()

const { t } = useI18n()
const { tr } = useI18nText()

const audience = computed(() => props.audience.map((entry) => ({ label: tr(entry), icon: audienceIcon(tr(entry)) })))
</script>

<template>
  <section
    v-if="props.goal || audience.length"
    class="grid overflow-hidden rounded-lg bg-(--color-day-surface) md:grid-cols-[minmax(0,1.1fr)_minmax(0,1fr)]"
    :aria-label="t('webinar.session.goalAndAudience')"
  >
    <div v-if="props.goal" class="p-5 sm:p-6.5">
      <h2 class="heading-condensed mb-3.5 text-[1.6rem] text-heading">{{ t('webinar.session.goal') }}</h2>
      <span class="mb-3.5 block h-1 w-12 bg-(--color-day-solid)" aria-hidden="true" />
      <p class="text-[1.2rem] leading-[1.55] font-medium text-text">{{ tr(props.goal) }}</p>
    </div>
    <div v-if="audience.length" class="border-(--color-day-line)/30 p-5 max-md:border-t sm:p-6.5 md:border-l">
      <h2 class="heading-condensed mb-3.5 text-[1.6rem] text-heading">{{ t('webinar.session.audience') }}</h2>
      <ul class="grid gap-0.5">
        <li v-for="entry in audience" :key="entry.label" class="grid min-h-11 grid-cols-[2.25rem_minmax(0,1fr)] items-center gap-3 text-[0.9rem] leading-tight">
          <span class="grid size-9 place-items-center rounded-full bg-surface-raised text-(--color-day)" aria-hidden="true">
            <UiIcon :name="entry.icon" size="1.15rem" :stroke-width="1.7" />
          </span>
          <span>{{ entry.label }}</span>
        </li>
      </ul>
    </div>
  </section>
</template>
