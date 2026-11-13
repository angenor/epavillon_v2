<script setup lang="ts">
import type { AttachedImage } from '~/types/media'

/** Photo ronde d'un panéliste, ses initiales sur fond creusé à défaut. Décoratif : le nom est écrit à côté. */
interface Props {
  name: string
  photo: AttachedImage | null
  /** Côté en rem. */
  size?: number
}

const props = withDefaults(defineProps<Props>(), { size: 3.5 })
const src = computed(() => (props.photo ? (props.photo.sources.thumb?.url ?? props.photo.url) : null))
</script>

<template>
  <img
    v-if="src"
    :src="src"
    alt=""
    class="shrink-0 rounded-full object-cover"
    :style="{ width: `${props.size}rem`, height: `${props.size}rem` }"
    loading="lazy"
  >
  <span
    v-else
    class="grid shrink-0 place-items-center rounded-full border border-dashed border-border-strong bg-surface-sunken font-condensed font-bold text-text-muted"
    :style="{ width: `${props.size}rem`, height: `${props.size}rem`, fontSize: `${props.size * 0.32}rem` }"
    aria-hidden="true"
  >{{ initialsOf(props.name) }}</span>
</template>
