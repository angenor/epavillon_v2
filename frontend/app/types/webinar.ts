/**
 * LES WEBINAIRES, CÔTÉ PUBLIC : le contrat que l'API suivra (12/11).
 *
 * Un cycle est un `event.events` de série `webinar_series` ; une réunion
 * ponctuelle, un `event.events` de la série partagée `webinaires_ponctuels`.
 * Une séance est une `programme.sessions` ordinaire : elle voyage donc sous la
 * forme `PublicScheduleRow` de `v_public_schedule`, et l'inscription, l'accès
 * par jeton et les rappels sont ceux des activités. Ce fichier n'ajoute que ce
 * qu'une séance de webinaire a en propre (`programme.webinar_session_pages`),
 * ce qu'un cycle a en propre (`event.webinar_settings`, `event.webinar_partners`)
 * et les compositions des trois pages.
 *
 * Routes :
 *   GET /webinars                               → WebinarListPage
 *   GET /webinars/{slug}                        → WebinarCyclePage (404 : inconnu, non publié, ou ponctuel)
 *   GET /webinars/{slug}/sessions/{session}     → WebinarSessionPage (`{slug}` : cycle ou ponctuel)
 *   POST /sessions/{id}/registrations           SessionRegisterPayload + `via` (existante)
 *   GET /sessions/{id}/meeting/access           X-Manage-Token (existante ; Teams « gateway » compris)
 */
import type { I18nText, IsoDateTime, OrganizationId, SessionId, EventId, Slug, TimeZoneName, Url } from './shared'
import type { AttachedDocument, AttachedImage } from './media'
import type { PublicEditionRow, PublicScheduleRow } from './views'
import type { PublicSessionSpeaker, SessionOrganization } from './programme/session'

/** `event.webinar_settings.provider`. */
export type WebinarProvider = 'zoom' | 'teams'

/**
 * `event.webinar_settings.teams_mode` : `gateway`, le site garde le lien de la
 * réunion et fait entrer par le jeton personnel ; `external`, l'inscription se
 * fait sur un formulaire Microsoft, hors du site.
 */
export type WebinarTeamsMode = 'gateway' | 'external'

/** Où la séance se tient et comment on s'y inscrit. Jamais le lien de la réunion. */
export interface WebinarPlatform {
  provider: WebinarProvider
  /** Nul pour Zoom. */
  teams_mode: WebinarTeamsMode | null
  /** Formulaire Microsoft, pour `external` seulement ; nul sinon. */
  external_registration_url: Url | null
}

/** Rythme du cycle, tiré de la règle de récurrence de `event.webinar_settings`. Le libellé se compose côté site. */
export type WebinarFrequency = 'weekly' | 'monthly' | 'quarterly'

export interface WebinarRecurrence {
  frequency: WebinarFrequency
  /** Jour ISO : 1 lundi … 7 dimanche. */
  weekday: number
  /** Rang du jour dans le mois (1 à 4, -1 le dernier) ; nul en hebdomadaire. */
  week_of_month: number | null
  /** Heure locale de début et de fin, « 14:00 ». */
  local_start: string
  local_end: string
  timezone: TimeZoneName
}

/** Ce que la page d'une séance sait de son cycle ; nul pour une réunion ponctuelle. */
export interface WebinarCycleRef {
  event_id: EventId
  slug: Slug
  title: I18nText
  /** Couleur du cycle (hexadécimale) : bande de date, frise, accents. Nulle : bleu nuit. */
  color: string | null
}

/** Partenaire du cycle (`event.webinar_partners`), pris dans l'annuaire des organisations. */
export interface WebinarPartner {
  organization_id: OrganizationId
  name: string
  acronym: string | null
  logo: AttachedImage | null
  /** Ce que fait le partenaire : « Finance le programme ». Nul : rien sous le nom. */
  role: I18nText | null
}

/** Une personne repérable d'une séance à l'autre : la clé publique sert au filtre `?avec=`. */
export interface WebinarPersonRef {
  /** Clé publique stable, sans l'identifiant de la personne : « mariam-toure ». */
  person_key: Slug
  display_name: string
  avatar: AttachedImage | null
}

/**
 * Une séance dans une liste (prochaines séances, « À venir » d'un cycle).
 * `availability = planned` : occurrence calculée par `event.webinar_occurrences()`
 * sans page publiée ; ni lien, ni inscription.
 */
export interface WebinarSessionCard {
  /** Nul pour une occurrence prévue. */
  session_id: SessionId | null
  /** Slug de la séance ; nul pour une occurrence prévue. */
  slug: Slug | null
  /** Slug de l'événement qui porte la séance : le cycle, ou la réunion ponctuelle. */
  event_slug: Slug
  /** Nul pour une réunion ponctuelle. */
  cycle_title: I18nText | null
  title: I18nText
  /** `programme.sessions.summary`. */
  subtitle: I18nText | null
  starts_at: IsoDateTime
  ends_at: IsoDateTime
  timezone: TimeZoneName
  availability: 'open' | 'planned'
  platform: WebinarPlatform
  /** Panel annoncé ; vide tant qu'il se constitue. */
  speakers: WebinarPersonRef[]
}

/** Une carte de cycle de la liste `/webinaires`. */
export interface WebinarCycleCard {
  event_id: EventId
  slug: Slug
  title: I18nText
  /** Une ligne : « Adaptation au changement climatique dans l'espace francophone. » */
  tagline: I18nText | null
  cover: AttachedImage | null
  color: string | null
  recurrence: WebinarRecurrence | null
  next_session: WebinarSessionCard | null
  replay_count: number
}

/** `GET /webinars` : seulement les cycles marqués `is_listed`, et les réunions ponctuelles à venir. */
export interface WebinarListPage {
  /** Séances ouvertes et occurrences prévues, tous cycles et réunions ponctuelles confondus, par date. */
  upcoming: WebinarSessionCard[]
  cycles: WebinarCycleCard[]
}

/** Une case de la frise du cycle, de la grille de l'année et des séances voisines. */
export interface WebinarTimelineItem {
  /** Nul pour une occurrence prévue (pas de page). */
  session_id: SessionId | null
  slug: Slug | null
  /** Titre court de la frise : « Santé publique ». */
  short_title: I18nText
  title: I18nText
  starts_at: IsoDateTime
  ends_at: IsoDateTime
  timezone: TimeZoneName
  /** `programme.webinar_session_pages.series_number` ; nul pour une séance pilote. */
  series_number: number | null
  has_replay: boolean
}

/** Une vignette de la médiathèque. */
export interface WebinarReplayCard {
  session_id: SessionId
  slug: Slug
  title: I18nText
  starts_at: IsoDateTime
  timezone: TimeZoneName
  series_number: number | null
  /** Couverture de la séance ; à défaut, la vignette YouTube (`youtube_id`). */
  thumbnail: AttachedImage | null
  youtube_id: string | null
  duration_seconds: number | null
  has_documents: boolean
  speakers: WebinarPersonRef[]
}

/** `GET /webinars/{slug}` : la page d'un cycle. */
export interface WebinarCyclePage {
  cycle: WebinarCycleRef & {
    tagline: I18nText | null
    /** « À propos du cycle », texte riche. */
    about: I18nText | null
    banner: AttachedImage | null
    recurrence: WebinarRecurrence | null
    platform: WebinarPlatform
  }
  figures: {
    /** Séances tenues. */
    session_count: number
    first_session_at: IsoDateTime | null
    /** Présents cumulés (`analytics.webinar_cycle_stats`). */
    participant_count: number
    country_count: number
  }
  /** La prochaine séance ouverte, en tête ; nulle entre deux saisons. */
  next_session: WebinarSessionCard | null
  /** Pays des panélistes de la prochaine séance. */
  next_session_country_count: number
  /** Après la prochaine : séances ouvertes et occurrences prévues, par date. */
  upcoming: WebinarSessionCard[]
  /** Toutes les séances, passées et prévues, par date : grille de l'année. */
  timeline: WebinarTimelineItem[]
  /** Replays, du plus récent au plus ancien. */
  replays: WebinarReplayCard[]
  partners: WebinarPartner[]
}

/** Un thème du « Contenu et axes thématiques » (`programme.webinar_session_themes`). */
export interface WebinarTheme {
  title: I18nText
  description: I18nText | null
}

/** Le contenu propre d'une séance de webinaire (`programme.webinar_session_pages`). */
export interface WebinarSessionContent {
  /** Libellé d'édition au-dessus du titre : « Sociétés et communautés ». */
  edition_label: I18nText | null
  /** « Série n° 4 » ; nul pour une séance pilote ou une réunion ponctuelle. */
  series_number: number | null
  general_objective: I18nText | null
  specific_objectives: I18nText[]
  /** Public cible propre, à défaut celui du cycle : résolu par l'API. */
  target_audience: I18nText[]
  themes: WebinarTheme[]
}

/** Intervenant d'une séance : la forme des activités, plus de quoi le suivre dans le cycle. */
export type WebinarSpeaker = PublicSessionSpeaker & {
  person_key: Slug
  /** Séances du même cycle où la personne intervient, celle-ci comprise. */
  cycle_session_count: number
}

/** La séance voisine dans le cycle. */
export interface WebinarSessionLink {
  /** Nul pour une occurrence prévue : la carte ne mène nulle part. */
  slug: Slug | null
  title: I18nText
  starts_at: IsoDateTime
  timezone: TimeZoneName
  registration_open: boolean
}

/** Replay d'une séance (`live.streams kind='replay'`) : YouTube par `embed_id`, ou fichier de la médiathèque. */
export type WebinarReplay =
  | { source: 'youtube'; youtube_id: string; duration_seconds: number | null }
  | { source: 'file'; url: Url; mime_type: string; duration_seconds: number | null }

/** `GET /webinars/{slug}/sessions/{session}` : la page d'une séance. */
export interface WebinarSessionPage {
  /** L'événement du cycle ou de la réunion ponctuelle, sous la forme des éditions (photo, fuseau). */
  edition: PublicEditionRow
  /** Nul pour une réunion ponctuelle. */
  cycle: WebinarCycleRef | null
  /** `summary` = sous-titre, `language_codes` = langues de la séance. */
  session: PublicScheduleRow
  /** `programme.sessions.description` : le contexte, texte riche. */
  context: I18nText | null
  content: WebinarSessionContent
  platform: WebinarPlatform
  speakers: WebinarSpeaker[]
  /** Rôle `partner` de `session_organizations`. */
  partners: SessionOrganization[]
  /** Présentations des panélistes, publiées avec le replay. */
  documents: AttachedDocument[]
  replay: WebinarReplay | null
  previous: WebinarSessionLink | null
  next: WebinarSessionLink | null
  /** Frise du cycle ; vide pour une réunion ponctuelle. */
  timeline: WebinarTimelineItem[]
}
