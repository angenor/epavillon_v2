<script setup lang="ts">
import type { WebinarSessionStats } from '~/types/admin-webinars'

/** L'onglet Statistiques d'une séance ou d'un ponctuel. */
interface Props {
  sessionId: string
  cycleLink: string | null
  isStandalone: boolean
}

const props = defineProps<Props>()
const emit = defineEmits<{ 'import-report': [] }>()
const { t } = useI18n()
const api = useApi()

const { data: stats, status, error, refresh } = useAsyncData<WebinarSessionStats>(
  `admin-webinar-session-stats-${props.sessionId}`,
  () => api.adminWebinars.sessionStats(props.sessionId),
  { lazy: true, watch: [() => props.sessionId] },
)
</script>

<template>
  <div v-if="status === 'pending' && !stats" class="grid gap-6" aria-busy="true" :aria-label="t('common.a11y.loading')">
    <UiSkeletonLoader height="8rem" />
    <UiSkeletonLoader height="18rem" />
  </div>
  <UiForbiddenState v-else-if="isForbiddenError(error)" compact />
  <UiErrorState v-else-if="error || !stats" compact :description="error ? apiErrorMessage(error, t) : undefined" :on-retry="() => refresh()" />
  <AdminWebinarsStatsSessionStats v-else :stats="stats" :cycle-link="props.cycleLink" :is-standalone="props.isStandalone" @import-report="emit('import-report')" />
</template>
