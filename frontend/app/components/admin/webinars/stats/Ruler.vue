<script setup lang="ts">
/**
 * La réglette des chiffres clés : un filet épais, cinq chiffres alignés. Un
 * chiffre qu'on ne connaît pas s'écrit (« Indisponible », « Après ») en gris,
 * jamais 0 : un zéro se lirait comme une mesure.
 */
interface RulerItem {
  key: string
  value: string
  label: string
  hint?: string | null
  /** Valeur inconnue ou à venir : écrite en mots, en retrait. */
  muted?: boolean
}

const props = defineProps<{ items: RulerItem[] }>()
const { t } = useI18n()
</script>

<template>
  <dl class="grid grid-cols-2 border-t-[3px] border-text sm:grid-cols-3 xl:grid-cols-5" :aria-label="t('admin.webinars.stats.ruler.label')">
    <div v-for="item in props.items" :key="item.key" class="flex min-w-0 flex-col border-b border-border-subtle py-2.5 pr-3.5">
      <dt class="mt-1 text-xs font-bold tracking-[0.06em] text-text-secondary uppercase">{{ item.label }}</dt>
      <dd
        class="order-first font-condensed leading-none font-bold tabular-nums"
        :class="item.muted ? 'pt-2.5 pb-1 text-2xl text-text-muted' : 'text-[2.6rem] text-text'"
      >
        {{ item.value }}
      </dd>
      <dd v-if="item.hint" class="text-[0.8rem] text-text-muted">{{ item.hint }}</dd>
    </div>
  </dl>
</template>
