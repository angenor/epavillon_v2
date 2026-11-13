import { test } from 'node:test'
import assert from 'node:assert/strict'
import type { WebinarReplayCard } from '../../app/types/webinar.ts'
import { bentoSpans, filterReplays, foldSearch, monthlyPauses, replayYears, themeIcons, timelineRank, webinarRoomOpen, webinarStateAt, yearGrid } from '../../app/utils/webinar.ts'

const session = { starts_at: '2026-11-26T14:00:00Z', ends_at: '2026-11-26T15:30:00Z', timezone: 'UTC' }

test("l'état d'une séance vient de l'horloge, le jour même compris", () => {
  assert.equal(webinarStateAt(session, Date.parse('2026-11-25T14:00:00Z')), 'upcoming')
  assert.equal(webinarStateAt(session, Date.parse('2026-11-26T08:00:00Z')), 'today')
  assert.equal(webinarStateAt(session, Date.parse('2026-11-26T14:10:00Z')), 'live')
  assert.equal(webinarStateAt(session, Date.parse('2026-11-26T15:30:00Z')), 'past')
  assert.equal(webinarStateAt({ ...session, status: 'cancelled' }, Date.parse('2026-11-25T14:00:00Z')), 'cancelled')
  // Avant montage : l'état du serveur, pour une hydratation sans écart.
  assert.equal(webinarStateAt({ ...session, temporal_state: 'ongoing' }, null), 'live')
})

test('la salle ouvre quinze minutes avant et ferme à la fin', () => {
  assert.equal(webinarRoomOpen(session, Date.parse('2026-11-26T13:44:00Z')), false)
  assert.equal(webinarRoomOpen(session, Date.parse('2026-11-26T13:45:00Z')), true)
  assert.equal(webinarRoomOpen(session, Date.parse('2026-11-26T15:30:00Z')), false)
})

const card = (title: string, starts: string, people: string[]): WebinarReplayCard => ({
  session_id: title,
  slug: title,
  title: { fr: title },
  starts_at: starts,
  timezone: 'UTC',
  series_number: null,
  thumbnail: null,
  youtube_id: null,
  duration_seconds: null,
  has_documents: false,
  speakers: people.map((name) => ({ person_key: foldSearch(name).replace(/ /g, '-'), display_name: name, avatar: null })),
})

test('la médiathèque se cherche sans accents, par titre ou panéliste, et se filtre par année et par personne', () => {
  const cards = [card('Santé publique', '2026-05-28T14:00:00Z', ['Yasmine Benali']), card('Eau et adaptation au Sahel', '2025-11-27T14:00:00Z', ['Mariam Touré'])]
  const title = (entry: WebinarReplayCard) => entry.title.fr
  assert.deepEqual(replayYears(cards), ['2026', '2025'])
  assert.equal(filterReplays(cards, { query: 'sante', year: null, person: null }, title).length, 1)
  assert.equal(filterReplays(cards, { query: 'toure', year: null, person: null }, title)[0]?.slug, 'Eau et adaptation au Sahel')
  assert.equal(filterReplays(cards, { query: '', year: '2025', person: null }, title).length, 1)
  assert.equal(filterReplays(cards, { query: '', year: null, person: 'yasmine-benali' }, title)[0]?.slug, 'Santé publique')
})

test('un cycle mensuel annonce les mois sautés', () => {
  const pauses = monthlyPauses([
    { starts_at: '2026-10-29T14:00:00Z', timezone: 'UTC' },
    { starts_at: '2026-11-26T14:00:00Z', timezone: 'UTC' },
    { starts_at: '2027-01-28T14:00:00Z', timezone: 'UTC' },
  ])
  assert.deepEqual(pauses, [{ after: 1, months: ['2026-12'] }])
})

test("l'année tient en douze cases", () => {
  const grid = yearGrid(
    [{ session_id: null, slug: null, short_title: { fr: 'a' }, title: { fr: 'a' }, starts_at: '2026-03-26T14:00:00Z', ends_at: '2026-03-26T15:30:00Z', timezone: 'UTC', series_number: 3, has_replay: true }],
    '2026',
  )
  assert.equal(grid.length, 12)
  assert.equal(grid[2]?.series_number, 3)
  assert.equal(grid[0], null)
})

test('le bento remplit toujours la largeur de six colonnes', () => {
  for (const count of [2, 4, 5, 6, 7]) {
    const spans = bentoSpans(count)
    // La grande tuile occupe deux rangs : 4 + 2 + 2 sur les deux premiers.
    const rest = spans.slice(3).reduce((sum, span) => sum + span.columns, 0)
    if (count > 3) assert.equal(rest % 6, 0, `${count} thèmes`)
    assert.equal(spans[0]?.columns, 4)
  }
})

test('un pictogramme par thème, sans doublon', () => {
  const icons = themeIcons([
    { title: 'Financement', description: 'Les fonds climatiques' },
    { title: 'Accès aux fonds', description: '' },
    { title: 'Données', description: '' },
  ])
  assert.equal(new Set(icons).size, icons.length)
  assert.equal(icons[0], 'coins')
})

test("une occurrence prévue prend son rang dans le cycle, une séance numérotée garde le sien", () => {
  const item = (series_number: number | null, starts_at: string) => ({
    session_id: null, slug: null, short_title: { fr: 'Cycle' }, title: { fr: 'Cycle' },
    starts_at, ends_at: starts_at, timezone: 'UTC', series_number, has_replay: false,
  })
  const timeline = [item(7, '2026-11-26T09:00:00Z'), item(null, '2026-12-31T09:00:00Z')]
  assert.equal(timelineRank(timeline, timeline[0]!), 7)
  assert.equal(timelineRank(timeline, timeline[1]!), 2)
})
