<script setup lang="ts">
import type { AttachedImage } from '~/types/media'

/** Les visages qui se chevauchent, puis « 4 panélistes ». */
interface Props {
  speakers: { display_name: string; photo: AttachedImage | null }[]
  max?: number
}

const props = withDefaults(defineProps<Props>(), { max: 5 })
const { t } = useI18n()
const shown = computed(() => props.speakers.slice(0, props.max))
const rest = computed(() => props.speakers.length - shown.value.length)
</script>

<template>
  <p class="flex min-w-0 items-center text-sm text-text-secondary">
    <span class="flex shrink-0 items-center" aria-hidden="true">
      <span v-for="(speaker, index) in shown" :key="index" class="-mr-2 rounded-full border-2 border-surface-raised">
        <AdminWebinarsSpeakersAvatar :name="speaker.display_name" :photo="speaker.photo" :size="1.875" />
      </span>
      <span
        v-if="rest > 0"
        class="-mr-2 grid size-8.5 place-items-center rounded-full border-2 border-surface-raised bg-surface-sunken text-xs font-semibold"
      >+{{ rest }}</span>
    </span>
    <span :class="props.speakers.length ? 'ml-4' : ''">{{ t('admin.webinars.edit.faces', { n: props.speakers.length }, props.speakers.length) }}</span>
  </p>
</template>
