<script setup lang="ts">
/**
 * L'ENTRÉE DANS UNE SÉANCE DE WEBINAIRE : le lien personnel du courriel
 * (`?jeton=`), ou « Rejoindre » depuis la page pour qui est connecté. L'API
 * vérifie l'inscription puis rend le lien de la réunion, Zoom ou Teams
 * (« gateway ») : il n'est jamais écrit dans une page. Adresse fixe : les
 * courriels y mènent.
 */

definePageMeta({ layout: 'public' })
defineI18nRoute({ paths: { fr: '/webinaires/[cycle]/[session]/direct', en: '/webinars/[cycle]/[session]/live' } })

const route = useRoute()
const api = useApi()
const auth = useAuthStore()
const { t } = useI18n()
const { tr } = useI18nText()
const { dayLong } = useDateTime()
const { hours } = useWebinarTime()
const localePath = useLocalePath()
const k = (key: string, params: Record<string, unknown> = {}) => t(`webinar.live.${key}`, params)

const cycleSlug = computed(() => String(route.params.cycle))
const sessionSlug = computed(() => String(route.params.session))

const { data, status, error, refresh } = await useRevisitedData(
  () => `webinaire-${cycleSlug.value}-${sessionSlug.value}`,
  () => api.webinars.session(cycleSlug.value, sessionSlug.value),
)
const session = computed(() => data.value?.session ?? null)
const dayStyle = computed(() => trackDayStyle(data.value?.cycle?.color ?? null))
const sessionTo = computed(() => localePath({ name: 'webinar-cycle-session', params: { cycle: cycleSlug.value, session: sessionSlug.value } }))
// Connecté ou non, à savoir avant de demander : sans jeton, seule la session ouvre la porte.
const authChecked = ref(false)
const ready = computed(() => session.value !== null && authChecked.value)
const requestAccess = (token: string) => api.meetings.access(session.value?.id ?? '', token || null)

onMounted(async () => {
  await auth.ensureLoaded().catch(() => undefined)
  authChecked.value = true
})

const when = computed(() => {
  const current = session.value
  if (!current) return ''
  return `${dayLong(current.starts_at, current.timezone)}, ${hours(current.starts_at, current.ends_at, current.timezone)}`
})

useHead(() => ({
  title: session.value ? k('title', { title: tr(session.value.title) }) : t('webinar.session.notFound.title'),
  meta: [
    { name: 'robots', content: 'noindex' },
    { name: 'referrer', content: 'no-referrer' },
  ],
}))
</script>

<template>
  <div data-direction="condensee" class="min-h-[60vh] font-sans text-text" :style="dayStyle">
    <div class="mx-auto max-w-xl">
      <UiLoadingState v-if="status === 'pending' && !session" :label="t('webinar.session.loading')" variant="form" :lines="3" />

      <UiErrorState v-else-if="error" :title="t('webinar.session.error.title')" :description="t('webinar.session.error.description')" @retry="refresh()" />

      <UiEmptyState
        v-else-if="!session"
        icon="video"
        :title="t('webinar.session.notFound.title')"
        :description="t('webinar.session.notFound.description')"
        :action-label="t('webinar.session.back')"
        :action-to="localePath('webinar')"
      />

      <article v-else class="overflow-hidden rounded-lg bg-surface-raised shadow-lg">
        <header class="bg-(--color-day-solid) px-5 py-4 text-(--color-day-on-solid) sm:px-6">
          <p class="font-condensed text-[0.95rem] font-semibold tracking-[0.05em] uppercase opacity-85">
            {{ data?.cycle ? tr(data.cycle.title) : k('kicker') }}
          </p>
          <h1 class="mt-0.5 font-condensed text-[1.9rem] leading-[1.05] font-bold text-balance text-inherit">{{ tr(session.title) }}</h1>
          <p v-if="when" class="mt-1.5 text-sm first-letter:uppercase">{{ when }}</p>
        </header>

        <EventLiveLinkEntry
          messages="webinar.live"
          :ready="ready"
          :request-access="requestAccess"
          :back-to="sessionTo"
          :token-optional="auth.isAuthenticated"
        />
      </article>
    </div>
  </div>
</template>
