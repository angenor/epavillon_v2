/**
 * Audience des activités (crate `analytics`, `domain/audience.rs`).
 *
 * Chaque chiffre garde sa part MESURÉE (`analytics.page_views`) et sa part
 * ESTIMÉE (`analytics.page_view_estimates`) : l'écran affiche le total et dit
 * ce qui est estimé. Un visiteur distinct l'est par jour : on ne reconnaît
 * personne d'un jour à l'autre, le cumul additionne donc les jours.
 */

import type { I18nText, IsoDateTime, SessionId, Uuid } from './shared'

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
  /** Nul quand une estimation ne porte que sur les vues. */
  visitors: number | null
  measured_views: number
  measured_visitors: number
  estimated_views: number
  estimated_visitors: number | null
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
  /** Première vue mesurée de la plateforme : rien n'est compté avant. */
  measured_since: IsoDateTime | null
  last_view_at: IsoDateTime | null
  /** Méthode des estimations de la période ; nulle sans estimation. */
  estimate_basis: string | null
  totals: AudienceCount
  /** Les plus vues d'abord. */
  activities: ActivityAudience[]
}

export interface AudienceDay {
  day: string
  views: number
  visitors: number | null
  estimated: boolean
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
  estimate_basis: string | null
  /** Série continue, du plus ancien au plus récent. */
  days: AudienceDay[]
}
