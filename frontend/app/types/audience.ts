/**
 * Audience des activités (crate `analytics`, `domain/audience.rs`).
 *
 * Chaque chiffre additionne la mesure du site (`analytics.page_views`) et les
 * vues comptées avant elle (`analytics.page_view_counts`). Un visiteur distinct l'est par jour : on ne reconnaît
 * personne d'un jour à l'autre, le cumul additionne donc les jours.
 */

import type { ColorHex, I18nText, IsoDateTime, SessionId, TrackId, Uuid } from './shared'

/** Ce que la page publique d'une activité annonce à son ouverture. */
export interface ActivityViewInput {
  path: string
  referrer?: string | null
  utm_source?: string | null
  utm_medium?: string | null
  utm_campaign?: string | null
}

export interface AudienceCount {
  views: number
  /** Nul quand un jour compté avant la mesure du site ne porte que les vues. */
  visitors: number | null
}

export interface ActivityAudience {
  session_id: SessionId
  slug: string
  title: I18nText
  organization_name: string | null
  starts_at: IsoDateTime
  timezone: string
  status: string
  count: AudienceCount
  /** Vues mesurées de la page de direct, comprises dans `count`. */
  live_views: number
  last_view_at: IsoDateTime | null
}

/** Jours de l'édition, AAAA-MM-JJ, bornes comprises ; nuls : sans borne. */
export interface AudiencePeriod {
  from: string | null
  to: string | null
}

export interface EventAudience {
  event_id: Uuid
  timezone: string
  period: AudiencePeriod
  /** Premier jour compté de la plateforme : rien ne l'est avant. */
  measured_since: IsoDateTime | null
  last_view_at: IsoDateTime | null
  totals: AudienceCount
  /** Les plus vues d'abord. */
  activities: ActivityAudience[]
  /** Journées spéciales de l'édition et leurs activités : le site en fait la somme. */
  tracks: AudienceTrack[]
}

export interface AudienceTrack {
  track_id: TrackId
  title: I18nText
  color_hex: ColorHex | null
  session_ids: SessionId[]
}

export interface AudienceDay {
  day: string
  views: number
  visitors: number | null
  cumulative_views: number
  cumulative_visitors: number | null
}

export interface SessionAudience {
  event_id: Uuid
  timezone: string
  period: AudiencePeriod
  activity: ActivityAudience
  rank: number
  ranked_of: number
  /** Part des vues de l'édition, de 0 à 1. */
  share: number | null
  /** Série continue, du plus ancien au plus récent. */
  days: AudienceDay[]
}
