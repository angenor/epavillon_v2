<script setup lang="ts">
import type { WebinarProvider, WebinarSpeaker } from '~/types/admin-webinars'

/** L'onglet Panélistes d'une séance ou d'un ponctuel : un seul groupe. */
interface Props {
  sessionId: string
  provider: WebinarProvider
  timezone: string
  title: string
  subject: string | null
  sessionLabel: string
}

const props = defineProps<Props>()
const emit = defineEmits<{ changed: [] }>()
const { t } = useI18n()
const api = useApi()

const { data: speakers, status, error, refresh } = useAsyncData<WebinarSpeaker[]>(
  `admin-webinar-session-speakers-${props.sessionId}`,
  () => api.adminWebinars.speakers(props.sessionId),
  { lazy: true, watch: [() => props.sessionId] },
)

async function changed(): Promise<void> {
  await refresh()
  emit('changed')
}
</script>

<template>
  <div v-if="status === 'pending' && !speakers" aria-busy="true" :aria-label="t('common.a11y.loading')">
    <UiSkeletonLoader height="12rem" />
  </div>
  <UiForbiddenState v-else-if="isForbiddenError(error)" compact />
  <UiErrorState v-else-if="error || !speakers" compact :description="error ? apiErrorMessage(error, t) : undefined" :on-retry="() => refresh()" />
  <AdminWebinarsSpeakersGroup
    v-else
    :session-id="props.sessionId"
    :title="props.title"
    :subject="props.subject"
    :provider="props.provider"
    :speakers="speakers"
    :timezone="props.timezone"
    :session-label="props.sessionLabel"
    @changed="changed"
  />
</template>
