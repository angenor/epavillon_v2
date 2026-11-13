<script setup lang="ts">
import type { WebinarSessionStats } from '~/types/admin-webinars'

/**
 * Ponctuel à formulaire externe : rien n'est compté sur le ePavillon, la page
 * dit ce qu'elle montrera et quand. La pastille double un état écrit
 * (lu par les lecteurs d'écran), jamais seule.
 */
const props = defineProps<{ stats: WebinarSessionStats }>()

const { t, locale } = useI18n()
const k = (key: string) => `admin.webinars.stats.coverage.${key}`
const nf = computed(() => new Intl.NumberFormat(locale.value))

type CoverageState = 'ok' | 'later' | 'never'

const DOT: Record<CoverageState, string> = {
  ok: 'border-success-solid bg-success-solid',
  later: 'border-info bg-transparent',
  never: 'border-neutral-border bg-neutral-border',
}

const items = computed(() => {
  const st = props.stats
  const views = st.replay_views
  return [
    { key: 'registrations', state: 'later' as CoverageState, title: t(k('registrations')), when: t(k('registrationsWhen')) },
    st.present !== null
      ? { key: 'presence', state: 'ok' as CoverageState, title: t(k('presence')), when: t(k('presenceDone')) }
      : { key: 'presence', state: 'later' as CoverageState, title: t(k('presence')), when: t(k('presenceWhen')) },
    ...(st.provider === 'teams'
      ? [{ key: 'connections', state: 'never' as CoverageState, title: t(k('connections')), when: t(k('connectionsWhen')) }]
      : []),
    views !== null
      ? { key: 'replay', state: 'ok' as CoverageState, title: t(k('replay')), when: t(k('replayDone'), { count: nf.value.format(views) }, views) }
      : { key: 'replay', state: 'later' as CoverageState, title: t(k('replay')), when: t(k('replayWhen')) },
  ]
})
</script>

<template>
  <AdminWebinarsPanel :title="t(k('title'))" flush>
    <ul>
      <li
        v-for="item in items"
        :key="item.key"
        class="grid grid-cols-[12px_minmax(0,1fr)] gap-x-3 gap-y-1 border-b border-border-subtle px-4 py-3 text-[0.9rem] last:border-b-0 sm:px-5"
      >
        <i class="mt-1.5 size-2.5 rounded-full border-[1.5px]" :class="DOT[item.state]" aria-hidden="true" />
        <b class="font-semibold">
          {{ item.title }}<span class="sr-only"> ({{ t(k(`state.${item.state}`)) }})</span>
        </b>
        <span class="col-start-2 text-[0.82rem] text-text-muted">{{ item.when }}</span>
      </li>
    </ul>
  </AdminWebinarsPanel>
</template>
