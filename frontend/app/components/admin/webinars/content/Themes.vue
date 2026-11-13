<script setup lang="ts">
import type { WebinarTheme } from '~/types/admin-webinars'
import { lacksEnglish, withLocale, type EditLocale } from './LocaleTabs.vue'

/** Les axes thématiques d'une séance : un titre et une phrase chacun, dans l'ordre de la page. */
const themes = defineModel<WebinarTheme[]>({ required: true })

const { t } = useI18n()
const k = (key: string, params: Record<string, unknown> = {}): string => t(`admin.webinars.edit.themes.${key}`, params)
const locale = ref<EditLocale>('fr')
const missing = computed(() => themes.value.filter((theme) => lacksEnglish(theme.title) || lacksEnglish(theme.body)).length)

function patch(index: number, part: 'title' | 'body', value: string): void {
  themes.value = themes.value.map((theme, i) => {
    if (i !== index) return theme
    if (part === 'title') return { ...theme, title: withLocale(theme.title, locale.value, value) }
    const body = withLocale(theme.body ?? { fr: '' }, locale.value, value)
    return { ...theme, body: body.fr.trim() || body.en ? body : null }
  })
}

function move(index: number, by: -1 | 1): void {
  const next = [...themes.value]
  const [theme] = next.splice(index, 1)
  if (theme) next.splice(index + by, 0, theme)
  themes.value = next
}

function add(): void {
  locale.value = 'fr'
  themes.value = [...themes.value, { title: { fr: '' }, body: null }]
}
</script>

<template>
  <div class="grid gap-3">
    <AdminWebinarsContentLocaleTabs v-model="locale" :label="k('language')" :missing="missing" />
    <ol v-if="themes.length" class="grid">
      <li
        v-for="(theme, index) in themes"
        :key="index"
        class="grid grid-cols-[minmax(0,1fr)_auto] items-start gap-2 border-b border-border-subtle py-3 first:pt-0"
      >
        <div class="grid gap-2">
          <UiInput
            :model-value="theme.title[locale] ?? ''"
            :label="k('titleOf', { n: index + 1 })"
            :placeholder="locale === 'en' ? theme.title.fr : undefined"
            class="font-semibold"
            hide-label
            hide-optional
            block
            @update:model-value="(value: string) => patch(index, 'title', value)"
          />
          <UiTextarea
            :model-value="theme.body?.[locale] ?? ''"
            :label="k('bodyOf', { n: index + 1 })"
            :placeholder="locale === 'en' ? (theme.body?.fr ?? '') : k('bodyPlaceholder')"
            :rows="2"
            auto-grow
            hide-label
            hide-optional
            block
            @update:model-value="(value: string) => patch(index, 'body', value)"
          />
        </div>
        <div class="flex flex-col items-center gap-1 sm:flex-row">
          <UiMoveButtons
            :item="k('itemOf', { n: index + 1 })"
            :first="index === 0"
            :last="index === themes.length - 1"
            @up="move(index, -1)"
            @down="move(index, 1)"
          />
          <UiButton
            variant="ghost"
            icon="close"
            icon-only
            :label="t('admin.webinars.edit.removeItem', { item: k('itemOf', { n: index + 1 }) })"
            @click="themes = themes.filter((_, i) => i !== index)"
          />
        </div>
      </li>
    </ol>
    <UiButton variant="ghost" icon="plus" class="justify-self-start" @click="add">{{ k('add') }}</UiButton>
  </div>
</template>
