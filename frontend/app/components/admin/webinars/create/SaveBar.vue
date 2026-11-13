<script setup lang="ts">
/** Barre collée au bas de l'écran : ce qui va se passer, ce qui manque, Annuler et Créer. */
interface Props {
  message: string
  /** « À compléter : … » ; tant qu'il en reste, Créer est désactivé. */
  missing: string | null
  error: string | null
  submitting: boolean
}

const props = defineProps<Props>()
const emit = defineEmits<{ create: [] }>()

const { t } = useI18n()
const localePath = useLocalePath()
const k = (key: string): string => t(`admin.webinars.create.bar.${key}`)
</script>

<template>
  <div class="sticky bottom-0 z-25 grid gap-3 rounded-lg border border-border-subtle bg-surface-raised px-4 py-3 shadow-md sm:px-5">
    <UiAlert v-if="props.error" intent="danger" live compact :title="k('failed')" :message="props.error" />
    <div class="flex flex-wrap items-center justify-end gap-x-4 gap-y-2.5 text-sm text-text-secondary">
      <p class="mr-auto min-w-0 basis-full sm:basis-auto">
        <b v-if="props.missing" class="text-warning">{{ props.missing }}</b>
        <span v-else>{{ props.message }}</span>
      </p>
      <UiButton variant="ghost" class="flex-1 sm:flex-none" :to="localePath('/admin/webinaires')">{{ k('cancel') }}</UiButton>
      <UiButton
        class="flex-1 sm:flex-none"
        :disabled="Boolean(props.missing)"
        :loading="props.submitting"
        @click="emit('create')"
      >
        {{ props.submitting ? k('creating') : k('create') }}
      </UiButton>
    </div>
  </div>
</template>
