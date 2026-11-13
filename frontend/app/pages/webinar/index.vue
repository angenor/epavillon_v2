<script setup lang="ts">
import type { WebinarCycleCard } from '~/types/webinar'

/**
 * LES WEBINAIRES (maquette `webinaires/public.html`, 12/11) : les prochaines
 * séances, tous cycles et réunions ponctuelles confondus, puis les cycles en
 * cartes photo. Hors conférences des Parties : rien ici ne vient d'une COP.
 */

definePageMeta({ layout: 'public' })
defineI18nRoute({ paths: { fr: '/webinaires', en: '/webinars' } })

const api = useApi()
const { t } = useI18n()
const { tr } = useI18nText()
const { dayLong } = useDateTime()
const { rhythm } = useWebinarTime()
const localePath = useLocalePath()
const k = (key: string, params: Record<string, unknown> = {}) => t(`webinar.list.${key}`, params)

const { data, status, error, refresh } = await useRevisitedData('webinaires', () => api.webinars.list())
const forbidden = computed(() => isForbiddenError(error.value))
const empty = computed(() => Boolean(data.value) && !data.value?.upcoming.length && !data.value?.cycles.length)

const cycleTo = (cycle: WebinarCycleCard) => localePath({ name: 'webinar-cycle', params: { cycle: cycle.slug } })
const cycleStyle = (cycle: WebinarCycleCard) => trackDayStyle(cycle.color)
const nextLabel = (cycle: WebinarCycleCard) =>
  cycle.next_session ? k('nextOn', { date: dayLong(cycle.next_session.starts_at, cycle.next_session.timezone) }) : k('noNext')

useHead(() => ({ title: k('title'), meta: [{ name: 'description', content: k('intro') }] }))
</script>

<template>
  <div data-direction="condensee" class="full-bleed -mt-8 -mb-8 min-h-[75vh] bg-surface font-sans text-text sm:-mt-10 sm:-mb-10">
    <header class="bg-surface-inverse text-text-on-inverse">
      <div class="mx-auto max-w-7xl px-4 pt-10 pb-11 sm:px-6">
        <h1 class="font-condensed text-[clamp(2.6rem,6vw,4.2rem)] leading-[0.95] font-semibold text-text-on-inverse uppercase">{{ k('title') }}</h1>
        <p class="mt-2.5 max-w-[62ch] text-[1.05rem] opacity-85">{{ k('intro') }}</p>
      </div>
    </header>

    <div class="mx-auto max-w-7xl px-4 pt-14 pb-24 sm:px-6">
      <UiLoadingState v-if="status === 'pending' && !data" variant="list" :lines="4" :label="k('loading')" />

      <UiForbiddenState v-else-if="forbidden" />

      <UiErrorState v-else-if="error" :title="k('error.title')" :description="k('error.description')" @retry="refresh()" />

      <UiEmptyState v-else-if="empty || !data" icon="video" :title="k('empty.title')" :description="k('empty.description')" />

      <template v-else>
        <section v-if="data.upcoming.length" aria-labelledby="prochaines-titre">
          <h2 id="prochaines-titre" class="heading-condensed mb-4.5 text-[clamp(1.8rem,3.4vw,2.3rem)] text-heading">{{ k('upcoming') }}</h2>
          <ul class="border-t-2 border-surface-inverse">
            <WebinarSessionRow v-for="(card, index) in data.upcoming" :key="card.session_id ?? card.starts_at" :card="card" show-origin :primary="index === 0" />
          </ul>
        </section>

        <section v-if="data.cycles.length" class="mt-18" aria-labelledby="cycles-titre">
          <h2 id="cycles-titre" class="heading-condensed mb-4.5 text-[clamp(1.8rem,3.4vw,2.3rem)] text-heading">{{ k('cycles') }}</h2>
          <ul class="grid grid-cols-1 gap-5 md:grid-cols-2">
            <li v-for="cycle in data.cycles" :key="cycle.event_id" :style="cycleStyle(cycle)">
              <NuxtLink
                :to="cycleTo(cycle)"
                class="group relative isolate flex min-h-80 flex-col justify-end overflow-hidden rounded-lg bg-surface-inverse p-5 text-text-on-inverse no-underline shadow-md sm:p-6"
              >
                <UiImage v-if="cycle.cover" :image="cycle.cover" ratio="auto" class="absolute inset-0 -z-20" frame-class="size-full transition-transform duration-500 group-hover:scale-[1.03]" sizes="(min-width: 768px) 40rem, 100vw" />
                <span class="absolute inset-0 -z-10 bg-scrim/30" aria-hidden="true" />
                <span class="absolute inset-0 -z-10 scrim-fade-bottom" aria-hidden="true" />
                <span v-if="cycle.recurrence" class="mb-3 inline-flex items-center gap-2 self-start rounded-md border border-glass-border bg-glass px-3 py-1.5 text-sm font-semibold backdrop-blur-glass">
                  <UiIcon name="refresh" />{{ rhythm(cycle.recurrence) }}
                </span>
                <h3 class="font-condensed text-[2.1rem] leading-none font-semibold text-text-on-inverse group-hover:underline">{{ tr(cycle.title) }}</h3>
                <p v-if="cycle.tagline" class="mt-2 max-w-[48ch] opacity-90">{{ tr(cycle.tagline) }}</p>
                <span class="mt-4 flex flex-wrap justify-between gap-x-4 gap-y-1 border-t border-text-on-inverse/25 pt-3 text-sm">
                  <span class="first-letter:uppercase">{{ nextLabel(cycle) }}</span>
                  <span>{{ t('webinar.list.replays', { count: cycle.replay_count }, cycle.replay_count) }}</span>
                </span>
              </NuxtLink>
            </li>
          </ul>
        </section>
      </template>
    </div>
  </div>
</template>
