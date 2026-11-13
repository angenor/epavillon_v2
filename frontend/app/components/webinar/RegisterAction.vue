<script setup lang="ts">
import type { WebinarSessionCard } from '~/types/webinar'

/**
 * « S'inscrire » depuis une liste (accueil des webinaires, page d'un cycle) :
 * la même fenêtre que sur la page de la séance, ou le formulaire Microsoft d'un
 * Teams « external », dans un nouvel onglet. Rien pour une occurrence prévue.
 */

interface Props {
  card: WebinarSessionCard
  variant?: 'signup' | 'secondary'
  block?: boolean
}

const props = withDefaults(defineProps<Props>(), { variant: 'signup', block: false })

const { t } = useI18n()
const { tr } = useI18nText()
const { zoneName } = useWebinarTime()
const route = useRoute()

const open = ref(false)
const via = computed(() => (typeof route.query.via === 'string' ? route.query.via : null))
const external = computed(() =>
  props.card.platform.teams_mode === 'external' ? props.card.platform.external_registration_url : null,
)
</script>

<template>
  <template v-if="props.card.availability === 'open' && props.card.session_id">
    <UiButton v-if="external" :variant="props.variant === 'signup' ? 'primary' : 'secondary'" icon="external-link" :block="props.block" :href="external">
      {{ t('webinar.ticket.registerShort') }}
      <span class="sr-only">{{ t('webinar.ticket.externalHint') }}</span>
    </UiButton>
    <template v-else>
      <UiButton :variant="props.variant" icon="calendar" :block="props.block" @click="open = true">
        {{ t('webinar.ticket.registerShort') }}
        <span class="sr-only">{{ tr(props.card.title) }}</span>
      </UiButton>
      <ActivityRegistrationDialog
        v-model:open="open"
        :session-id="props.card.session_id"
        :session-title="tr(props.card.title)"
        :dialog-title="t('webinar.registerDialog')"
        :timezone="props.card.timezone"
        :timezone-label="zoneName(props.card.timezone)"
        :via="via"
      />
    </template>
  </template>
</template>
