<script setup lang="ts">
import type { WebinarProvider, WebinarSpeaker } from '~/types/admin-webinars'

/**
 * Les panélistes d'une séance : ordre de passage, rôle, ce qui manque encore
 * (photo, lien Zoom). Chaque écriture part tout de suite ; le parent relit.
 */
interface Props {
  sessionId: string
  title: string
  subject: string | null
  provider: WebinarProvider
  speakers: WebinarSpeaker[]
  timezone: string
  sessionLabel: string
}

const props = defineProps<Props>()
const emit = defineEmits<{ changed: [] }>()

const { t } = useI18n()
const api = useApi()
const toast = useToast()
const k = (key: string, params: Record<string, unknown> = {}): string => t(`admin.webinars.edit.speakers.${key}`, params)

const ordered = computed(() => [...props.speakers].sort((a, b) => a.sort_order - b.sort_order))
const busy = ref(false)
const error = ref<string | null>(null)
const adding = ref(false)
const editOpen = ref(false)
const editing = ref<WebinarSpeaker | null>(null)
const removing = ref<WebinarSpeaker | null>(null)
const removeOpen = computed({
  get: () => removing.value !== null,
  set: (value: boolean) => {
    if (!value) removing.value = null
  },
})

async function run(action: () => Promise<unknown>, success?: string): Promise<boolean> {
  busy.value = true
  error.value = null
  try {
    await action()
    if (success) toast.success(success)
    emit('changed')
    return true
  } catch (caught) {
    error.value = apiErrorMessage(caught, t)
    return false
  } finally {
    busy.value = false
  }
}

function move(index: number, by: -1 | 1): void {
  const ids = ordered.value.map((s) => s.speaker_id)
  const [id] = ids.splice(index, 1)
  if (!id) return
  ids.splice(index + by, 0, id)
  run(() => api.adminWebinars.reorderSpeakers(props.sessionId, ids))
}

function edit(speaker: WebinarSpeaker): void {
  editing.value = speaker
  editOpen.value = true
}

async function confirmRemove(): Promise<void> {
  const speaker = removing.value
  if (!speaker) return
  const done = await run(() => api.adminWebinars.removeSpeaker(props.sessionId, speaker.speaker_id), k('removed', { name: speaker.display_name }))
  if (done) removing.value = null
}
</script>

<template>
  <div>
    <AdminWebinarsPanel :title="props.title" :count="props.subject" flush>
      <template #actions>
        <UiButton variant="secondary" icon="plus" @click="adding = true">{{ k('add') }}</UiButton>
      </template>
      <UiAlert v-if="error" class="m-4 sm:mx-5" intent="danger" live compact :title="k('failed')" :message="error" />
      <ul v-if="ordered.length" :aria-busy="busy">
        <AdminWebinarsSpeakersRow
          v-for="(speaker, index) in ordered"
          :key="speaker.speaker_id"
          :speaker="speaker"
          :timezone="props.timezone"
          :first="index === 0"
          :last="index === ordered.length - 1"
          :busy="busy"
          @up="move(index, -1)"
          @down="move(index, 1)"
          @edit="edit(speaker)"
          @remove="removing = speaker"
        />
      </ul>
      <p v-else class="px-4 py-4 text-sm text-text-muted sm:px-5">{{ k('empty') }}</p>
    </AdminWebinarsPanel>

    <AdminWebinarsSpeakersAddDialog
      v-model:open="adding"
      :session-id="props.sessionId"
      :provider="props.provider"
      :session-label="props.sessionLabel"
      :timezone="props.timezone"
      @added="emit('changed')"
    />
    <AdminWebinarsSpeakersEditDrawer v-model:open="editOpen" :session-id="props.sessionId" :speaker="editing" @saved="emit('changed')" />
    <UiModal v-model:open="removeOpen" :title="k('removeTitle', { name: removing?.display_name ?? '' })" :description="k('removeBody')" size="sm">
      <template #footer>
        <div class="flex flex-wrap justify-end gap-2">
          <UiButton variant="ghost" :disabled="busy" @click="removing = null">{{ k('keep') }}</UiButton>
          <UiButton variant="danger" :loading="busy" @click="confirmRemove">{{ k('removeConfirm') }}</UiButton>
        </div>
      </template>
    </UiModal>
  </div>
</template>
