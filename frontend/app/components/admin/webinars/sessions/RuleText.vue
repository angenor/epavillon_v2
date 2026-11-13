<script setup lang="ts">
import type { IsoWeekday, WebinarRecurrence } from '~/types/admin-webinars'
import { ruleSummary } from '~/utils/webinar-rule'

/** La règle d'un cycle en clair : « Le dernier jeudi du mois ». */
const props = defineProps<{ rule: WebinarRecurrence }>()
const { t } = useI18n()
const dt = useDateTime()
const k = (key: string, params: Record<string, unknown> = {}, plural?: number): string =>
  plural === undefined ? t(`admin.webinars.space.rule.${key}`, params) : t(`admin.webinars.space.rule.${key}`, params, plural)

const weekdayName = (day: IsoWeekday): string =>
  new Intl.DateTimeFormat(dt.intlLocale.value, { weekday: 'long', timeZone: 'UTC' }).format(new Date(Date.UTC(2024, 0, day)))

const text = computed(() => {
  const summary = ruleSummary(props.rule)
  switch (summary.kind) {
    case 'weekly':
      return summary.week_interval > 1
        ? k('weeklyEvery', { weekday: weekdayName(summary.weekday), count: summary.week_interval })
        : k('weekly', { weekday: weekdayName(summary.weekday) })
    case 'monthly_last_weekday':
      return k('monthlyLast', { weekday: weekdayName(summary.weekday) })
    case 'monthly_nth_weekday':
      return k('monthlyNth', { weekday: weekdayName(summary.weekday), rank: k(`ranks.${summary.month_rank}`) })
    case 'dates':
      return k('dates', { count: summary.count }, summary.count)
    default:
      return k('none')
  }
})
</script>

<template>
  <span>{{ text }}</span>
</template>
