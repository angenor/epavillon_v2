<script setup lang="ts">
/**
 * LA FAÇADE D'UNE VIDÉO YOUTUBE : vignette, bouton de lecture et légende, sans
 * rien charger de YouTube avant le clic (ni cookie, ni script). Deux usages :
 * `inline`, le lecteur prend sa place au clic (replay d'un webinaire) ; sinon,
 * elle émet `play` et la page ouvre le lecteur où elle veut (fenêtre des
 * ressources d'une journée).
 *
 * La vignette `hqdefault` est en 4:3 avec bandes noires : elle est agrandie
 * pour les rogner, sauf quand on fournit sa propre image (`poster`).
 */

interface Props {
  videoId: string
  /** Nom accessible du bouton : « Lire la vidéo : … ». */
  label: string
  /** Titre de l'iframe une fois lancée. */
  title?: string
  /** Image à la place de la vignette YouTube. */
  poster?: string | null
  inline?: boolean
}

const props = withDefaults(defineProps<Props>(), { title: '', poster: null, inline: false })
const emit = defineEmits<{ play: [] }>()

const playing = ref(false)

function play(): void {
  if (props.inline) playing.value = true
  emit('play')
}
</script>

<template>
  <iframe
    v-if="playing"
    :src="youtubeEmbed(props.videoId)"
    :title="props.title || props.label"
    class="block size-full border-0 bg-surface-inverse"
    allow="autoplay; encrypted-media; picture-in-picture; fullscreen"
    allowfullscreen
    referrerpolicy="strict-origin-when-cross-origin"
  />
  <button
    v-else
    type="button"
    class="youtube-facade group relative isolate block cursor-pointer overflow-hidden bg-surface-inverse text-left"
    :aria-label="props.label"
    @click="play"
  >
    <img
      :src="props.poster ?? youtubeThumbnail(props.videoId)"
      alt=""
      loading="lazy"
      class="absolute inset-0 -z-10 size-full object-cover transition-transform duration-500"
      :class="props.poster ? 'group-hover:scale-[1.04]' : 'scale-[1.34] group-hover:scale-[1.39]'"
    >
    <span class="absolute inset-0 -z-10 scrim-fade-bottom" aria-hidden="true" />
    <span
      class="absolute top-[42%] left-1/2 grid size-14 -translate-1/2 place-items-center rounded-full bg-live text-live-contrast ring-5 ring-text-on-inverse/80 transition-transform group-hover:scale-110 md:size-17"
      aria-hidden="true"
    >
      <svg viewBox="0 0 12 14" class="ms-1 h-5 w-4.5" fill="currentColor"><path d="M0 0l12 7-12 7z" /></svg>
    </span>
    <span class="absolute inset-x-0 bottom-0 p-4 text-text-on-inverse md:p-5.5">
      <slot />
    </span>
  </button>
</template>
