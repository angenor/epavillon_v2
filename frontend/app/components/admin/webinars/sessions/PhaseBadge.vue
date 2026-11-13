<script setup lang="ts">
import type { WebinarSessionPhase } from '~/types/admin-webinars'

/** L'état d'une séance en étiquette : gris tenue et brouillon, cyan à venir, violet déplacée. */
interface Props {
  phase: WebinarSessionPhase
  size?: 'sm' | 'md'
}

const props = withDefaults(defineProps<Props>(), { size: 'sm' })
const { t } = useI18n()

const STATES: Record<WebinarSessionPhase, 'past' | 'upcoming' | 'postponed' | 'cancelled'> = {
  held: 'past',
  next: 'upcoming',
  upcoming: 'upcoming',
  postponed: 'postponed',
  draft: 'past',
  removed: 'past',
  cancelled: 'cancelled',
}
</script>

<template>
  <UiStatusBadge :size="props.size" :state="STATES[props.phase]" :label="t(`admin.webinars.space.phase.${props.phase}`)" />
</template>
