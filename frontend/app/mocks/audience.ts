/**
 * Audience d'exemple, pour les tests et le travail hors ligne : trois activités,
 * dont une avec une part estimée et une jamais ouverte.
 */
import type { ActivityAudience, AudienceCount, EventAudience, SessionAudience } from '~/types/audience'
import type { Uuid } from '~/types/shared'

const compte = (mv: number, mu: number, ev = 0, eu: number | null = 0): AudienceCount => ({
  views: mv + ev,
  visitors: eu === null ? null : mu + eu,
  measured_views: mv,
  measured_visitors: mu,
  estimated_views: ev,
  estimated_visitors: eu,
})

const activites: ActivityAudience[] = [
  {
    session_id: '01a17da1-0000-7000-8000-00000000a001',
    slug: 'financement-adaptation',
    title: { fr: "Financement de l'adaptation en Afrique francophone", en: 'Adaptation finance in French-speaking Africa' },
    organization_name: 'IFDD',
    starts_at: '2026-11-10T07:00:00Z',
    timezone: 'Europe/Istanbul',
    status: 'completed',
    count: compte(42, 30, 180, null),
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
    (t, a) =>
      compte(
        t.measured_views + a.count.measured_views,
        t.measured_visitors + a.count.measured_visitors,
        t.estimated_views + a.count.estimated_views,
        t.estimated_visitors === null || a.count.estimated_visitors === null ? null : t.estimated_visitors + a.count.estimated_visitors,
      ),
    compte(0, 0),
  )
  return {
    event_id: eventId,
    timezone: 'Europe/Istanbul',
    period: { from: null, to: null },
    measured_since: '2026-11-28T10:00:00Z',
    last_view_at: '2026-12-02T15:42:00Z',
    estimate_basis: "Estimation de l'IFDD : extrapolation de l'audience de l'année passée, rapportée à la participation sur place.",
    totals,
    activities: activites,
  }
}

export function sessionAudience(sessionId: Uuid): SessionAudience {
  const activity = activites.find((a) => a.session_id === sessionId) ?? activites[0]!
  const jours: Array<[string, number, number | null, boolean]> = [
    ['2026-11-09', 60, null, true],
    ['2026-11-10', 120, null, true],
    ['2026-11-28', 20, 14, false],
    ['2026-11-29', 22, 16, false],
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
    estimate_basis: activity.count.estimated_views > 0 ? eventAudience(activity.session_id).estimate_basis : null,
    days: jours.map(([day, views, visitors, estimated]) => {
      cv += views
      cu = cu === null || visitors === null ? null : cu + visitors
      return { day, views, visitors, estimated, cumulative_views: cv, cumulative_visitors: cu }
    }),
  }
}
