<script setup lang="ts">
/** Barre collée en bas : modifications en attente, Annuler, Enregistrer. */
interface Props {
  count: number
  saving: boolean
  error: string | null
  /** Ce qui empêche d'enregistrer (« Le titre en français manque ») ; Enregistrer est alors désactivé. */
  blocked?: string | null
}

const props = withDefaults(defineProps<Props>(), { blocked: null })
const emit = defineEmits<{ cancel: []; save: [] }>()

const { t } = useI18n()
const k = (key: string): string => t(`admin.webinars.edit.bar.${key}`)
</script>

<template>
  <div class="sticky bottom-0 z-25 grid gap-3 rounded-lg border border-border-subtle bg-surface-raised px-4 py-3 shadow-md sm:px-5" role="region" :aria-label="k('label')">
    <UiAlert v-if="props.error" intent="danger" live compact :title="k('failed')" :message="props.error" />
    <div class="flex flex-wrap items-center justify-end gap-x-4 gap-y-2.5 text-sm text-text-secondary">
      <p class="mr-auto min-w-0 basis-full sm:basis-auto" aria-live="polite">
        <b v-if="props.blocked" class="text-warning">{{ props.blocked }}</b>
        <template v-else>
          <b class="text-warning">{{ t('admin.webinars.edit.bar.count', { n: props.count }, props.count) }}</b>
          {{ t('admin.webinars.edit.bar.unsaved', {}, props.count) }}
        </template>
      </p>
      <UiButton variant="ghost" class="flex-1 sm:flex-none" :disabled="props.saving" @click="emit('cancel')">{{ k('cancel') }}</UiButton>
      <UiButton class="flex-1 sm:flex-none" :disabled="Boolean(props.blocked)" :loading="props.saving" @click="emit('save')">
        {{ props.saving ? k('saving') : k('save') }}
      </UiButton>
    </div>
  </div>
</template>
