<script setup lang="ts">
import type { TeamsAttendanceImport } from '~/types/admin-webinars'
import type { TimeZoneName } from '~/types/shared'
import { decodeReport, parseTeamsAttendance } from '~/utils/teams-attendance'

/**
 * Le dépôt du rapport de présence Teams : lu dans le navigateur, montré en
 * aperçu (lignes lues, dont l'animation), envoyé seulement après confirmation.
 */
interface Props {
  sessionId: string
  timezone: TimeZoneName
}

const props = defineProps<Props>()
const emit = defineEmits<{ imported: [] }>()
const { t } = useI18n()
const dt = useDateTime()
const api = useApi()
const toast = useToast()
const k = (key: string, params: Record<string, unknown> = {}, plural?: number): string =>
  plural === undefined ? t(`admin.webinars.space.report.${key}`, params) : t(`admin.webinars.space.report.${key}`, params, plural)

const input = ref<HTMLInputElement | null>(null)
const dragging = ref(false)
const reading = ref(false)
const sending = ref(false)
const failure = ref<string | null>(null)
const preview = ref<{ payload: TeamsAttendanceImport; skipped: number } | null>(null)

const hosts = computed(() => preview.value?.payload.rows.filter((row) => row.role === 'organizer' || row.role === 'presenter').length ?? 0)
const meeting = computed(() => {
  const p = preview.value?.payload
  return p?.meeting_started_at && p.meeting_ended_at ? dt.timeRange(p.meeting_started_at, p.meeting_ended_at, props.timezone) : null
})

async function read(file: File | undefined): Promise<void> {
  if (!file) return
  failure.value = null
  preview.value = null
  if (/\.xlsx?$/i.test(file.name)) {
    failure.value = k('errors.xlsx')
    return
  }
  reading.value = true
  try {
    const text = decodeReport(new Uint8Array(await file.arrayBuffer()))
    const parsed = parseTeamsAttendance(text, file.name, props.timezone)
    if (parsed.ok) preview.value = { payload: parsed.import, skipped: parsed.skipped }
    else failure.value = k(`errors.${parsed.reason}`)
  } catch {
    failure.value = k('errors.unreadable')
  } finally {
    reading.value = false
    if (input.value) input.value.value = ''
  }
}

function onDrop(event: DragEvent): void {
  dragging.value = false
  void read(event.dataTransfer?.files[0])
}

async function confirm(): Promise<void> {
  const p = preview.value
  if (!p) return
  sending.value = true
  try {
    const result = await api.adminWebinars.importAttendance(props.sessionId, p.payload)
    toast.success(k('done', { count: result.matched }, result.matched))
    preview.value = null
    emit('imported')
  } catch (caught) {
    failure.value = apiErrorMessage(caught, t)
  } finally {
    sending.value = false
  }
}
</script>

<template>
  <div class="grid gap-3">
    <div
      v-if="!preview"
      class="flex flex-wrap items-center justify-center gap-2.5 rounded-md border-2 border-dashed p-5 text-center text-sm text-text-muted transition-colors"
      :class="dragging ? 'border-accent bg-accent-surface' : 'border-border-strong bg-surface'"
      @dragover.prevent="dragging = true"
      @dragleave.prevent="dragging = false"
      @drop.prevent="onDrop"
    >
      <UiIcon name="upload" size="1.25rem" class="shrink-0" />
      <span>
        <b class="text-text">{{ k('drop') }}</b>
        {{ k('or') }}
        <button type="button" class="inline-flex min-h-(--target-min) cursor-pointer items-center font-semibold text-accent underline underline-offset-2" @click="input?.click()">
          {{ k('choose') }}
        </button>
        {{ k('formats') }}
      </span>
      <input ref="input" type="file" accept=".csv,text/csv" class="sr-only" :aria-label="k('choose')" @change="read(($event.target as HTMLInputElement).files?.[0])">
      <UiSpinner v-if="reading" size="1rem" />
    </div>

    <div v-else class="grid gap-3 rounded-md border border-accent-border bg-accent-surface p-4" aria-live="polite">
      <p class="text-sm">
        <b>{{ preview.payload.file_name }}</b> :
        {{ k('preview', { count: preview.payload.rows.length, hosts }, preview.payload.rows.length) }}
        <template v-if="preview.skipped">{{ k('skipped', { count: preview.skipped }, preview.skipped) }}</template>
      </p>
      <p v-if="meeting" class="text-sm text-text-secondary">{{ k('meeting', { range: meeting }) }}</p>
      <p class="text-xs text-text-muted">{{ k('matching') }}</p>
      <div class="flex flex-wrap gap-2">
        <UiButton icon="upload" :loading="sending" @click="confirm">{{ k('confirm') }}</UiButton>
        <UiButton variant="ghost" :disabled="sending" @click="preview = null">{{ k('other') }}</UiButton>
      </div>
    </div>

    <UiAlert v-if="failure" intent="danger" compact live :title="k('failed')" :message="failure" />
  </div>
</template>
