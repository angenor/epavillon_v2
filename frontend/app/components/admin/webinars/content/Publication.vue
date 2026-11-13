<script setup lang="ts">
import type { EventStatus } from '~/types/event/edition'
import type { WebinarShareLink } from '~/types/admin-webinars'

/** Visibilité, adresse publique, publication et liens de partage suivis. */
interface Props {
  /** L'adresse enregistrée : les liens de partage ne valent que pour elle. */
  savedSlug: string
  /** Statut enregistré : seuls brouillon et annoncé se choisissent ici. */
  savedStatus: EventStatus
  shareLinks: WebinarShareLink[]
  slugError: string | null
}

const props = defineProps<Props>()
const isListed = defineModel<boolean>('isListed', { required: true })
const slug = defineModel<string>('slug', { required: true })
const status = defineModel<EventStatus>('status', { required: true })

const { t } = useI18n()
const { tr } = useI18nText()
const k = (key: string, params: Record<string, unknown> = {}): string => t(`admin.webinars.edit.publication.${key}`, params)
const origin = useRequestURL().origin
const slugId = useId()

type Visibility = 'listed' | 'unlisted'
const visibility = computed<Visibility>({
  get: () => (isListed.value ? 'listed' : 'unlisted'),
  set: (value) => (isListed.value = value === 'listed'),
})
const visibilityOptions = computed(() =>
  (['listed', 'unlisted'] as const).map((value) => ({ value, label: k(value), description: k(`${value}Hint`) })),
)

const choosable = computed(() => props.savedStatus === 'draft' || props.savedStatus === 'announced')
type Publishing = 'announced' | 'draft'
const publishing = computed<Publishing>({
  get: () => (status.value === 'announced' ? 'announced' : 'draft'),
  set: (value) => (status.value = value),
})
const publishingOptions = computed(() =>
  (['announced', 'draft'] as const).map((value) => ({ value, label: k(`status.${value}`), description: k(`status.${value}Hint`) })),
)

const shareUrl = (code: string): string => `${origin}/webinaires/${props.savedSlug}?via=${encodeURIComponent(code)}`
</script>

<template>
  <AdminWebinarsPanel :title="k('title')">
    <div class="grid gap-5">
      <AdminWebinarsCreateChoices v-if="choosable" v-model="publishing" :options="publishingOptions" :label="k('status.label')" />
      <p v-else class="text-sm text-text-secondary">{{ k('status.current', { status: k(`status.${props.savedStatus}`) }) }}</p>

      <AdminWebinarsCreateChoices v-model="visibility" :options="visibilityOptions" :label="k('visibility')" />

      <div class="grid gap-1.5">
        <label :for="slugId" class="text-sm font-semibold">{{ k('slug') }}</label>
        <div class="flex min-w-0 items-center gap-2">
          <span class="shrink-0 font-mono text-sm text-text-muted" aria-hidden="true">…/webinaires/</span>
          <UiInput
            :id="slugId"
            v-model="slug"
            class="min-w-0 flex-1"
            :label="k('slug')"
            :error="props.slugError ?? undefined"
            autocomplete="off"
            hide-label
            hide-optional
            block
          />
        </div>
        <p class="text-sm text-text-muted">{{ k('slugHint') }}</p>
      </div>

      <div class="grid gap-1.5">
        <p class="text-sm font-semibold">{{ k('links') }}</p>
        <p class="text-sm text-text-muted">{{ k('linksHint') }}</p>
        <ul class="mt-1 grid">
          <li
            v-for="link in props.shareLinks"
            :key="link.code"
            class="grid grid-cols-[minmax(0,1fr)_auto] items-center gap-x-3 border-b border-border-subtle py-1.5 last:border-b-0 sm:grid-cols-[minmax(8rem,12rem)_minmax(0,1fr)_auto]"
          >
            <b class="text-sm">{{ tr(link.label) }}</b>
            <code class="hidden truncate font-mono text-xs text-text-secondary sm:block">?via={{ link.code }}</code>
            <UiCopyButton :text="shareUrl(link.code)" :label="k('copy')" variant="ghost" />
          </li>
        </ul>
      </div>
    </div>
  </AdminWebinarsPanel>
</template>
