<script setup lang="ts">
/**
 * Le bandeau en aplat des écrans des webinaires, dessin de la barre de la régie
 * (`AdminRegieTopBar`) : sur-titre, titre condensé dont la fin est accentuée,
 * méta en ligne, grand chiffre à droite (horloge, J-14, taux de présence).
 */
interface Props {
  title: string
  /** Fin du titre, en couleur d'accent : « Webinaires IFDD ». */
  accent?: string
  kicker?: string
  /** Sous-titre de la séance, sous le titre. */
  subject?: string
  figure?: string | null
  figureLabel?: string | null
}

const props = defineProps<Props>()
</script>

<template>
  <header class="bg-surface-inverse text-text-on-inverse">
    <div class="mx-auto flex max-w-[90rem] flex-wrap items-end gap-x-6 gap-y-3 px-4 py-4 sm:px-6">
      <div class="min-w-0 flex-1">
        <p v-if="props.kicker || $slots.kicker" class="mb-1 font-condensed text-sm font-semibold tracking-[0.06em] text-text-on-inverse-muted uppercase">
          <slot name="kicker">{{ props.kicker }}</slot>
        </p>
        <h1 class="heading-condensed text-[1.7rem] text-balance break-words text-text-on-inverse sm:text-[2rem]">
          {{ props.title }}
          <span v-if="props.accent" class="text-accent-on-inverse">{{ props.accent }}</span>
        </h1>
        <p v-if="props.subject" class="mt-1 max-w-[60rem] text-base text-text-on-inverse">{{ props.subject }}</p>
        <div v-if="$slots.meta" class="mt-2 flex flex-wrap items-center gap-x-4 gap-y-1.5 text-sm text-text-on-inverse-muted">
          <slot name="meta" />
        </div>
      </div>
      <div class="flex items-end gap-4">
        <div v-if="props.figure" class="text-right font-condensed leading-none">
          <b class="block text-[2.4rem] font-bold tabular-nums">{{ props.figure }}</b>
          <small v-if="props.figureLabel" class="mt-1 block text-[0.8rem] font-semibold tracking-[0.05em] text-text-on-inverse-muted uppercase">
            {{ props.figureLabel }}
          </small>
        </div>
        <slot name="end" />
      </div>
    </div>
  </header>
</template>
