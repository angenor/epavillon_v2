<script setup lang="ts">
import type { UpdateWebinarPayload, WebinarDetail, WebinarPartner } from '~/types/admin-webinars'
import type { EventStatus, ParticipationMode } from '~/types/event/edition'
import type { AttachedImage } from '~/types/media'
import type { I18nText } from '~/types/shared'
import type { SelectOption } from '~/types/ui'

/**
 * Le contenu porté par le webinaire lui-même : en-tête, repères, public cible,
 * partenaires, puis les réglages. Un cycle monte tout ; un ponctuel ne monte que
 * partenaires et réglages, sous le contenu de sa séance unique.
 */
type Part = 'header' | 'audience' | 'partners' | 'settings'

interface Props {
  detail: WebinarDetail
  parts: Part[]
}

const props = defineProps<Props>()
const emit = defineEmits<{ saved: [detail: WebinarDetail] }>()

const { t } = useI18n()
const { timeRange } = useDateTime()
const api = useApi()
const toast = useToast()
const route = useRoute()
const k = (key: string, params: Record<string, unknown> = {}, plural?: number): string =>
  plural === undefined ? t(`admin.webinars.edit.${key}`, params) : t(`admin.webinars.edit.${key}`, params, plural)

interface Draft {
  title: I18nText | null
  subtitle: I18nText | null
  banner: AttachedImage | null
  format: ParticipationMode
  target_audiences: I18nText[]
  partners: WebinarPartner[]
  capacity: number | null
  waitlist_enabled: boolean
  registration_closes_before_minutes: number | null
  asks_profile: boolean
  auto_publish_replay: boolean
  is_listed: boolean
  slug: string
  status: EventStatus
}

const FIELDS: Record<Part, (keyof Draft)[]> = {
  header: ['title', 'subtitle', 'banner', 'format'],
  audience: ['target_audiences'],
  partners: ['partners'],
  settings: ['capacity', 'waitlist_enabled', 'registration_closes_before_minutes', 'asks_profile', 'auto_publish_replay', 'is_listed', 'slug', 'status'],
}

// Copie profonde : le brouillon ne doit jamais muter le détail reçu.
const clone = <T,>(value: T): T => JSON.parse(JSON.stringify(value)) as T
const fromDetail = (d: WebinarDetail): Draft => clone<Draft>({
  title: d.title, subtitle: d.subtitle, banner: d.banner, format: d.format, target_audiences: d.target_audiences,
  partners: d.partners, capacity: d.capacity, waitlist_enabled: d.waitlist_enabled,
  registration_closes_before_minutes: d.registration_closes_before_minutes, asks_profile: d.asks_profile,
  auto_publish_replay: d.auto_publish_replay, is_listed: d.is_listed, slug: d.slug, status: d.status,
})

const base = computed(() => fromDetail(props.detail))
const draft = ref<Draft>(fromDetail(props.detail))
// Rechargé parce qu'une AUTRE barre a enregistré (ponctuel : contenu de la séance) :
// un champ changé ici et pas encore enregistré garde sa valeur, les autres suivent.
watch(
  () => props.detail,
  (next, previous) => {
    const before = fromDetail(previous)
    const fresh = fromDetail(next)
    const kept = (Object.keys(fresh) as (keyof Draft)[]).filter((key) => JSON.stringify(draft.value[key]) !== JSON.stringify(before[key]))
    draft.value = { ...fresh, ...Object.fromEntries(kept.map((key) => [key, draft.value[key]])) }
  },
)

const has = (part: Part): boolean => props.parts.includes(part)
const changed = computed(() =>
  props.parts.flatMap((part) => FIELDS[part]).filter((key) => JSON.stringify(draft.value[key]) !== JSON.stringify(base.value[key])),
)

const slugError = computed(() => (/^[a-z0-9]+(?:-[a-z0-9]+)*$/.test(draft.value.slug.trim()) ? null : k('publication.slugInvalid')))
const blocked = computed(() => {
  if (has('header') && !draft.value.title?.fr.trim()) return k('header.titleMissing')
  if (has('settings') && slugError.value) return slugError.value
  return null
})

function payload(): UpdateWebinarPayload {
  const d = draft.value
  const out: UpdateWebinarPayload = {}
  for (const key of changed.value) {
    if (key === 'title' && d.title) out.title = d.title
    else if (key === 'subtitle') out.subtitle = d.subtitle
    else if (key === 'banner') out.banner_asset_id = d.banner?.asset_id ?? null
    else if (key === 'format') out.format = d.format
    else if (key === 'target_audiences') out.target_audiences = d.target_audiences.filter((a) => a.fr.trim())
    else if (key === 'partners') out.partners = d.partners.map((p) => ({ organization_id: p.organization_id, role_code: p.role_code }))
    else if (key === 'capacity') out.capacity = d.capacity
    else if (key === 'waitlist_enabled') out.waitlist_enabled = d.waitlist_enabled
    else if (key === 'registration_closes_before_minutes') out.registration_closes_before_minutes = d.registration_closes_before_minutes
    else if (key === 'asks_profile') out.asks_profile = d.asks_profile
    else if (key === 'auto_publish_replay') out.auto_publish_replay = d.auto_publish_replay
    else if (key === 'is_listed') out.is_listed = d.is_listed
    else if (key === 'slug') out.slug = d.slug.trim()
    else if (key === 'status') out.status = d.status
  }
  return out
}

const saving = ref(false)
const error = ref<string | null>(null)

async function save(): Promise<void> {
  if (blocked.value || saving.value) return
  saving.value = true
  error.value = null
  try {
    const next = await api.adminWebinars.update(props.detail.event_id, payload())
    draft.value = fromDetail(next)
    toast.success(k('bar.saved'))
    emit('saved', next)
  } catch (caught) {
    error.value = apiErrorMessage(caught, t)
  } finally {
    saving.value = false
  }
}

function cancel(): void {
  draft.value = fromDetail(props.detail)
  error.value = null
}

const formatOptions = computed<SelectOption[]>(() =>
  (['online', 'in_person', 'hybrid'] as const).map((value) => ({ value, label: k(`formats.${value}`) })),
)
const formatModel = computed({
  get: () => draft.value.format,
  set: (value: string) => (draft.value.format = value as ParticipationMode),
})

const previewMarks = computed(() => {
  const first = scheduleOccurrences(props.detail.schedule)[0]
  return [
    k('preview.sessions', { n: props.detail.counts.sessions }, props.detail.counts.sessions),
    first ? timeRange(first.starts_at, first.ends_at, props.detail.timezone) : '',
    k(`formats.${draft.value.format}`),
  ].filter(Boolean)
})
const connection = computed(() => props.detail.connection)
</script>

<template>
  <div class="grid items-start gap-5" :class="has('header') && 'min-[1280px]:grid-cols-[minmax(0,1fr)_20rem]'">
    <div class="grid min-w-0 gap-5">
      <i18n-t v-if="has('header')" keypath="admin.webinars.edit.intro.cycle" tag="p" scope="global" class="max-w-[70ch] text-[0.95rem] text-text-secondary">
        <template #link>
          <NuxtLink :to="{ query: { ...route.query, onglet: 'seances' } }" class="font-semibold text-accent underline-offset-2 hover:underline">{{ k('intro.cycleLink') }}</NuxtLink>
        </template>
      </i18n-t>

      <template v-if="has('header')">
        <AdminWebinarsPanel :title="k('header.title')">
          <div class="grid gap-5">
            <AdminEventsI18nField v-model="draft.title" :label="k('header.fieldTitle')" :maxlength="200" required />
            <AdminEventsI18nField v-model="draft.subtitle" :label="k('header.subtitle')" :maxlength="300" />
            <AdminWebinarsContentBanner
              :owner="{ schema: 'event', table: 'events', id: props.detail.event_id }"
              :image="draft.banner"
              :label="k('header.banner')"
              @update:image="(image: AttachedImage | null) => (draft.banner = image)"
            />
          </div>
        </AdminWebinarsPanel>
        <AdminWebinarsPanel :title="k('marks.title')" :count="k('marks.count')">
          <UiSelect v-model="formatModel" :options="formatOptions" :label="k('marks.format')" :hint="k('marks.formatHint')" hide-optional class="max-w-sm" block />
        </AdminWebinarsPanel>
      </template>

      <AdminWebinarsPanel v-if="has('audience')" :title="k('audiences.title')" :count="k('audiences.countCycle')">
        <AdminWebinarsContentAudiences v-model="draft.target_audiences" />
      </AdminWebinarsPanel>

      <AdminWebinarsPanel v-if="has('partners')" :title="k('partners.title')" :count="k('partners.count')">
        <AdminWebinarsContentPartners v-model="draft.partners" :roles="props.detail.partner_roles" />
      </AdminWebinarsPanel>

      <template v-if="has('settings')">
        <p class="mt-3 border-t-2 border-text pt-3.5 text-xs font-bold uppercase tracking-[0.06em] text-text">{{ k('settings.label') }}</p>
        <AdminWebinarsContentSettings
          v-model:capacity="draft.capacity"
          v-model:waitlist="draft.waitlist_enabled"
          v-model:closes-before="draft.registration_closes_before_minutes"
          v-model:asks-profile="draft.asks_profile"
          v-model:auto-replay="draft.auto_publish_replay"
          :kind="props.detail.kind"
          :provider="connection.provider"
          :external="connection.provider === 'teams' && connection.teams_mode === 'external'"
        />
        <AdminWebinarsContentPublication
          v-model:is-listed="draft.is_listed"
          v-model:slug="draft.slug"
          v-model:status="draft.status"
          :saved-slug="props.detail.slug"
          :saved-status="props.detail.status"
          :share-links="props.detail.share_links"
          :slug-error="slugError"
        />
      </template>
    </div>

    <AdminWebinarsContentPreview
      v-if="has('header')"
      :banner="draft.banner"
      :title="draft.title"
      :subtitle="draft.subtitle"
      :marks="previewMarks"
      :audiences="draft.target_audiences"
      :partners="draft.partners"
      cycle-note
    />

    <AdminWebinarsContentSaveBar
      v-if="changed.length || error"
      class="col-span-full"
      :count="changed.length"
      :saving="saving"
      :error="error"
      :blocked="blocked"
      @cancel="cancel"
      @save="save"
    />
  </div>
</template>
