<script setup lang="ts" generic="T extends string">
/** Les puces de filtre d'une liste d'inscrits, chacune avec son compte. */
interface Props {
  options: { value: T; label: string; count: number }[]
  label: string
}

const props = defineProps<Props>()
const model = defineModel<T>({ required: true })
const { locale } = useI18n()
const nf = computed(() => new Intl.NumberFormat(locale.value))
</script>

<template>
  <div role="group" class="flex flex-wrap gap-2" :aria-label="props.label">
    <button
      v-for="option in props.options"
      :key="option.value"
      type="button"
      class="inline-flex min-h-(--target-min) cursor-pointer items-center gap-2 rounded-full border px-3.5 text-sm font-semibold transition-colors duration-(--duration-fast)"
      :class="model === option.value ? 'border-accent-solid bg-accent-surface text-accent' : 'border-border bg-surface-raised text-text-secondary hover:border-accent hover:text-accent'"
      :aria-pressed="model === option.value"
      @click="model = option.value"
    >
      {{ option.label }}
      <b class="tabular-nums">{{ nf.format(option.count) }}</b>
    </button>
  </div>
</template>
