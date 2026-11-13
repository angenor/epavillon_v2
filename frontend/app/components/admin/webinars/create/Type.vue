<script setup lang="ts">
import type { WebinarKind } from '~/types/admin-webinars'

const { t } = useI18n()
const kind = defineModel<WebinarKind>({ required: true })
const k = (key: string): string => t(`admin.webinars.create.type.${key}`)

const options = computed(() => [
  { value: 'cycle' as const, label: k('cycle'), description: k('cycleHint') },
  { value: 'standalone' as const, label: k('standalone'), description: k('standaloneHint') },
])
</script>

<template>
  <AdminWebinarsPanel :title="k('title')">
    <AdminWebinarsCreateChoices v-model="kind" :options="options" :label="k('label')" hide-label />
  </AdminWebinarsPanel>
</template>
