/**
 * Audience d'exemple, pour les tests et le travail hors ligne : trois activités,
 * dont une sans visiteurs connus et une jamais ouverte.
 */
import type { ActivityAudience, AudienceCount, EventAudience, SessionAudience } from '~/types/audience'
import type { Uuid } from '~/types/shared'
import { TRACK } from './ids'

const compte = (views: number, visitors: number | null): AudienceCount => ({ views, visitors })

const activites: ActivityAudience[] = [
  {
    session_id: '01a17da1-0000-7000-8000-00000000a001',
    slug: 'financement-adaptation',
    title: { fr: "Financement de l'adaptation en Afrique francophone", en: 'Adaptation finance in French-speaking Africa' },
    organization_name: 'IFDD',
    starts_at: '2026-11-10T07:00:00Z',
    timezone: 'Europe/Istanbul',
    status: 'completed',
    count: compte(222, null),
    live_views: 6,
    last_view_at: '2026-12-02T15:42:00Z',
  },
  {
    session_id: '01a17da1-0000-7000-8000-00000000a002',
    slug: 'forets-femmes',
    title: { fr: 'Femmes et gestion durable des forêts', en: 'Women and sustainable forest management' },
    organization_name: 'Réseau Sahel Vert',
    starts_at: '2026-11-11T11:30:00Z',
    timezone: 'Europe/Istanbul',
    status: 'completed',
    count: compte(18, 12),
    live_views: 0,
    last_view_at: '2026-12-01T09:05:00Z',
  },
  {
    session_id: '01a17da1-0000-7000-8000-00000000a003',
    slug: 'donnees-climatiques',
    title: { fr: 'Données climatiques ouvertes', en: 'Open climate data' },
    organization_name: null,
    starts_at: '2026-11-18T11:00:00Z',
    timezone: 'Europe/Istanbul',
    status: 'completed',
    count: compte(0, 0),
    live_views: 0,
    last_view_at: null,
  },
]

export function eventAudience(eventId: Uuid): EventAudience {
  const totals = activites.reduce(
    (t, a) => compte(t.views + a.count.views, t.visitors === null || a.count.visitors === null ? null : t.visitors + a.count.visitors),
    compte(0, 0),
  )
  return {
    event_id: eventId,
    timezone: 'Europe/Istanbul',
    period: { from: null, to: null },
    measured_since: '2026-11-09T12:00:00Z',
    last_view_at: '2026-12-02T15:42:00Z',
    totals,
    activities: activites,
    tracks: [
      { track_id: TRACK.financeDurable, title: { fr: 'Journée finance durable', en: 'Sustainable finance day' }, color_hex: null, session_ids: [activites[0]!.session_id, activites[1]!.session_id] },
    ],
  }
}

export function sessionAudience(sessionId: Uuid): SessionAudience {
  const activity = activites.find((a) => a.session_id === sessionId) ?? activites[0]!
  const jours: Array<[string, number, number | null]> = [
    ['2026-11-09', 60, null],
    ['2026-11-10', 120, null],
    ['2026-11-28', 20, 14],
    ['2026-11-29', 22, 16],
  ]
  let cv = 0
  let cu: number | null = 0
  return {
    event_id: '01a17da1-9b46-75b2-895a-d9e226226be2',
    timezone: 'Europe/Istanbul',
    period: { from: null, to: null },
    activity,
    rank: activites.indexOf(activity) + 1,
    ranked_of: activites.length,
    share: 0.75,
    days: jours.map(([day, views, visitors]) => {
      cv += views
      cu = cu === null || visitors === null ? null : cu + visitors
      return { day, views, visitors, cumulative_views: cv, cumulative_visitors: cu }
    }),
  }
}
