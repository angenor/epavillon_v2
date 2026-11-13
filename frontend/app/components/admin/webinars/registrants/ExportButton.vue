<script setup lang="ts">
import type { WebinarCsvExport } from '~/types/admin-webinars'

/** « Exporter en CSV » : le fichier tel que la route `.csv` le sert, téléchargé tel quel. */
interface Props {
  load: () => Promise<WebinarCsvExport>
}

const props = defineProps<Props>()
const { t } = useI18n()
const toast = useToast()
const busy = ref(false)

async function download(): Promise<void> {
  busy.value = true
  try {
    const file = await props.load()
    const blob = new Blob([file.content], { type: 'text/csv;charset=utf-8' })
    const url = URL.createObjectURL(blob)
    const link = document.createElement('a')
    link.href = url
    link.download = file.file_name
    link.click()
    URL.revokeObjectURL(url)
  } catch (caught) {
    toast.error(apiErrorMessage(caught, t))
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <UiButton variant="secondary" size="sm" icon="download" class="max-lg:min-h-(--target-min)" :loading="busy" @click="download">
    {{ t('admin.webinars.space.registrants.export') }}
  </UiButton>
</template>
