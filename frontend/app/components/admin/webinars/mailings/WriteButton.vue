<script setup lang="ts">
import type { ButtonVariant, Size } from '~/types/ui'

/**
 * « Écrire aux inscrits » : un brouillon adressé aux inscrits du webinaire (ou
 * d'une séance), ouvert aussitôt dans la fenêtre de rédaction du back-office.
 */
interface Props {
  eventId: string
  /** Nul : tous les inscrits du webinaire. */
  sessionId?: string | null
  variant?: ButtonVariant
  size?: Size
}

const props = withDefaults(defineProps<Props>(), { sessionId: null, variant: 'primary', size: 'md' })
const { t } = useI18n()
const api = useApi()
const toast = useToast()
const composer = useMailComposerStore()
const busy = ref(false)

async function write(): Promise<void> {
  if (busy.value) return
  busy.value = true
  try {
    const mailing = await api.adminMailings.create({
      event_id: props.eventId,
      audience: [{ kind: 'registrants', proposal_statuses: [], registration_statuses: [], role_codes: [], session_id: props.sessionId }],
    })
    composer.open(mailing.id)
  } catch (caught) {
    toast.error(apiErrorMessage(caught, t))
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <UiButton :variant="props.variant" :size="props.size" icon="mail" :loading="busy" @click="write">
    {{ t('admin.webinars.space.mailings.write') }}
  </UiButton>
</template>
