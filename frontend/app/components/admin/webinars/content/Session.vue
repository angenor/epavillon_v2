<script setup lang="ts">
import type { WebinarDetail, WebinarSessionContent, WebinarSessionContentPayload, WebinarSpeaker } from '~/types/admin-webinars'
import type { AttachedImage } from '~/types/media'
import type { I18nText, IsoDateTime } from '~/types/shared'

/**
 * Le contenu de la page publique d'une séance, bloc par bloc dans l'ordre de la
 * page (v1 PACO). Une séance de cycle reprend public cible et partenaires du
 * webinaire ; un ponctuel n'a ni numéro de série, ni frise, ni rien de « repris ».
 */
interface Props {
  sessionId: string
  webinar: WebinarDetail
  startsAt: IsoDateTime
  endsAt: IsoDateTime
}

const props = defineProps<Props>()
const emit = defineEmits<{ saved: [] }>()

const { t } = useI18n()
const { tr } = useI18nText()
const { date, timeRange } = useDateTime()
const api = useApi()
const toast = useToast()
const k = (key: string, params: Record<string, unknown> = {}): string => t(`admin.webinars.edit.${key}`, params)

type Draft = Omit<WebinarSessionContentPayload, 'banner_asset_id'> & { banner: AttachedImage | null }
const clone = <T,>(value: T): T => JSON.parse(JSON.stringify(value)) as T
const toDraft = (c: WebinarSessionContent): Draft => clone<Draft>({
  title: c.title, subtitle: c.subtitle, short_title: c.short_title, edition_label: c.edition_label,
  series_number: c.series_number, banner: c.banner, format: c.format, language_codes: c.language_codes,
  context: c.context, general_objective: c.general_objective, specific_objectives: c.specific_objectives,
  themes: c.themes, target_audiences: c.target_audiences,
})

const content = ref<WebinarSessionContent | null>(null)
const draft = ref<Draft | null>(null)
const speakers = ref<WebinarSpeaker[]>([])
const status = ref<'loading' | 'ready' | 'error' | 'forbidden'>('loading')
const failure = ref<string | null>(null)

async function load(): Promise<void> {
  status.value = 'loading'
  try {
    const [loaded, people] = await Promise.all([
      api.adminWebinars.content(props.sessionId),
      api.adminWebinars.speakers(props.sessionId).catch(() => [] as WebinarSpeaker[]),
    ])
    content.value = loaded
    draft.value = toDraft(loaded)
    speakers.value = people
    status.value = 'ready'
  } catch (caught) {
    failure.value = apiErrorMessage(caught, t)
    status.value = isForbiddenError(caught) ? 'forbidden' : 'error'
  }
}
onMounted(load)
watch(() => props.sessionId, load)

const route = useRoute()
const router = useRouter()
const speakersTab = computed(() => router.resolve({ query: { ...route.query, onglet: 'panelistes' } }).fullPath)

const isCycle = computed(() => props.webinar.kind === 'cycle')
const base = computed(() => (content.value ? toDraft(content.value) : null))
const changed = computed(() => {
  const d = draft.value
  const b = base.value
  if (!d || !b) return 0
  return (Object.keys(d) as (keyof Draft)[]).filter((key) => JSON.stringify(d[key]) !== JSON.stringify(b[key])).length
})

const saving = ref(false)
const saveError = ref<string | null>(null)

function payload(d: Draft): WebinarSessionContentPayload {
  const { banner, ...rest } = d
  return {
    ...rest,
    banner_asset_id: banner?.asset_id ?? null,
    specific_objectives: d.specific_objectives.filter((o) => o.fr.trim()),
    themes: d.themes.filter((th) => th.title.fr.trim()).map((th) => ({ title: th.title, body: th.body?.fr.trim() ? th.body : null })),
    target_audiences: d.target_audiences?.filter((a) => a.fr.trim()) ?? null,
  }
}

async function save(): Promise<void> {
  if (!draft.value || saving.value) return
  saving.value = true
  saveError.value = null
  try {
    const saved = await api.adminWebinars.saveContent(props.sessionId, payload(draft.value))
    content.value = saved
    draft.value = toDraft(saved)
    toast.success(k('bar.saved'))
    emit('saved')
  } catch (caught) {
    saveError.value = apiErrorMessage(caught, t)
  } finally {
    saving.value = false
  }
}

function cancel(): void {
  if (content.value) draft.value = toDraft(content.value)
  saveError.value = null
}

const audiences = computed<I18nText[]>({
  get: () => draft.value?.target_audiences ?? content.value?.inherited_target_audiences ?? [],
  set: (value) => {
    if (draft.value) draft.value.target_audiences = value
  },
})
const inheritsAudiences = computed(() => isCycle.value && draft.value?.target_audiences === null)

const previewMarks = computed(() => {
  const d = draft.value
  if (!d) return []
  return [
    date(props.startsAt, props.webinar.timezone),
    timeRange(props.startsAt, props.endsAt, props.webinar.timezone),
    k(`formats.${d.format}`),
    k(`marks.lang.${d.language_codes.join('_') || 'fr'}`),
  ]
})
</script>

<template>
  <div v-if="status === 'loading'" class="grid gap-5" aria-busy="true">
    <UiSkeletonLoader v-for="n in 3" :key="n" height="11rem" rounded="var(--radius-lg)" />
  </div>
  <UiForbiddenState v-else-if="status === 'forbidden'" compact :description="failure ?? undefined" />
  <UiErrorState v-else-if="status === 'error' || !draft || !content" compact :description="failure ?? undefined" :on-retry="load" />

  <div v-else class="grid items-start gap-5 min-[1280px]:grid-cols-[minmax(0,1fr)_20rem]">
    <div class="grid min-w-0 gap-5">
      <p class="max-w-[70ch] text-[0.95rem] text-text-secondary">{{ isCycle ? k('intro.session') : k('intro.standalone') }}</p>

      <AdminWebinarsContentSessionHeader
        v-model:title="draft.title"
        v-model:subtitle="draft.subtitle"
        v-model:edition-label="draft.edition_label"
        v-model:short-title="draft.short_title"
        v-model:series-number="draft.series_number"
        v-model:banner="draft.banner"
        v-model:format="draft.format"
        v-model:languages="draft.language_codes"
        :session-id="props.sessionId"
        :is-cycle="isCycle"
        :inherited-banner="content.inherited_banner"
        :starts-at="props.startsAt"
        :ends-at="props.endsAt"
        :timezone="props.webinar.timezone"
      />

      <AdminWebinarsPanel :title="k('context.title')">
        <AdminEventsI18nField v-model="draft.context" :label="k('context.title')" multiline :rows="6" />
      </AdminWebinarsPanel>

      <AdminWebinarsPanel :title="k('objectives.title')">
        <div class="grid gap-5">
          <AdminEventsI18nField v-model="draft.general_objective" :label="k('objectives.general')" multiline :rows="3" />
          <AdminWebinarsContentTextList
            v-model="draft.specific_objectives"
            :label="k('objectives.specific')"
            :item-label="(n: number) => k('objectives.itemOf', { n })"
            :add-label="k('objectives.add')"
          />
        </div>
      </AdminWebinarsPanel>

      <AdminWebinarsPanel :title="k('themes.title')" :count="k('themes.count')">
        <AdminWebinarsContentThemes v-model="draft.themes" />
      </AdminWebinarsPanel>

      <AdminWebinarsPanel :title="k('audiences.title')" :count="isCycle ? (inheritsAudiences ? k('audiences.countInherited') : k('audiences.countOwn')) : null">
        <template v-if="isCycle && !inheritsAudiences" #actions>
          <UiButton variant="ghost" icon="refresh" @click="draft.target_audiences = null">{{ k('audiences.reset') }}</UiButton>
        </template>
        <AdminWebinarsContentAudiences v-model="audiences" />
      </AdminWebinarsPanel>

      <AdminWebinarsPanel :title="k('speakers.title')">
        <template #actions>
          <UiButton variant="ghost" :to="speakersTab">{{ k('speakers.manage') }}</UiButton>
        </template>
        <div class="grid gap-2">
          <AdminWebinarsSpeakersFaces :speakers="speakers" :max="6" />
          <p v-if="speakers.length" class="text-sm text-text-muted">{{ speakers.map((s) => s.display_name).join(', ') }}</p>
        </div>
      </AdminWebinarsPanel>

      <AdminWebinarsPanel v-if="isCycle" :title="k('partners.title')" :count="k('partners.countInherited')">
        <AdminWebinarsContentPartners :model-value="content.partners" :roles="props.webinar.partner_roles" readonly />
      </AdminWebinarsPanel>
    </div>

    <AdminWebinarsContentPreview
      :banner="draft.banner ?? content.inherited_banner"
      :title="draft.title"
      :subtitle="draft.subtitle"
      :marks="previewMarks"
      :audiences="audiences"
      :partners="content.partners"
      :series-number="isCycle ? draft.series_number : null"
      :edition-label="draft.edition_label"
      :context="draft.context"
      :general-objective="draft.general_objective"
      :objective-count="draft.specific_objectives.filter((o) => o.fr.trim()).length"
      :theme-titles="draft.themes.map((th) => tr(th.title)).filter(Boolean)"
      :speakers="speakers"
    />

    <AdminWebinarsContentSaveBar
      v-if="changed || saveError"
      class="col-span-full"
      :count="changed"
      :saving="saving"
      :error="saveError"
      @cancel="cancel"
      @save="save"
    />
  </div>
</template>
