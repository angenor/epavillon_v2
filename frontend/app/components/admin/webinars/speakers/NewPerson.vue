<script setup lang="ts">
import type { AttachableRoleRule, AttachedImage } from '~/types/media'
import type { Country } from '~/types/reference'
import type { I18nText } from '~/types/shared'
import type { SelectOption } from '~/types/ui'

/** Saisie d'un panéliste qui n'a encore été invité nulle part. */
const firstName = defineModel<string>('firstName', { required: true })
const lastName = defineModel<string>('lastName', { required: true })
const position = defineModel<I18nText | null>('position', { required: true })
const organization = defineModel<string>('organization', { required: true })
const country = defineModel<string | null>('country', { required: true })
const biography = defineModel<I18nText | null>('biography', { required: true })
const photo = defineModel<AttachedImage | null>('photo', { required: true })

const { t } = useI18n()
const { tr } = useI18nText()
const api = useApi()
const k = (key: string): string => t(`admin.webinars.edit.add.${key}`)

const countries = ref<Country[]>([])
const photoRule = ref<AttachableRoleRule | null>(null)
onMounted(async () => {
  const [list, rules] = await Promise.all([
    api.reference.countries().catch(() => [] as Country[]),
    api.media.roles('programme', 'session_speakers').catch(() => [] as AttachableRoleRule[]),
  ])
  countries.value = list
  photoRule.value = rules.find((rule) => rule.role === 'avatar') ?? null
})

const countryOptions = computed<SelectOption[]>(() =>
  countries.value.map((c) => ({ value: c.iso2, label: tr(c.name) })).sort((a, b) => a.label.localeCompare(b.label)),
)
</script>

<template>
  <div class="grid gap-4">
    <div class="grid gap-4 min-[520px]:grid-cols-2">
      <UiInput v-model="firstName" :label="k('firstName')" autocomplete="off" :maxlength="100" required block />
      <UiInput v-model="lastName" :label="k('lastName')" autocomplete="off" :maxlength="100" required block />
    </div>
    <AdminEventsI18nField v-model="position" :label="k('position')" :maxlength="200" />
    <div class="grid gap-4 min-[520px]:grid-cols-2">
      <UiInput v-model="organization" :label="k('organization')" :maxlength="200" block />
      <UiCombobox
        :model-value="country"
        :options="countryOptions"
        :label="k('country')"
        :placeholder="k('countryPlaceholder')"
        block
        @update:model-value="(code: string) => (country = code || null)"
      />
    </div>
    <AdminEventsI18nField v-model="biography" :label="k('biography')" multiline :rows="4" />
    <MediaImageField
      role="avatar"
      :label="k('photo')"
      shape-label="1:1"
      :rule="photoRule"
      :image="photo"
      :asset-id="photo?.asset_id ?? null"
      @update:image="(next: AttachedImage | null) => (photo = next)"
    />
  </div>
</template>
