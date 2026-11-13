<script setup lang="ts">
import type { WebinarCycleStats, WebinarDetail } from '~/types/admin-webinars'

/** L'onglet Statistiques d'un cycle ; chaque séance renvoie à ses propres chiffres. */
interface Props {
  detail: WebinarDetail
}

const props = defineProps<Props>()
const { t } = useI18n()
const api = useApi()
const localePath = useLocalePath()

const { data: stats, status, error, refresh } = useAsyncData<WebinarCycleStats>(
  `admin-webinar-cycle-stats-${props.detail.event_id}`,
  () => api.adminWebinars.stats(props.detail.event_id),
  { lazy: true },
)
const sessionLink = (sessionId: string): string => localePath(`/admin/webinaires/${props.detail.event_id}/seances/${sessionId}?onglet=stats`)
</script>

<template>
  <div v-if="status === 'pending' && !stats" class="grid gap-6" aria-busy="true" :aria-label="t('common.a11y.loading')">
    <UiSkeletonLoader height="8rem" />
    <UiSkeletonLoader height="18rem" />
  </div>
  <UiForbiddenState v-else-if="isForbiddenError(error)" compact />
  <UiErrorState v-else-if="error || !stats" compact :description="error ? apiErrorMessage(error, t) : undefined" :on-retry="() => refresh()" />
  <AdminWebinarsStatsCycleStats v-else :stats="stats" :timezone="props.detail.timezone" :session-link="sessionLink" />
</template>
