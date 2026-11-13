<script setup lang="ts">
/** « Changer de lien » : le lien de connexion Teams de la séance, jamais montré au public en mode passerelle. */
interface Props {
  current: string | null
  submitting?: boolean
  error?: string | null
}

const props = withDefaults(defineProps<Props>(), { submitting: false, error: null })
const open = defineModel<boolean>('open', { required: true })
const emit = defineEmits<{ submit: [url: string] }>()
const { t } = useI18n()
const k = (key: string): string => t(`admin.webinars.space.teamsDialog.${key}`)

const url = ref('')
watch(open, (value) => {
  if (value) url.value = props.current ?? ''
}, { immediate: true })
const invalid = computed(() => url.value.trim() !== '' && !/^https:\/\/\S+\.\S+$/.test(url.value.trim()))
const canSubmit = computed(() => url.value.trim() !== '' && !invalid.value && url.value.trim() !== props.current)
</script>

<template>
  <UiModal v-model:open="open" :title="k('title')" :description="k('description')" size="md">
    <form class="grid gap-4" @submit.prevent="canSubmit && emit('submit', url.trim())">
      <UiInput v-model="url" type="url" :label="k('label')" :error="invalid ? k('invalid') : undefined" placeholder="https://teams.microsoft.com/l/meetup-join/…" required block />
      <UiAlert v-if="props.error" intent="danger" compact live :message="props.error" />
    </form>
    <template #footer>
      <div class="flex flex-wrap justify-end gap-2">
        <UiButton variant="ghost" :disabled="props.submitting" @click="open = false">{{ k('cancel') }}</UiButton>
        <UiButton :loading="props.submitting" :disabled="!canSubmit" @click="emit('submit', url.trim())">{{ k('save') }}</UiButton>
      </div>
    </template>
  </UiModal>
</template>
