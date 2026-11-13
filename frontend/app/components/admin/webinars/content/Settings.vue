<script setup lang="ts">
import type { WebinarKind, WebinarProvider } from '~/types/admin-webinars'
import type { SelectOption } from '~/types/ui'

/** Réglages du formulaire d'inscription et du replay, communs à toutes les séances d'un cycle. */
interface Props {
  kind: WebinarKind
  provider: WebinarProvider
  /** Teams à formulaire externe : les questions se posent dans Microsoft Forms. */
  external: boolean
}

const props = defineProps<Props>()
const capacity = defineModel<number | null>('capacity', { required: true })
const waitlist = defineModel<boolean>('waitlist', { required: true })
const closesBefore = defineModel<number | null>('closesBefore', { required: true })
const asksProfile = defineModel<boolean>('asksProfile', { required: true })
const autoReplay = defineModel<boolean>('autoReplay', { required: true })

const { t } = useI18n()
const k = (key: string, params: Record<string, unknown> = {}): string => t(`admin.webinars.edit.settings.${key}`, params)

const capacityText = ref('')
const capacityInvalid = ref(false)
// Annuler remet le modèle : le texte suit, sauf s'il dit déjà la même chose.
watch(capacity, (value) => {
  const typed = capacityText.value.trim() === '' ? null : Number(capacityText.value)
  if (typed === value) return
  capacityText.value = value === null ? '' : String(value)
  capacityInvalid.value = false
}, { immediate: true })

function setCapacity(text: string): void {
  capacityText.value = text
  const trimmed = text.trim()
  capacityInvalid.value = trimmed !== '' && !/^[1-9]\d*$/.test(trimmed)
  if (!capacityInvalid.value) capacity.value = trimmed === '' ? null : Number(trimmed)
}

const PRESETS = [null, 60, 1440] as const
const closeOptions = computed<SelectOption[]>(() => {
  const options: SelectOption[] = [
    { value: 'start', label: k('closeAtStart') },
    { value: '60', label: k('closeHourBefore') },
    { value: '1440', label: k('closeDayBefore') },
  ]
  const current = closesBefore.value
  if (!PRESETS.some((preset) => preset === current) && current !== null) {
    options.push({ value: String(current), label: k('closeMinutesBefore', { n: current }) })
  }
  return options
})
const closeValue = computed({
  get: () => (closesBefore.value === null ? 'start' : String(closesBefore.value)),
  set: (value: string) => (closesBefore.value = value === 'start' ? null : Number(value)),
})
</script>

<template>
  <AdminWebinarsPanel :title="k('formTitle')" :count="props.kind === 'cycle' ? k('formCount') : null">
    <div class="grid gap-4">
      <UiAlert v-if="props.external" intent="info" compact :message="k('external')" />
      <div class="grid gap-4 min-[560px]:grid-cols-2">
        <UiInput
          :model-value="capacityText"
          type="number"
          inputmode="numeric"
          :min="1"
          :label="k('capacity')"
          :hint="k('capacityHint')"
          :error="capacityInvalid ? k('capacityInvalid') : undefined"
          hide-optional
          block
          @update:model-value="setCapacity"
        />
        <UiSelect v-model="closeValue" :options="closeOptions" :label="k('closes')" hide-optional block />
      </div>
      <UiSwitch v-model="waitlist" :label="k('waitlist')" :hint="k('waitlistHint')" />
      <p class="text-sm text-text-muted">{{ k('always') }}</p>
      <UiSwitch v-model="asksProfile" :label="k('profile')" :hint="k('profileHint')" />
    </div>
  </AdminWebinarsPanel>

  <AdminWebinarsPanel :title="k('replayTitle')">
    <UiSwitch
      v-model="autoReplay"
      :label="props.kind === 'cycle' ? k('replayCycle') : k('replayStandalone')"
      :hint="props.provider === 'zoom' ? k('replayZoom') : k('replayTeams')"
    />
  </AdminWebinarsPanel>
</template>
