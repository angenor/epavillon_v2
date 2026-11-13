<script setup lang="ts">
import type { WebinarProvider, WebinarSessionRow } from '~/types/admin-webinars'
import type { IsoDate, TimeZoneName } from '~/types/shared'

/**
 * Déplacer une séance (`move`, avec « Prévenir les inscrits ») ou en ajouter une
 * hors règle (`add`). Date et début se lisent dans le fuseau du webinaire.
 */
interface Props {
  mode: 'move' | 'add'
  row?: WebinarSessionRow | null
  timezone: TimeZoneName
  provider: WebinarProvider
  /** Début proposé pour un ajout : celui de la règle. */
  defaultStart?: string
  submitting?: boolean
  error?: string | null
}

const props = withDefaults(defineProps<Props>(), { row: null, defaultStart: '10:00', submitting: false, error: null })
const open = defineModel<boolean>('open', { required: true })
const emit = defineEmits<{ submit: [payload: { local_date: IsoDate; local_start: string; notify_registrants: boolean }] }>()

const { t } = useI18n()
const { tr } = useI18nText()
const dt = useDateTime()
const k = (key: string, params: Record<string, unknown> = {}, plural?: number): string =>
  plural === undefined ? t(`admin.webinars.space.dialog.${key}`, params) : t(`admin.webinars.space.dialog.${key}`, params, plural)

const date = ref<IsoDate>('')
const start = ref('')
const notify = ref(true)
const today = computed(() => dayKeyInZone(Date.now(), props.timezone))

watch(open, (value) => {
  if (!value) return
  date.value = props.mode === 'move' && props.row ? props.row.local_date : ''
  start.value = props.mode === 'move' && props.row ? dt.time(props.row.starts_at, props.timezone) : props.defaultStart
  notify.value = (props.row?.registrations ?? 0) > 0
}, { immediate: true })

const startValid = computed(() => /^([01]?\d|2[0-3]):[0-5]\d$/.test(start.value.trim()))
const normalized = computed(() => start.value.trim().padStart(5, '0'))
const unchanged = computed(() => props.mode === 'move' && props.row !== null && date.value === props.row.local_date && normalized.value === dt.time(props.row.starts_at, props.timezone))
const canSubmit = computed(() => date.value !== '' && startValid.value && !unchanged.value)

const shortDay = (iso: string): string =>
  new Intl.DateTimeFormat(dt.intlLocale.value, { weekday: 'short', day: 'numeric', month: 'short', timeZone: props.timezone }).format(new Date(iso))

const title = computed(() => (props.mode === 'add' ? k('addTitle') : props.row?.rank ? k('moveTitle', { rank: props.row.rank }) : k('moveTitleBare')))
const description = computed(() => {
  if (props.mode === 'add' || !props.row) return k('addHint')
  const name = props.row.title ? tr(props.row.title) : t('admin.webinars.space.slot.untitled')
  return k('moveHint', { title: name, date: shortDay(props.row.starts_at) })
})
const registrants = computed(() => props.row?.registrations ?? 0)

function submit(): void {
  if (!canSubmit.value) return
  emit('submit', { local_date: date.value, local_start: normalized.value, notify_registrants: props.mode === 'move' && notify.value && registrants.value > 0 })
}
</script>

<template>
  <UiModal v-model:open="open" :title="title" :description="description" size="md">
    <form class="grid gap-4" @submit.prevent="submit">
      <div class="grid gap-4 min-[480px]:grid-cols-2">
        <UiDatePicker v-model="date" :label="k('date')" :min="today" required block />
        <UiInput
          v-model="start"
          :label="k('start')"
          :hint="dt.zoneLabel(props.timezone)"
          :error="start && !startValid ? k('startInvalid') : undefined"
          inputmode="numeric"
          placeholder="10:00"
          required
          block
        />
      </div>
      <UiCheckbox v-if="props.mode === 'move' && registrants > 0" v-model="notify" :label="k('notify', { count: registrants }, registrants)" :hint="props.provider === 'zoom' ? k('notifyZoom') : undefined" />
      <p class="text-sm text-text-secondary">{{ props.mode === 'move' ? k(props.provider === 'zoom' ? 'moveNoteZoom' : 'moveNote') : k(props.provider === 'zoom' ? 'addNoteZoom' : 'addNote') }}</p>
      <p v-if="unchanged" class="text-sm text-text-muted">{{ k('unchanged') }}</p>
      <UiAlert v-if="props.error" intent="danger" compact live :message="props.error" />
    </form>
    <template #footer>
      <div class="flex flex-wrap justify-end gap-2">
        <UiButton variant="ghost" :disabled="props.submitting" @click="open = false">
          {{ props.mode === 'move' && props.row ? k('keep', { date: shortDay(props.row.starts_at) }) : k('cancel') }}
        </UiButton>
        <UiButton :loading="props.submitting" :disabled="!canSubmit" @click="submit">{{ props.mode === 'move' ? k('move') : k('add') }}</UiButton>
      </div>
    </template>
  </UiModal>
</template>
