<script setup lang="ts">
import type { WebinarPartner, WebinarPartnerRole } from '~/types/admin-webinars'
import type { Organization } from '~/types/org'
import type { SelectOption } from '~/types/ui'

/**
 * Les partenaires (logos du pied de page) : des fiches de l'annuaire, jamais un
 * nom saisi, pour qu'« IFDD » et son nom long restent une seule organisation.
 */
interface Props {
  roles: WebinarPartnerRole[]
  readonly?: boolean
}

const props = withDefaults(defineProps<Props>(), { readonly: false })
const partners = defineModel<WebinarPartner[]>({ required: true })

const { t } = useI18n()
const { tr } = useI18nText()
const api = useApi()
const k = (key: string, params: Record<string, unknown> = {}): string => t(`admin.webinars.edit.partners.${key}`, params)

const directory = ref<Organization[]>([])
const directoryError = ref(false)
const picked = ref<string | null>(null)

onMounted(async () => {
  if (props.readonly) return
  try {
    directory.value = await api.organizations.list()
  } catch {
    directoryError.value = true
  }
})

const roleOptions = computed<SelectOption[]>(() => props.roles.map((role) => ({ value: role.code, label: tr(role.label) })))
const roleLabel = (code: string): string => roleOptions.value.find((option) => option.value === code)?.label ?? code

const organizationOptions = computed<SelectOption[]>(() =>
  directory.value
    .filter((org) => org.status !== 'merged' && !partners.value.some((p) => p.organization_id === org.id))
    .map((org) => ({ value: org.id, label: org.acronym ? `${org.acronym} (${org.legal_name})` : org.legal_name })),
)

function add(id: string): void {
  const org = directory.value.find((entry) => entry.id === id)
  if (!org) return
  const role = props.roles.find((entry) => entry.code === 'partner') ?? props.roles[0]
  partners.value = [
    ...partners.value,
    { organization_id: org.id, name: org.legal_name, acronym: org.acronym, logo: null, role_code: role?.code ?? 'partner', sort_order: partners.value.length },
  ]
  nextTick(() => (picked.value = null))
}

function move(index: number, by: -1 | 1): void {
  const next = [...partners.value]
  const [partner] = next.splice(index, 1)
  if (partner) next.splice(index + by, 0, partner)
  partners.value = next
}

const setRole = (index: number, code: string): void => {
  partners.value = partners.value.map((partner, i) => (i === index ? { ...partner, role_code: code } : partner))
}
</script>

<template>
  <div class="grid gap-3">
    <ul v-if="partners.length" class="grid gap-3 min-[560px]:grid-cols-2 min-[1500px]:grid-cols-3">
      <li v-for="(partner, index) in partners" :key="partner.organization_id" class="grid gap-2.5 rounded-md border border-border-subtle p-3">
        <div class="flex min-w-0 items-center gap-2.5">
          <OrganizationLogoMark :name="partner.name" :acronym="partner.acronym" :logo="partner.logo" />
          <span class="min-w-0 text-sm">
            <b class="block truncate">{{ partner.acronym ?? partner.name }}</b>
            <small v-if="partner.acronym" class="block truncate text-text-muted">{{ partner.name }}</small>
          </span>
        </div>
        <span v-if="props.readonly" class="text-sm text-text-secondary">{{ roleLabel(partner.role_code) }}</span>
        <template v-else>
          <div class="flex items-center gap-1">
            <UiSelect
              :model-value="partner.role_code"
              :options="roleOptions"
              :label="k('roleOf', { name: partner.acronym ?? partner.name })"
              class="min-w-0 flex-1"
              hide-label
              hide-optional
              block
              @update:model-value="(code: string) => setRole(index, code)"
            />
            <UiMoveButtons
              :item="partner.acronym ?? partner.name"
              :first="index === 0"
              :last="index === partners.length - 1"
              @up="move(index, -1)"
              @down="move(index, 1)"
            />
            <UiButton
              variant="ghost"
              icon="close"
              icon-only
              :label="t('admin.webinars.edit.removeItem', { item: partner.acronym ?? partner.name })"
              @click="partners = partners.filter((_, i) => i !== index)"
            />
          </div>
        </template>
      </li>
    </ul>
    <p v-else class="text-sm text-text-muted">{{ k('empty') }}</p>

    <template v-if="!props.readonly">
      <UiCombobox
        v-model="picked"
        :options="organizationOptions"
        :label="k('add')"
        :placeholder="k('addPlaceholder')"
        :hint="directoryError ? k('directoryFailed') : k('addHint')"
        hide-optional
        block
        @update:model-value="add"
      />
    </template>
  </div>
</template>
