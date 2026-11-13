<script setup lang="ts">
/**
 * Barres horizontales en HTML, pour les valeurs que `AdminBreakdown` ne sait
 * pas dire : un taux (la longueur est un pourcentage, pas un compte) ou des
 * vues sans part. Chiffre et précision écrits en clair : rien ne se lit au survol seul.
 */
interface BarRow {
  key: string
  label: string
  /** Longueur de la barre, entre 0 et 1. */
  ratio: number
  value: string
  detail?: string | null
}

const props = defineProps<{ rows: BarRow[]; label: string }>()
</script>

<template>
  <ul class="grid gap-1" :aria-label="props.label">
    <li
      v-for="row in props.rows"
      :key="row.key"
      class="grid min-h-[30px] grid-cols-[minmax(5.5rem,9.5rem)_minmax(0,1fr)_minmax(4.5rem,max-content)] items-center gap-3 text-sm"
    >
      <span class="truncate" :title="row.label">{{ row.label }}</span>
      <span class="relative h-3.5" aria-hidden="true">
        <i
          class="absolute inset-y-0 left-0 min-w-0.5 rounded-r bg-chart-measure"
          :style="{ width: `${Math.min(100, Math.max(0, row.ratio * 100))}%` }"
        />
      </span>
      <span class="text-right whitespace-nowrap tabular-nums">
        <b class="font-condensed text-lg">{{ row.value }}</b>
        <span v-if="row.detail" class="ml-1 text-xs text-text-muted">{{ row.detail }}</span>
      </span>
    </li>
  </ul>
</template>
