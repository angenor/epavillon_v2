<script setup lang="ts">
/** Partager la séance : les réseaux de la v1 et la copie du lien. Aucun script tiers : de simples liens de partage. */

interface Props {
  title: string
}

const props = defineProps<Props>()

const { t } = useI18n()
const { copied, share, url } = useShareLink(() => props.title)

const networks = computed(() => {
  const address = encodeURIComponent(url.href)
  const text = encodeURIComponent(props.title)
  return [
    { key: 'facebook', href: `https://www.facebook.com/sharer/sharer.php?u=${address}` },
    { key: 'x', href: `https://x.com/intent/post?url=${address}&text=${text}` },
    { key: 'linkedin', href: `https://www.linkedin.com/sharing/share-offsite/?url=${address}` },
    { key: 'whatsapp', href: `https://wa.me/?text=${text}%20${address}` },
  ]
})
</script>

<template>
  <section aria-labelledby="partager-titre">
    <h2 id="partager-titre" class="heading-condensed mb-4.5 text-[clamp(1.8rem,3.4vw,2.3rem)] text-heading">{{ t('webinar.share.title') }}</h2>
    <div class="flex flex-wrap gap-2">
      <UiButton v-for="network in networks" :key="network.key" variant="secondary" :href="network.href">
        {{ t(`webinar.share.${network.key}`) }}
      </UiButton>
      <UiButton variant="ghost" :icon="copied ? 'check' : 'copy'" @click="share">{{ t(copied ? 'webinar.share.copied' : 'webinar.share.copy') }}</UiButton>
    </div>
  </section>
</template>
