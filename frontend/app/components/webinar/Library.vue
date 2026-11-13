<script setup lang="ts">
import type { WebinarReplayCard } from '~/types/webinar'

/**
 * LA MÉDIATHÈQUE DU CYCLE : tous les replays, une recherche (titre ou
 * panéliste), l'année, et une personne choisie depuis sa fiche (`?avec=`).
 * Le filtre par personne se lit dans l'adresse : « Toutes les séances avec… »
 * y mène, et le retirer la nettoie.
 */

interface Props {
  replays: WebinarReplayCard[]
  cycleSlug: string
}

const props = defineProps<Props>()

const { t } = useI18n()
const { tr } = useI18nText()
const { date } = useDateTime()
const route = useRoute()
const router = useRouter()
const localePath = useLocalePath()
const k = (key: string, params: Record<string, unknown> = {}) => t(`webinar.library.${key}`, params)

const query = ref('')
const year = ref<string | null>(null)
const person = computed(() => (typeof route.query.avec === 'string' ? route.query.avec : null))

const years = computed(() => replayYears(props.replays))
const shown = computed(() =>
  filterReplays(props.replays, { query: query.value, year: year.value, person: person.value }, (card) => tr(card.title)),
)
const chosen = computed(() => {
  for (const card of props.replays) {
    const found = card.speakers.find((speaker) => speaker.person_key === person.value)
    if (found) return found
  }
  return null
})

function clearPerson(): void {
  const { avec: _removed, ...rest } = route.query
  void router.replace({ query: rest, hash: '#mediatheque' })
}

function reset(): void {
  query.value = ''
  year.value = null
  if (person.value) clearPerson()
}

const toSession = (card: WebinarReplayCard) => localePath({ name: 'webinar-cycle-session', params: { cycle: props.cycleSlug, session: card.slug } })
const length = (seconds: number | null) => {
  if (!seconds) return ''
  const parts = durationParts(Math.round(seconds / 60))
  if (!parts) return ''
  return parts.hours ? t('webinar.time.hoursMinutes', { hours: parts.hours, minutes: parts.minutes }) : t('webinar.time.minutes', { minutes: parts.minutes })
}
const thumbnailOf = (card: WebinarReplayCard) => (card.youtube_id && !card.thumbnail ? youtubeThumbnail(card.youtube_id) : null)
</script>

<template>
  <section id="mediatheque" class="scroll-mt-28" aria-labelledby="mediatheque-titre">
    <h2 id="mediatheque-titre" class="heading-condensed text-[clamp(1.8rem,3.4vw,2.3rem)] text-heading">{{ k('title') }}</h2>
    <p class="mt-1.5 mb-4.5 text-sm text-text-muted">{{ k('hint') }}</p>

    <div class="flex flex-wrap items-center gap-x-4 gap-y-3">
      <UiSearchInput v-model="query" class="w-full sm:max-w-105" :placeholder="k('search')" :debounce="0" :min-length="1" />
      <div class="flex flex-wrap gap-1" role="group" :aria-label="k('year')">
        <UiButton variant="ghost" :pressed="year === null" @click="year = null">{{ k('allYears') }}</UiButton>
        <UiButton v-for="entry in years" :key="entry" variant="ghost" :pressed="year === entry" @click="year = entry">{{ entry }}</UiButton>
      </div>
    </div>

    <div class="mt-3 mb-4.5 flex min-h-11 flex-wrap items-center gap-x-3.5 gap-y-2 text-sm text-text-secondary">
      <span aria-live="polite">{{ t('webinar.library.count', { count: shown.length }, shown.length) }}</span>
      <span v-if="chosen" class="inline-flex items-center gap-2 rounded-full border border-accent-border bg-accent-surface ps-3 font-semibold text-accent">
        {{ k('with', { name: chosen.display_name }) }}
        <button
          type="button"
          class="grid size-11 cursor-pointer place-items-center rounded-full hover:bg-surface-raised"
          :aria-label="k('removePerson', { name: chosen.display_name })"
          @click="clearPerson"
        >
          <UiIcon name="close" />
        </button>
      </span>
    </div>

    <ul v-if="shown.length" class="grid grid-cols-1 gap-x-5 gap-y-7 sm:grid-cols-2 lg:grid-cols-3">
      <li v-for="card in shown" :key="card.session_id">
        <NuxtLink :to="toSession(card)" class="group block no-underline">
          <span class="relative block aspect-video overflow-hidden rounded-lg bg-surface-sunken">
            <UiImage v-if="card.thumbnail" :image="card.thumbnail" ratio="auto" class="size-full" frame-class="size-full transition-transform duration-400 group-hover:scale-[1.04]" sizes="(min-width: 1024px) 24rem, 100vw" />
            <img v-else-if="thumbnailOf(card)" :src="thumbnailOf(card) ?? undefined" alt="" loading="lazy" class="size-full scale-[1.34] object-cover">
            <span v-if="card.duration_seconds" class="absolute right-2 bottom-2 inline-flex items-center gap-1.5 rounded-sm bg-scrim/80 px-2 py-0.5 text-xs font-semibold text-text-on-inverse">
              <svg viewBox="0 0 12 14" class="size-2.5" fill="currentColor" aria-hidden="true"><path d="M0 0l12 7-12 7z" /></svg>
              {{ length(card.duration_seconds) }}
            </span>
          </span>
          <small class="mt-2.5 block text-[0.8rem] text-text-muted">{{ date(card.starts_at, card.timezone) }}</small>
          <h3 class="mt-1 font-condensed text-[1.25rem] leading-[1.12] font-semibold text-heading group-hover:text-accent group-hover:underline">{{ tr(card.title) }}</h3>
        </NuxtLink>
        <p class="mt-2.5 flex flex-wrap items-center gap-x-3.5 gap-y-2 text-[0.8rem] text-text-secondary">
          <span class="flex" aria-hidden="true">
            <span
              v-for="speaker in card.speakers.slice(0, 3)"
              :key="speaker.person_key"
              class="-ml-2 grid size-7.5 place-items-center overflow-hidden rounded-full border-2 border-surface bg-(--color-day-surface) text-[0.62rem] font-bold text-(--color-day) first:ml-0"
            >
              <UiImage v-if="speaker.avatar" :image="speaker.avatar" ratio="1 / 1" class="size-full" sizes="30px" />
              <template v-else>{{ initialsOf(speaker.display_name) }}</template>
            </span>
            <span v-if="card.speakers.length > 3" class="-ml-2 grid size-7.5 place-items-center rounded-full border-2 border-surface bg-surface-sunken text-[0.62rem] font-bold">+{{ card.speakers.length - 3 }}</span>
          </span>
          <span class="sr-only">{{ k('panel', { names: card.speakers.map((speaker) => speaker.display_name).join(', ') }) }}</span>
          <span v-if="card.has_documents" class="inline-flex items-center gap-1.5"><UiIcon name="document" class="text-success" />{{ k('documents') }}</span>
        </p>
      </li>
    </ul>
    <UiEmptyState v-else filtered compact icon="search" :title="k('empty.title')" :description="query ? k('empty.query', { query }) : k('empty.filters')">
      <template #actions>
        <UiButton variant="secondary" @click="reset">{{ k('reset') }}</UiButton>
      </template>
    </UiEmptyState>
  </section>
</template>
