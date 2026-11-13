<script setup lang="ts">
import type { WebinarDetail, WebinarSpeakerGroup } from '~/types/admin-webinars'

/** L'onglet Panélistes d'un cycle : un groupe par séance, dans l'ordre. */
interface Props {
  detail: WebinarDetail
}

const props = defineProps<Props>()
const emit = defineEmits<{ changed: [] }>()
const { t } = useI18n()
const { tr } = useI18nText()
const dt = useDateTime()
const api = useApi()
const k = (key: string, params: Record<string, unknown> = {}): string => t(`admin.webinars.space.speakers.${key}`, params)

const { data: groups, status, error, refresh } = useAsyncData<WebinarSpeakerGroup[]>(
  `admin-webinar-speakers-${props.detail.event_id}`,
  () => api.adminWebinars.speakerGroups(props.detail.event_id),
  { lazy: true },
)

const day = (iso: string): string => journalShortDay(iso, props.detail.timezone, dt.intlLocale.value)
const title = (group: WebinarSpeakerGroup): string => k('groupTitle', { date: day(group.starts_at) })
const subject = (group: WebinarSpeakerGroup): string => (group.title ? tr(group.title) : t('admin.webinars.space.slot.untitled'))

async function changed(): Promise<void> {
  await refresh()
  emit('changed')
}
</script>

<template>
  <div class="grid gap-6">
    <p class="max-w-[70ch] text-[0.95rem] text-text-secondary">{{ k('intro') }}</p>
    <div v-if="status === 'pending' && !groups" class="grid gap-6" aria-busy="true" :aria-label="t('common.a11y.loading')">
      <UiSkeletonLoader v-for="n in 3" :key="n" height="9rem" />
    </div>
    <UiForbiddenState v-else-if="isForbiddenError(error)" compact />
    <UiErrorState v-else-if="error || !groups" compact :description="error ? apiErrorMessage(error, t) : undefined" :on-retry="() => refresh()" />
    <UiEmptyState v-else-if="!groups.length" compact icon="users" :title="k('empty')" />
    <template v-else>
      <AdminWebinarsSpeakersGroup
        v-for="group in groups"
        :key="group.session_id"
        :session-id="group.session_id"
        :title="title(group)"
        :subject="subject(group)"
        :provider="group.provider"
        :speakers="group.speakers"
        :timezone="props.detail.timezone"
        :session-label="k('sessionLabel', { date: day(group.starts_at), title: subject(group) })"
        @changed="changed"
      />
    </template>
  </div>
</template>
