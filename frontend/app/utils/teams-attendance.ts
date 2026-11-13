/**
 * Rapport de présence Microsoft Teams (CSV exporté), lu dans le navigateur et
 * testé par `tests/site/teams-attendance.test.ts`. Lecture tolérante : Teams a
 * changé de format, de langue et d'encodage selon les versions, et un fichier
 * inattendu rend une raison, jamais une exception.
 */
import type { TeamsAttendanceImport, TeamsAttendanceRow } from '~/types/admin-webinars'
import type { IsoDateTime, TimeZoneName } from '~/types/shared'
import { instantFromWallClock } from './datetime.ts'

export type TeamsAttendanceParse =
  | { ok: true; import: TeamsAttendanceImport; skipped: number }
  | { ok: false; reason: 'empty' | 'no_participants' | 'unrecognized' }

type Delimiter = '\t' | ';' | ','

export function decodeReport(bytes: Uint8Array): string {
  if (bytes.length >= 2 && bytes[0] === 0xff && bytes[1] === 0xfe) {
    return new TextDecoder('utf-16le').decode(bytes.subarray(2))
  }
  if (bytes.length >= 2 && bytes[0] === 0xfe && bytes[1] === 0xff) {
    return new TextDecoder('utf-16be').decode(bytes.subarray(2))
  }
  if (bytes.length >= 3 && bytes[0] === 0xef && bytes[1] === 0xbb && bytes[2] === 0xbf) {
    return new TextDecoder('utf-8').decode(bytes.subarray(3))
  }
  const sample = bytes.subarray(0, 512)
  let zeroesAtOdd = 0
  for (let i = 1; i < sample.length; i += 2) if (sample[i] === 0) zeroesAtOdd += 1
  const pairs = Math.floor(sample.length / 2)
  if (pairs > 0 && zeroesAtOdd >= pairs / 2) return new TextDecoder('utf-16le').decode(bytes)
  return new TextDecoder('utf-8').decode(bytes)
}

/** Sans casse, accents, espaces ni ponctuation : « E-mail » et « Email » se rejoignent. */
function normalizeKey(value: string): string {
  return value
    .normalize('NFD')
    .replace(/[̀-ͯ]/g, '')
    .toLowerCase()
    .replace(/[^a-z0-9]/g, '')
}

function detectDelimiter(line: string): Delimiter {
  const tabs = line.split('\t').length - 1
  const semicolons = line.split(';').length - 1
  const commas = line.split(',').length - 1
  if (tabs > 0 && tabs >= semicolons && tabs >= commas) return '\t'
  if (semicolons > 0 && semicolons >= commas) return ';'
  return commas > 0 ? ',' : '\t'
}

function splitCells(line: string, delimiter: Delimiter): string[] {
  const cells: string[] = []
  let current = ''
  let quoted = false
  for (let i = 0; i < line.length; i += 1) {
    const char = line.charAt(i)
    if (quoted) {
      if (char === '"' && line.charAt(i + 1) === '"') {
        current += '"'
        i += 1
      } else if (char === '"') {
        quoted = false
      } else {
        current += char
      }
    } else if (char === '"' && current.trim() === '') {
      quoted = true
      current = ''
    } else if (char === delimiter) {
      cells.push(current.trim())
      current = ''
    } else {
      current += char
    }
  }
  cells.push(current.trim())
  return cells
}

// Préfixe « 1. », « 2. » des titres de section du rapport récent.
const SECTION_TITLE = /^\s*\d+\.\s*\p{L}/u

const START_KEYS = new Set(['heurededebut', 'starttime', 'meetingstarttime', 'debutdelareunion', 'heuredebut'])
const END_KEYS = new Set(['heuredefin', 'endtime', 'meetingendtime', 'findelareunion', 'heurefin'])

const NAME_KEYS = new Set(['nom', 'name', 'fullname', 'nomcomplet', 'displayname', 'nomdaffichage', 'participant', 'participantname', 'nomduparticipant'])
const FIRST_JOIN_KEYS = new Set(['premiereparticipation', 'firstjoin', 'firstjointime', 'jointime', 'heuredarrivee', 'premierearrivee', 'heuredeparticipation'])
const LAST_LEAVE_KEYS = new Set(['dernieresortie', 'lastleave', 'lastleavetime', 'leavetime', 'heuredesortie', 'heuredepart'])
const DURATION_KEYS = new Set(['dureedelareunion', 'inmeetingduration', 'duree', 'duration', 'dureedanslareunion', 'attendanceduration', 'dureedeparticipation'])
const EMAIL_KEYS = new Set(['email', 'courriel', 'adresseemail', 'emailaddress', 'adressedecourriel', 'mail'])
const ROLE_KEYS = new Set(['role'])
const ACTION_KEYS = new Set(['useraction', 'actiondelutilisateur', 'action', 'activite', 'activity'])
const TIMESTAMP_KEYS = new Set(['timestamp', 'horodatage', 'dateheure', 'datetime'])

interface Columns {
  name: number
  firstJoin: number
  lastLeave: number
  duration: number
  email: number
  upn: number
  role: number
  action: number
  timestamp: number
}

function locateColumns(cells: string[]): Columns {
  const keys = cells.map(normalizeKey)
  const find = (set: Set<string>): number => keys.findIndex((key) => set.has(key))
  return {
    name: find(NAME_KEYS),
    firstJoin: find(FIRST_JOIN_KEYS),
    lastLeave: find(LAST_LEAVE_KEYS),
    duration: find(DURATION_KEYS),
    email: find(EMAIL_KEYS),
    upn: keys.findIndex((key) => key.includes('upn')),
    role: find(ROLE_KEYS),
    action: find(ACTION_KEYS),
    timestamp: find(TIMESTAMP_KEYS),
  }
}

function cell(cells: string[], index: number): string {
  return index >= 0 ? (cells[index] ?? '').trim() : ''
}

export function parseDurationSeconds(value: string): number | null {
  const text = value.trim().toLowerCase()
  if (text === '') return null
  const clock = /^(\d+):(\d{1,2})(?::(\d{1,2}))?$/.exec(text)
  if (clock) {
    const [a, b, c] = [Number(clock[1]), Number(clock[2]), clock[3] === undefined ? null : Number(clock[3])]
    return c === null ? a * 60 + b : a * 3600 + b * 60 + c
  }
  let total = 0
  let matched = false
  for (const match of text.matchAll(/(\d+)\s*([hms])[a-z]*/g)) {
    matched = true
    const amount = Number(match[1])
    total += match[2] === 'h' ? amount * 3600 : match[2] === 'm' ? amount * 60 : amount
  }
  return matched ? total : null
}

const ISO_STAMP = /^(\d{4})-(\d{1,2})-(\d{1,2})[T ](\d{1,2}):(\d{2})(?::(\d{2}))?(?:\.\d+)?\s*(Z|[+-]\d{2}:?\d{2})?$/i
const LOCAL_STAMP = /^(\d{1,2})[/.-](\d{1,2})[/.-](\d{2,4}),?\s*(?:a|à|at)?\s+(\d{1,2}):(\d{2})(?::(\d{2}))?\s*([ap])?\.?\s*m?\.?$/i

function pad(value: number): string {
  return String(value).padStart(2, '0')
}

/** L'heure du rapport est celle de l'organisateur : on la lit dans `timezone`. */
export function parseTeamsTimestamp(value: string, timezone: TimeZoneName): IsoDateTime | null {
  const text = value.trim()
  let year: number
  let month: number
  let day: number
  let hour: number
  let minute: number
  let second: number

  const iso = ISO_STAMP.exec(text)
  const local = iso ? null : LOCAL_STAMP.exec(text)
  if (iso) {
    if (iso[7]) {
      const date = new Date(text.replace(' ', 'T'))
      return Number.isNaN(date.getTime()) ? null : date.toISOString()
    }
    ;[year, month, day, hour, minute, second] = [1, 2, 3, 4, 5, 6].map((i) => Number(iso[i] ?? 0)) as [number, number, number, number, number, number]
  } else if (local) {
    const first = Number(local[1])
    const secondPart = Number(local[2])
    const meridiem = local[7]?.toLowerCase()
    const monthFirst = first <= 12 && meridiem !== undefined
    day = monthFirst ? secondPart : first
    month = monthFirst ? first : secondPart
    year = Number(local[3])
    if (year < 100) year += 2000
    hour = Number(local[4])
    minute = Number(local[5])
    second = Number(local[6] ?? 0)
    if (meridiem !== undefined) {
      if (hour < 1 || hour > 12) return null
      hour = (hour % 12) + (meridiem === 'p' ? 12 : 0)
    }
  } else {
    return null
  }

  if (month < 1 || month > 12 || day < 1 || hour > 23 || minute > 59 || second > 59) return null
  if (new Date(Date.UTC(year, month - 1, day)).getUTCDate() !== day) return null
  const instant = instantFromWallClock(`${year}-${pad(month)}-${pad(day)} ${pad(hour)}:${pad(minute)}`, timezone)
  if (!instant) return null
  return new Date(Date.parse(instant) + second * 1000).toISOString()
}

function parseRole(value: string): TeamsAttendanceRow['role'] {
  const key = normalizeKey(value)
  if (key === 'organisateur' || key === 'organizer') return 'organizer'
  if (['presentateur', 'presentatrice', 'presenter', 'coorganisateur', 'coorganizer'].includes(key)) return 'presenter'
  if (key === 'participant' || key === 'attendee') return 'attendee'
  return null
}

function pickEmail(email: string, upn: string): string | null {
  for (const candidate of [email, upn]) {
    if (candidate.includes('@')) return candidate.trim().toLowerCase()
  }
  return null
}

type ActionKind = 'join' | 'leave' | null

function parseAction(value: string): ActionKind {
  const key = normalizeKey(value)
  if (key.includes('join') || key.includes('rejoint') || key.includes('arrive')) return 'join'
  if (key.includes('left') || key.includes('leave') || key.includes('quitte') || key.includes('parti')) return 'leave'
  return null
}

interface Table {
  columns: Columns
  delimiter: Delimiter
  rows: string[][]
  legacy: boolean
}

function readTable(lines: string[], headerIndex: number, columns: Columns, delimiter: Delimiter, legacy: boolean): Table {
  const rows: string[][] = []
  for (let i = headerIndex + 1; i < lines.length; i += 1) {
    const line = lines[i] ?? ''
    if (line.trim() === '' || SECTION_TITLE.test(line)) break
    rows.push(splitCells(line, delimiter))
  }
  return { columns, delimiter, rows, legacy }
}

function modernRows(table: Table, timezone: TimeZoneName): { rows: TeamsAttendanceRow[]; skipped: number } {
  const { columns } = table
  const rows: TeamsAttendanceRow[] = []
  let skipped = 0
  for (const cells of table.rows) {
    const name = cell(cells, columns.name)
    if (name === '') {
      skipped += 1
      continue
    }
    rows.push({
      name,
      email: pickEmail(cell(cells, columns.email), cell(cells, columns.upn)),
      role: parseRole(cell(cells, columns.role)),
      first_join: parseTeamsTimestamp(cell(cells, columns.firstJoin), timezone),
      last_leave: parseTeamsTimestamp(cell(cells, columns.lastLeave), timezone),
      duration_seconds: parseDurationSeconds(cell(cells, columns.duration)),
    })
  }
  return { rows, skipped }
}

/** Ancien format : une ligne par entrée ou sortie, qu'on regroupe par personne. */
function legacyRows(table: Table, timezone: TimeZoneName): { rows: TeamsAttendanceRow[]; skipped: number } {
  const { columns } = table
  interface Person {
    row: TeamsAttendanceRow
    openedAt: number | null
    seconds: number
    measured: boolean
  }
  const people = new Map<string, Person>()
  let skipped = 0

  for (const cells of table.rows) {
    const name = cell(cells, columns.name)
    if (name === '') {
      skipped += 1
      continue
    }
    const email = pickEmail(cell(cells, columns.email), cell(cells, columns.upn))
    const key = email ?? normalizeKey(name)
    let person = people.get(key)
    if (!person) {
      person = {
        row: { name, email, role: parseRole(cell(cells, columns.role)), first_join: null, last_leave: null, duration_seconds: null },
        openedAt: null,
        seconds: 0,
        measured: false,
      }
      people.set(key, person)
    }

    const at = parseTeamsTimestamp(cell(cells, columns.timestamp), timezone)
    const action = parseAction(cell(cells, columns.action))
    if (at === null || action === null) continue
    const ms = Date.parse(at)

    if (action === 'join') {
      if (person.row.first_join === null || ms < Date.parse(person.row.first_join)) person.row.first_join = at
      if (person.openedAt === null) person.openedAt = ms
    } else {
      if (person.row.last_leave === null || ms > Date.parse(person.row.last_leave)) person.row.last_leave = at
      if (person.openedAt !== null && ms >= person.openedAt) {
        person.seconds += Math.round((ms - person.openedAt) / 1000)
        person.measured = true
      }
      person.openedAt = null
    }
  }

  const rows = [...people.values()].map((person) => ({
    ...person.row,
    duration_seconds: person.measured ? person.seconds : null,
  }))
  return { rows, skipped }
}

export function parseTeamsAttendance(text: string, fileName: string, timezone: TimeZoneName): TeamsAttendanceParse {
  const lines = text.replace(/^﻿/, '').split(/\r\n|\r|\n/)
  if (lines.every((line) => line.trim() === '')) return { ok: false, reason: 'empty' }

  let meetingStartedAt: IsoDateTime | null = null
  let meetingEndedAt: IsoDateTime | null = null
  let recognized = false
  let inActivities = false
  let table: Table | null = null

  for (let i = 0; i < lines.length && table === null; i += 1) {
    const line = lines[i] ?? ''
    if (line.trim() === '') continue

    if (SECTION_TITLE.test(line)) {
      recognized = true
      const title = normalizeKey(line)
      inActivities = title.includes('activit')
      continue
    }
    if (inActivities) continue

    const delimiter = detectDelimiter(line)
    const cells = splitCells(line, delimiter)
    const key = normalizeKey(cells[0] ?? '')
    const value = cells.slice(1).filter((part) => part !== '').join(', ')
    if (START_KEYS.has(key)) {
      recognized = true
      meetingStartedAt = parseTeamsTimestamp(value, timezone)
      continue
    }
    if (END_KEYS.has(key)) {
      recognized = true
      meetingEndedAt = parseTeamsTimestamp(value, timezone)
      continue
    }

    const columns = locateColumns(cells)
    if (columns.name < 0) continue
    if (columns.action >= 0 && columns.timestamp >= 0) {
      table = readTable(lines, i, columns, delimiter, true)
    } else if (columns.firstJoin >= 0 || columns.lastLeave >= 0 || columns.duration >= 0 || columns.email >= 0) {
      table = readTable(lines, i, columns, delimiter, false)
    }
  }

  if (table === null) return { ok: false, reason: recognized ? 'no_participants' : 'unrecognized' }

  const { rows, skipped } = table.legacy ? legacyRows(table, timezone) : modernRows(table, timezone)
  if (rows.length === 0) return { ok: false, reason: 'no_participants' }

  return {
    ok: true,
    skipped,
    import: {
      source: 'teams_report',
      file_name: fileName,
      meeting_started_at: meetingStartedAt,
      meeting_ended_at: meetingEndedAt,
      rows,
    },
  }
}
