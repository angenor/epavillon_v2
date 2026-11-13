<script setup lang="ts">
import type { AttachableRoleRule, AttachedImage } from '~/types/media'
import type { Uuid } from '~/types/shared'

/**
 * L'image de bandeau (32:9) d'un webinaire ou d'une séance. La forme exigée vient
 * de `media.attachable_roles` ; sans image propre, celle qui sera reprise est
 * montrée en dessous, pour que l'absence ne passe pas pour un oubli.
 */
interface Props {
  owner: { schema: string; table: string; id: Uuid }
  image: AttachedImage | null
  label: string
  inherited?: AttachedImage | null
  inheritedNote?: string | null
}

const props = withDefaults(defineProps<Props>(), { inherited: null, inheritedNote: null })
const emit = defineEmits<{ 'update:image': [value: AttachedImage | null] }>()

const { t } = useI18n()
const api = useApi()
const rule = ref<AttachableRoleRule | null>(null)

onMounted(async () => {
  try {
    const rules = await api.media.roles(props.owner.schema, props.owner.table)
    rule.value = rules.find((entry) => entry.role === 'banner') ?? null
  } catch {
    // Sans règle, l'éditeur recadre quand même au 32:9 annoncé ; le dépôt tranchera.
    rule.value = null
  }
})
</script>

<template>
  <div class="grid gap-2">
    <MediaImageField
      v-if="props.image"
      role="banner"
      :label="props.label"
      :use="t('admin.webinars.edit.header.bannerUse')"
      shape-label="32:9"
      :rule="rule"
      :image="props.image"
      :asset-id="props.image.asset_id"
      :owner="props.owner"
      @update:image="(next: AttachedImage | null) => emit('update:image', next)"
    />
    <template v-else>
      <p class="text-sm font-semibold">{{ props.label }} <small class="font-normal text-text-muted">{{ t('admin.webinars.edit.header.bannerUse') }}</small></p>
      <!-- Sans image, un bouton seul : l'emplacement vide ne dirait rien que l'image reprise ne dise mieux. -->
      <div class="flex flex-wrap items-center gap-3 rounded-md border border-dashed border-border-strong p-2">
        <img
          v-if="props.inherited"
          :src="props.inherited.sources.thumb?.url ?? props.inherited.url"
          alt=""
          class="aspect-[32/9] w-32 shrink-0 rounded-sm object-cover"
        >
        <p class="min-w-0 flex-1 text-sm text-text-muted">{{ props.inherited ? props.inheritedNote : t('admin.webinars.edit.header.bannerNone') }}</p>
        <MediaImageField
          role="banner"
          :label="props.label"
          shape-label="32:9"
          :rule="rule"
          :asset-id="null"
          :owner="props.owner"
          :button-label="t('admin.webinars.edit.header.bannerChoose')"
          button-icon="upload"
          @update:image="(next: AttachedImage | null) => emit('update:image', next)"
        />
      </div>
    </template>
  </div>
</template>
