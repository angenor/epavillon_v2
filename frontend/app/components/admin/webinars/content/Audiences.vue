<script setup lang="ts">
import type { I18nText } from '~/types/shared'
import { lacksEnglish, withLocale, type EditLocale } from './LocaleTabs.vue'

/**
 * Le public cible en étiquettes. En français on ajoute et on retire (Entrée ou
 * virgule) ; en anglais on traduit chaque étiquette, son français en regard.
 */
const tags = defineModel<I18nText[]>({ required: true })

const { t } = useI18n()
const k = (key: string, params: Record<string, unknown> = {}): string => t(`admin.webinars.edit.audiences.${key}`, params)
const locale = ref<EditLocale>('fr')
const draft = ref('')
const missing = computed(() => tags.value.filter(lacksEnglish).length)

function commit(): void {
  const added = draft.value
    .split(',')
    .map((part) => part.trim())
    .filter((part) => part && !tags.value.some((tag) => tag.fr.toLocaleLowerCase() === part.toLocaleLowerCase()))
  if (added.length) tags.value = [...tags.value, ...added.map((fr) => ({ fr }))]
  draft.value = ''
}

function onKey(event: KeyboardEvent): void {
  if (event.key === 'Enter' || event.key === ',') {
    event.preventDefault()
    commit()
  } else if (event.key === 'Backspace' && !draft.value && tags.value.length) {
    tags.value = tags.value.slice(0, -1)
  }
}

function translate(index: number, value: string): void {
  tags.value = tags.value.map((tag, i) => (i === index ? withLocale(tag, 'en', value) : tag))
}
</script>

<template>
  <div class="grid gap-3">
    <AdminWebinarsContentLocaleTabs v-model="locale" :label="k('language')" :missing="missing" />

    <template v-if="locale === 'fr'">
      <div class="flex min-h-13 flex-wrap items-center gap-1.5 rounded-md border border-border-strong bg-surface p-1.5 focus-within:border-focus">
        <span
          v-for="(tag, index) in tags"
          :key="`${index}-${tag.fr}`"
          class="inline-flex min-h-10 items-center gap-1 rounded-full border border-border-strong pl-3 text-sm"
        >
          {{ tag.fr }}
          <button
            type="button"
            class="relative grid size-8 cursor-pointer place-items-center rounded-full text-text-muted after:absolute after:-inset-1.5 hover:bg-surface-sunken hover:text-danger"
            :aria-label="k('remove', { tag: tag.fr })"
            @click="tags = tags.filter((_, i) => i !== index)"
          >
            <UiIcon name="close" size="0.9rem" />
          </button>
        </span>
        <input
          v-model="draft"
          class="min-h-10 min-w-40 flex-1 bg-transparent px-2 text-sm outline-none placeholder:text-text-subtle"
          :placeholder="k('add')"
          :aria-label="k('add')"
          @keydown="onKey"
          @blur="commit"
        >
      </div>
      <p class="text-sm text-text-muted">{{ k('hint') }}</p>
    </template>

    <ul v-else-if="tags.length" class="grid gap-2">
      <li v-for="(tag, index) in tags" :key="index" class="grid items-center gap-x-3 gap-y-1 sm:grid-cols-[12rem_minmax(0,1fr)]">
        <span class="text-sm text-text-secondary">{{ tag.fr }}</span>
        <UiInput
          :model-value="tag.en ?? ''"
          :label="k('translationOf', { tag: tag.fr })"
          :placeholder="tag.fr"
          hide-label
          hide-optional
          block
          @update:model-value="(value: string) => translate(index, value)"
        />
      </li>
    </ul>
    <p v-else class="text-sm text-text-muted">{{ k('emptyEn') }}</p>
  </div>
</template>
