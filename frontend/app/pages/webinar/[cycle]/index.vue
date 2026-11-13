<script setup lang="ts">
/**
 * LA PAGE D'UN CYCLE DE WEBINAIRES (maquette `webinaires/public.html`, 12/11) :
 * bandeau photo avec rythme et chiffres, la prochaine séance en carte qui
 * remonte, la médiathèque des replays, l'année en douze cases, ce qui vient
 * (pauses comprises), puis le cycle et ses partenaires.
 */

definePageMeta({ layout: 'public' })
defineI18nRoute({ paths: { fr: '/webinaires/[cycle]', en: '/webinars/[cycle]' } })

const route = useRoute()
const api = useApi()
const { t } = useI18n()
const { tr } = useI18nText()
const { dayLong, intlLocale } = useDateTime()
const { rhythm, platformName } = useWebinarTime()
const localePath = useLocalePath()
const k = (key: string, params: Record<string, unknown> = {}) => t(`webinar.cycle.${key}`, params)

const slug = computed(() => String(route.params.cycle))
const { data, status, error, refresh } = await useRevisitedData(() => `webinaire-cycle-${slug.value}`, () => api.webinars.cycle(slug.value))
if (import.meta.server && status.value === 'success' && !data.value) setResponseStatus(useRequestEvent()!, 404)

const page = computed(() => data.value ?? null)
const forbidden = computed(() => isForbiddenError(error.value))
const dayStyle = computed(() => trackDayStyle(page.value?.cycle.color ?? null))
const listTo = computed(() => localePath('webinar'))

const since = computed(() => {
  const first = page.value?.figures.first_session_at
  return first ? new Intl.DateTimeFormat(intlLocale.value, { month: 'long', year: 'numeric', timeZone: 'UTC' }).format(new Date(first)) : ''
})
const figures = computed(() => {
  const value = page.value?.figures
  if (!value) return []
  const number = (count: number) => new Intl.NumberFormat(intlLocale.value).format(count)
  return [
    {
      label: since.value
        ? t('webinar.cycle.figures.sessionsSince', { since: since.value }, value.session_count)
        : t('webinar.cycle.figures.sessions', value.session_count),
      value: number(value.session_count),
    },
    { label: t('webinar.cycle.figures.participants', value.participant_count), value: number(value.participant_count) },
    { label: t('webinar.cycle.figures.countries', value.country_count), value: number(value.country_count) },
  ].filter((entry) => entry.value !== '0')
})

const coming = computed(() => (page.value ? [...(page.value.next_session ? [page.value.next_session] : []), ...page.value.upcoming] : []))
const pauses = computed(() => {
  if (page.value?.cycle.recurrence?.frequency !== 'monthly') return new Map<number, string>()
  const monthName = (key: string) =>
    new Intl.DateTimeFormat(intlLocale.value, { month: 'long', timeZone: 'UTC' }).format(new Date(`${key}-15T12:00:00Z`))
  return new Map(
    monthlyPauses(coming.value).map((pause) => {
      const resume = coming.value[pause.after + 1]
      return [
        pause.after,
        k('pause', { months: pause.months.map(monthName).join(', '), date: resume ? dayLong(resume.starts_at, resume.timezone) : '' }),
      ] as const
    }),
  )
})
const year = computed(() => {
  const next = page.value?.next_session ?? page.value?.timeline.at(-1)
  return next ? dayKeyInZone(next.starts_at, next.timezone).slice(0, 4) : String(new Date().getUTCFullYear())
})
const about = computed(() => (page.value?.cycle.about ? tr(page.value.cycle.about) : ''))

useHead(() => ({
  title: page.value ? tr(page.value.cycle.title) : k('notFound.title'),
  meta: page.value?.cycle.tagline ? [{ name: 'description', content: tr(page.value.cycle.tagline) }] : [],
}))
</script>

<template>
  <div data-direction="condensee" :style="dayStyle" class="full-bleed -mt-8 -mb-8 min-h-[75vh] bg-surface font-sans text-text sm:-mt-10 sm:-mb-10">
    <UiLoadingState v-if="status === 'pending' && !data" :label="k('loading')">
      <ActivitySkeleton />
    </UiLoadingState>

    <div v-else-if="forbidden" class="mx-auto max-w-[1280px] px-4 py-10 sm:px-6">
      <UiForbiddenState :action-to="listTo" :action-label="t('webinar.session.back')" />
    </div>

    <div v-else-if="error" class="mx-auto max-w-[1280px] px-4 py-10 sm:px-6">
      <UiErrorState :title="k('error.title')" :description="k('error.description')" @retry="refresh()" />
    </div>

    <div v-else-if="!page" class="mx-auto max-w-[1280px] px-4 py-10 sm:px-6">
      <UiEmptyState icon="video" :title="k('notFound.title')" :description="k('notFound.description')" :action-label="t('webinar.session.back')" :action-to="listTo" />
    </div>

    <template v-else>
      <UiMediaBanner :image="page.cycle.banner" :back-to="listTo" :back-label="t('webinar.list.title')" :trail="t('webinar.list.title')" class="lg:pb-34!">
        <div class="mt-5 flex flex-wrap gap-2">
          <UiBannerPill><UiIcon name="refresh" size="0.9375rem" :stroke-width="2" />{{ k('tag') }}</UiBannerPill>
          <UiBannerPill><UiIcon name="video" size="0.9375rem" :stroke-width="2" />{{ t('webinar.ticket.platform', { platform: platformName(page.cycle.platform.provider) }) }}</UiBannerPill>
        </div>
        <h1 class="mt-4 font-condensed text-[clamp(2.6rem,6vw,4.6rem)] leading-[0.95] font-semibold text-balance text-text-on-inverse">{{ tr(page.cycle.title) }}</h1>
        <p v-if="page.cycle.tagline" class="mt-3 max-w-[60ch] text-[1.12rem] leading-normal opacity-90">{{ tr(page.cycle.tagline) }}</p>
        <p
          v-if="page.cycle.recurrence"
          class="mt-4.5 inline-flex items-center gap-2.5 rounded-md border border-glass-border bg-glass px-3.5 py-2.5 text-[0.98rem] backdrop-blur-glass"
        >
          <UiIcon name="calendar" size="1.15rem" class="text-accent-on-inverse" />{{ rhythm(page.cycle.recurrence) }}
        </p>
        <dl v-if="figures.length" class="mt-6.5 flex flex-wrap gap-x-10 gap-y-3.5 border-t border-text-on-inverse/20 pt-4.5">
          <div v-for="figure in figures" :key="figure.label" class="flex items-baseline gap-2.5">
            <dt class="order-2 text-[0.9rem] opacity-80">{{ figure.label }}</dt>
            <dd class="order-1 font-condensed text-[2.2rem] leading-none font-semibold tabular-nums">{{ figure.value }}</dd>
          </div>
        </dl>
      </UiMediaBanner>

      <div class="mx-auto flex max-w-7xl flex-col gap-16 px-4 pb-24 sm:px-6">
        <WebinarNextFeature v-if="page.next_session" class="-mt-20" :card="page.next_session" :country-count="page.next_session_country_count" />
        <UiAlert v-else intent="info" class="mt-8" :message="k('noNext')" />

        <WebinarLibrary v-if="page.replays.length" :replays="page.replays" :cycle-slug="page.cycle.slug" />

        <WebinarYearGrid :timeline="page.timeline" :year="year" :cycle-slug="page.cycle.slug" :next-slug="page.next_session?.slug ?? null" />

        <section v-if="coming.length" aria-labelledby="a-venir-titre">
          <h2 id="a-venir-titre" class="heading-condensed mb-4.5 text-[clamp(1.8rem,3.4vw,2.3rem)] text-heading">{{ k('upcoming') }}</h2>
          <ul class="border-t-2 border-(--color-day-solid)">
            <template v-for="(card, index) in coming" :key="card.session_id ?? card.starts_at">
              <WebinarSessionRow :card="card" :primary="index === 0" />
              <li v-if="pauses.get(index)" class="border-b border-dashed border-border-subtle py-3 text-[0.9rem] text-text-secondary sm:ps-[7.0625rem]">
                {{ pauses.get(index) }}
              </li>
            </template>
          </ul>
        </section>

        <section class="grid items-start gap-10 lg:grid-cols-[minmax(0,1fr)_380px]" aria-labelledby="a-propos-titre">
          <div v-if="about">
            <h2 id="a-propos-titre" class="heading-condensed mb-4.5 text-[clamp(1.8rem,3.4vw,2.3rem)] text-heading">{{ k('about') }}</h2>
            <UiRichContent class="max-w-[68ch]! text-[1.04rem] leading-[1.75]" :html="about" />
          </div>
          <WebinarPartners :partners="page.partners" />
        </section>
      </div>
    </template>
  </div>
</template>
