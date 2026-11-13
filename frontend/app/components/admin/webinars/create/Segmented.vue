<script setup lang="ts" generic="T extends string">
/** Choix exclusif à deux ou trois options, dessin du sélecteur de vue de la programmation. */
interface Props {
  options: { value: T; label: string }[]
  label: string
}

const props = defineProps<Props>()
const model = defineModel<T>({ required: true })
</script>

<template>
  <div
    role="group"
    class="flex max-w-full flex-wrap gap-0.5 sm:w-fit rounded-md border border-border-subtle bg-surface-sunken p-0.75 sm:inline-flex"
    :aria-label="props.label"
  >
    <UiButton
      v-for="option in props.options"
      :key="option.value"
      variant="ghost"
      class="flex-1 justify-center sm:flex-none"
      :pressed="model === option.value"
      @click="model = option.value"
    >
      {{ option.label }}
    </UiButton>
  </div>
</template>
