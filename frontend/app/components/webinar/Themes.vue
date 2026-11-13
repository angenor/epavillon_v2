<script setup lang="ts">
import type { AttachedImage } from '~/types/media'
import type { WebinarTheme } from '~/types/webinar'

/**
 * « CONTENU ET AXES THÉMATIQUES » en bento (maquette, variante A retenue) : le
 * premier thème en grande tuile sur la photo de la séance, les autres en tuiles
 * teintées à la couleur du cycle. Le relief vient de la photo, pas d'une ombre.
 */

interface Props {
  themes: WebinarTheme[]
  image: AttachedImage | null
}

const props = defineProps<Props>()

const { tr } = useI18nText()

const tiles = computed(() => {
  const texts = props.themes.map((theme) => ({ title: tr(theme.title), description: theme.description ? tr(theme.description) : '' }))
  const icons = themeIcons(texts)
  const spans = bentoSpans(texts.length)
  return texts.map((text, index) => ({
    ...text,
    number: String(index + 1).padStart(2, '0'),
    icon: icons[index] ?? 'document',
    style: { '--cols': String(spans[index]?.columns ?? 2), '--rows': String(spans[index]?.rows ?? 1) },
  }))
})
</script>

<template>
  <ul class="grid grid-cols-1 gap-3 md:grid-cols-6">
    <li
      v-for="(tile, index) in tiles"
      :key="tile.number"
      class="tile relative flex min-w-0 flex-col gap-2.5 rounded-lg p-4.5"
      :class="index === 0 ? 'hero isolate min-h-75 justify-end overflow-hidden bg-surface-inverse p-6 text-text-on-inverse md:min-h-85' : 'bg-(--color-day-surface)'"
      :style="tile.style"
    >
      <template v-if="index === 0">
        <UiImage v-if="props.image" :image="props.image" ratio="auto" class="absolute inset-0 -z-20" frame-class="size-full" sizes="(min-width: 1024px) 40rem, 100vw" />
        <span class="absolute inset-0 -z-10 bg-scrim/35" aria-hidden="true" />
        <span class="absolute inset-0 -z-10 scrim-fade-bottom" aria-hidden="true" />
        <span class="absolute top-5 right-5 grid size-12 place-items-center rounded-md border border-glass-border bg-glass text-text-on-inverse backdrop-blur-glass" aria-hidden="true">
          <UiIcon :name="tile.icon" size="1.5rem" :stroke-width="1.6" />
        </span>
        <span class="font-condensed text-[4rem] leading-[0.9] font-semibold tabular-nums md:text-[5.2rem]" aria-hidden="true">{{ tile.number }}</span>
        <b class="font-condensed text-[1.6rem] leading-[1.08] font-bold tracking-[0.01em] uppercase md:text-[2rem]">{{ tile.title }}</b>
        <p v-if="tile.description" class="max-w-[46ch] text-[0.98rem] leading-normal opacity-90">{{ tile.description }}</p>
      </template>
      <template v-else>
        <div class="flex items-start justify-between gap-3">
          <span class="font-condensed text-[2.2rem] leading-[0.9] font-semibold text-(--color-day) tabular-nums" aria-hidden="true">{{ tile.number }}</span>
          <span class="grid size-12 shrink-0 place-items-center rounded-md bg-surface-raised text-(--color-day)" aria-hidden="true">
            <UiIcon :name="tile.icon" size="1.5rem" :stroke-width="1.6" />
          </span>
        </div>
        <b class="font-condensed text-[1.3rem] leading-[1.08] font-bold tracking-[0.01em] text-heading uppercase">{{ tile.title }}</b>
        <p v-if="tile.description" class="text-[0.88rem] leading-normal text-text-secondary">{{ tile.description }}</p>
      </template>
    </li>
  </ul>
</template>

<style scoped>
@media (min-width: 48rem) {
  .tile {
    grid-column: span var(--cols) / span var(--cols);
    grid-row: span var(--rows) / span var(--rows);
  }
}
</style>
