<script setup lang="ts">
/**
 * Un panneau des écrans des webinaires, dessin de ceux de la régie : bordure
 * fine, en-tête au titre condensé, compte ou actions à droite. `flush` : le
 * contenu touche les bords (liste, tableau) ; sinon il prend la marge du panneau.
 */
interface Props {
  title: string
  count?: string | null
  flush?: boolean
  /** Niveau du titre : `h2` par défaut, `h3` dans une colonne déjà titrée. */
  level?: 'h2' | 'h3'
}

const props = withDefaults(defineProps<Props>(), { count: null, flush: false, level: 'h2' })
const titleId = useId()
</script>

<template>
  <section class="min-w-0 rounded-lg border border-border-subtle bg-surface-raised shadow-sm" :aria-labelledby="titleId">
    <div class="flex flex-wrap items-center gap-x-3 gap-y-2 border-b border-border-subtle px-4 py-3.5 sm:px-5">
      <component :is="props.level" :id="titleId" class="heading-condensed mr-auto text-[1.35rem]">{{ props.title }}</component>
      <span v-if="props.count" class="text-sm text-text-muted">{{ props.count }}</span>
      <slot name="actions" />
    </div>
    <div :class="props.flush ? '' : 'p-4 sm:p-5'">
      <slot />
    </div>
    <div v-if="$slots.footer" class="border-t border-border-subtle px-4 py-3 sm:px-5">
      <slot name="footer" />
    </div>
  </section>
</template>
