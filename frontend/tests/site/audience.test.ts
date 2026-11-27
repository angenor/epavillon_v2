import { test } from 'node:test'
import assert from 'node:assert/strict'
import { audienceCsv, audiencePeriod, civilDay, hasEstimate } from '../../app/utils/audience.ts'

const nuitDAntalya = new Date('2026-11-27T22:30:00Z')

test('le jour se lit dans le fuseau de l’édition', () => {
  assert.equal(civilDay(nuitDAntalya, 'Europe/Istanbul'), '2026-11-28')
  assert.equal(civilDay(nuitDAntalya, 'UTC'), '2026-11-27')
})

test('périodes en jours de l’édition, bornes comprises', () => {
  const vide = { from: null, to: null }
  assert.deepEqual(audiencePeriod('all', 'Europe/Istanbul', vide, nuitDAntalya), vide)
  assert.deepEqual(audiencePeriod('today', 'Europe/Istanbul', vide, nuitDAntalya), { from: '2026-11-28', to: '2026-11-28' })
  assert.deepEqual(audiencePeriod('last7', 'Europe/Istanbul', vide, nuitDAntalya), { from: '2026-11-22', to: '2026-11-28' })
  assert.deepEqual(audiencePeriod('custom', 'UTC', { from: '2026-11-09', to: '' }, nuitDAntalya), { from: '2026-11-09', to: null })
})

test('l’export garde ses séparateurs et s’ouvre en UTF-8', () => {
  const csv = audienceCsv([['Activité', 'Vues'], ['Finance; climat "durable"', 12]])
  assert.ok(csv.startsWith('﻿Activité;Vues\r\n'))
  assert.ok(csv.includes('"Finance; climat ""durable""";12'))
})

test('une estimation se repère à ses vues estimées', () => {
  const base = { views: 5, visitors: 3, measured_views: 5, measured_visitors: 3, estimated_views: 0, estimated_visitors: 0 }
  assert.equal(hasEstimate(base), false)
  assert.equal(hasEstimate({ ...base, estimated_views: 10, views: 15 }), true)
})
