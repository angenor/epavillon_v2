import { test } from 'node:test'
import assert from 'node:assert/strict'
import {
  dstShift,
  endLocalTime,
  equivalentTimes,
  MAX_OCCURRENCES,
  occurrenceDates,
  REFERENCE_ZONES,
  ruleSummary,
  scheduleOccurrences,
} from '../../app/utils/webinar-rule.ts'
import type { WebinarRecurrence, WebinarSchedule } from '../../app/types/admin-webinars.ts'

function rule(overrides: Partial<WebinarRecurrence>): WebinarRecurrence {
  return {
    kind: 'weekly',
    weekday: null,
    week_interval: 1,
    month_rank: null,
    first_date: null,
    last_date: null,
    occurrence_count: null,
    dates: [],
    ...overrides,
  }
}

const lastThursday = rule({ kind: 'monthly_last_weekday', weekday: 4, first_date: '2026-09-24', last_date: '2027-02-25' })

test('mensuel : le dernier jeudi du mois, de septembre à février', () => {
  assert.deepEqual(occurrenceDates(lastThursday), [
    '2026-09-24', '2026-10-29', '2026-11-26', '2026-12-31', '2027-01-28', '2027-02-25',
  ])
})

test('mensuel : arrêt au premier atteint, date de fin ou nombre de séances', () => {
  assert.deepEqual(
    occurrenceDates({ ...lastThursday, occurrence_count: 3 }),
    ['2026-09-24', '2026-10-29', '2026-11-26'],
  )
  assert.deepEqual(
    occurrenceDates({ ...lastThursday, last_date: null, occurrence_count: 2 }),
    ['2026-09-24', '2026-10-29'],
  )
  // first_date après le dernier jeudi de septembre : septembre est sauté.
  assert.deepEqual(
    occurrenceDates({ ...lastThursday, first_date: '2026-09-25', last_date: '2026-11-30' }),
    ['2026-10-29', '2026-11-26'],
  )
})

test('mensuel : le premier lundi, hors plage écartés', () => {
  assert.deepEqual(
    occurrenceDates(rule({ kind: 'monthly_nth_weekday', weekday: 1, month_rank: 1, first_date: '2026-09-10', last_date: '2026-12-06' })),
    ['2026-10-05', '2026-11-02'],
  )
  assert.deepEqual(occurrenceDates(rule({ kind: 'monthly_nth_weekday', weekday: 1, first_date: '2026-09-10', last_date: '2026-12-06' })), [])
})

test('hebdomadaire : toutes les deux semaines, départ recalé sur le bon jour', () => {
  // 2026-09-21 est un lundi : on part du mercredi suivant.
  const biweekly = rule({ weekday: 3, week_interval: 2, first_date: '2026-09-21', occurrence_count: 4 })
  assert.deepEqual(occurrenceDates(biweekly), ['2026-09-23', '2026-10-07', '2026-10-21', '2026-11-04'])
  assert.deepEqual(occurrenceDates({ ...biweekly, last_date: '2026-10-20' }), ['2026-09-23', '2026-10-07'])
})

test('hebdomadaire : le garde-fou borne le nombre de séances', () => {
  assert.equal(occurrenceDates(rule({ weekday: 1, first_date: '2026-01-05', occurrence_count: 10_000 })).length, MAX_OCCURRENCES)
  assert.equal(occurrenceDates(rule({ weekday: 1, first_date: '2026-01-05' })).length, MAX_OCCURRENCES)
})

test('dates : triées et dédoublonnées, les dates illisibles écartées', () => {
  assert.deepEqual(
    occurrenceDates(rule({ kind: 'dates', dates: ['2026-12-03', '2026-10-01', '2026-12-03', '2026-02-30', 'demain'] })),
    ['2026-10-01', '2026-12-03'],
  )
  assert.deepEqual(occurrenceDates(rule({ kind: 'dates', dates: ['2026-11-19'] })), ['2026-11-19'])
})

test('endLocalTime : ajoute la durée et passe minuit', () => {
  assert.equal(endLocalTime('10:00', 90), '11:30')
  assert.equal(endLocalTime('9:15', 45), '10:00')
  assert.equal(endLocalTime('23:30', 60), '00:30')
  assert.equal(endLocalTime('n’importe quoi', 60), '')
})

const parisSchedule: WebinarSchedule = {
  rule: lastThursday,
  local_start: '10:00',
  duration_minutes: 90,
  timezone: 'Europe/Paris',
}

test("scheduleOccurrences : l'heure d'hiver ne déplace pas l'heure locale", () => {
  const occurrences = scheduleOccurrences(parisSchedule, ['2026-12-31'])
  assert.equal(occurrences.length, 6)
  assert.deepEqual(occurrences[0], {
    local_date: '2026-09-24',
    starts_at: '2026-09-24T08:00:00.000Z',
    ends_at: '2026-09-24T09:30:00.000Z',
    excluded: false,
  })
  assert.equal(occurrences[1]?.starts_at, '2026-10-29T09:00:00.000Z')
  assert.equal(occurrences[3]?.excluded, true)
  assert.equal(scheduleOccurrences(parisSchedule)[3]?.excluded, false)
})

test('ruleSummary : une forme par sorte de règle', () => {
  assert.deepEqual(ruleSummary(lastThursday), {
    kind: 'monthly_last_weekday', weekday: 4, first_date: '2026-09-24', last_date: '2027-02-25', occurrence_count: null,
  })
  assert.deepEqual(
    ruleSummary(rule({ kind: 'monthly_nth_weekday', weekday: 1, month_rank: 2, first_date: '2026-09-01', occurrence_count: 5 })),
    { kind: 'monthly_nth_weekday', weekday: 1, month_rank: 2, first_date: '2026-09-14', last_date: null, occurrence_count: 5 },
  )
  assert.deepEqual(
    ruleSummary(rule({ weekday: 3, week_interval: 2, first_date: '2026-09-21', occurrence_count: 4 })),
    { kind: 'weekly', weekday: 3, week_interval: 2, first_date: '2026-09-23', last_date: null, occurrence_count: 4 },
  )
  assert.deepEqual(ruleSummary(rule({ kind: 'dates', dates: ['2026-12-03', '2026-10-01'] })), {
    kind: 'dates', count: 2, first: '2026-10-01', last: '2026-12-03',
  })
  assert.deepEqual(ruleSummary(rule({ kind: 'dates' })), { kind: 'dates', count: 0, first: null, last: null })
  assert.deepEqual(ruleSummary(rule({ kind: 'dates', dates: ['2026-11-19'] })), { kind: 'single', date: '2026-11-19' })
  assert.deepEqual(ruleSummary(rule({ weekday: 3 })), { kind: 'incomplete', rule_kind: 'weekly' })
})

test('equivalentTimes : heure murale ailleurs et décalage de jour', () => {
  // 10:00 à Paris le 29 octobre 2026 (heure d'hiver) = 09:00Z.
  assert.deepEqual(equivalentTimes('2026-10-29T09:00:00.000Z', REFERENCE_ZONES, 'Europe/Paris'), [
    { timezone: 'Africa/Dakar', local_time: '09:00', day_offset: 0 },
    { timezone: 'Africa/Kinshasa', local_time: '10:00', day_offset: 0 },
    { timezone: 'America/Montreal', local_time: '05:00', day_offset: 0 },
    { timezone: 'Indian/Mauritius', local_time: '13:00', day_offset: 0 },
  ])
  // 23:30 à Paris : déjà le lendemain à Maurice, encore la veille nulle part.
  assert.deepEqual(equivalentTimes('2026-10-29T22:30:00.000Z', ['Indian/Mauritius', 'America/Montreal'], 'Europe/Paris'), [
    { timezone: 'Indian/Mauritius', local_time: '02:30', day_offset: 1 },
    { timezone: 'America/Montreal', local_time: '18:30', day_offset: 0 },
  ])
  assert.deepEqual(equivalentTimes('2026-10-29T03:00:00.000Z', ['America/Montreal'], 'Europe/Paris'), [
    { timezone: 'America/Montreal', local_time: '23:00', day_offset: -1 },
  ])
})

test("dstShift : le passage à l'heure d'été de Paris décale Dakar", () => {
  const sundays: WebinarSchedule = {
    rule: rule({ weekday: 7, first_date: '2027-03-14', occurrence_count: 4 }),
    local_start: '10:00',
    duration_minutes: 60,
    timezone: 'Europe/Paris',
  }
  assert.deepEqual(dstShift(sundays, 'Africa/Dakar'), { local_date: '2027-03-28', before: '09:00', after: '08:00' })
  // Montréal passe à l'heure d'été le 14 mars, avant la première séance : seul Paris compte.
  assert.deepEqual(dstShift(sundays, 'America/Montreal'), { local_date: '2027-03-28', before: '05:00', after: '04:00' })
  assert.equal(dstShift({ ...sundays, rule: rule({ kind: 'dates', dates: ['2027-03-28'] }) }, 'Africa/Dakar'), null)
  // Séance du 28 retirée : le changement se lit le 4 avril.
  assert.deepEqual(dstShift(sundays, 'Africa/Dakar', ['2027-03-28']), { local_date: '2027-04-04', before: '09:00', after: '08:00' })
})
