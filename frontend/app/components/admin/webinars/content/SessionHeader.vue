<script setup lang="ts">
import type { ParticipationMode } from '~/types/event/edition'
import type { AttachedImage } from '~/types/media'
import type { I18nText, IsoDateTime, TimeZoneName } from '~/types/shared'
import type { SelectOption } from '~/types/ui'

/** En-tête et repères d'une séance : les deux premiers blocs de sa page publique. */
interface Props {
  sessionId: string
  isCycle: boolean
  inheritedBanner: AttachedImage | null
  startsAt: IsoDateTime
  endsAt: IsoDateTime
  timezone: TimeZoneName
}

const props = defineProps<Props>()
const title = defineModel<I18nText | null>('title', { required: true })
const subtitle = defineModel<I18nText | null>('subtitle', { required: true })
const editionLabel = defineModel<I18nText | null>('editionLabel', { required: true })
const shortTitle = defineModel<I18nText | null>('shortTitle', { required: true })
const seriesNumber = defineModel<number | null>('seriesNumber', { required: true })
const banner = defineModel<AttachedImage | null>('banner', { required: true })
const format = defineModel<ParticipationMode>('format', { required: true })
const languages = defineModel<string[]>('languages', { required: true })

const { t } = useI18n()
const { date, timeRange } = useDateTime()
const k = (key: string): string => t(`admin.webinars.edit.${key}`)

const seriesText = computed({
  get: () => (seriesNumber.value === null ? '' : String(seriesNumber.value)),
  set: (value: string) => {
    const trimmed = value.trim()
    if (trimmed === '') seriesNumber.value = null
    else if (/^[1-9]\d*$/.test(trimmed)) seriesNumber.value = Number(trimmed)
  },
})

const formatOptions = computed<SelectOption[]>(() =>
  (['online', 'in_person', 'hybrid'] as const).map((value) => ({ value, label: k(`formats.${value}`) })),
)
const formatModel = computed({
  get: () => format.value,
  set: (value: string) => (format.value = value as ParticipationMode),
})

const LANGUAGE_SETS = ['fr', 'en', 'fr_en'] as const
const languageOptions = computed<SelectOption[]>(() => LANGUAGE_SETS.map((value) => ({ value, label: k(`marks.lang.${value}`) })))
const languageModel = computed({
  get: () => (languages.value.includes('fr') && languages.value.includes('en') ? 'fr_en' : (languages.value[0] ?? 'fr')),
  set: (value: string) => (languages.value = value === 'fr_en' ? ['fr', 'en'] : [value]),
})
</script>

<template>
  <AdminWebinarsPanel :title="k('header.title')">
    <div class="grid gap-5">
      <AdminEventsI18nField v-model="title" :label="k('header.fieldTitle')" :maxlength="200" />
      <AdminEventsI18nField v-model="subtitle" :label="k('header.subtitle')" :maxlength="300" />
      <div class="grid items-start gap-5 min-[720px]:grid-cols-2">
        <AdminEventsI18nField v-model="editionLabel" :label="k('header.edition')" :hint="k('header.editionHint')" :maxlength="80" />
        <UiInput
          v-if="props.isCycle"
          v-model="seriesText"
          type="number"
          inputmode="numeric"
          :min="1"
          :label="k('header.series')"
          :hint="k('header.seriesHint')"
          hide-optional
          block
        />
      </div>
      <AdminEventsI18nField v-if="props.isCycle" v-model="shortTitle" :label="k('header.shortTitle')" :hint="k('header.shortTitleHint')" :maxlength="60" />
      <AdminWebinarsContentBanner
        v-model:image="banner"
        :owner="{ schema: 'programme', table: 'sessions', id: props.sessionId }"
        :label="k('header.banner')"
        :inherited="props.inheritedBanner"
        :inherited-note="props.isCycle ? k('header.inheritedCycle') : k('header.inheritedWebinar')"
      />
    </div>
  </AdminWebinarsPanel>

  <AdminWebinarsPanel :title="k('marks.title')" :count="k('marks.count')">
    <div class="grid gap-4">
      <div class="flex flex-wrap items-center gap-x-3 gap-y-2">
        <span class="inline-flex min-h-9 items-center gap-2 rounded-full border border-border bg-surface px-3.5 text-sm font-semibold">
          <UiIcon name="calendar" class="text-accent" />{{ date(props.startsAt, props.timezone) }}
        </span>
        <span class="inline-flex min-h-9 items-center gap-2 rounded-full border border-border bg-surface px-3.5 text-sm font-semibold">
          <UiIcon name="clock" class="text-accent" />{{ timeRange(props.startsAt, props.endsAt, props.timezone) }}
        </span>
        <span class="text-sm text-text-muted">{{ k('marks.fromCalendar') }}</span>
      </div>
      <div class="grid gap-4 min-[560px]:grid-cols-2">
        <UiSelect v-model="formatModel" :options="formatOptions" :label="k('marks.format')" :hint="k('marks.formatHint')" hide-optional block />
        <UiSelect v-model="languageModel" :options="languageOptions" :label="k('marks.language')" hide-optional block />
      </div>
    </div>
  </AdminWebinarsPanel>
</template>
