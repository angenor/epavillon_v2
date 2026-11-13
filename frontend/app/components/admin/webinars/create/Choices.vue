<script setup lang="ts" generic="T extends string">
/** Choix exclusif en cartes, une phrase d'explication sous chaque option. */
interface Props {
  options: { value: T; label: string; description: string }[]
  label: string
  /** Libellé lu par les lecteurs d'écran seulement : le titre du panneau le dit déjà. */
  hideLabel?: boolean
}

const props = defineProps<Props>()
const model = defineModel<T>({ required: true })
const name = useId()
</script>

<template>
  <fieldset class="min-w-0">
    <legend class="mb-2 text-sm font-bold" :class="props.hideLabel && 'sr-only'">{{ props.label }}</legend>
    <div class="grid gap-2.5 sm:grid-cols-2">
      <label
        v-for="option in props.options"
        :key="option.value"
        class="flex min-h-(--target-min) cursor-pointer items-start gap-2.5 rounded-md border p-3 transition-colors duration-(--duration-fast)"
        :class="model === option.value ? 'border-accent-solid bg-accent-surface' : 'border-border bg-surface-raised hover:border-border-strong'"
      >
        <input
          v-model="model"
          type="radio"
          class="mt-0.5 size-4.5 shrink-0 cursor-pointer accent-(--color-accent-solid)"
          :name="name"
          :value="option.value"
        >
        <span class="min-w-0">
          <b class="block text-[0.95rem]">{{ option.label }}</b>
          <small class="text-sm text-text-secondary">{{ option.description }}</small>
        </span>
      </label>
    </div>
  </fieldset>
</template>
