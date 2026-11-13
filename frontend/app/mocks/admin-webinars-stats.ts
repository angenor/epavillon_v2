/**
 * Statistiques simulées d'un webinaire et d'une séance
 * (`analytics.webinar_cycle_stats`, `analytics.webinar_session_stats`).
 * Les profils d'une séance sont ceux du cycle ramenés à son nombre d'inscrits.
 */
import type {
  WebinarCycleStats,
  WebinarPaceSeries,
  WebinarProfileStats,
  WebinarSessionStats,
  WebinarStatSlice,
} from '~/types/admin-webinars'
import type { SessionId, Uuid } from '~/types/shared'
import { ApiRequestError } from '~/utils/api-error'
import { CYCLE_PROFILE, MOCK_NOW, MOCK_WEBINARS, PARIS, fr, type MockSession, type MockWebinar } from './admin-webinars-data'

const notFound = (): never => {
  throw new ApiRequestError({ code: 'NOT_FOUND', message: 'Webinaire introuvable.' }, 404)
}
const isPast = (iso: string): boolean => iso < MOCK_NOW
const sorted = (w: MockWebinar): MockSession[] => [...w.sessions].sort((a, b) => a.starts_at.localeCompare(b.starts_at))

/** Répartit `total` selon les poids de `list`, au plus fort reste : la somme tombe juste. */
function scale(list: WebinarStatSlice[], total: number): WebinarStatSlice[] {
  const sum = list.reduce((s, x) => s + x.count, 0) || 1
  const raw = list.map((x) => (x.count * total) / sum)
  const whole = raw.map(Math.floor)
  let rest = total - whole.reduce((s, x) => s + x, 0)
  raw.map((r, i) => [r - whole[i]!, i] as const).sort((a, b) => b[0] - a[0]).forEach(([, i]) => {
    if (rest > 0) {
      whole[i]! += 1
      rest -= 1
    }
  })
  return list.map((x, i) => ({ ...x, count: whole[i]! }))
}

function profile(total: number, presentRatio: number | null, withOrigins = true): WebinarProfileStats {
  const cycle = total === 702
  const pick = (list: WebinarStatSlice[]): WebinarStatSlice[] => (cycle ? list : scale(list, total))
  return {
    respondents: total,
    gender: pick(CYCLE_PROFILE.gender),
    age_range: pick(CYCLE_PROFILE.age_range),
    professional_status: pick(CYCLE_PROFILE.professional_status),
    countries: pick(CYCLE_PROFILE.countries),
    country_count: cycle ? 31 : Math.max(8, Math.round(total / 14)),
    regions: pick(CYCLE_PROFILE.regions),
    origins: withOrigins ? pick(CYCLE_PROFILE.origins) : null,
    organizations: CYCLE_PROFILE.organizations.map((o) => {
      const first = cycle ? o.first : Math.max(2, Math.round((o.first * total) / 640))
      return { ...o, first, second: cycle ? o.second : presentRatio === null ? null : Math.round(first * presentRatio) }
    }),
  }
}

/** Courbe d'inscriptions cumulées sur 40 jours, en S. */
function pace(total: number, untilDay = 0): { day: number; cumulative: number }[] {
  const points: { day: number; cumulative: number }[] = []
  for (let day = -40; day <= untilDay; day += 2) {
    const x = (day + 40) / 40
    points.push({ day, cumulative: Math.round(total * (x * x * (3 - 2 * x))) })
  }
  return points
}

const daysBefore = (iso: string): number => Math.ceil((Date.parse(iso) - Date.parse(MOCK_NOW)) / 86_400_000)

export function webinarCycleStats(eventId: Uuid): WebinarCycleStats {
  const w = MOCK_WEBINARS.find((x) => x.id === eventId) ?? notFound()
  const all = sorted(w)
  const measured = [...all].reverse().find((s) => s.present !== null && s.registrations > 0) ?? null
  const isPaco = w.id === MOCK_WEBINARS[0]!.id
  const people = isPaco ? 702 : Math.max(0, ...all.map((s) => s.registrations))
  const series: WebinarPaceSeries[] = all
    .filter((s) => s.registrations > 0 && (isPast(s.starts_at) || all.find((o) => !isPast(o.starts_at))?.id === s.id))
    .map((s) => {
      const current = !isPast(s.starts_at)
      const final = current ? Math.round(s.registrations * 1.45) : s.registrations
      return { session_id: s.id, starts_at: s.starts_at, is_current: current, points: pace(final, current ? -daysBefore(s.starts_at) : 0) }
    })
  return structuredClone({
    people,
    registrations: all.reduce((sum, s) => sum + s.registrations, 0),
    country_count: isPaco ? 31 : 12,
    oif_member_countries: isPaco ? 27 : 10,
    last_measured: measured
      ? { session_id: measured.id, starts_at: measured.starts_at, rate: measured.present! / measured.registrations, average_minutes: 64, duration_minutes: w.duration }
      : null,
    replay_views: isPaco ? 680 : 0,
    replays_published: all.filter((s) => s.replay_published).length,
    lead_vs_previous: isPaco ? 44 : null,
    sessions: all.map((s, index) => ({
      session_id: s.id,
      rank: index + 1,
      starts_at: s.starts_at,
      provider: s.provider,
      phase: s.phase,
      registrations: s.registrations > 0 ? s.registrations : null,
      present: s.present,
      average_minutes: s.present !== null ? 64 : null,
      replay_views: s.replay_published ? (s.provider === 'teams' ? 412 : 268) : null,
    })),
    pace: series,
    loyalty: isPaco ? { one: 512, two: 141, three_plus: 49 } : { one: people, two: 0, three_plus: 0 },
    returning_next: isPaco ? { registrations: 212, returning: 96 } : null,
    profile: profile(people, null),
    replay_absentee_views: isPaco ? 71 : null,
  })
}

export function webinarSessionStats(sessionId: SessionId): WebinarSessionStats {
  let found: { w: MockWebinar; s: MockSession; index: number } | null = null
  for (const w of MOCK_WEBINARS) {
    const list = sorted(w)
    const index = list.findIndex((s) => s.id === sessionId)
    if (index >= 0) found = { w, s: list[index]!, index }
  }
  if (!found) return notFound()
  const { w, s, index } = found
  const external = w.connection.provider === 'teams' && w.connection.teams_mode === 'external'
  const held = isPast(s.starts_at)
  const measured = s.present !== null
  const zoomCurve = measured && s.provider === 'zoom'
  const connections = zoomCurve
    ? Array.from({ length: 95 }, (_, m) => {
        const ramp = Math.min(1, m / 18)
        const tail = m > 82 ? Math.max(0, 1 - (m - 82) / 12) : 1
        return { at: new Date(Date.parse(s.starts_at) + m * 60_000).toISOString().replace('.000Z', 'Z'), count: Math.round(198 * ramp * tail * (0.92 + 0.08 * Math.sin(m / 6))) }
      })
    : null
  return structuredClone({
    phase: s.phase,
    provider: s.provider,
    timezone: PARIS,
    registrations: external ? 0 : s.registrations,
    capacity: w.capacity,
    present: s.present,
    walk_ins: measured && s.provider === 'teams' ? 19 : null,
    average_minutes: measured ? (s.provider === 'zoom' ? 64 : 58) : null,
    duration_minutes: w.duration,
    peak: zoomCurve ? { count: 198, at: new Date(Date.parse(s.starts_at) + 24 * 60_000).toISOString().replace('.000Z', 'Z') } : null,
    replay_views: s.replay_published ? (s.provider === 'zoom' ? 268 : 412) : null,
    replay_absentee_views: s.replay_published && measured ? 71 : null,
    returning: index > 0 ? Math.round(s.registrations * 0.45) : 0,
    questions: held ? 0 : 61,
    lead_vs_previous: !held && index > 0 ? 44 : null,
    days_left: held ? null : daysBefore(s.starts_at),
    connections,
    duration_buckets: measured
      ? [
          { code: 'lt15', label: fr('Moins de 15 min', 'Under 15 min'), count: s.provider === 'zoom' ? 21 : 17, kind: 'value' },
          { code: '15_45', label: fr('15 à 45 min', '15 to 45 min'), count: s.provider === 'zoom' ? 38 : 39, kind: 'value' },
          { code: '45_75', label: fr('45 à 75 min', '45 to 75 min'), count: s.provider === 'zoom' ? 61 : 52, kind: 'value' },
          { code: 'gt75', label: fr('Plus de 75 min', 'Over 75 min'), count: s.provider === 'zoom' ? 104 : 68, kind: 'value' },
        ]
      : null,
    pace: external ? [] : pace(s.registrations, held ? 0 : -daysBefore(s.starts_at)),
    pace_marks: external ? [] : [{ day: -28, label: 'Annonce' }, { day: -14, label: 'Liens personnels' }, { day: -1, label: 'Rappel' }],
    presence_by_status: measured
      ? [
          { label: fr('Salarié', 'Employee'), present: 130, total: 207 },
          { label: fr('Étudiant', 'Student'), present: 32, total: 66 },
          { label: fr('Entrepreneur'), present: 19, total: 34 },
          { label: fr('Sans emploi', 'Unemployed'), present: 10, total: 22 },
          { label: fr('Autre', 'Other'), present: 16, total: 31 },
        ]
      : null,
    profile: profile(external ? 0 : s.registrations, measured ? s.present! / s.registrations : null, !external),
    external_registration: external,
  })
}
