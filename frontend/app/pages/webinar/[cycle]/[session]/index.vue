<script setup lang="ts">
import type { ProgrammeSessionState } from '~/composables/useProgrammeSession'

/**
 * LA PAGE D'UNE SÉANCE DE WEBINAIRE (maquette `webinaires/public.html`, 12/11) :
 * la frise du cycle, le bandeau de la page d'une activité, le billet collé à
 * droite ; dessous, les blocs de la v1 (contexte, objectif et public, objectifs,
 * contenu, panélistes, partenaires). Terminée, le replay se lit en tête, avec la
 * séance précédente et la suivante.
 *
 * `[cycle]` est le slug de l'événement : le cycle, ou la réunion ponctuelle.
 */

definePageMeta({ layout: 'public' })
defineI18nRoute({ paths: { fr: '/webinaires/[cycle]/[session]', en: '/webinars/[cycle]/[session]' } })

const route = useRoute()
const api = useApi()
const { t, locale } = useI18n()
const { tr } = useI18nText()
const localePath = useLocalePath()
const { hours, platformName } = useWebinarTime()
const k = (key: string, params: Record<string, unknown> = {}) => t(`webinar.session.${key}`, params)

const cycleSlug = computed(() => String(route.params.cycle))
const sessionSlug = computed(() => String(route.params.session))
const via = computed(() => (typeof route.query.via === 'string' ? route.query.via : null))

const { data, status, error, refresh } = await useRevisitedData(
  () => `webinaire-${cycleSlug.value}-${sessionSlug.value}`,
  () => api.webinars.session(cycleSlug.value, sessionSlug.value),
)
if (import.meta.server && status.value === 'success' && !data.value) setResponseStatus(useRequestEvent()!, 404)

const page = computed(() => data.value ?? null)
const session = computed(() => page.value?.session ?? null)
const forbidden = computed(() => isForbiddenError(error.value))

const now = ref<number | null>(null)
let clock: ReturnType<typeof setInterval> | undefined
onMounted(() => {
  now.value = Date.now()
  clock = setInterval(() => (now.value = Date.now()), 30_000)
})
onBeforeUnmount(() => clearInterval(clock))

const state = computed(() => (session.value ? webinarStateAt(session.value, now.value) : 'upcoming'))
const heroState = computed<ProgrammeSessionState>(() => (state.value === 'today' ? 'upcoming' : state.value))
const dayStyle = computed(() => trackDayStyle(page.value?.cycle?.color ?? null))

const listTo = computed(() => localePath('webinar'))
const backTo = computed(() =>
  page.value?.cycle ? localePath({ name: 'webinar-cycle', params: { cycle: page.value.cycle.slug } }) : listTo.value,
)
const trail = computed(() => [t('webinar.list.title'), page.value?.cycle ? tr(page.value.cycle.title) : ''].filter(Boolean).join(' / '))
const liveTo = computed(() =>
  localePath({ name: 'webinar-cycle-session-live', params: { cycle: cycleSlug.value, session: sessionSlug.value } }),
)

const series = computed(() => {
  if (!page.value?.cycle) return null
  const number = page.value.content.series_number
  return number ? k('series', { number }) : k('pilot')
})
const languages = computed(() =>
  (session.value?.language_codes ?? []).map((code) => {
    try {
      return new Intl.DisplayNames([locale.value], { type: 'language' }).of(code) ?? code
    } catch {
      return code
    }
  }),
)
const facts = computed(() => {
  const current = session.value
  const currentPage = page.value
  if (!current || !currentPage) return []
  return [
    { icon: 'clock', label: hours(current.starts_at, current.ends_at, current.timezone) },
    { icon: 'video', label: platformName(currentPage.platform.provider) },
    ...(languages.value.length ? [{ icon: 'globe', label: languages.value.join(', ') }] : []),
  ]
})

const context = computed(() => (page.value?.context ? tr(page.value.context) : ''))
const hasContext = computed(() => richTextToPlain(context.value).length > 0)
const objectives = computed(() => (page.value?.content.specific_objectives ?? []).map((entry) => tr(entry)))
const replayCaption = computed(() => {
  const current = page.value
  if (!current?.replay || !session.value) return ''
  const seconds = current.replay.duration_seconds
  const length = seconds ? durationLabel(Math.round(seconds / 60)) : ''
  return [t('webinar.session.replay'), length].filter(Boolean).join(' · ')
})

function durationLabel(minutes: number): string {
  const parts = durationParts(minutes)
  if (!parts) return ''
  return parts.hours ? t('webinar.time.hoursMinutes', { hours: parts.hours, minutes: parts.minutes }) : t('webinar.time.minutes', { minutes: parts.minutes })
}

const speakerOf = (id: string) => page.value?.speakers.find((speaker) => speaker.id === id) ?? null
const withTo = (key: string) =>
  page.value?.cycle ? `${localePath({ name: 'webinar-cycle', params: { cycle: page.value.cycle.slug }, query: { avec: key } })}#mediatheque` : ''

useHead(() => ({
  title: session.value ? tr(session.value.title) : t('webinar.session.notFound.title'),
  meta: session.value?.summary ? [{ name: 'description', content: tr(session.value.summary) }] : [],
}))
const requestUrl = useRequestURL()
useSeoMeta({
  ogType: 'website',
  ogUrl: () => requestUrl.href,
  ogTitle: () => (session.value ? tr(session.value.title) : undefined),
  ogDescription: () => (session.value?.summary ? tr(session.value.summary) : undefined),
  ogImage: () => {
    const cover = session.value?.cover
    return cover ? new URL(cover.sources.partage?.url ?? cover.sources.md?.url ?? cover.url, requestUrl.origin).href : undefined
  },
  twitterCard: 'summary_large_image',
})
</script>

<template>
  <div data-direction="condensee" :style="dayStyle" class="full-bleed -mt-8 -mb-8 min-h-[75vh] bg-surface font-sans text-text sm:-mt-10 sm:-mb-10">
    <UiLoadingState v-if="status === 'pending' && !data" :label="k('loading')">
      <ActivitySkeleton />
    </UiLoadingState>

    <div v-else-if="forbidden" class="mx-auto max-w-[1280px] px-4 py-10 sm:px-6">
      <UiForbiddenState :action-to="listTo" :action-label="k('back')" />
    </div>

    <div v-else-if="error" class="mx-auto max-w-[1280px] px-4 py-10 sm:px-6">
      <UiErrorState :title="k('error.title')" :description="k('error.description')" @retry="refresh()" />
    </div>

    <div v-else-if="!page || !session" class="mx-auto max-w-[1280px] px-4 py-10 sm:px-6">
      <UiEmptyState icon="video" :title="k('notFound.title')" :description="k('notFound.description')" :action-label="k('back')" :action-to="listTo" />
    </div>

    <template v-else>
      <WebinarCycleStrip v-if="page.cycle && page.timeline.length" :cycle="page.cycle" :items="page.timeline" :current="session.slug" :now="now" />

      <ActivityHero
        :session="session"
        :edition="page.edition"
        :state="heroState"
        :state-label="t(`webinar.state.${state}`)"
        :back-to="backTo"
        :back-label="page.cycle ? tr(page.cycle.title) : t('webinar.list.title')"
        :trail="trail"
        :series="series"
        :kicker="page.content.edition_label ? tr(page.content.edition_label) : null"
        :subtitle="session.summary ? tr(session.summary) : null"
        :facts="facts"
      />

      <div class="mx-auto max-w-7xl px-4 pb-16 sm:px-6">
        <div class="grid grid-cols-1 gap-7 pt-6 lg:grid-cols-[minmax(0,1fr)_380px] lg:items-start lg:gap-10 lg:pt-0">
          <div class="relative z-1 min-w-0 lg:sticky lg:top-[calc(var(--nav-height)+1rem)] lg:col-start-2 lg:row-start-1 lg:-mt-18">
            <WebinarTicket
              class="lg:max-h-[calc(100dvh-var(--nav-height)-2rem)]"
              :page="page"
              :state="state"
              :now="now"
              :live-to="liveTo"
              :via="via"
              @started="refresh()"
            />
          </div>

          <div class="relative z-1 flex min-w-0 flex-col gap-13 lg:col-start-1 lg:row-start-1" :class="state === 'past' ? 'lg:-mt-18' : 'lg:pt-10'">
            <div v-if="state === 'past'" class="flex flex-col gap-4">
              <ActivityStage
                :session="session"
                state="past"
                :streams="[]"
                :cover="session.cover"
                :acronym="null"
                :edition-image="page.edition.cover ?? page.edition.banner"
                :is-recorded="true"
                :replay="page.replay"
                :replay-caption="replayCaption"
              />
              <WebinarPrevNext v-if="page.cycle" :cycle-slug="page.cycle.slug" :previous="page.previous" :next="page.next" />
            </div>

            <section v-if="hasContext" aria-labelledby="contexte-titre">
              <h2 id="contexte-titre" class="heading-condensed mb-4.5 text-[clamp(1.8rem,3.4vw,2.3rem)] text-heading">{{ k('context') }}</h2>
              <UiRichContent class="max-w-[68ch]! text-[1.04rem] leading-[1.75]" :html="context" />
            </section>

            <WebinarGoalAudience :goal="page.content.general_objective" :audience="page.content.target_audience" />

            <section v-if="objectives.length" aria-labelledby="objectifs-titre">
              <h2 id="objectifs-titre" class="heading-condensed mb-4.5 text-[clamp(1.8rem,3.4vw,2.3rem)] text-heading">{{ k('objectives') }}</h2>
              <h3 class="mb-2.5 font-condensed text-base font-semibold tracking-[0.05em] text-(--color-day) uppercase">{{ k('specificObjectives') }}</h3>
              <ul class="grid max-w-[68ch] gap-2.5">
                <li v-for="objective in objectives" :key="objective" class="grid grid-cols-[1.375rem_minmax(0,1fr)] gap-2.5 leading-normal">
                  <UiIcon name="check" size="1.1rem" :stroke-width="2.2" class="mt-1 text-(--color-day)" />
                  <span>{{ objective }}</span>
                </li>
              </ul>
            </section>

            <section v-if="page.content.themes.length" aria-labelledby="contenu-titre">
              <h2 id="contenu-titre" class="heading-condensed mb-4.5 text-[clamp(1.8rem,3.4vw,2.3rem)] text-heading">{{ k('content') }}</h2>
              <WebinarThemes :themes="page.content.themes" :image="session.cover ?? page.edition.cover" />
            </section>

            <ActivityPeople :speakers="page.speakers">
              <template #sheet="{ speakerId }">
                <NuxtLink
                  v-if="page.cycle && (speakerOf(speakerId)?.cycle_session_count ?? 0) > 1"
                  :to="withTo(speakerOf(speakerId)?.person_key ?? '')"
                  class="flex min-h-11 items-center gap-2 border-t border-dashed border-border-subtle pt-2 text-sm font-semibold text-accent hover:underline"
                >
                  <UiIcon name="video" />
                  {{ k('allWith', { name: speakerOf(speakerId)?.display_name ?? '', count: speakerOf(speakerId)?.cycle_session_count ?? 0 }) }}
                </NuxtLink>
              </template>
            </ActivityPeople>

            <ActivityOrganizations :organizations="page.partners" :title="k('partners')" />

            <TrackResources v-if="page.documents.length" :documents="page.documents" :links="[]" />

            <WebinarShare :title="tr(session.title)" />
          </div>
        </div>
      </div>
    </template>
  </div>
</template>
