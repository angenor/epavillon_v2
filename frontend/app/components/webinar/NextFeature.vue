<script setup lang="ts">
import type { WebinarSessionCard } from '~/types/webinar'

/**
 * La prochaine séance d'un cycle, en tête de sa page : bande de date à la
 * couleur du cycle, titre et heures, panel en visages, compte à rebours et
 * inscription. Elle remonte sur le bandeau comme le billet d'une activité.
 */

interface Props {
  card: WebinarSessionCard
  countryCount: number
}

const props = defineProps<Props>()

const { t } = useI18n()
const { tr } = useI18nText()
const { intlLocale } = useDateTime()
const { hours, visitorLine } = useWebinarTime()
const localePath = useLocalePath()

const now = ref<number | null>(null)
onMounted(() => (now.value = Date.now()))

const to = computed(() =>
  props.card.slug ? localePath({ name: 'webinar-cycle-session', params: { cycle: props.card.event_slug, session: props.card.slug } }) : null,
)
const format = (options: Intl.DateTimeFormatOptions) =>
  new Intl.DateTimeFormat(intlLocale.value, { ...options, timeZone: props.card.timezone }).format(new Date(props.card.starts_at))
const visitor = computed(() => visitorLine(props.card.starts_at, props.card.ends_at, props.card.timezone, now.value))
const faces = computed(() => props.card.speakers.slice(0, 6))
const more = computed(() => props.card.speakers.length - faces.value.length)
</script>

<template>
  <section
    class="relative z-1 grid overflow-hidden rounded-lg bg-surface-raised shadow-xl sm:grid-cols-[10rem_minmax(0,1fr)] lg:grid-cols-[12.5rem_minmax(0,1fr)_18.75rem]"
    aria-labelledby="prochaine-titre"
  >
    <div class="flex items-center gap-4 bg-(--color-day-solid) px-4.5 py-3.5 text-(--color-day-on-solid) sm:flex-col sm:items-start sm:justify-between sm:px-6 sm:py-5.5">
      <span class="font-condensed text-base font-semibold tracking-[0.05em] uppercase max-sm:sr-only">{{ t('webinar.cycle.next') }}</span>
      <span class="flex items-center gap-3.5">
        <b class="font-condensed text-[3.4rem] leading-[0.8] font-bold sm:text-[5rem]">{{ format({ day: 'numeric' }) }}</b>
        <span class="font-condensed text-[1.1rem] leading-[1.15] font-bold tracking-[0.04em] uppercase">
          {{ format({ weekday: 'long' }) }}<br>{{ format({ month: 'long', year: 'numeric' }) }}
        </span>
      </span>
    </div>

    <div class="min-w-0 p-4.5 sm:p-6.5">
      <h2 id="prochaine-titre" class="font-condensed text-[clamp(1.7rem,3vw,2.3rem)] leading-[1.05] font-semibold text-heading">
        <NuxtLink v-if="to" :to="to" class="no-underline hover:underline hover:decoration-2 hover:underline-offset-5">{{ tr(props.card.title) }}</NuxtLink>
        <template v-else>{{ tr(props.card.title) }}</template>
      </h2>
      <p v-if="props.card.subtitle" class="mt-2 text-text-secondary">{{ tr(props.card.subtitle) }}</p>
      <p class="mt-3.5 text-[0.92rem]">
        <b class="font-semibold">{{ hours(props.card.starts_at, props.card.ends_at, props.card.timezone) }}</b>
        <span v-if="visitor" class="block text-[0.84rem] text-text-muted">{{ visitor }}</span>
      </p>
      <div v-if="faces.length" class="mt-4 flex flex-wrap items-center gap-3 text-[0.85rem] text-text-secondary">
        <span class="flex" aria-hidden="true">
          <span
            v-for="person in faces"
            :key="person.person_key"
            class="-ml-2.5 grid size-10 place-items-center overflow-hidden rounded-full border-2 border-surface-raised bg-(--color-day-surface) font-condensed text-sm font-bold text-(--color-day) first:ml-0"
          >
            <UiImage v-if="person.avatar" :image="person.avatar" ratio="1 / 1" class="size-full" sizes="40px" />
            <template v-else>{{ initialsOf(person.display_name) }}</template>
          </span>
          <span v-if="more > 0" class="-ml-2.5 grid size-10 place-items-center rounded-full border-2 border-surface-raised bg-surface-sunken text-xs font-bold">+{{ more }}</span>
        </span>
        <span>{{ t('webinar.cycle.panel', { count: props.card.speakers.length, countries: props.countryCount }, props.card.speakers.length) }}</span>
        <span class="sr-only">{{ props.card.speakers.map((person) => person.display_name).join(', ') }}</span>
      </div>
    </div>

    <div class="flex flex-col justify-between gap-4 border-border-subtle p-4.5 max-lg:border-t sm:col-span-2 sm:p-6 lg:col-span-1 lg:border-l">
      <ActivityCountdown :starts-at="props.card.starts_at" />
      <div class="grid gap-2">
        <WebinarRegisterAction :card="props.card" block />
        <UiButton v-if="to" variant="link" :to="to" class="self-center">{{ t('webinar.cycle.programme') }}</UiButton>
      </div>
    </div>
  </section>
</template>
