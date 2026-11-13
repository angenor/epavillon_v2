<script setup lang="ts">
import type { WebinarOrganizationStat } from '~/types/admin-webinars'

/**
 * Les organisations les plus représentées, dénominations regroupées (règle 1).
 * Deux colonnes chiffrées : personnes et inscriptions pour le cycle, inscrits
 * et présents pour une séance ; la seconde disparaît quand elle est inconnue.
 */
const props = defineProps<{
  organizations: WebinarOrganizationStat[]
  firstLabel: string
  /** Nul : seconde colonne inconnue (présence non mesurée), retirée. */
  secondLabel: string | null
}>()

const { t, locale } = useI18n()
const k = (key: string) => `admin.webinars.stats.organizations.${key}`
const nf = computed(() => new Intl.NumberFormat(locale.value))
</script>

<template>
  <AdminWebinarsPanel :title="t(k('title'))" :count="t(k('count'))" flush>
    <p class="max-w-[70ch] px-4 pt-3 text-sm text-text-muted sm:px-5">{{ t(k('help')) }}</p>
    <p v-if="props.organizations.length === 0" class="px-4 py-6 text-sm text-text-muted sm:px-5">{{ t(k('empty')) }}</p>
    <div v-else class="overflow-x-auto">
      <table class="w-full border-collapse text-sm">
        <caption class="sr-only">{{ t(k('caption')) }}</caption>
        <thead>
          <tr class="border-b border-border-subtle text-left text-xs tracking-[0.05em] text-text-muted uppercase">
            <th scope="col" class="px-4 py-2.5 font-semibold sm:px-5">{{ t(k('name')) }}</th>
            <th scope="col" class="px-3 py-2.5 text-right font-semibold">{{ props.firstLabel }}</th>
            <th v-if="props.secondLabel" scope="col" class="py-2.5 pr-4 pl-3 text-right font-semibold sm:pr-5">{{ props.secondLabel }}</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="org in props.organizations" :key="org.name" class="border-b border-border-subtle last:border-b-0">
            <th scope="row" class="px-4 py-2.5 text-left font-semibold sm:px-5">
              {{ org.name }}
              <small v-if="org.hint" class="block font-normal text-text-muted">{{ org.hint }}</small>
            </th>
            <td class="px-3 py-2.5 text-right tabular-nums">{{ nf.format(org.first) }}</td>
            <td v-if="props.secondLabel" class="py-2.5 pr-4 pl-3 text-right tabular-nums sm:pr-5">
              {{ org.second === null ? '' : nf.format(org.second) }}
            </td>
          </tr>
        </tbody>
      </table>
    </div>
  </AdminWebinarsPanel>
</template>
