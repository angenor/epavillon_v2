<script setup lang="ts">
import type { WebinarPartner } from '~/types/admin-webinars'
import type { AttachedImage } from '~/types/media'
import type { I18nText } from '~/types/shared'

/**
 * Dessin indicatif de la page publique, dans l'ordre des blocs, qui suit la
 * saisie. La vraie page est maquettée à part : ceci ne cherche pas à l'imiter.
 */
interface Props {
  banner: AttachedImage | null
  title: I18nText | null
  subtitle: I18nText | null
  /** Pastilles sous le titre : date, heure, format, langue, déjà rédigées. */
  marks: string[]
  audiences: I18nText[]
  partners: WebinarPartner[]
  seriesNumber?: number | null
  editionLabel?: I18nText | null
  /** Cycle : contexte, objectifs et contenu vivent sur chaque séance. */
  cycleNote?: boolean
  context?: I18nText | null
  generalObjective?: I18nText | null
  objectiveCount?: number
  themeTitles?: string[]
  speakers?: { display_name: string; photo: AttachedImage | null }[] | null
}

const props = withDefaults(defineProps<Props>(), {
  seriesNumber: null,
  editionLabel: null,
  cycleNote: false,
  context: null,
  generalObjective: null,
  objectiveCount: 0,
  themeTitles: () => [],
  speakers: null,
})

const { t } = useI18n()
const { tr } = useI18nText()
const k = (key: string, params: Record<string, unknown> = {}): string => t(`admin.webinars.edit.preview.${key}`, params)
const audienceLabels = computed(() => props.audiences.map((a) => tr(a)).filter(Boolean))
const heading = 'mt-1.5 font-condensed text-[0.95rem] font-bold uppercase tracking-[0.05em] text-text'
</script>

<template>
  <aside class="sticky top-24 hidden gap-2 min-[1280px]:grid" :aria-label="k('label')">
    <p class="text-xs font-bold uppercase tracking-[0.06em] text-text-muted">{{ k('label') }}</p>
    <div class="overflow-hidden rounded-lg border border-border-subtle bg-surface-raised shadow-md">
      <img v-if="props.banner" :src="props.banner.sources.hd_16_9?.url ?? props.banner.url" alt="" class="aspect-video w-full object-cover">
      <div v-else class="aspect-video w-full bg-surface-sunken" />
      <div class="grid justify-items-start gap-1.5 p-3.5 text-sm">
        <UiBadge v-if="props.seriesNumber" intent="warning" size="sm" :label="k('series', { n: props.seriesNumber })" />
        <span v-if="tr(props.editionLabel)" class="text-xs font-bold uppercase tracking-[0.08em] text-success">{{ tr(props.editionLabel) }}</span>
        <h4 class="heading-condensed text-[1.4rem] text-text">{{ tr(props.title) || k('untitled') }}</h4>
        <p v-if="tr(props.subtitle)" class="text-text-secondary">{{ tr(props.subtitle) }}</p>
        <p class="flex flex-wrap gap-1">
          <span v-for="mark in props.marks" :key="mark" class="rounded-full border border-border-subtle px-2 py-0.5 text-xs">{{ mark }}</span>
        </p>

        <p v-if="props.cycleNote" class="text-xs leading-snug text-text-secondary">{{ k('cycleNote') }}</p>
        <template v-else>
          <template v-if="tr(props.context)">
            <p :class="heading">{{ k('context') }}</p>
            <p class="line-clamp-4 text-xs leading-snug text-text-secondary">{{ tr(props.context) }}</p>
          </template>
          <template v-if="tr(props.generalObjective) || props.objectiveCount">
            <p :class="heading">{{ k('objectives') }}</p>
            <p v-if="tr(props.generalObjective)" class="border-l-3 border-accent-solid bg-accent-surface px-2 py-1.5 text-xs font-semibold leading-snug">{{ tr(props.generalObjective) }}</p>
            <p v-if="props.objectiveCount" class="text-xs text-text-secondary">{{ t('admin.webinars.edit.preview.specific', { n: props.objectiveCount }, props.objectiveCount) }}</p>
          </template>
          <template v-if="props.themeTitles.length">
            <p :class="heading">{{ k('themes') }}</p>
            <p class="text-xs leading-snug text-text-secondary">{{ props.themeTitles.join(', ') }}</p>
          </template>
        </template>

        <template v-if="audienceLabels.length">
          <p :class="heading">{{ k('audiences') }}</p>
          <p class="flex flex-wrap gap-1">
            <span v-for="label in audienceLabels.slice(0, 4)" :key="label" class="rounded-full border border-border-subtle px-2 py-0.5 text-xs">{{ label }}</span>
            <span v-if="audienceLabels.length > 4" class="rounded-full border border-border-subtle px-2 py-0.5 text-xs">+{{ audienceLabels.length - 4 }}</span>
          </p>
        </template>

        <template v-if="props.speakers?.length">
          <p :class="heading">{{ k('speakers') }}</p>
          <AdminWebinarsSpeakersFaces :speakers="props.speakers" :max="6" />
        </template>

        <template v-if="props.partners.length">
          <p :class="heading">{{ k('partners') }}</p>
          <p class="flex flex-wrap gap-1">
            <OrganizationLogoMark v-for="partner in props.partners" :key="partner.organization_id" :name="partner.name" :acronym="partner.acronym" :logo="partner.logo" size="sm" />
          </p>
        </template>
        <span class="mt-1 rounded-md bg-accent-solid px-3 py-1.5 text-xs font-semibold text-accent-contrast" aria-hidden="true">{{ k('register') }}</span>
      </div>
    </div>
    <p class="text-xs text-text-muted">{{ k('note') }}</p>
  </aside>
</template>
