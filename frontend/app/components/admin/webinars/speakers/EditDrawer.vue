<script setup lang="ts">
import type { UpdateWebinarSpeakerPayload, WebinarSpeaker } from '~/types/admin-webinars'
import type { AttachableRoleRule, AttachedImage } from '~/types/media'
import type { SpeakerRole } from '~/types/programme/proposal'
import type { I18nText } from '~/types/shared'

/** Modifier un panéliste de la séance : rôle, fonction, organisation, biographie, photo. */
interface Props {
  sessionId: string
  speaker: WebinarSpeaker | null
}

const props = defineProps<Props>()
const open = defineModel<boolean>('open', { required: true })
const emit = defineEmits<{ saved: [] }>()

const { t } = useI18n()
const api = useApi()
const toast = useToast()
const k = (key: string, params: Record<string, unknown> = {}): string => t(`admin.webinars.edit.speakers.${key}`, params)

type EditRole = 'moderator' | 'speaker'
const role = ref<EditRole>('speaker')
const position = ref<I18nText | null>(null)
const organization = ref('')
const biography = ref<I18nText | null>(null)
const photo = ref<AttachedImage | null>(null)
const saving = ref(false)
const error = ref<string | null>(null)
const photoRule = ref<AttachableRoleRule | null>(null)

watch(() => [open.value, props.speaker] as const, ([isOpen, speaker]) => {
  if (!isOpen || !speaker) return
  role.value = speaker.role === 'moderator' ? 'moderator' : 'speaker'
  position.value = speaker.position
  organization.value = speaker.organization_name ?? ''
  biography.value = speaker.biography
  photo.value = speaker.photo
  error.value = null
}, { immediate: true })

onMounted(async () => {
  photoRule.value = (await api.media.roles('programme', 'session_speakers').catch(() => [])).find((r) => r.role === 'avatar') ?? null
})

const roleOptions = computed(() => (['moderator', 'speaker'] as const).map((value) => ({ value, label: k(`roles.${value}`) })))
const same = (a: unknown, b: unknown): boolean => JSON.stringify(a) === JSON.stringify(b)

async function save(): Promise<void> {
  const speaker = props.speaker
  if (!speaker || saving.value) return
  const payload: UpdateWebinarSpeakerPayload = {}
  const currentRole: SpeakerRole = speaker.role === 'moderator' ? 'moderator' : 'speaker'
  if (role.value !== currentRole) payload.role = role.value
  if (!same(position.value, speaker.position)) payload.position = position.value
  if (organization.value.trim() !== (speaker.organization_name ?? '')) payload.organization_name = organization.value.trim() || null
  if (!same(biography.value, speaker.biography)) payload.biography = biography.value
  if ((photo.value?.asset_id ?? null) !== (speaker.photo?.asset_id ?? null)) payload.photo_asset_id = photo.value?.asset_id ?? null
  if (!Object.keys(payload).length) {
    open.value = false
    return
  }
  saving.value = true
  error.value = null
  try {
    await api.adminWebinars.updateSpeaker(props.sessionId, speaker.speaker_id, payload)
    toast.success(k('updated', { name: speaker.display_name }))
    open.value = false
    emit('saved')
  } catch (caught) {
    error.value = apiErrorMessage(caught, t)
  } finally {
    saving.value = false
  }
}
</script>

<template>
  <UiDrawer v-model:open="open" :title="props.speaker ? k('editTitle', { name: props.speaker.display_name }) : k('edit')" width="32rem">
    <div v-if="props.speaker" class="grid gap-5">
      <div class="grid gap-1.5">
        <span class="text-sm font-semibold">{{ k('role') }}</span>
        <AdminWebinarsCreateSegmented v-model="role" :options="roleOptions" :label="k('role')" />
      </div>
      <MediaImageField
        role="avatar"
        :label="k('photo')"
        shape-label="1:1"
        :rule="photoRule"
        :image="photo"
        :asset-id="photo?.asset_id ?? null"
        :owner="{ schema: 'programme', table: 'session_speakers', id: props.speaker.speaker_id }"
        @update:image="(next: AttachedImage | null) => (photo = next)"
      />
      <AdminEventsI18nField v-model="position" :label="k('position')" :maxlength="200" />
      <UiInput v-model="organization" :label="k('organization')" :maxlength="200" block />
      <AdminEventsI18nField v-model="biography" :label="k('biography')" multiline :rows="5" />
      <UiAlert v-if="error" intent="danger" live compact :title="k('saveFailed')" :message="error" />
    </div>
    <template #footer>
      <div class="flex flex-wrap justify-end gap-2">
        <UiButton variant="ghost" :disabled="saving" @click="open = false">{{ t('admin.webinars.edit.bar.cancel') }}</UiButton>
        <UiButton :loading="saving" @click="save">{{ t('admin.webinars.edit.bar.save') }}</UiButton>
      </div>
    </template>
  </UiDrawer>
</template>
