<script setup lang="ts">
import type { WebinarPartner } from '~/types/webinar'

/** Les partenaires du cycle, avec ce que chacun y fait : même carte que les organisations d'une activité. */

interface Props {
  partners: WebinarPartner[]
}

const props = defineProps<Props>()

const { t } = useI18n()
const { tr } = useI18nText()
</script>

<template>
  <section v-if="props.partners.length" aria-labelledby="partenaires-titre">
    <h2 id="partenaires-titre" class="heading-condensed mb-3.5 text-[1.6rem] text-heading">{{ t('webinar.cycle.partners') }}</h2>
    <ul class="grid gap-3">
      <li v-for="partner in props.partners" :key="partner.organization_id" class="flex min-w-0 items-center gap-3 rounded-lg border border-border-subtle bg-surface-raised p-3">
        <OrganizationLogoMark :name="partner.name" :acronym="partner.acronym" :logo="partner.logo" />
        <div class="min-w-0">
          <b class="block text-[0.92rem] leading-snug">{{ partner.name }}</b>
          <small v-if="partner.role" class="text-[0.8rem] text-text-muted">{{ tr(partner.role) }}</small>
        </div>
      </li>
    </ul>
  </section>
</template>
