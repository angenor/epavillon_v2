<script setup lang="ts">
import type { WebinarSessionCard } from '~/types/webinar'

/**
 * Une ligne de séance à venir : grand jour à gauche, titre, sous-titre et heure,
 * le geste à droite. Une occurrence prévue n'a ni lien ni inscription : son
 * panel se constitue.
 */

interface Props {
  card: WebinarSessionCard
  /** Sous le titre, le cycle ou « Réunion en ligne » plutôt que le sous-titre (liste de tous les webinaires). */
  showOrigin?: boolean
  /** La prochaine séance : bouton plein ; les autres en contour. */
  primary?: boolean
}

const props = withDefaults(defineProps<Props>(), { showOrigin: false, primary: false })

const { t } = useI18n()
const { tr } = useI18nText()
const { intlLocale } = useDateTime()
const { hours, platformName } = useWebinarTime()
const localePath = useLocalePath()

const day = computed(() => new Intl.DateTimeFormat(intlLocale.value, { day: 'numeric', timeZone: props.card.timezone }).format(new Date(props.card.starts_at)))
const month = computed(() =>
  new Intl.DateTimeFormat(intlLocale.value, { month: 'short', year: 'numeric', timeZone: props.card.timezone }).format(new Date(props.card.starts_at)),
)
const to = computed(() =>
  props.card.slug ? localePath({ name: 'webinar-cycle-session', params: { cycle: props.card.event_slug, session: props.card.slug } }) : null,
)
const origin = computed(() =>
  props.card.cycle_title ? tr(props.card.cycle_title) : t('webinar.list.standalone', { platform: platformName(props.card.platform.provider) }),
)
const line = computed(() => (props.showOrigin ? origin.value : props.card.subtitle ? tr(props.card.subtitle) : ''))
</script>

<template>
  <li class="grid grid-cols-[4rem_minmax(0,1fr)] items-center gap-x-3.5 gap-y-2 border-b border-border-subtle py-4.5 sm:grid-cols-[5.75rem_minmax(0,1fr)_auto] sm:gap-x-5">
    <p class="font-condensed leading-none text-heading uppercase">
      <b class="block text-[2rem] leading-[0.85] font-bold sm:text-[2.6rem]">{{ day }}</b>
      <span class="text-base font-semibold tracking-[0.04em]">{{ month }}</span>
    </p>
    <div class="min-w-0">
      <h3 class="font-condensed text-[1.2rem] leading-[1.1] font-semibold text-heading sm:text-[1.4rem]">
        <NuxtLink v-if="to" :to="to" class="no-underline hover:text-accent hover:underline hover:underline-offset-4">{{ tr(props.card.title) }}</NuxtLink>
        <template v-else>{{ tr(props.card.title) }}</template>
      </h3>
      <p v-if="line" class="mt-1.5 text-sm text-text-secondary">{{ line }}</p>
      <p class="mt-1.5 flex flex-wrap gap-x-4 gap-y-1 text-[0.82rem] text-text-muted">
        <span class="inline-flex items-center gap-1.5"><UiIcon name="clock" />{{ hours(props.card.starts_at, props.card.ends_at, props.card.timezone) }}</span>
        <span v-if="props.card.availability === 'planned'" class="inline-flex items-center gap-1.5"><UiIcon name="users" />{{ t('webinar.list.panelPending') }}</span>
      </p>
    </div>
    <div class="col-start-2 sm:col-start-auto">
      <WebinarRegisterAction v-if="props.card.availability === 'open'" :card="props.card" :variant="props.primary ? 'signup' : 'secondary'" />
      <UiStatusBadge v-else state="upcoming" :label="t('webinar.list.planned')" size="sm" />
    </div>
  </li>
</template>
