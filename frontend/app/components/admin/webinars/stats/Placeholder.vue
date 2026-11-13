<script setup lang="ts">
/**
 * La place d'un graphique qui n'a pas de données. `unavailable` : la mesure
 * n'existera pas ou attend un geste (hachures) ; `later` : elle viendra seule
 * après la séance (aplat calme).
 */
const props = defineProps<{
  kind: 'unavailable' | 'later'
  text?: string | null
}>()
const { t } = useI18n()
</script>

<template>
  <div
    class="grid min-h-[170px] content-center justify-items-start gap-2 rounded-md border border-dashed border-border-strong p-5 text-sm text-text-secondary"
    :class="props.kind === 'unavailable' ? 'stats-hatched bg-surface-raised' : 'bg-surface'"
  >
    <b class="font-condensed text-xl tracking-[0.04em] text-text uppercase">
      {{ props.kind === 'unavailable' ? t('admin.webinars.stats.unavailable') : t('admin.webinars.stats.afterSession') }}
    </b>
    <p v-if="props.text" class="max-w-[52ch] rounded-md bg-surface-raised px-2.5 py-1.5">{{ props.text }}</p>
  </div>
</template>

<style scoped>
/* Hachures fines : « indisponible » ne se lit pas comme une zone vide. */
.stats-hatched {
  background-image: repeating-linear-gradient(
    135deg,
    transparent 0 9px,
    color-mix(in srgb, var(--color-chart-hatch) 22%, transparent) 9px 10px
  );
}
</style>
