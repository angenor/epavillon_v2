<script setup lang="ts">
const titleFr = defineModel<string>('fr', { required: true })
const titleEn = defineModel<string>('en', { required: true })

const { t } = useI18n()
const k = (key: string): string => t(`admin.webinars.create.titleStep.${key}`)
</script>

<template>
  <AdminWebinarsPanel :title="k('title')" :count="k('count')">
    <div class="grid gap-4">
      <div class="grid gap-4 min-[560px]:grid-cols-2">
        <UiInput v-model="titleFr" :label="k('fr')" :maxlength="200" required block />
        <UiInput v-model="titleEn" :label="k('en')" :maxlength="200" block />
      </div>
      <p class="text-sm text-text-muted">{{ k('after') }}</p>
    </div>
  </AdminWebinarsPanel>
</template>
