import { test } from 'node:test'
import assert from 'node:assert/strict'
import {
  decodeReport,
  parseDurationSeconds,
  parseTeamsAttendance,
  parseTeamsTimestamp,
} from '../../app/utils/teams-attendance.ts'

const PARIS = 'Europe/Paris'

function utf16le(text: string, bom: boolean): Uint8Array {
  const bytes = new Uint8Array((bom ? 2 : 0) + text.length * 2)
  let offset = 0
  if (bom) {
    bytes[0] = 0xff
    bytes[1] = 0xfe
    offset = 2
  }
  for (let i = 0; i < text.length; i += 1) {
    const code = text.charCodeAt(i)
    bytes[offset + i * 2] = code & 0xff
    bytes[offset + i * 2 + 1] = code >> 8
  }
  return bytes
}

const recentEnglish = [
  '1. Summary',
  'Meeting title\tWebinaire climat',
  'Attended participants\t3',
  'Start time\t10/29/26, 9:58:02 AM',
  'End time\t10/29/26, 11:35:40 AM',
  'Meeting duration\t1h 37m 38s',
  '',
  '2. Participants',
  'Name\tFirst Join\tLast Leave\tIn-Meeting Duration\tEmail\tParticipant ID (UPN)\tRole',
  'Awa Diop\t10/29/26, 9:58:02 AM\t10/29/26, 11:35:40 AM\t1h 37m 38s\tAwa.Diop@ifdd.org\tawa.diop@ifdd.org\tOrganizer',
  'Jean Martin\t10/29/26, 10:02:13 AM\t10/29/26, 11:30:00 AM\t1h 27m 47s\t\tJean.Martin@exemple.fr\tPresenter',
  '\t10/29/26, 10:05:00 AM\t10/29/26, 10:06:00 AM\t1m\t\t\tAttendee',
  'Invité externe\t10/29/26, 10:10:00 AM\t10/29/26, 11:00:00 AM\t50m\t\t\tAttendee',
  '',
  '3. In-Meeting Activities',
  'Name\tJoin Time\tLeave Time\tDuration\tEmail\tRole',
  'Personne fantôme\t10/29/26, 10:00:00 AM\t10/29/26, 10:01:00 AM\t1m\t\tAttendee',
].join('\r\n')

test('decodeReport : BOM UTF-16 LE, UTF-16 BE, UTF-8, et sans BOM', () => {
  assert.equal(decodeReport(utf16le('Nom\tRôle', true)), 'Nom\tRôle')
  assert.equal(decodeReport(utf16le('Nom\tRôle', false)), 'Nom\tRôle')
  assert.equal(decodeReport(new Uint8Array([0xfe, 0xff, 0x00, 0x4e, 0x00, 0xe9])), 'Né')
  const utf8 = new TextEncoder().encode('Durée')
  assert.equal(decodeReport(new Uint8Array([0xef, 0xbb, 0xbf, ...utf8])), 'Durée')
  assert.equal(decodeReport(utf8), 'Durée')
})

test('rapport récent anglais en UTF-16 LE à tabulations', () => {
  const result = parseTeamsAttendance(decodeReport(utf16le(recentEnglish, true)), 'presence.csv', PARIS)
  assert.equal(result.ok, true)
  if (!result.ok) return
  assert.equal(result.skipped, 1)
  assert.equal(result.import.source, 'teams_report')
  assert.equal(result.import.file_name, 'presence.csv')
  assert.equal(result.import.meeting_started_at, '2026-10-29T08:58:02.000Z')
  assert.equal(result.import.meeting_ended_at, '2026-10-29T10:35:40.000Z')
  assert.deepEqual(result.import.rows.map((row) => row.name), ['Awa Diop', 'Jean Martin', 'Invité externe'])
  assert.deepEqual(result.import.rows[0], {
    name: 'Awa Diop',
    email: 'awa.diop@ifdd.org',
    role: 'organizer',
    first_join: '2026-10-29T08:58:02.000Z',
    last_leave: '2026-10-29T10:35:40.000Z',
    duration_seconds: 5858,
  })
  assert.equal(result.import.rows[1]?.email, 'jean.martin@exemple.fr')
  assert.equal(result.import.rows[1]?.role, 'presenter')
  assert.equal(result.import.rows[2]?.email, null)
  assert.equal(result.import.rows[2]?.duration_seconds, 3000)
})

test('rapport français en UTF-8 à point-virgule, champs entre guillemets', () => {
  const text = [
    '1. Résumé',
    'Titre de la réunion;"Climat ; finance"',
    'Heure de début;29/10/2026 10:00:00',
    'Heure de fin;29/10/2026 11:30:00',
    '',
    '2. Participants',
    'Nom;Première participation;Dernière sortie;Durée de la réunion;E-mail;ID du participant (UPN);Rôle',
    '"Diallo, Mariam";29/10/2026 10:01:00;29/10/2026 11:29:00;1 h 28 min;MARIAM@exemple.sn;;Participant',
    'Koffi;29/10/2026 10:15:00;29/10/2026 10:45:00;30 min;;;Coorganisateur',
  ].join('\n')
  const bytes = new Uint8Array([0xef, 0xbb, 0xbf, ...new TextEncoder().encode(text)])
  const result = parseTeamsAttendance(decodeReport(bytes), 'rapport.csv', PARIS)
  assert.equal(result.ok, true)
  if (!result.ok) return
  assert.equal(result.skipped, 0)
  assert.equal(result.import.meeting_started_at, '2026-10-29T09:00:00.000Z')
  assert.deepEqual(result.import.rows[0], {
    name: 'Diallo, Mariam',
    email: 'mariam@exemple.sn',
    role: 'attendee',
    first_join: '2026-10-29T09:01:00.000Z',
    last_leave: '2026-10-29T10:29:00.000Z',
    duration_seconds: 5280,
  })
  assert.equal(result.import.rows[1]?.role, 'presenter')
})

test('ancien format : entrées et sorties regroupées par personne', () => {
  const text = [
    'Full Name\tUser Action\tTimestamp',
    'Awa Diop\tJoined\t10/29/2026, 10:00:00 AM',
    'Jean Martin\tJoined\t10/29/2026, 10:05:00 AM',
    'Awa Diop\tLeft\t10/29/2026, 10:30:00 AM',
    'Awa Diop\tJoined\t10/29/2026, 10:40:00 AM',
    'Awa Diop\tLeft\t10/29/2026, 11:00:00 AM',
    'Jean Martin\tJoined before\t10/29/2026, 10:05:00 AM',
    '\tLeft\t10/29/2026, 11:00:00 AM',
  ].join('\n')
  const result = parseTeamsAttendance(text, 'ancien.csv', PARIS)
  assert.equal(result.ok, true)
  if (!result.ok) return
  assert.equal(result.skipped, 1)
  assert.equal(result.import.meeting_started_at, null)
  assert.deepEqual(result.import.rows[0], {
    name: 'Awa Diop',
    email: null,
    role: null,
    first_join: '2026-10-29T09:00:00.000Z',
    last_leave: '2026-10-29T10:00:00.000Z',
    duration_seconds: 3000,
  })
  assert.equal(result.import.rows[1]?.name, 'Jean Martin')
  assert.equal(result.import.rows[1]?.last_leave, null)
  assert.equal(result.import.rows[1]?.duration_seconds, null)
})

test('ancien format français', () => {
  const text = [
    'Nom complet;Action de l’utilisateur;Horodatage',
    'Mariam Diallo;A rejoint;29/10/2026 10:00:00',
    'Mariam Diallo;A quitté;29/10/2026 10:45:30',
  ].join('\n')
  const result = parseTeamsAttendance(text, 'ancien.csv', PARIS)
  assert.equal(result.ok, true)
  if (!result.ok) return
  assert.equal(result.import.rows[0]?.duration_seconds, 2730)
})

test('fichiers inattendus : une raison, jamais une exception', () => {
  assert.deepEqual(parseTeamsAttendance('', 'vide.csv', PARIS), { ok: false, reason: 'empty' })
  assert.deepEqual(parseTeamsAttendance('\r\n  \n', 'vide.csv', PARIS), { ok: false, reason: 'empty' })
  assert.deepEqual(
    parseTeamsAttendance('1. Summary\nStart time\t10/29/26, 9:58:02 AM\n\n3. In-Meeting Activities\nName\tJoin Time\tDuration\nX\t10/29/26, 9:58:02 AM\t1m', 'r.csv', PARIS),
    { ok: false, reason: 'no_participants' },
  )
  assert.deepEqual(parseTeamsAttendance('a,b,c\n1,2,3', 'autre.csv', PARIS), { ok: false, reason: 'unrecognized' })
  assert.deepEqual(parseTeamsAttendance('Name\tEmail\n\t\n', 'r.csv', PARIS), { ok: false, reason: 'no_participants' })
})

test('durées', () => {
  assert.equal(parseDurationSeconds('1 h 23 min 5 s'), 4985)
  assert.equal(parseDurationSeconds('1h 23m 5s'), 4985)
  assert.equal(parseDurationSeconds('45 min'), 2700)
  assert.equal(parseDurationSeconds('1:23:05'), 4985)
  assert.equal(parseDurationSeconds('23m 5s'), 1385)
  assert.equal(parseDurationSeconds('2 heures 3 secondes'), 7203)
  assert.equal(parseDurationSeconds(''), null)
  assert.equal(parseDurationSeconds('inconnue'), null)
})

test('horodatages : formats et ambiguïté jour/mois', () => {
  assert.equal(parseTeamsTimestamp('10/29/26, 10:02:13 AM', PARIS), '2026-10-29T09:02:13.000Z')
  assert.equal(parseTeamsTimestamp('11/03/26, 1:00:00 PM', PARIS), '2026-11-03T12:00:00.000Z')
  assert.equal(parseTeamsTimestamp('11/03/2026 13:00:00', PARIS), '2026-03-11T12:00:00.000Z')
  assert.equal(parseTeamsTimestamp('29/10/2026 10:02:13', PARIS), '2026-10-29T09:02:13.000Z')
  assert.equal(parseTeamsTimestamp('2026-10-29 10:02:13', PARIS), '2026-10-29T09:02:13.000Z')
  assert.equal(parseTeamsTimestamp('2026-10-29T10:02:13Z', PARIS), '2026-10-29T10:02:13.000Z')
  assert.equal(parseTeamsTimestamp('12/12/26, 12:00:00 AM', PARIS), '2026-12-11T23:00:00.000Z')
  assert.equal(parseTeamsTimestamp('31/02/2026 10:00', PARIS), null)
  assert.equal(parseTeamsTimestamp('hier', PARIS), null)
})
