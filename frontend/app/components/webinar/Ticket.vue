<script setup lang="ts">
import type { RegistrationResult } from '~/types/programme/registration'
import type { WebinarSessionPage } from '~/types/webinar'
import type { WebinarState } from '~/utils/webinar'

/**
 * LE BILLET D'UNE SÉANCE DE WEBINAIRE (maquette `webinaires/public.html`) :
 * l'heure de référence et celle du visiteur, la plateforme, le compte à rebours,
 * puis LE geste du moment. S'inscrire ouvre la fenêtre des activités (formulaire
 * de la séance, sans compte) ; Teams « external » mène au formulaire Microsoft.
 * Le jour venu, « Rejoindre » passe par la page du direct, qui demande l'accès :
 * le lien de la réunion n'est jamais dans la page.
 *
 * Le bouton qui compte sort de l'écran : une barre collée en bas le reprend.
 */

interface Props {
  page: WebinarSessionPage
  state: WebinarState
  now: number | null
  /** Page du direct de la séance. */
  liveTo: string
  /** Canal d'arrivée, `?via=`. */
  via?: string | null
}

const props = withDefaults(defineProps<Props>(), { via: null })
const emit = defineEmits<{ started: [] }>()

const { t } = useI18n()
const { tr } = useI18nText()
const { dayLong, time } = useDateTime()
const { duration } = useProgrammeSession()
const { hours, reference, visitorLine, zoneName, platformName } = useWebinarTime()
const k = (key: string, params: Record<string, unknown> = {}) => t(`webinar.ticket.${key}`, params)

const session = computed(() => props.page.session)
const sessionId = computed(() => session.value.id)
const { mine, refresh, guestRegistered, rememberGuest } = useSessionRegistration(sessionId)
const { copied, share, url: requestUrl } = useShareLink(() => tr(session.value.title))

const dialogOpen = ref(false)
const external = computed(() => props.page.platform.teams_mode === 'external' ? props.page.platform.external_registration_url : null)
const roomOpen = computed(() => webinarRoomOpen(session.value, props.now))
const ended = computed(() => props.state === 'past' || props.state === 'cancelled')

type Action = 'register' | 'external' | 'join' | 'registered' | 'guest' | 'none'

const action = computed<Action>(() => {
  if (ended.value) return 'none'
  if (external.value) return 'external'
  if (mine.value) return roomOpen.value ? 'join' : 'registered'
  if (guestRegistered.value) return 'guest'
  return 'register'
})

const timeLabel = computed(() => hours(session.value.starts_at, session.value.ends_at, session.value.timezone))
const span = computed(() => `${time(session.value.starts_at, session.value.timezone)} ${t('webinar.time.to')} ${time(session.value.ends_at, session.value.timezone)}`)
const visitor = computed(() => visitorLine(session.value.starts_at, session.value.ends_at, session.value.timezone, props.now))
const caption = computed(() => (props.page.cycle ? tr(props.page.cycle.title) : t('webinar.ticket.standalone')))
const platform = computed(() => k('platform', { platform: platformName(props.page.platform.provider) }))

const liveSince = computed(() =>
  k('liveSince', { time: time(session.value.starts_at, session.value.timezone), zone: zoneName(session.value.timezone) }),
)

const actions = useTemplateRef<HTMLElement>('actions')
const actionsInView = ref(true)
const footerInView = ref(false)
const barShown = computed(() => action.value !== 'none' && action.value !== 'registered' && !actionsInView.value && !footerInView.value)
let observer: IntersectionObserver | undefined

onMounted(() => {
  const footer = [...document.querySelectorAll('footer')].at(-1)
  observer = new IntersectionObserver((entries) => {
    for (const entry of entries) {
      if (entry.target === actions.value) actionsInView.value = entry.isIntersecting
      else footerInView.value = entry.isIntersecting
    }
  })
  if (actions.value) observer.observe(actions.value)
  if (footer) observer.observe(footer)
})
onBeforeUnmount(() => observer?.disconnect())

async function onDone(result: RegistrationResult, asGuest: boolean): Promise<void> {
  if (asGuest && (result.status === 'registered' || result.status === 'waitlisted' || result.status === 'already_registered')) rememberGuest()
  await refresh()
}

function downloadCalendar(): void {
  downloadIcs(
    {
      uid: `${session.value.id}@epavillon`,
      title: tr(session.value.title),
      startsAt: session.value.starts_at,
      endsAt: session.value.ends_at,
      location: platformName(props.page.platform.provider),
      url: requestUrl.href,
    },
    session.value.slug,
  )
}
</script>

<template>
  <UiTicket :label="k('label')">
    <template #band>
      <EventTicketDate :date="session.starts_at" :timezone="session.timezone" :caption="caption" />
    </template>

    <div class="-m-6 min-h-0 overflow-y-auto px-6 pt-4.5 pb-5.5">
      <p class="flex flex-wrap items-baseline gap-x-2.5 gap-y-1">
        <span class="font-condensed text-[2.4rem] leading-none font-bold tabular-nums" :class="props.state === 'live' ? 'text-live' : 'text-heading'">
          {{ span }}
        </span>
        <span class="font-condensed text-[1.1rem] font-semibold text-text-secondary">{{ duration(session) }}</span>
      </p>
      <p class="mt-1.5 text-sm text-text-secondary">{{ reference(session.starts_at, session.timezone) }}</p>
      <p v-if="visitor" class="mt-1 text-sm text-text">{{ visitor }}</p>
      <p class="mt-3.5 flex items-center gap-2.5 border-t border-border-subtle pt-3 text-sm text-text-secondary">
        <UiIcon name="video" size="1.15rem" class="text-text-muted" />{{ platform }}
      </p>

      <div v-if="props.state === 'upcoming' || props.state === 'today'" class="mt-3.5 border-t border-border-subtle pt-3.5">
        <ActivityCountdown :starts-at="session.starts_at" @elapsed="emit('started')" />
      </div>

      <div v-show="action !== 'none' || ended" ref="actions" class="mt-4 flex flex-col gap-2">
        <div v-if="props.state === 'live' && action !== 'external'" class="flex flex-col gap-2.5 rounded-md border border-live-border bg-live-surface p-3">
          <UiStatusBadge state="live" :label="liveSince" size="sm" class="self-start" />
          <p class="text-sm leading-relaxed text-text">{{ k('liveNote', { end: time(session.ends_at, session.timezone), zone: zoneName(session.timezone), platform: platformName(props.page.platform.provider) }) }}</p>
          <UiButton v-if="action === 'join'" variant="live" size="lg" icon="video" :to="props.liveTo">{{ k('join') }}</UiButton>
          <UiButton v-else-if="action === 'register'" variant="signup" size="lg" @click="dialogOpen = true">{{ k('register') }}</UiButton>
          <p v-else-if="action === 'guest'" class="text-sm text-text">{{ k('guestNote') }}</p>
        </div>

        <div v-else-if="props.state === 'today' && action !== 'external'" class="flex flex-col gap-2 rounded-md border border-warning-border bg-warning-surface p-3">
          <p class="text-sm leading-relaxed">
            <b class="font-bold">{{ roomOpen ? k('roomOpen') : k('today') }}</b>
            {{ k('startsAt', { time: time(session.starts_at, session.timezone), zone: zoneName(session.timezone) }) }}
          </p>
          <UiButton v-if="action === 'join'" variant="primary" size="lg" icon="video" :to="props.liveTo">{{ k('join') }}</UiButton>
          <UiButton v-else-if="action === 'register'" variant="signup" size="lg" @click="dialogOpen = true">{{ k('register') }}</UiButton>
          <p v-else-if="action === 'guest' || action === 'registered'" class="text-sm">{{ k(action === 'guest' ? 'guestNote' : 'registeredToday') }}</p>
        </div>

        <div v-else-if="action === 'external'" class="flex flex-col gap-2.5 rounded-md border border-info-border bg-info-surface p-3">
          <p class="text-sm leading-relaxed text-text">{{ k('externalNote') }}</p>
          <UiButton variant="primary" size="lg" icon="external-link" :href="external ?? undefined">{{ k('externalRegister') }}</UiButton>
        </div>

        <template v-else-if="action === 'register'">
          <UiButton variant="signup" size="lg" icon="calendar" class="min-h-12!" @click="dialogOpen = true">{{ k('register') }}</UiButton>
          <p class="text-[0.8125rem] leading-relaxed text-text-muted">{{ k('registerNote') }}</p>
        </template>

        <div v-else-if="action === 'registered' || action === 'guest'" class="flex flex-col items-start gap-2 rounded-md border border-success-border bg-success-surface p-3">
          <span class="inline-flex items-center gap-1.5 rounded-full bg-success-solid px-2.5 py-1 text-xs font-bold tracking-[0.05em] text-success-contrast uppercase">
            <UiIcon name="check" size="0.875rem" :stroke-width="2.5" />{{ k('registered') }}
          </span>
          <p class="text-sm leading-relaxed text-text">{{ k(action === 'guest' ? 'guestNote' : 'registeredNote') }}</p>
          <UiButton v-if="action === 'guest'" variant="link" @click="dialogOpen = true">{{ k('resend') }}</UiButton>
        </div>

        <div v-else-if="props.state === 'past'" class="rounded-md border border-neutral-border bg-neutral-surface p-3 text-sm">
          <UiStatusBadge state="past" :label="k('closed')" size="sm" />
          <p class="mt-2">{{ props.page.replay ? k('closedReplay') : k('closedNote') }}</p>
        </div>
        <div v-else-if="props.state === 'cancelled'" class="rounded-md border border-danger-border bg-danger-surface p-3 text-sm">
          <UiStatusBadge state="cancelled" :label="k('cancelled')" size="sm" />
        </div>

        <UiButton
          v-if="(props.state === 'today' || props.state === 'live') && action === 'join'"
          variant="link"
          class="self-start"
          @click="dialogOpen = true"
        >
          {{ k('resend') }}
        </UiButton>
      </div>

      <div class="mt-4 grid gap-2.5" :class="ended ? 'grid-cols-1' : 'grid-cols-2'">
        <UiButton v-if="!ended" variant="secondary" icon="calendar" block @click="downloadCalendar">{{ k('calendar') }}</UiButton>
        <UiButton variant="secondary" :icon="copied ? 'check' : 'copy'" block @click="share">{{ k(copied ? 'copied' : 'share') }}</UiButton>
      </div>
    </div>

    <template #outside>
      <ActivityRegistrationDialog
        v-model:open="dialogOpen"
        :session-id="session.id"
        :session-title="tr(session.title)"
        :dialog-title="t('webinar.registerDialog')"
        :timezone="session.timezone"
        :timezone-label="zoneName(session.timezone)"
        :via="props.via"
        @done="onDone"
      />

      <ClientOnly>
        <Teleport to="body">
          <Transition
            enter-active-class="transition-transform duration-200 ease-out"
            leave-active-class="transition-transform duration-150 ease-in"
            enter-from-class="translate-y-full"
            leave-to-class="translate-y-full"
          >
            <div
              v-if="barShown"
              data-direction="condensee"
              class="fixed inset-x-0 bottom-0 z-40 border-t border-border bg-surface-raised pb-[env(safe-area-inset-bottom)] text-text shadow-lg lg:hidden"
              role="region"
              :aria-label="k('bar')"
            >
              <div class="mx-auto flex max-w-360 items-center justify-between gap-3 px-4 py-2.5 sm:px-6">
                <div class="min-w-0">
                  <p class="font-condensed text-[1.3rem] leading-tight font-bold whitespace-nowrap text-heading tabular-nums">{{ span }}</p>
                  <p class="truncate text-xs text-text-muted first-letter:uppercase">{{ dayLong(session.starts_at, session.timezone) }}, {{ zoneName(session.timezone) }}</p>
                </div>
                <UiButton v-if="action === 'join'" variant="live" icon="video" class="shrink-0" :to="props.liveTo">{{ k('joinShort') }}</UiButton>
                <UiButton v-else-if="action === 'external'" variant="primary" icon="external-link" class="shrink-0" :href="external ?? undefined">{{ k('registerShort') }}</UiButton>
                <UiButton v-else-if="action === 'register'" variant="signup" class="shrink-0" @click="dialogOpen = true">{{ k('registerShort') }}</UiButton>
                <span v-else class="sr-only">{{ timeLabel }}</span>
              </div>
            </div>
          </Transition>
        </Teleport>
      </ClientOnly>
    </template>
  </UiTicket>
</template>
