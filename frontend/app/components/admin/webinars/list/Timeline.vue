<script setup lang="ts">
import type { WebinarSessionPhase } from '~/types/admin-webinars'

/**
 * La frise d'un cycle : une marque par séance, dans l'ordre. La forme double la
 * couleur (pleine, creuse, tiretée, pointillée) pour rester lisible en gris.
 */
interface Props {
  phases: WebinarSessionPhase[]
  /** Ce que dit la frise, pour les lecteurs d'écran : « 6 séances : 2 tenues, … ». */
  label: string
}

const props = defineProps<Props>()

const MARKS: Record<WebinarSessionPhase, string> = {
  held: 'size-2.5 border-border bg-border',
  next: 'size-3.5 border-accent-solid bg-accent-solid',
  upcoming: 'size-2.5 border-accent-solid',
  postponed: 'size-2.5 border-dashed border-postponed',
  draft: 'size-2.5 border-dotted border-border-strong',
  removed: 'size-2.5 border-border opacity-50',
  cancelled: 'size-2.5 border-danger opacity-60',
}
</script>

<template>
  <span class="inline-flex items-center gap-1" role="img" :aria-label="props.label">
    <i
      v-for="(phase, index) in props.phases"
      :key="index"
      class="block shrink-0 rounded-[2px] border-[1.5px]"
      :class="MARKS[phase]"
    />
  </span>
</template>
