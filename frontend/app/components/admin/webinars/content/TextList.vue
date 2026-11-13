<script setup lang="ts">
import type { I18nText } from '~/types/shared'
import { lacksEnglish, withLocale, type EditLocale } from './LocaleTabs.vue'

/** Une liste ordonnée de phrases multilingues : les objectifs spécifiques. */
interface Props {
  label: string
  /** « Objectif spécifique {n} », pour les lecteurs d'écran et les boutons. */
  itemLabel: (n: number) => string
  addLabel: string
}

const props = defineProps<Props>()
const items = defineModel<I18nText[]>({ required: true })

const { t } = useI18n()
const locale = ref<EditLocale>('fr')
const missing = computed(() => items.value.filter(lacksEnglish).length)

function set(index: number, value: string): void {
  items.value = items.value.map((item, i) => (i === index ? withLocale(item, locale.value, value) : item))
}

function move(index: number, by: -1 | 1): void {
  const next = [...items.value]
  const [item] = next.splice(index, 1)
  if (item) next.splice(index + by, 0, item)
  items.value = next
}

function add(): void {
  locale.value = 'fr'
  items.value = [...items.value, { fr: '' }]
}
</script>

<template>
  <div class="grid gap-3">
    <div class="flex flex-wrap items-center justify-between gap-2">
      <span class="text-sm font-semibold">{{ props.label }}</span>
      <AdminWebinarsContentLocaleTabs v-model="locale" :label="props.label" :missing="missing" />
    </div>
    <ol v-if="items.length" class="grid gap-2">
      <li
        v-for="(item, index) in items"
        :key="index"
        class="grid grid-cols-[minmax(0,1fr)_auto] items-start gap-2 min-[480px]:grid-cols-[auto_minmax(0,1fr)_auto]"
      >
        <span class="hidden pt-3 text-sm font-semibold tabular-nums text-text-muted min-[480px]:block" aria-hidden="true">{{ index + 1 }}.</span>
        <UiTextarea
          :model-value="item[locale] ?? ''"
          :label="props.itemLabel(index + 1)"
          :placeholder="locale === 'en' ? item.fr : undefined"
          :rows="2"
          auto-grow
          hide-label
          hide-optional
          block
          @update:model-value="(value: string) => set(index, value)"
        />
        <div class="col-span-2 flex justify-end gap-1 min-[480px]:col-span-1">
          <UiMoveButtons
            :item="props.itemLabel(index + 1)"
            :first="index === 0"
            :last="index === items.length - 1"
            @up="move(index, -1)"
            @down="move(index, 1)"
          />
          <UiButton
            variant="ghost"
            icon="close"
            icon-only
            :label="t('admin.webinars.edit.removeItem', { item: props.itemLabel(index + 1) })"
            @click="items = items.filter((_, i) => i !== index)"
          />
        </div>
      </li>
    </ol>
    <UiButton variant="ghost" icon="plus" class="justify-self-start" @click="add">{{ props.addLabel }}</UiButton>
  </div>
</template>
