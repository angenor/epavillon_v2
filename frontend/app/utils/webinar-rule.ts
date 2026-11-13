/**
 * Calendrier des webinaires : ce que produit une règle de récurrence, testé par
 * `tests/site/webinar-rule.test.ts`. Aucune chaîne d'interface : les résumés
 * sont des valeurs que le composant compose par i18n.
 */
import type { IsoWeekday, MonthRank, RecurrenceKind, WebinarRecurrence, WebinarSchedule } from '~/types/admin-webinars'
import type { IsoDate, IsoDateTime, TimeZoneName } from '~/types/shared'
import { dayKeyInZone, instantFromWallClock, wallClockInZone } from './datetime.ts'

const DAY_MS = 86_400_000
const MINUTE_MS = 60_000

/** Garde-fou : une règle mal saisie (« toutes les semaines pendant 10 000 fois ») ne fige pas l'écran. */
export const MAX_OCCURRENCES = 200

export const REFERENCE_ZONES: TimeZoneName[] = [
  'Africa/Dakar',
  'Africa/Kinshasa',
  'America/Montreal',
  'Indian/Mauritius',
]

export interface ScheduledOccurrence {
  local_date: IsoDate
  starts_at: IsoDateTime
  ends_at: IsoDateTime
  excluded: boolean
}

/** Une règle périodique s'arrête à `last_date` ou après `occurrence_count` séances, au premier atteint. */
export interface RuleEnd {
  last_date: IsoDate | null
  occurrence_count: number | null
}

export type RuleSummary =
  | ({ kind: 'weekly'; weekday: IsoWeekday; week_interval: number; first_date: IsoDate } & RuleEnd)
  | ({ kind: 'monthly_last_weekday'; weekday: IsoWeekday; first_date: IsoDate } & RuleEnd)
  | ({ kind: 'monthly_nth_weekday'; weekday: IsoWeekday; month_rank: MonthRank; first_date: IsoDate } & RuleEnd)
  | { kind: 'dates'; count: number; first: IsoDate | null; last: IsoDate | null }
  | { kind: 'single'; date: IsoDate }
  | { kind: 'incomplete'; rule_kind: RecurrenceKind }

export interface EquivalentTime {
  timezone: TimeZoneName
  local_time: string
  day_offset: -1 | 0 | 1
}

export interface DstShift {
  local_date: IsoDate
  before: string
  after: string
}

/** Jour civil en millisecondes UTC à minuit, ou null si la date est illisible. */
function parseIsoDate(value: IsoDate): number | null {
  const match = /^(\d{4})-(\d{2})-(\d{2})$/.exec(value)
  if (!match) return null
  const [, y, m, d] = match as unknown as [string, string, string, string]
  const ms = Date.UTC(Number(y), Number(m) - 1, Number(d))
  return new Date(ms).getUTCDate() === Number(d) ? ms : null
}

function formatIsoDate(ms: number): IsoDate {
  return new Date(ms).toISOString().slice(0, 10)
}

function isoWeekdayOf(ms: number): IsoWeekday {
  const day = new Date(ms).getUTCDay()
  return (day === 0 ? 7 : day) as IsoWeekday
}

/** `date + interval 'n months'` de PostgreSQL : le jour est ramené au dernier du mois s'il déborde. */
function addMonths(ms: number, months: number): number {
  const date = new Date(ms)
  const target = Date.UTC(date.getUTCFullYear(), date.getUTCMonth() + months, 1)
  const lastDay = new Date(Date.UTC(date.getUTCFullYear(), date.getUTCMonth() + months + 1, 0)).getUTCDate()
  return target + (Math.min(date.getUTCDate(), lastDay) - 1) * DAY_MS
}

/** Reproduit `event.webinar_rule_occurrences` (docs/database/060_events.sql), à l'heure près. */
export function occurrenceDates(rule: WebinarRecurrence): IsoDate[] {
  if (rule.kind === 'dates') {
    const found = rule.dates.map(parseIsoDate).filter((ms): ms is number => ms !== null)
    return [...new Set(found)].sort((a, b) => a - b).slice(0, MAX_OCCURRENCES).map(formatIsoDate)
  }

  const first = rule.first_date === null ? null : parseIsoDate(rule.first_date)
  if (first === null || rule.weekday === null) return []
  const weekday = rule.weekday
  const count = rule.occurrence_count ?? MAX_OCCURRENCES
  const limit = Math.min(Math.max(0, Math.floor(count)), MAX_OCCURRENCES)
  const interval = Math.max(1, Math.floor(rule.week_interval))
  const lastDate = rule.last_date === null ? null : parseIsoDate(rule.last_date)

  const candidates: number[] = []
  if (rule.kind === 'weekly') {
    const end = lastDate ?? first + count * interval * 7 * DAY_MS
    for (let d = first + ((weekday - isoWeekdayOf(first) + 7) % 7) * DAY_MS; d <= end && candidates.length < limit; d += interval * 7 * DAY_MS) {
      candidates.push(d)
    }
    return candidates.map(formatIsoDate)
  }

  if (rule.kind === 'monthly_nth_weekday' && rule.month_rank === null) return []
  const rank = rule.month_rank ?? 1
  const end = lastDate ?? addMonths(first, count + 1)
  const start = new Date(first)
  for (let i = 0; candidates.length < limit; i += 1) {
    const monthStart = Date.UTC(start.getUTCFullYear(), start.getUTCMonth() + i, 1)
    if (monthStart > end) break
    let d: number
    if (rule.kind === 'monthly_last_weekday') {
      const last = Date.UTC(start.getUTCFullYear(), start.getUTCMonth() + i + 1, 0)
      d = last - ((isoWeekdayOf(last) - weekday + 7) % 7) * DAY_MS
    } else {
      d = monthStart + (((weekday - isoWeekdayOf(monthStart) + 7) % 7) + (rank - 1) * 7) * DAY_MS
    }
    if (d >= first && d <= end) candidates.push(d)
  }
  return candidates.map(formatIsoDate)
}

function minutesOf(localTime: string): number | null {
  const match = /^(\d{1,2}):(\d{2})$/.exec(localTime.trim())
  if (!match) return null
  const hours = Number(match[1])
  const minutes = Number(match[2])
  if (hours > 23 || minutes > 59) return null
  return hours * 60 + minutes
}

export function endLocalTime(localStart: string, durationMinutes: number): string {
  const start = minutesOf(localStart)
  if (start === null) return ''
  const total = (((start + Math.round(durationMinutes)) % 1440) + 1440) % 1440
  return `${String(Math.floor(total / 60)).padStart(2, '0')}:${String(total % 60).padStart(2, '0')}`
}

export function scheduleOccurrences(schedule: WebinarSchedule, removedDates: IsoDate[] = []): ScheduledOccurrence[] {
  if (minutesOf(schedule.local_start) === null) return []
  const hhmm = endLocalTime(schedule.local_start, 0)
  const excluded = new Set(removedDates)
  const result: ScheduledOccurrence[] = []

  for (const date of occurrenceDates(schedule.rule)) {
    const startsAt = instantFromWallClock(`${date} ${hhmm}`, schedule.timezone)
    if (!startsAt) continue
    result.push({
      local_date: date,
      starts_at: startsAt,
      ends_at: new Date(Date.parse(startsAt) + schedule.duration_minutes * MINUTE_MS).toISOString(),
      excluded: excluded.has(date),
    })
  }
  return result
}

export function ruleSummary(rule: WebinarRecurrence): RuleSummary {
  if (rule.kind === 'dates') {
    const dates = occurrenceDates(rule)
    if (dates.length === 1 && dates[0] !== undefined) return { kind: 'single', date: dates[0] }
    return { kind: 'dates', count: dates.length, first: dates[0] ?? null, last: dates.at(-1) ?? null }
  }
  if (rule.weekday === null || rule.first_date === null) return { kind: 'incomplete', rule_kind: rule.kind }
  const end: RuleEnd = { last_date: rule.last_date, occurrence_count: rule.occurrence_count }
  const firstDate = occurrenceDates(rule)[0] ?? rule.first_date
  switch (rule.kind) {
    case 'weekly':
      return { kind: 'weekly', weekday: rule.weekday, week_interval: rule.week_interval, first_date: firstDate, ...end }
    case 'monthly_last_weekday':
      return { kind: 'monthly_last_weekday', weekday: rule.weekday, first_date: firstDate, ...end }
    case 'monthly_nth_weekday':
      if (rule.month_rank === null) return { kind: 'incomplete', rule_kind: rule.kind }
      return { kind: 'monthly_nth_weekday', weekday: rule.weekday, month_rank: rule.month_rank, first_date: firstDate, ...end }
  }
}

export function equivalentTimes(
  instant: IsoDateTime,
  zones: TimeZoneName[],
  referenceZone: TimeZoneName,
): EquivalentTime[] {
  const referenceDay = parseIsoDate(dayKeyInZone(instant, referenceZone))
  if (referenceDay === null) return []

  return zones.flatMap((timezone) => {
    const wall = wallClockInZone(instant, timezone)
    const day = parseIsoDate(wall.slice(0, 10))
    if (day === null) return []
    const offset = Math.round((day - referenceDay) / DAY_MS)
    return [{
      timezone,
      local_time: wall.slice(11, 16),
      day_offset: (offset < 0 ? -1 : offset > 0 ? 1 : 0) as -1 | 0 | 1,
    }]
  })
}

export function dstShift(schedule: WebinarSchedule, zone: TimeZoneName, removedDates: IsoDate[] = []): DstShift | null {
  let previous: string | null = null
  for (const occurrence of scheduleOccurrences(schedule, removedDates)) {
    if (occurrence.excluded) continue
    const current = wallClockInZone(occurrence.starts_at, zone).slice(11, 16)
    if (previous !== null && current !== previous) {
      return { local_date: occurrence.local_date, before: previous, after: current }
    }
    previous = current
  }
  return null
}
