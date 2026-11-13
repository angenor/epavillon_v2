<script setup lang="ts">
import type { TeamsRegistrationMode, WebinarKind, WebinarProvider, ZoomFormat } from '~/types/admin-webinars'

interface Props {
  kind: WebinarKind
  joinUrlInvalid: boolean
  registrationUrlInvalid: boolean
}

const props = defineProps<Props>()
const provider = defineModel<WebinarProvider>('provider', { required: true })
const zoomFormat = defineModel<ZoomFormat>('zoomFormat', { required: true })
const waitlist = defineModel<boolean>('waitlist', { required: true })
const recordsToCloud = defineModel<boolean>('recordsToCloud', { required: true })
const reminders = defineModel<boolean>('reminders', { required: true })
const teamsMode = defineModel<TeamsRegistrationMode>('teamsMode', { required: true })
const joinUrl = defineModel<string>('joinUrl', { required: true })
const registrationUrl = defineModel<string>('registrationUrl', { required: true })

const { t } = useI18n()
const k = (key: string): string => t(`admin.webinars.create.connection.${key}`)

const providerOptions = computed(() => (['zoom', 'teams'] as const).map((value) => ({ value, label: k(value) })))
const formatOptions = computed(() => (['meeting', 'webinar'] as const).map((value) => ({ value, label: k(value) })))
const modeOptions = computed(() =>
  (['gateway', 'external'] as const).map((value) => ({ value, label: k(value), description: k(`${value}Hint`) })),
)
</script>

<template>
  <AdminWebinarsPanel :title="k('title')">
    <div class="grid gap-4">
      <AdminWebinarsCreateSegmented v-model="provider" :options="providerOptions" :label="k('provider')" />

      <template v-if="provider === 'zoom'">
        <UiAlert intent="info" :title="k('zoomNoteTitle')" :message="props.kind === 'cycle' ? k('zoomNoteCycle') : k('zoomNote')" />
        <AdminWebinarsCreateSegmented v-model="zoomFormat" :options="formatOptions" :label="k('format')" />
        <div class="grid gap-1">
          <UiSwitch v-model="waitlist" :label="k('waitlist')" :hint="k('waitlistHint')" />
          <UiSwitch v-model="recordsToCloud" :label="k('cloud')" :hint="k('cloudHint')" />
          <UiSwitch v-model="reminders" :label="k('reminders')" :hint="k('remindersHint')" />
        </div>
      </template>

      <template v-else>
        <AdminWebinarsCreateChoices v-model="teamsMode" :options="modeOptions" :label="k('teamsMode')" />
        <UiInput
          v-model="joinUrl"
          type="url"
          inputmode="url"
          :label="k('joinUrl')"
          :required="teamsMode === 'gateway'"
          :hint="teamsMode === 'external' ? k('joinUrlOptional') : undefined"
          :error="props.joinUrlInvalid ? k('urlInvalid') : undefined"
          block
        />
        <UiInput
          v-if="teamsMode === 'external'"
          v-model="registrationUrl"
          type="url"
          inputmode="url"
          :label="k('registrationUrl')"
          :error="props.registrationUrlInvalid ? k('urlInvalid') : undefined"
          required
          block
        />
        <UiAlert intent="warning" :title="k('teamsNoteTitle')" :message="k('teamsNote')" />
      </template>
    </div>
  </AdminWebinarsPanel>
</template>
