<script setup lang="ts">
import type { WebinarSpeaker } from '~/types/admin-webinars'
import type { TimeZoneName } from '~/types/shared'
import type { MenuItem } from '~/types/ui'

/** Une ligne de panéliste : visage, nom, fonction, et ce qui reste à faire pour lui. */
interface Props {
  speaker: WebinarSpeaker
  timezone: TimeZoneName
  first: boolean
  last: boolean
  busy: boolean
}

const props = defineProps<Props>()
const emit = defineEmits<{ edit: []; remove: []; up: []; down: [] }>()

const { t } = useI18n()
const { tr } = useI18nText()
const { intlLocale } = useDateTime()
const k = (key: string, params: Record<string, unknown> = {}, plural?: number): string =>
  plural === undefined ? t(`admin.webinars.edit.speakers.${key}`, params) : t(`admin.webinars.edit.speakers.${key}`, params, plural)

const details = computed(() =>
  [tr(props.speaker.position), props.speaker.organization_name, tr(props.speaker.country_name)].filter(Boolean).join(', '),
)

const also = computed(() => {
  const others = props.speaker.other_sessions
  if (!others.length) return null
  const day = new Intl.DateTimeFormat(intlLocale.value, { day: 'numeric', month: 'short', timeZone: props.timezone })
  const dates = new Intl.ListFormat(intlLocale.value, { type: 'conjunction' }).format(others.map((o) => day.format(new Date(o.starts_at))))
  return k('also', { dates }, others.length)
})

const menu = computed<MenuItem[]>(() => [{ value: 'remove', label: k('remove'), icon: 'trash', destructive: true }])
</script>

<template>
  <li class="grid grid-cols-[3rem_minmax(0,1fr)] items-center gap-x-3.5 gap-y-2 border-b border-border-subtle px-4 py-3 last:border-b-0 sm:grid-cols-[3.5rem_minmax(0,1fr)_auto] sm:px-5">
    <AdminWebinarsSpeakersAvatar :name="props.speaker.display_name" :photo="props.speaker.photo" :size="3.5" class="self-start max-sm:size-12! sm:self-center" />
    <div class="min-w-0">
      <h3 class="text-[1.1rem] font-semibold leading-tight">{{ props.speaker.display_name }}</h3>
      <p v-if="details" class="text-sm text-text-secondary">{{ details }}</p>
      <div class="mt-1.5 flex flex-wrap items-center gap-x-3.5 gap-y-1.5 text-[0.8rem] text-text-secondary">
        <UiBadge
          size="sm"
          solid
          :intent="props.speaker.role === 'moderator' ? 'warning' : 'neutral'"
          :label="props.speaker.role === 'moderator' ? k('roles.moderator') : k('roles.speaker')"
        />
        <span v-if="!props.speaker.photo" class="font-semibold text-warning">{{ k('photoMissing') }}</span>
        <span v-if="props.speaker.link_state === 'sent'" class="inline-flex items-center gap-1 text-success">
          <UiIcon name="check" size="0.9rem" />{{ k('linkSent') }}
        </span>
        <span v-else-if="props.speaker.link_state === 'pending'" class="font-semibold text-warning">{{ k('linkPending') }}</span>
        <span v-if="also">{{ also }}</span>
      </div>
    </div>
    <div class="col-span-2 flex items-center justify-end gap-1 sm:col-span-1">
      <UiMoveButtons
        :item="props.speaker.display_name"
        :first="props.first"
        :last="props.last"
        :disabled="props.busy"
        @up="emit('up')"
        @down="emit('down')"
      />
      <UiButton variant="ghost" :disabled="props.busy" @click="emit('edit')">{{ k('edit') }}</UiButton>
      <UiContextMenu
        :items="menu"
        :label="k('actionsOf', { name: props.speaker.display_name })"
        :disabled="props.busy"
        @select="(value: string) => value === 'remove' && emit('remove')"
      />
    </div>
  </li>
</template>
