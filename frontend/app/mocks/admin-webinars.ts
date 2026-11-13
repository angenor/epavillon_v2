/**
 * Réponses simulées des routes `/admin/webinars…` et `/admin/webinar-sessions…`
 * (contrat : `types/admin-webinars.ts`). Les écritures modifient l'état en
 * mémoire pour que l'écran relise ce qu'il vient d'enregistrer ; chaque réponse
 * est une copie, jamais l'objet partagé.
 */
import type {
  AddWebinarSessionPayload,
  AddWebinarSpeakerPayload,
  AttendanceImportResult,
  CreateWebinarPayload,
  CycleMark,
  CyclePeopleFilter,
  RegistrantFilter,
  RescheduleWebinarSessionPayload,
  TeamsAttendanceImport,
  TeamsMeetingPayload,
  UpdateWebinarPayload,
  UpdateWebinarSpeakerPayload,
  WebinarAlert,
  WebinarCreated,
  WebinarCsvExport,
  WebinarCyclePeoplePage,
  WebinarDetail,
  WebinarListRow,
  WebinarListScreen,
  WebinarOccurrence,
  WebinarRegistrant,
  WebinarRegistrantPage,
  WebinarSchedule,
  WebinarSessionConnection,
  WebinarSessionContent,
  WebinarSessionContentPayload,
  WebinarSessionDetail,
  WebinarSessionRow,
  WebinarSpeaker,
  WebinarSpeakerCandidate,
  WebinarSpeakerGroup,
  WebinarSyncEntry,
} from '~/types/admin-webinars'
import type { I18nText, IsoDateTime, SessionId, Uuid } from '~/types/shared'
import { ApiRequestError } from '~/utils/api-error'
import { scheduleOccurrences } from '~/utils/webinar-rule'
import {
  COUNTRIES,
  FIRST_NAMES,
  LAST_NAMES,
  MOCK_NOW,
  MOCK_PEOPLE,
  MOCK_WEBINARS,
  ORGANIZATIONS,
  ORIGINS,
  PARIS,
  PARTNER_ROLES,
  PACO_PARTNERS,
  fr,
  themesOf,
  type MockSession,
  type MockWebinar,
} from './admin-webinars-data'

export { webinarCycleStats, webinarSessionStats } from './admin-webinars-stats'

const copy = <T>(value: T): T => structuredClone(value)
const notFound = (): never => {
  throw new ApiRequestError({ code: 'NOT_FOUND', message: 'Webinaire introuvable.' }, 404)
}
const t = (text: string | null): I18nText | null => (text ? fr(text) : null)
const PER_PAGE = 25

function webinarOf(eventId: Uuid): MockWebinar {
  return MOCK_WEBINARS.find((w) => w.id === eventId) ?? notFound()
}
function sessionOf(sessionId: SessionId): { webinar: MockWebinar; session: MockSession; rank: number } {
  for (const webinar of MOCK_WEBINARS) {
    const index = webinar.sessions.findIndex((s) => s.id === sessionId)
    if (index >= 0) return { webinar, session: webinar.sessions[index]!, rank: index + 1 }
  }
  return notFound()
}
const sorted = (webinar: MockWebinar): MockSession[] => [...webinar.sessions].sort((a, b) => a.starts_at.localeCompare(b.starts_at))
const isPast = (iso: IsoDateTime): boolean => iso < MOCK_NOW
const schedule = (w: MockWebinar): WebinarSchedule => ({ rule: w.rule, local_start: w.local_start, duration_minutes: w.duration, timezone: PARIS })

// ---------------------------------------------------------------------------
// Liste
// ---------------------------------------------------------------------------

function alertsOf(w: MockWebinar): WebinarAlert[] {
  const base = { event_id: w.id, webinar_title: w.title, timezone: PARIS, person_name: null, at: null }
  const out: WebinarAlert[] = []
  for (const s of sorted(w)) {
    const at = { ...base, session_id: s.id, session_starts_at: s.starts_at }
    if (s.sync === 'failed') out.push({ ...at, kind: 'meeting_failed', count: 3, at: '2026-11-12T13:06:00Z' })
    if (s.report_missing) out.push({ ...at, kind: 'attendance_report_missing', count: 1 })
    if (s.links_failed) out.push({ ...at, kind: 'links_failed', count: s.links_failed })
    if (!isPast(s.starts_at)) {
      for (const sp of s.speakers) {
        if (!MOCK_PEOPLE[sp.key]?.photo) out.push({ ...at, kind: 'speaker_photo_missing', count: 1, person_name: MOCK_PEOPLE[sp.key]?.display_name ?? null })
      }
    }
  }
  const queued = w.sessions.filter((s) => s.sync === 'queued').length
  if (queued) out.push({ ...base, kind: 'meeting_queued', session_id: null, session_starts_at: null, count: queued })
  return out
}

function listRow(w: MockWebinar): WebinarListRow {
  const all = sorted(w)
  const upcoming = all.filter((s) => !isPast(s.starts_at))
  const focus = upcoming[0] ?? all[all.length - 1] ?? null
  const syncs = upcoming.map((s) => s.sync)
  const meeting_sync = syncs.includes('failed') ? 'failed' : syncs.includes('queued') ? 'queued' : w.connection.provider === 'zoom' ? 'synced' : null
  return {
    event_id: w.id,
    kind: w.kind,
    slug: w.slug,
    title: w.title,
    status: w.status,
    is_listed: w.is_listed,
    timezone: PARIS,
    provider: w.connection.provider,
    teams_mode: w.connection.provider === 'teams' ? w.connection.teams_mode : null,
    rule: w.kind === 'cycle' ? w.rule : null,
    local_start: w.local_start,
    session_count: all.length,
    focus_session: focus ? { session_id: focus.id, starts_at: focus.starts_at, title: t(focus.title), registrations: focus.registrations } : null,
    timeline: [...all.map((s) => s.phase), ...w.removed.map(() => 'removed' as const)],
    meeting_sync,
    registrations_total: all.reduce((sum, s) => sum + s.registrations, 0),
    people_total: w.id === MOCK_WEBINARS[0]!.id ? 702 : all.reduce((sum, s) => sum + s.registrations, 0),
    attended_total: all.some((s) => s.present !== null) ? all.reduce((sum, s) => sum + (s.present ?? 0), 0) : null,
    attendance_report_missing: all.filter((s) => s.report_missing).length,
    replay_published: all.some((s) => s.replay_published),
    ends_at: all[all.length - 1]?.ends_at ?? MOCK_NOW,
  }
}

export function webinarAdminList(): WebinarListScreen {
  return copy({ rows: MOCK_WEBINARS.map(listRow), alerts: MOCK_WEBINARS.flatMap(alertsOf), timezone: PARIS })
}

// ---------------------------------------------------------------------------
// Création
// ---------------------------------------------------------------------------

export function webinarPreview(payload: WebinarSchedule): WebinarOccurrence[] {
  return scheduleOccurrences(payload).map((o, index) => ({
    sequence_number: index + 1,
    original_date: o.local_date,
    local_date: o.local_date,
    starts_at: o.starts_at,
    ends_at: o.ends_at,
    is_moved: false,
    is_removed: false,
  }))
}

let created = 0
export function webinarCreate(payload: CreateWebinarPayload): WebinarCreated {
  created += 1
  const id = `0195f0a0-7b1e-7000-8000-${String(800 + created).padStart(12, '0')}`
  const occurrences = scheduleOccurrences(payload.schedule, payload.removed_dates).filter((o) => !o.excluded)
  const zoom = payload.connection.provider === 'zoom'
  MOCK_WEBINARS.unshift({
    id,
    kind: payload.kind,
    slug: (payload.title.fr ?? 'webinaire').toLowerCase().normalize('NFD').replace(/[̀-ͯ]/g, '').replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, ''),
    title: payload.title,
    subtitle: null,
    status: 'draft',
    is_listed: true,
    rule: payload.schedule.rule,
    local_start: payload.schedule.local_start,
    duration: payload.schedule.duration_minutes,
    connection: payload.connection,
    capacity: zoom ? 300 : null,
    waitlist_enabled: payload.waitlist_enabled,
    closes_before: 60,
    asks_profile: true,
    auto_publish_replay: true,
    banner: null,
    format: 'online',
    target_audiences: [],
    partners: PACO_PARTNERS.slice(0, 1),
    removed: payload.removed_dates,
    sessions: occurrences.map((o, index) => ({
      id: `${id.slice(0, -4)}${String(index + 1).padStart(4, '0')}`,
      local_date: o.local_date,
      starts_at: o.starts_at,
      ends_at: o.ends_at,
      title: payload.kind === 'standalone' ? (payload.title.fr ?? null) : null,
      short_title: null, subtitle: null, edition_label: null,
      phase: 'draft', provider: payload.connection.provider, sync: zoom ? 'queued' : null,
      registrations: 0, present: null, report_missing: false, moved_from: null, links_failed: 0, replay_published: false,
      context: null, goal: null, objectives: [], themes: [], speakers: [],
    })),
  })
  return { event_id: id, kind: payload.kind, session_count: occurrences.length, meetings_queued: zoom ? occurrences.length : 0 }
}

// ---------------------------------------------------------------------------
// Espace d'un webinaire
// ---------------------------------------------------------------------------

function journalOf(w: MockWebinar): WebinarSyncEntry[] {
  if (w.connection.provider !== 'zoom') return []
  const first = sorted(w)[0]
  const entries: WebinarSyncEntry[] = [
    { id: `${w.id}-j1`, at: '2026-11-12T13:58:00Z', kind: 'checked', session_starts_at: null, count: w.sessions.length, actor_name: null, notified: null },
  ]
  const moved = w.sessions.find((s) => s.moved_from)
  if (moved) entries.push({ id: `${w.id}-j2`, at: '2026-11-02T10:12:00Z', kind: 'moved', session_starts_at: moved.starts_at, count: null, actor_name: 'Awa Kaboré', notified: moved.registrations })
  entries.push({ id: `${w.id}-j3`, at: '2026-09-18T08:30:00Z', kind: 'created', session_starts_at: first?.starts_at ?? null, count: w.sessions.length, actor_name: null, notified: null })
  return entries
}

export function webinarAdminDetail(eventId: Uuid): WebinarDetail {
  const w = webinarOf(eventId)
  const all = sorted(w)
  const focus = all.find((s) => !isPast(s.starts_at)) ?? (w.kind === 'standalone' ? all[0] : null) ?? null
  return copy({
    event_id: w.id,
    kind: w.kind,
    slug: w.slug,
    public_url: `/webinaires/${w.slug}`,
    title: w.title,
    subtitle: w.subtitle,
    status: w.status,
    is_listed: w.is_listed,
    timezone: PARIS,
    schedule: schedule(w),
    connection: w.connection,
    capacity: w.capacity,
    waitlist_enabled: w.waitlist_enabled,
    registration_closes_before_minutes: w.closes_before,
    asks_profile: w.asks_profile,
    auto_publish_replay: w.auto_publish_replay,
    banner: w.banner,
    format: w.format,
    target_audiences: w.target_audiences,
    partners: w.partners,
    partner_roles: PARTNER_ROLES,
    share_links: [
      { code: 'courriel', label: fr("Courriel d'annonce", 'Announcement email') },
      { code: 'linkedin', label: fr('LinkedIn') },
      { code: 'whatsapp', label: fr('WhatsApp') },
      { code: 'partenaires', label: fr('Partenaires', 'Partners') },
    ],
    counts: {
      sessions: all.length,
      held: all.filter((s) => s.phase === 'held').length,
      removed: w.removed.length,
      speakers: new Set(all.flatMap((s) => s.speakers.map((sp) => sp.key))).size,
      registrations: all.reduce((sum, s) => sum + s.registrations, 0),
      people: listRow(w).people_total,
      failed_mailings: all.some((s) => s.links_failed) ? 1 : 0,
      missing_translations: w.title.en ? 2 : 3,
    },
    focus_session_id: focus?.id ?? null,
    alerts: alertsOf(w),
    journal: journalOf(w),
  })
}

export function webinarAdminUpdate(eventId: Uuid, payload: UpdateWebinarPayload): WebinarDetail {
  const w = webinarOf(eventId)
  if (payload.title) w.title = payload.title
  if (payload.subtitle !== undefined) w.subtitle = payload.subtitle
  if (payload.slug) w.slug = payload.slug
  if (payload.is_listed !== undefined) w.is_listed = payload.is_listed
  if (payload.status) w.status = payload.status
  if (payload.capacity !== undefined) w.capacity = payload.capacity
  if (payload.waitlist_enabled !== undefined) w.waitlist_enabled = payload.waitlist_enabled
  if (payload.registration_closes_before_minutes !== undefined) w.closes_before = payload.registration_closes_before_minutes
  if (payload.asks_profile !== undefined) w.asks_profile = payload.asks_profile
  if (payload.auto_publish_replay !== undefined) w.auto_publish_replay = payload.auto_publish_replay
  if (payload.format) w.format = payload.format
  if (payload.target_audiences) w.target_audiences = payload.target_audiences
  if (payload.connection) w.connection = payload.connection
  if (payload.banner_asset_id === null) w.banner = null
  if (payload.schedule) {
    w.rule = payload.schedule.rule
    w.local_start = payload.schedule.local_start
    w.duration = payload.schedule.duration_minutes
  }
  if (payload.partners) {
    const known = new Map([...w.partners, ...PACO_PARTNERS].map((p) => [p.organization_id, p]))
    w.partners = payload.partners.map((p, sort_order) => ({
      organization_id: p.organization_id,
      name: known.get(p.organization_id)?.name ?? p.organization_id,
      acronym: known.get(p.organization_id)?.acronym ?? null,
      logo: null,
      role_code: p.role_code,
      sort_order,
    }))
  }
  return webinarAdminDetail(eventId)
}

export function webinarOccurrences(eventId: Uuid): WebinarOccurrence[] {
  const w = webinarOf(eventId)
  const rows: WebinarOccurrence[] = sorted(w).map((s, index) => ({
    sequence_number: index + 1,
    original_date: s.moved_from ? s.moved_from.slice(0, 10) : s.local_date,
    local_date: s.local_date,
    starts_at: s.starts_at,
    ends_at: s.ends_at,
    is_moved: s.moved_from !== null,
    is_removed: false,
  }))
  for (const date of w.removed) rows.push({ sequence_number: null, original_date: date, local_date: date, starts_at: null, ends_at: null, is_moved: false, is_removed: true })
  return copy(rows.sort((a, b) => a.local_date.localeCompare(b.local_date)))
}

function sessionRow(w: MockWebinar, s: MockSession, rank: number): WebinarSessionRow {
  return {
    session_id: s.id,
    rank,
    local_date: s.local_date,
    starts_at: s.starts_at,
    ends_at: s.ends_at,
    title: t(s.title),
    phase: s.phase,
    provider: s.provider,
    meeting_sync: s.sync,
    registrations: s.registrations,
    present: s.present,
    moved_from: s.moved_from,
    speakers: s.speakers.length,
    speaker_links_pending: s.speakers.filter((sp) => sp.link === 'pending').length,
    links_failed: s.links_failed,
    attendance_report_missing: s.report_missing,
    replay_published: s.replay_published,
    registrations_open: s.phase !== 'draft' && !isPast(s.starts_at),
  }
}

export function webinarSessions(eventId: Uuid): WebinarSessionRow[] {
  const w = webinarOf(eventId)
  return copy(sorted(w).map((s, index) => sessionRow(w, s, index + 1)))
}

export function webinarAddSession(eventId: Uuid, payload: AddWebinarSessionPayload): WebinarSessionRow {
  const w = webinarOf(eventId)
  const [occurrence] = scheduleOccurrences({ ...schedule(w), rule: { ...w.rule, kind: 'dates', dates: [payload.local_date] }, local_start: payload.local_start })
  if (!occurrence) return notFound()
  const s: MockSession = {
    ...w.sessions[w.sessions.length - 1]!,
    id: `${w.id.slice(0, -4)}${String(w.sessions.length + 50).padStart(4, '0')}`,
    local_date: occurrence.local_date, starts_at: occurrence.starts_at, ends_at: occurrence.ends_at,
    title: null, short_title: null, subtitle: null, edition_label: null, phase: 'draft',
    registrations: 0, present: null, moved_from: null, links_failed: 0, replay_published: false, speakers: [],
  }
  w.sessions.push(s)
  return webinarSessions(eventId).find((row) => row.session_id === s.id)!
}

export function webinarReschedule(sessionId: SessionId, payload: RescheduleWebinarSessionPayload): WebinarSessionRow {
  const { webinar, session } = sessionOf(sessionId)
  const [occurrence] = scheduleOccurrences({ ...schedule(webinar), rule: { ...webinar.rule, kind: 'dates', dates: [payload.local_date] }, local_start: payload.local_start })
  if (!occurrence) return notFound()
  session.moved_from = session.moved_from ?? session.starts_at
  session.local_date = occurrence.local_date
  session.starts_at = occurrence.starts_at
  session.ends_at = occurrence.ends_at
  session.phase = 'postponed'
  if (session.provider === 'zoom') session.sync = 'queued'
  return webinarSessions(webinar.id).find((row) => row.session_id === sessionId)!
}

export function webinarWithdraw(sessionId: SessionId): WebinarSessionRow {
  const { webinar, session, rank } = sessionOf(sessionId)
  const row = sessionRow(webinar, session, rank)
  webinar.sessions = webinar.sessions.filter((s) => s.id !== sessionId)
  webinar.removed.push(session.moved_from?.slice(0, 10) ?? session.local_date)
  return copy({ ...row, phase: 'removed', rank: null })
}

export function webinarRestore(eventId: Uuid, originalDate: string): WebinarSessionRow {
  const w = webinarOf(eventId)
  w.removed = w.removed.filter((d) => d !== originalDate)
  return webinarAddSession(eventId, { local_date: originalDate, local_start: w.local_start })
}

// ---------------------------------------------------------------------------
// Une séance
// ---------------------------------------------------------------------------

function connectionOf(w: MockWebinar, s: MockSession): WebinarSessionConnection {
  if (w.connection.provider === 'teams' || s.provider === 'teams') {
    const c = w.connection.provider === 'teams' ? w.connection : null
    return {
      provider: 'teams',
      teams_mode: c?.teams_mode ?? 'gateway',
      teams_join_url: c?.teams_join_url ?? 'https://teams.microsoft.com/l/meetup-join/19%3ameeting_Mj',
      teams_registration_url: c?.teams_registration_url ?? null,
      links_sent: s.registrations,
      joined_page: Math.round(s.registrations * 0.77),
    }
  }
  const failed = s.sync === 'failed'
  const queued = s.sync === 'queued'
  const requested = failed || queued ? new Date(Date.parse(s.starts_at) - 30 * 60_000).toISOString().replace('.000Z', 'Z') : null
  return {
    provider: 'zoom',
    sync: s.sync ?? 'missing',
    meeting_number: s.sync === 'queued' && s.phase === 'draft' ? null : `845 2231 ${String(97 + s.registrations % 7).padStart(4, '0')}`,
    checked_at: '2026-11-12T13:58:00Z',
    requested_start: requested,
    requested_at: requested ? '2026-11-12T14:02:00Z' : null,
    remote_start: failed ? s.starts_at : null,
    attempts: failed ? 3 : 0,
    last_attempt_at: failed ? '2026-11-12T14:06:00Z' : null,
    failure_detail: failed ? 'Zoom API 502 Bad Gateway (meetings.update)' : null,
    ended_at: s.phase === 'held' ? new Date(Date.parse(s.ends_at) + 4 * 60_000).toISOString().replace('.000Z', 'Z') : null,
    links: { sent: s.registrations, delivered: s.registrations - s.links_failed, failed: s.links_failed },
    reminders: isPast(s.starts_at) ? [] : [new Date(Date.parse(s.starts_at) - 86_400_000).toISOString().replace('.000Z', 'Z'), new Date(Date.parse(s.starts_at) - 3_600_000).toISOString().replace('.000Z', 'Z')],
  }
}

const reports = new Map<SessionId, AttendanceImportResult>()

function speakerOf(s: MockSession, key: string, index: number): WebinarSpeaker {
  const p = MOCK_PEOPLE[key]!
  const role = s.speakers[index]?.role ?? 'speaker'
  const others = MOCK_WEBINARS.flatMap((w) => w.sessions.filter((o) => o.id !== s.id && o.speakers.some((sp) => sp.key === key)).map((o) => ({ session_id: o.id, starts_at: o.starts_at, webinar_title: w.title })))
  return {
    speaker_id: `${s.id}-${key}`,
    person_id: null,
    ...p,
    biography: null,
    role,
    sort_order: index,
    link_state: s.speakers[index]?.link ?? 'not_applicable',
    other_sessions: others,
  }
}

export function webinarSessionDetail(sessionId: SessionId): WebinarSessionDetail {
  const { webinar: w, session: s } = sessionOf(sessionId)
  const all = sorted(w)
  const index = all.findIndex((o) => o.id === sessionId)
  const report = reports.get(sessionId) ?? null
  const measured = s.present !== null
  const state = measured ? 'measured' : s.report_missing ? 'report_missing' : s.provider === 'teams' ? 'after_meeting' : 'automatic_pending'
  return copy({
    session_id: s.id,
    event_id: w.id,
    webinar_kind: w.kind,
    webinar_title: w.title,
    timezone: PARIS,
    rank: index + 1,
    session_count: all.length,
    previous_session_id: all[index - 1]?.id ?? null,
    next_session_id: all[index + 1]?.id ?? null,
    title: t(s.title),
    starts_at: s.starts_at,
    ends_at: s.ends_at,
    phase: s.phase,
    capacity: w.capacity,
    registrations: s.registrations,
    connection: connectionOf(w, s),
    attendance: {
      state,
      source: measured ? (s.provider === 'zoom' ? 'zoom' : 'teams_report') : null,
      present: s.present,
      registrants: s.registrations,
      average_minutes: measured ? (s.provider === 'zoom' ? 64 : 58) : null,
      duration_minutes: w.duration,
      peak: measured && s.provider === 'zoom' ? { count: 198, at: new Date(Date.parse(s.starts_at) + 24 * 60_000).toISOString().replace('.000Z', 'Z') } : null,
      replay_views: s.replay_published ? (s.provider === 'zoom' ? 268 : 412) : null,
      report,
    },
    replay: s.replay_published
      ? { state: 'published', published_at: new Date(Date.parse(s.ends_at) + 86_400_000).toISOString().replace('.000Z', 'Z'), absentees_notified: s.present !== null ? s.registrations - s.present : null }
      : { state: 'none', published_at: null, absentees_notified: null },
    speakers: s.speakers.map((sp, i) => {
      const full = speakerOf(s, sp.key, i)
      return { speaker_id: full.speaker_id, display_name: full.display_name, role: full.role, photo: full.photo }
    }),
    journal: s.provider === 'zoom' ? journalOf(w).slice(0, 2) : [],
  })
}

export function webinarSessionContent(sessionId: SessionId): WebinarSessionContent {
  const { webinar: w, session: s, rank } = sessionOf(sessionId)
  return copy({
    title: t(s.title),
    subtitle: t(s.subtitle),
    short_title: t(s.short_title),
    edition_label: t(s.edition_label),
    series_number: w.kind === 'cycle' ? rank : null,
    banner: null,
    inherited_banner: w.banner,
    format: w.format,
    language_codes: ['fr'],
    context: t(s.context),
    general_objective: t(s.goal),
    specific_objectives: s.objectives.map((o) => fr(o)),
    themes: themesOf(s.themes),
    target_audiences: null,
    inherited_target_audiences: w.target_audiences,
    partners: w.partners,
  })
}

export function webinarSaveSessionContent(sessionId: SessionId, payload: WebinarSessionContentPayload): WebinarSessionContent {
  const { session: s } = sessionOf(sessionId)
  s.title = payload.title?.fr ?? null
  s.subtitle = payload.subtitle?.fr ?? null
  s.short_title = payload.short_title?.fr ?? null
  s.edition_label = payload.edition_label?.fr ?? null
  s.context = payload.context?.fr ?? null
  s.goal = payload.general_objective?.fr ?? null
  s.objectives = payload.specific_objectives.map((o) => o.fr ?? '')
  s.themes = payload.themes.map((th) => [th.title.fr ?? '', th.body?.fr ?? ''])
  if (s.title && s.phase === 'draft') s.phase = 'upcoming'
  return webinarSessionContent(sessionId)
}

// ---------------------------------------------------------------------------
// Panélistes
// ---------------------------------------------------------------------------

export function webinarSessionSpeakers(sessionId: SessionId): WebinarSpeaker[] {
  const { session: s } = sessionOf(sessionId)
  return copy(s.speakers.map((sp, i) => speakerOf(s, sp.key, i)))
}

export function webinarSpeakerGroups(eventId: Uuid): WebinarSpeakerGroup[] {
  const w = webinarOf(eventId)
  return copy(sorted(w).map((s) => ({ session_id: s.id, starts_at: s.starts_at, title: t(s.title), provider: s.provider, speakers: s.speakers.map((sp, i) => speakerOf(s, sp.key, i)) })))
}

export function webinarSpeakerCandidates(query: string): WebinarSpeakerCandidate[] {
  const q = query.trim().toLowerCase()
  return copy(
    Object.entries(MOCK_PEOPLE)
      .filter(([, p]) => !q || p.display_name.toLowerCase().includes(q))
      .map(([key, p]) => {
        const seen = MOCK_WEBINARS.flatMap((w) => w.sessions.filter((s) => s.speakers.some((sp) => sp.key === key)).map((s) => ({ webinar_title: w.title, starts_at: s.starts_at })))
        return { candidate_id: key, display_name: p.display_name, position: p.position, organization_name: p.organization_name, country_name: p.country_name, photo: p.photo, last_seen: seen[seen.length - 1] ?? null }
      }),
  )
}

export function webinarAddSpeaker(sessionId: SessionId, payload: AddWebinarSpeakerPayload): WebinarSpeaker {
  const { webinar, session: s } = sessionOf(sessionId)
  let key: string
  if (payload.source === 'existing') key = payload.candidate_id
  else {
    key = `new-${Object.keys(MOCK_PEOPLE).length}`
    MOCK_PEOPLE[key] = {
      display_name: `${payload.first_name} ${payload.last_name}`.trim(),
      position: payload.position,
      organization_name: payload.organization_name,
      country_name: null,
      photo: null,
    }
  }
  const link = webinar.connection.provider === 'zoom' ? (payload.send_link ? 'sent' : 'pending') : 'not_applicable'
  s.speakers.push({ key, role: payload.role === 'moderator' ? 'moderator' : 'speaker', link })
  return copy(speakerOf(s, key, s.speakers.length - 1))
}

function speakerIndex(s: MockSession, speakerId: Uuid): number {
  const index = s.speakers.findIndex((sp) => `${s.id}-${sp.key}` === speakerId)
  return index >= 0 ? index : notFound()
}

export function webinarUpdateSpeaker(sessionId: SessionId, speakerId: Uuid, payload: UpdateWebinarSpeakerPayload): WebinarSpeaker {
  const { session: s } = sessionOf(sessionId)
  const index = speakerIndex(s, speakerId)
  if (payload.role) s.speakers[index]!.role = payload.role === 'moderator' ? 'moderator' : 'speaker'
  return copy(speakerOf(s, s.speakers[index]!.key, index))
}

export function webinarRemoveSpeaker(sessionId: SessionId, speakerId: Uuid): { removed: boolean } {
  const { session: s } = sessionOf(sessionId)
  s.speakers.splice(speakerIndex(s, speakerId), 1)
  return { removed: true }
}

export function webinarReorderSpeakers(sessionId: SessionId, speakerIds: Uuid[]): WebinarSpeaker[] {
  const { session: s } = sessionOf(sessionId)
  s.speakers = speakerIds.map((id) => s.speakers[speakerIndex(s, id)]!)
  return webinarSessionSpeakers(sessionId)
}

// ---------------------------------------------------------------------------
// Inscrits : engendrés à partir du rang, toujours les mêmes
// ---------------------------------------------------------------------------

const pick = <T>(list: T[], n: number): T => list[n % list.length]!
const hash = (n: number): number => ((n * 2654435761) >>> 0) % 1000

function registrantsOf(w: MockWebinar, s: MockSession): WebinarRegistrant[] {
  const teams = s.provider === 'teams'
  const gatewayExternal = w.connection.provider === 'teams' && w.connection.teams_mode === 'external'
  if (gatewayExternal) return []
  const held = isPast(s.starts_at)
  const measured = s.present !== null
  const presentRanks = new Set<number>()
  if (measured) for (let i = 0; i < s.registrations && presentRanks.size < (s.present ?? 0); i++) if (hash(i + 7) < 600 + 400 * ((s.present ?? 0) / s.registrations)) presentRanks.add(i)
  return Array.from({ length: s.registrations }, (_, i) => {
    const first = pick(FIRST_NAMES, i)
    const last = pick(LAST_NAMES, Math.floor(i / FIRST_NAMES.length) + i)
    const failed = i < s.links_failed
    const present = presentRanks.has(i)
    const attendance: WebinarRegistrant['attendance'] = !held
      ? { state: 'upcoming', minutes: null }
      : !measured
        ? { state: 'unknown', minutes: null }
        : present
          ? { state: 'present', minutes: 10 + (hash(i) % 81) }
          : { state: 'absent', minutes: null }
    const linkState: WebinarRegistrant['link_state'] = teams
      ? (hash(i + 3) < 770 ? 'joined_page' : 'no_click')
      : failed ? 'failed' : held || hash(i) < 500 ? 'opened' : 'sent'
    return {
      registration_id: `${s.id}-r${i}`,
      name: `${first} ${last}`,
      email: `${first[0]!.toLowerCase()}.${last.toLowerCase().normalize('NFD').replace(/[^a-z]/g, '')}${i}@exemple.org`,
      organization: pick(ORGANIZATIONS, i * 3),
      country_name: pick(COUNTRIES, i * 5),
      registered_at: new Date(Date.parse(s.starts_at) - (1 + (i % 40)) * 86_400_000).toISOString().replace('.000Z', 'Z'),
      origin: pick(ORIGINS, i * 7),
      link_state: linkState,
      link_error: failed ? 'adresse refusée par le destinataire' : null,
      attendance,
      resend: attendance.state === 'absent' && s.replay_published ? 'replay' : held ? null : 'link',
    }
  })
}

const matches = (r: { name: string; email: string; organization: string | null }, q: string): boolean =>
  !q || [r.name, r.email, r.organization ?? ''].some((v) => v.toLowerCase().includes(q.toLowerCase()))

export function webinarRegistrants(sessionId: SessionId, filter: RegistrantFilter, q: string, page: number): WebinarRegistrantPage {
  const { webinar: w, session: s, rank } = sessionOf(sessionId)
  const all = registrantsOf(w, s)
  const held = isPast(s.starts_at)
  const keys: RegistrantFilter[] = s.provider === 'teams'
    ? s.present !== null ? ['all', 'present', 'absent', 'walk_in'] : held ? ['all', 'joined_page', 'no_click'] : ['all']
    : held ? ['all', 'present', 'absent'] : ['all', 'link_failed', 'returning', 'waitlist']
  const test: Record<RegistrantFilter, (r: WebinarRegistrant, i: number) => boolean> = {
    all: () => true,
    present: (r) => r.attendance.state === 'present',
    absent: (r) => r.attendance.state === 'absent',
    link_failed: (r) => r.link_state === 'failed',
    returning: (_r, i) => rank > 1 && hash(i + 11) < 450,
    waitlist: () => false,
    joined_page: (r) => r.link_state === 'joined_page',
    no_click: (r) => r.link_state === 'no_click',
    walk_in: () => false,
  }
  const filtered = all.filter((r, i) => test[filter](r, i) && matches(r, q))
  const current = Math.max(1, page)
  return copy({
    total: all.length,
    filters: keys.map((key) => ({ key, count: key === 'walk_in' ? 19 : all.filter((r, i) => test[key](r, i)).length })),
    rows: filtered.slice((current - 1) * PER_PAGE, current * PER_PAGE),
    page: current,
    per_page: PER_PAGE,
    link_kind: w.connection.provider === 'teams' ? 'gateway' : 'zoom',
    external: w.connection.provider === 'teams' && w.connection.teams_mode === 'external',
    capacity: w.capacity,
    remaining: w.capacity !== null ? Math.max(0, w.capacity - s.registrations) : null,
  })
}

function csvCell(value: string): string {
  const safe = /^[=+\-@\t\r]/.test(value) ? `'${value}` : value
  return /[";\n\r]/.test(safe) ? `"${safe.replace(/"/g, '""')}"` : safe
}
const csv = (rows: string[][]): string => `﻿${rows.map((r) => r.map(csvCell).join(';')).join('\r\n')}\r\n`

export function webinarRegistrantsCsv(sessionId: SessionId): WebinarCsvExport {
  const { webinar: w, session: s } = sessionOf(sessionId)
  const rows = registrantsOf(w, s).map((r) => [r.name, r.email, r.organization ?? '', r.country_name?.fr ?? '', r.registered_at, r.origin?.fr ?? '', r.link_state, r.attendance.state, String(r.attendance.minutes ?? '')])
  return { file_name: `inscrits-${w.slug}-${s.local_date}.csv`, content: csv([['Nom', 'Courriel', 'Organisation', 'Pays', 'Inscrit le', 'Origine', 'Lien', 'Présence', 'Minutes'], ...rows]) }
}

function cyclePeople(w: MockWebinar): WebinarCyclePeoplePage['rows'] {
  const open = sorted(w).filter((s) => s.registrations > 0)
  const total = w.id === MOCK_WEBINARS[0]!.id ? 702 : Math.max(0, ...open.map((s) => s.registrations))
  return Array.from({ length: total }, (_, i) => {
    const marks: CycleMark[] = open.map((s, k) => {
      if (hash(i * 13 + k * 101) > (s.registrations / total) * 1000) return 'none'
      if (!isPast(s.starts_at)) return 'upcoming'
      if (s.present === null) return 'unknown'
      return hash(i + k) < (s.present / s.registrations) * 1000 ? 'present' : 'absent'
    })
    if (marks.length && !marks.some((m) => m !== 'none')) marks[i % marks.length] = isPast(open[i % marks.length]!.starts_at) ? 'unknown' : 'upcoming'
    const first = pick(FIRST_NAMES, i)
    const last = pick(LAST_NAMES, Math.floor(i / FIRST_NAMES.length) + i)
    return { person_key: `${w.id}-p${i}`, name: `${first} ${last}`, email: `${first[0]!.toLowerCase()}.${i}@exemple.org`, organization: pick(ORGANIZATIONS, i * 3), country_name: pick(COUNTRIES, i * 5), marks }
  })
}

export function webinarCyclePeople(eventId: Uuid, filter: CyclePeopleFilter, q: string, page: number): WebinarCyclePeoplePage {
  const w = webinarOf(eventId)
  const all = cyclePeople(w)
  const count = (marks: CycleMark[]): number => marks.filter((m) => m !== 'none').length
  const test: Record<CyclePeopleFilter, (marks: CycleMark[]) => boolean> = { all: () => true, loyal: (m) => count(m) >= 3, single: (m) => count(m) === 1 }
  const filtered = all.filter((r) => test[filter](r.marks) && matches(r, q))
  const current = Math.max(1, page)
  return copy({
    people: all.length,
    registrations: all.reduce((sum, r) => sum + count(r.marks), 0),
    filters: (['all', 'loyal', 'single'] as const).map((key) => ({ key, count: all.filter((r) => test[key](r.marks)).length })),
    sessions: sorted(w).filter((s) => s.registrations > 0).map((s) => ({ session_id: s.id, starts_at: s.starts_at })),
    rows: filtered.slice((current - 1) * PER_PAGE, current * PER_PAGE),
    page: current,
    per_page: PER_PAGE,
  })
}

export function webinarCyclePeopleCsv(eventId: Uuid): WebinarCsvExport {
  const w = webinarOf(eventId)
  const dates = sorted(w).filter((s) => s.registrations > 0).map((s) => s.local_date)
  const rows = cyclePeople(w).map((r) => [r.name, r.email, r.organization ?? '', r.country_name?.fr ?? '', ...r.marks])
  return { file_name: `inscrits-${w.slug}.csv`, content: csv([['Nom', 'Courriel', 'Organisation', 'Pays', ...dates], ...rows]) }
}

export function webinarResend(sessionId: SessionId, registrationId: Uuid): { sent: boolean } {
  sessionOf(sessionId)
  return { sent: registrationId.length > 0 }
}

// ---------------------------------------------------------------------------
// Connexion et présence
// ---------------------------------------------------------------------------

export function webinarSetTeams(sessionId: SessionId, payload: TeamsMeetingPayload): WebinarSessionConnection {
  const { webinar: w, session: s } = sessionOf(sessionId)
  if (w.connection.provider === 'teams') w.connection = { ...w.connection, teams_join_url: payload.teams_join_url }
  return copy(connectionOf(w, s))
}

export function webinarImportAttendance(sessionId: SessionId, payload: TeamsAttendanceImport): AttendanceImportResult {
  const { session: s } = sessionOf(sessionId)
  const hosts = payload.rows.filter((r) => r.role === 'organizer' || r.role === 'presenter').length
  const attendees = payload.rows.length - hosts
  const matched = Math.min(s.registrations, Math.round(attendees * 0.9))
  const result: AttendanceImportResult = {
    imported_at: new Date().toISOString(),
    imported_by: 'Awa Kaboré',
    file_name: payload.file_name,
    rows_read: payload.rows.length,
    matched,
    walk_ins: attendees - matched,
    ignored: hosts,
  }
  reports.set(sessionId, result)
  s.present = matched
  s.report_missing = false
  return copy(result)
}
