<script setup lang="ts">
import type { MailingListScreen, MailingSummary } from '~/types/admin-mailings'

/**
 * L'onglet Courriels d'un webinaire ou d'une séance : les envois de l'événement
 * du webinaire, du plus récent au plus ancien, et « Écrire aux inscrits ». La
 * garde réelle est côté API ; la portée locale évite seulement le refus anticipé.
 */
interface Props {
  eventId: string
  sessionId?: string | null
  title: string
  /** Une ligne discrète sous l'en-tête (la liste couvre tout le webinaire). */
  note?: string | null
}

const props = withDefaults(defineProps<Props>(), { sessionId: null, note: null })
const { t } = useI18n()
const api = useApi()
const dt = useDateTime()
const localePath = useLocalePath()
const composer = useMailComposerStore()
const k = (key: string, params: Record<string, unknown> = {}, plural?: number): string =>
  plural === undefined ? t(`admin.webinars.space.mailings.${key}`, params) : t(`admin.webinars.space.mailings.${key}`, params, plural)

const { data: screen, status, error, refresh } = useAsyncData<MailingListScreen>(
  `admin-webinar-mailings-${props.eventId}`,
  () => api.adminMailings.list(props.eventId, { is_global: false, event_ids: [props.eventId] }),
  { lazy: true, watch: [() => props.eventId] },
)
watch(() => composer.version, () => void refresh())

const rows = computed<MailingSummary[]>(() =>
  [...(screen.value?.rows ?? [])].sort((a, b) => (b.queued_at ?? b.updated_at).localeCompare(a.queued_at ?? a.updated_at)),
)
const forbidden = computed(() => isForbiddenError(error.value))
const zone = computed(() => screen.value?.timezone ?? 'Europe/Paris')

function day(row: MailingSummary): string {
  return journalShortDay(row.queued_at ?? row.updated_at, zone.value, dt.intlLocale.value)
}

function detail(row: MailingSummary): string {
  const parts: string[] = []
  if (row.counts.total) parts.push(k('recipients', { count: row.counts.total }, row.counts.total))
  if (row.status !== 'draft' && row.queued_at) parts.push(dt.timeWithZone(row.queued_at, zone.value))
  return parts.join(k('separator'))
}

function open(row: MailingSummary): void {
  if (row.status === 'draft') composer.open(row.id)
  else navigateTo(localePath(`/admin/courriels/${row.id}`))
}
</script>

<template>
  <AdminWebinarsPanel :title="props.title" flush>
    <template #actions>
      <AdminWebinarsMailingsWriteButton :event-id="props.eventId" :session-id="props.sessionId" size="sm" class="max-lg:min-h-(--target-min)" />
    </template>
    <p v-if="props.note" class="border-b border-border-subtle px-4 py-2.5 text-xs text-text-muted sm:px-5">{{ props.note }}</p>

    <div v-if="status === 'pending' && !screen" class="grid gap-3 p-4 sm:p-5" aria-busy="true" :aria-label="t('common.a11y.loading')">
      <UiSkeletonLoader v-for="n in 3" :key="n" height="2.75rem" />
    </div>
    <UiForbiddenState v-else-if="forbidden" compact class="m-4 sm:m-5" :description="k('forbidden')" />
    <UiErrorState v-else-if="error" compact class="m-4 sm:m-5" :description="apiErrorMessage(error, t)" :on-retry="() => refresh()" />
    <UiEmptyState v-else-if="!rows.length" compact class="m-4 sm:m-5" icon="mail" :title="k('empty.title')" :description="k('empty.description')" />
    <ul v-else class="m-0 list-none p-0">
      <li v-for="row in rows" :key="row.id" class="border-b border-border-subtle last:border-b-0">
        <button
          type="button"
          class="grid min-h-(--target-min) w-full cursor-pointer grid-cols-[3.75rem_minmax(0,1fr)] items-center gap-x-2.5 gap-y-1.5 px-4 py-2.5 text-left text-sm hover:bg-surface sm:grid-cols-[3.75rem_minmax(0,1fr)_auto] sm:px-5"
          @click="open(row)"
        >
          <time :datetime="row.queued_at ?? row.updated_at" class="font-condensed text-[1.05rem] font-bold tabular-nums">{{ day(row) }}</time>
          <span class="min-w-0">
            <b class="block font-semibold wrap-break-word">{{ row.mail_text_name ?? (row.shown_subject || t('admin.mailing.common.noSubject')) }}</b>
            <small class="block text-xs text-text-muted">{{ detail(row) }}</small>
            <small v-if="row.counts.failed" class="block text-xs font-semibold text-danger">{{ k('failed', { count: row.counts.failed }, row.counts.failed) }}</small>
          </span>
          <span class="col-start-2 sm:col-start-3"><AdminMailingsStatusBadge of="mailing" :status="row.status" /></span>
        </button>
      </li>
    </ul>
  </AdminWebinarsPanel>
</template>
