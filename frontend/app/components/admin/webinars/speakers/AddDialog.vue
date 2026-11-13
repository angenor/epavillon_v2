<script setup lang="ts">
import type { AddWebinarSpeakerPayload, WebinarProvider, WebinarSpeakerCandidate } from '~/types/admin-webinars'
import type { AttachedImage } from '~/types/media'
import type { I18nText, TimeZoneName } from '~/types/shared'

/**
 * Ajouter un panéliste à une séance. Une personne déjà invitée (dans ce
 * webinaire ou un autre) passe d'abord : sa fiche, sa photo et sa biographie
 * sont reprises, rien n'est ressaisi.
 */
interface Props {
  sessionId: string
  provider: WebinarProvider
  sessionLabel: string
  timezone: TimeZoneName
}

const props = defineProps<Props>()
const open = defineModel<boolean>('open', { required: true })
const emit = defineEmits<{ added: [] }>()

const { t } = useI18n()
const { tr } = useI18nText()
const { intlLocale } = useDateTime()
const api = useApi()
const toast = useToast()
const k = (key: string, params: Record<string, unknown> = {}): string => t(`admin.webinars.edit.add.${key}`, params)

type Mode = 'existing' | 'new'
const mode = ref<Mode>('existing')
const query = ref('')
const candidates = ref<WebinarSpeakerCandidate[]>([])
const searching = ref(false)
const searchError = ref<string | null>(null)
const picked = ref<string | null>(null)
const role = ref<'moderator' | 'speaker'>('speaker')
const sendLink = ref(true)
const person = reactive({
  firstName: '',
  lastName: '',
  position: null as I18nText | null,
  organization: '',
  country: null as string | null,
  biography: null as I18nText | null,
  photo: null as AttachedImage | null,
})
const saving = ref(false)
const error = ref<string | null>(null)

let request = 0
async function search(q: string): Promise<void> {
  const current = ++request
  searching.value = true
  try {
    const found = await api.adminWebinars.speakerCandidates(q)
    if (current !== request) return
    candidates.value = found
    searchError.value = null
  } catch (caught) {
    if (current === request) searchError.value = apiErrorMessage(caught, t)
  } finally {
    if (current === request) searching.value = false
  }
}

watch(open, (isOpen) => {
  if (!isOpen) return
  Object.assign(person, { firstName: '', lastName: '', position: null, organization: '', country: null, biography: null, photo: null })
  mode.value = 'existing'
  query.value = ''
  picked.value = null
  role.value = 'speaker'
  sendLink.value = true
  error.value = null
  search('')
}, { immediate: true })

const modeOptions = computed(() => (['existing', 'new'] as const).map((value) => ({ value, label: k(`${value}`), description: k(`${value}Hint`) })))
const roleOptions = computed(() => (['moderator', 'speaker'] as const).map((value) => ({ value, label: t(`admin.webinars.edit.speakers.roles.${value}`) })))

const day = computed(() => new Intl.DateTimeFormat(intlLocale.value, { day: 'numeric', month: 'short', timeZone: props.timezone }))
function describe(c: WebinarSpeakerCandidate): string {
  const where = [c.organization_name, tr(c.country_name)].filter(Boolean).join(', ')
  const seen = c.last_seen ? `${tr(c.last_seen.webinar_title)}, ${day.value.format(new Date(c.last_seen.starts_at))}` : ''
  return [where, seen].filter(Boolean).join('. ')
}

const name = computed(() =>
  mode.value === 'existing'
    ? (candidates.value.find((c) => c.candidate_id === picked.value)?.display_name ?? '')
    : `${person.firstName.trim()} ${person.lastName.trim()}`.trim(),
)
const ready = computed(() => (mode.value === 'existing' ? Boolean(picked.value) : Boolean(person.firstName.trim() && person.lastName.trim())))

async function submit(): Promise<void> {
  if (!ready.value || saving.value) return
  const common = { role: role.value, send_link: props.provider === 'zoom' && sendLink.value }
  const payload: AddWebinarSpeakerPayload = mode.value === 'existing' && picked.value
    ? { source: 'existing', candidate_id: picked.value, ...common }
    : {
        source: 'new',
        first_name: person.firstName.trim(),
        last_name: person.lastName.trim(),
        position: person.position,
        organization_name: person.organization.trim() || null,
        country_code: person.country,
        biography: person.biography,
        photo_asset_id: person.photo?.asset_id ?? null,
        ...common,
      }
  saving.value = true
  error.value = null
  try {
    await api.adminWebinars.addSpeaker(props.sessionId, payload)
    toast.success(k('added', { name: name.value }))
    open.value = false
    emit('added')
  } catch (caught) {
    error.value = apiErrorMessage(caught, t)
  } finally {
    saving.value = false
  }
}
</script>

<template>
  <UiModal v-model:open="open" :title="k('title')" :description="props.sessionLabel" size="lg" fullscreen-mobile>
    <div class="grid gap-5">
      <AdminWebinarsCreateChoices v-model="mode" :options="modeOptions" :label="k('who')" hide-label />

      <div v-if="mode === 'existing'" class="grid gap-2">
        <UiSearchInput v-model="query" :label="k('search')" :placeholder="k('searchPlaceholder')" :min-length="1" :loading="searching" :result-count="candidates.length" block @search="search" />
        <UiAlert v-if="searchError" intent="danger" compact :message="searchError" />
        <ul v-else-if="candidates.length" role="listbox" :aria-label="k('search')" class="max-h-72 overflow-y-auto rounded-md border border-border-subtle">
          <li
            v-for="c in candidates"
            :key="c.candidate_id"
            role="option"
            tabindex="0"
            :aria-selected="picked === c.candidate_id"
            class="grid min-h-14 cursor-pointer grid-cols-[2.5rem_minmax(0,1fr)_auto] items-center gap-3 border-b border-border-subtle px-3 py-1.5 text-sm last:border-b-0 hover:bg-surface-sunken focus-visible:outline-2 focus-visible:outline-focus"
            :class="picked === c.candidate_id && 'bg-accent-surface hover:bg-accent-surface'"
            @click="picked = c.candidate_id"
            @keydown.enter.prevent="picked = c.candidate_id"
            @keydown.space.prevent="picked = c.candidate_id"
          >
            <AdminWebinarsSpeakersAvatar :name="c.display_name" :photo="c.photo" :size="2.5" />
            <span class="min-w-0">
              <b class="block">{{ c.display_name }}</b>
              <small class="block text-text-muted">{{ describe(c) }}</small>
            </span>
            <UiIcon v-if="picked === c.candidate_id" name="check" class="text-accent" />
          </li>
        </ul>
        <p v-else-if="!searching" class="text-sm text-text-muted">{{ k('noCandidate') }}</p>
      </div>

      <AdminWebinarsSpeakersNewPerson
        v-else
        v-model:first-name="person.firstName"
        v-model:last-name="person.lastName"
        v-model:position="person.position"
        v-model:organization="person.organization"
        v-model:country="person.country"
        v-model:biography="person.biography"
        v-model:photo="person.photo"
      />

      <div class="grid gap-1.5">
        <span class="text-sm font-semibold">{{ k('role') }}</span>
        <AdminWebinarsCreateSegmented v-model="role" :options="roleOptions" :label="k('role')" />
      </div>
      <UiCheckbox v-if="props.provider === 'zoom'" v-model="sendLink" :label="k('sendLink')" />
      <UiAlert v-if="error" intent="danger" live compact :title="k('failed')" :message="error" />
    </div>
    <template #footer>
      <div class="flex flex-wrap justify-end gap-2">
        <UiButton variant="ghost" :disabled="saving" @click="open = false">{{ t('admin.webinars.edit.bar.cancel') }}</UiButton>
        <UiButton :disabled="!ready" :loading="saving" @click="submit">{{ name ? k('submitNamed', { name }) : k('submit') }}</UiButton>
      </div>
    </template>
  </UiModal>
</template>
