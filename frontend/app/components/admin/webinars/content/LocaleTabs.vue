<script lang="ts">
import type { I18nText } from '~/types/shared'

export type EditLocale = 'fr' | 'en'

/** Une langue d'un `I18nText` remplacée ; l'anglais vide est retiré, pas laissé à « ». */
export function withLocale(text: I18nText, locale: EditLocale, value: string): I18nText {
  if (locale === 'fr') return { ...text, fr: value }
  const next: I18nText = { ...text }
  if (value.trim()) next.en = value
  else delete next.en
  return next
}

export const lacksEnglish = (text: I18nText | null | undefined): boolean => Boolean(text?.fr.trim()) && !text?.en?.trim()
</script>

<script setup lang="ts">
/**
 * Langue de saisie d'une liste (objectifs, thèmes, étiquettes) : le même
 * sélecteur que `AdminEventsI18nField`, une fois pour toute la liste, puisque
 * chaque entrée y est un `I18nText`.
 */
interface Props {
  label: string
  /** Entrées sans anglais : signalées, jamais bloquantes (repli sur le français). */
  missing?: number
}

const props = withDefaults(defineProps<Props>(), { missing: 0 })
const locale = defineModel<EditLocale>({ required: true })

const { t } = useI18n()
const tabs = computed(() => (['fr', 'en'] as const).map((value) => ({ value, label: t(`admin.event.form.localeTab.${value}`) })))
</script>

<template>
  <div class="flex flex-wrap items-center justify-between gap-2">
    <div class="inline-flex rounded-md border border-border bg-surface-sunken p-0.5" role="tablist" :aria-label="props.label">
      <button
        v-for="tab in tabs"
        :key="tab.value"
        type="button"
        role="tab"
        :aria-selected="locale === tab.value"
        class="min-h-(--target-compact) cursor-pointer rounded px-3 text-sm transition-colors"
        :class="locale === tab.value ? 'bg-surface-raised font-semibold text-text shadow-xs' : 'text-text-muted hover:text-text'"
        @click="locale = tab.value"
      >
        {{ tab.label }}
      </button>
    </div>
    <p v-if="props.missing > 0" class="text-xs text-text-subtle">
      {{ t('admin.webinars.edit.toTranslate', { n: props.missing }, props.missing) }}
    </p>
  </div>
</template>
