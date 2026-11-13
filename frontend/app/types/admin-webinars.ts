/**
 * BACK-OFFICE DES WEBINAIRES : les formes que l'API sert (13/11/2026).
 *
 * Écrit avant l'API, servi depuis le 13/11 ; `mocks/admin-webinars.ts` ne sert
 * plus qu'aux tests et au travail hors ligne. Plan et
 * représentation : `docs/progression/ecrans/webinaires.md`. Maquette :
 * `docs/maquettes/webinaires/back-office.html`.
 *
 * Un webinaire est un `event.events` : un cycle (`event_series.kind =
 * 'webinar_series'`, plusieurs séances) ou un ponctuel (série partagée
 * `webinaires_ponctuels`, `kind = 'standalone'`, une seule séance). Une séance
 * est une `programme.sessions` sans proposition. Toutes les routes exigent
 * `event.webinar.manage` (portée `global` ou `webinars`) et refusent un
 * événement qui n'est pas un webinaire (404, indiscernable d'un inexistant).
 *
 * ROUTES (toutes sous `/admin`) :
 *   GET    /webinars                                  → WebinarListScreen
 *   POST   /webinars                                  CreateWebinarPayload → WebinarCreated
 *   POST   /webinars/preview                          WebinarSchedule → WebinarOccurrence[] (aperçu, sans événement)
 *   GET    /webinars/{event_id}                       → WebinarDetail
 *   PATCH  /webinars/{event_id}                       UpdateWebinarPayload → WebinarDetail
 *   GET    /webinars/{event_id}/occurrences           → WebinarOccurrence[]
 *   POST   /webinars/{event_id}/occurrences/{original_date}/restore → WebinarSessionRow
 *   GET    /webinars/{event_id}/sessions              → WebinarSessionRow[]
 *   POST   /webinars/{event_id}/sessions              AddWebinarSessionPayload → WebinarSessionRow
 *   GET    /webinars/{event_id}/speakers              → WebinarSpeakerGroup[]
 *   GET    /webinars/{event_id}/registrants           ?filter&q&page → WebinarCyclePeoplePage
 *   GET    /webinars/{event_id}/registrants.csv       → WebinarCsvExport (CSV en JSON : BOM UTF-8, point-virgule)
 *   GET    /webinars/{event_id}/stats                 → WebinarCycleStats
 *   GET    /webinar-sessions/{session_id}             → WebinarSessionDetail
 *   PATCH  /webinar-sessions/{session_id}/schedule    RescheduleWebinarSessionPayload → WebinarSessionRow
 *   POST   /webinar-sessions/{session_id}/withdraw    → WebinarSessionRow
 *   GET    /webinar-sessions/{session_id}/content     → WebinarSessionContent
 *   PUT    /webinar-sessions/{session_id}/content     WebinarSessionContentPayload → WebinarSessionContent
 *   GET    /webinar-sessions/{session_id}/speakers    → WebinarSpeaker[]
 *   POST   /webinar-sessions/{session_id}/speakers    AddWebinarSpeakerPayload → WebinarSpeaker
 *   PATCH  /webinar-sessions/{session_id}/speakers/{speaker_id} UpdateWebinarSpeakerPayload → WebinarSpeaker
 *   DELETE /webinar-sessions/{session_id}/speakers/{speaker_id}
 *   PUT    /webinar-sessions/{session_id}/speakers/order { speaker_ids } → WebinarSpeaker[]
 *   GET    /webinar-speakers/candidates               ?q → WebinarSpeakerCandidate[]
 *   GET    /webinar-sessions/{session_id}/registrants ?filter&q&page → WebinarRegistrantPage
 *   GET    /webinar-sessions/{session_id}/registrants.csv → WebinarCsvExport
 *   POST   /webinar-sessions/{session_id}/registrants/{registration_id}/resend ResendToRegistrantPayload → { sent }
 *   GET    /webinar-sessions/{session_id}/stats       → WebinarSessionStats
 *   PUT    /sessions/{session_id}/meeting/teams       TeamsMeetingPayload → WebinarSessionConnection
 *   POST   /sessions/{session_id}/attendance          TeamsAttendanceImport → AttendanceImportResult
 * Réutilisées : `POST /admin/sessions/{session_id}/meeting` (création ou relance
 * Zoom), `/meeting/push`, `/meeting/host` (celles de la régie),
 * `GET|POST /admin/mailings` (courriels de l'événement du webinaire).
 */
import type { ParticipationMode, EventStatus } from '~/types/event/edition'
import type { AttachedImage } from '~/types/media'
import type { SpeakerRole } from '~/types/programme/proposal'
import type {
  AssetId,
  EventId,
  I18nText,
  IsoDate,
  IsoDateTime,
  OrganizationId,
  PersonId,
  RegistrationId,
  SessionId,
  Slug,
  TaxonomyTermCode,
  TimeZoneName,
  Url,
  Uuid,
} from '~/types/shared'

// ---------------------------------------------------------------------------
// Vocabulaire
// ---------------------------------------------------------------------------

export type WebinarKind = 'cycle' | 'standalone'
/** `event.webinar_settings.provider`. */
export type WebinarProvider = 'zoom' | 'teams'
/** `event.webinar_settings.teams_mode` : inscription sur le ePavillon (lien Teams caché) ou formulaire externe. */
export type TeamsRegistrationMode = 'gateway' | 'external'
export type ZoomFormat = 'meeting' | 'webinar'
/** ISO 8601 (`extract(isodow)`) : 1 = lundi, 7 = dimanche. */
export type IsoWeekday = 1 | 2 | 3 | 4 | 5 | 6 | 7
/** `month_rank` : le n-ième jour du mois ; « le dernier » est `monthly_last_weekday`. */
export type MonthRank = 1 | 2 | 3 | 4

/**
 * Ce que l'écran montre d'une séance, déduit par l'API de son statut, de ses
 * dates et du calendrier : `held` tenue, `next` la prochaine, `upcoming` à venir,
 * `postponed` déplacée (violet, arbitrée), `draft` sans titre ni inscription
 * ouverte, `removed` produite par la règle puis retirée, `cancelled` annulée.
 */
export type WebinarSessionPhase = 'held' | 'next' | 'upcoming' | 'postponed' | 'draft' | 'removed' | 'cancelled'

// ---------------------------------------------------------------------------
// Calendrier
// ---------------------------------------------------------------------------

/** `event.webinar_settings.recurrence_kind`. Un ponctuel est `dates` à une date. */
export type RecurrenceKind = 'weekly' | 'monthly_last_weekday' | 'monthly_nth_weekday' | 'dates'

/**
 * La règle, colonne pour colonne (`event.webinar_settings`, `ck_webinar_settings_rule`).
 * Dates : jours civils du fuseau du webinaire. La fin d'une règle périodique se
 * donne par `last_date` ou par `occurrence_count`.
 */
export interface WebinarRecurrence {
  kind: RecurrenceKind
  weekday: IsoWeekday | null
  week_interval: number
  month_rank: MonthRank | null
  first_date: IsoDate | null
  last_date: IsoDate | null
  occurrence_count: number | null
  dates: IsoDate[]
}

export interface WebinarSchedule {
  rule: WebinarRecurrence
  /** `local_start_time`, « HH:MM » dans `timezone` (celui de l'événement) : l'heure d'été ne la déplace pas. */
  local_start: string
  duration_minutes: number
  timezone: TimeZoneName
}

/**
 * Une ligne de `event.webinar_occurrences(event_id)` : la règle et ses exceptions
 * (`event.webinar_date_exceptions`). Une date retirée reste, sans instants ni rang.
 * L'aperçu de la création lit la même règle par `POST /admin/webinars/preview`
 * (`event.webinar_rule_occurrences`), sans exception ni séance.
 */
export interface WebinarOccurrence {
  sequence_number: number | null
  original_date: IsoDate
  local_date: IsoDate
  starts_at: IsoDateTime | null
  ends_at: IsoDateTime | null
  is_moved: boolean
  is_removed: boolean
}

// ---------------------------------------------------------------------------
// Connexion
// ---------------------------------------------------------------------------

/** Colonnes de connexion de `event.webinar_settings` (`ck_webinar_settings_teams`). */
export type WebinarConnectionSettings =
  | {
      provider: 'zoom'
      zoom_format: ZoomFormat
      records_to_cloud: boolean
    }
  | {
      provider: 'teams'
      teams_mode: TeamsRegistrationMode
      /** `teams_join_url` : par défaut des séances ; jamais rendu au public en `gateway`. */
      teams_join_url: Url | null
      /** `teams_registration_url` : obligatoire en `external`. */
      teams_registration_url: Url | null
    }

/** État Zoom d'une séance, du point de vue de la file de synchronisation. */
export type ZoomSyncState = 'synced' | 'queued' | 'failed' | 'ended' | 'missing'

export type WebinarSessionConnection =
  | {
      provider: 'zoom'
      sync: ZoomSyncState
      meeting_number: string | null
      checked_at: IsoDateTime | null
      /** Modification en file ou en échec : le début demandé, et quand. */
      requested_start: IsoDateTime | null
      requested_at: IsoDateTime | null
      /** Ce que Zoom indique encore, en échec : la séance peut y revenir. */
      remote_start: IsoDateTime | null
      attempts: number
      last_attempt_at: IsoDateTime | null
      failure_detail: string | null
      ended_at: IsoDateTime | null
      links: { sent: number; delivered: number; failed: number }
      reminders: IsoDateTime[]
    }
  | {
      provider: 'teams'
      teams_mode: TeamsRegistrationMode
      /** Montré au back-office seulement ; jamais au public en `gateway`. */
      teams_join_url: Url | null
      teams_registration_url: Url | null
      links_sent: number
      /** Personnes passées par la page de connexion du ePavillon : n'est pas une présence. */
      joined_page: number
    }

/** `PUT /admin/sessions/{id}/meeting/teams`. */
export interface TeamsMeetingPayload {
  teams_join_url: Url | null
}

// ---------------------------------------------------------------------------
// Liste
// ---------------------------------------------------------------------------

export type WebinarAlertKind =
  | 'meeting_failed'
  | 'meeting_queued'
  | 'attendance_report_missing'
  | 'links_failed'
  | 'speaker_photo_missing'
  | 'speaker_link_pending'

export interface WebinarAlert {
  kind: WebinarAlertKind
  event_id: EventId
  session_id: SessionId | null
  webinar_title: I18nText
  session_starts_at: IsoDateTime | null
  timezone: TimeZoneName
  /** Nombre concerné (liens refusés, séances en file), 1 sinon. */
  count: number
  /** Nom de la personne visée (photo manquante). */
  person_name: string | null
  at: IsoDateTime | null
}

export interface WebinarListRow {
  event_id: EventId
  kind: WebinarKind
  slug: Slug
  title: I18nText
  status: EventStatus
  is_listed: boolean
  timezone: TimeZoneName
  provider: WebinarProvider
  teams_mode: TeamsRegistrationMode | null
  /** Cycle seulement. */
  rule: WebinarRecurrence | null
  local_start: string
  session_count: number
  /** La prochaine séance, ou la dernière pour un webinaire terminé. */
  focus_session: {
    session_id: SessionId
    starts_at: IsoDateTime
    title: I18nText | null
    registrations: number
  } | null
  /** Une marque par séance, dans l'ordre : la frise de la liste. */
  timeline: WebinarSessionPhase[]
  /** État Zoom le plus grave parmi les séances à venir. */
  meeting_sync: ZoomSyncState | null
  registrations_total: number
  people_total: number
  attended_total: number | null
  attendance_report_missing: number
  replay_published: boolean
  ends_at: IsoDateTime
}

export interface WebinarListScreen {
  rows: WebinarListRow[]
  alerts: WebinarAlert[]
  /** Fuseau de l'horloge du bandeau (celui de l'IFDD). */
  timezone: TimeZoneName
}

// ---------------------------------------------------------------------------
// Création
// ---------------------------------------------------------------------------

export interface CreateWebinarPayload {
  kind: WebinarKind
  title: I18nText
  schedule: WebinarSchedule
  /** Dates de la règle retirées dès la création : `webinar_date_exceptions` à `new_date` nul. */
  removed_dates: IsoDate[]
  connection: WebinarConnectionSettings
  /** `waitlist_enabled` : liste d'attente au-delà de `capacity`. */
  waitlist_enabled: boolean
  /** Pose les règles de rappel (`programme.reminder_rules`) la veille et une heure avant. */
  with_reminders: boolean
}

export interface WebinarCreated {
  event_id: EventId
  kind: WebinarKind
  session_count: number
  /** Zoom : la création des réunions part en file. */
  meetings_queued: number
}

// ---------------------------------------------------------------------------
// Espace d'un webinaire
// ---------------------------------------------------------------------------

/** `event.webinar_partners` ; rôle : terme de `track_partner_role`. */
export interface WebinarPartner {
  organization_id: OrganizationId
  name: string
  acronym: string | null
  logo: AttachedImage | null
  role_code: TaxonomyTermCode
  sort_order: number
}

export interface WebinarPartnerRole {
  code: TaxonomyTermCode
  label: I18nText
}

export interface WebinarShareLink {
  /** Valeur de `?via=`, terme de `referral_source`. */
  code: string
  label: I18nText
}

/** Journal des échanges avec Zoom, pour le cycle ou une séance. */
export interface WebinarSyncEntry {
  id: Uuid
  at: IsoDateTime
  kind: 'checked' | 'created' | 'moved' | 'queued' | 'failed' | 'ended' | 'recording' | 'removed'
  /** Paramètres du libellé (date de séance, nombre). */
  session_starts_at: IsoDateTime | null
  count: number | null
  actor_name: string | null
  notified: number | null
}

export interface WebinarDetail {
  event_id: EventId
  kind: WebinarKind
  slug: Slug
  public_url: Url
  title: I18nText
  subtitle: I18nText | null
  status: EventStatus
  is_listed: boolean
  timezone: TimeZoneName
  schedule: WebinarSchedule
  connection: WebinarConnectionSettings
  capacity: number | null
  waitlist_enabled: boolean
  /** `registration_closes_before_minutes` ; nul : au début de la séance. */
  registration_closes_before_minutes: number | null
  /** Genre, tranche d'âge, situation professionnelle (formulaire `webinar_default`). */
  asks_profile: boolean
  auto_publish_replay: boolean
  /** Rattachée en `banner` à l'événement (32:9). */
  banner: AttachedImage | null
  /** `events.participation_mode`. */
  format: ParticipationMode
  /** `event.webinar_settings.target_audiences` : repris par chaque séance qui n'a pas les siens. */
  target_audiences: I18nText[]
  partners: WebinarPartner[]
  partner_roles: WebinarPartnerRole[]
  share_links: WebinarShareLink[]
  counts: {
    sessions: number
    held: number
    removed: number
    speakers: number
    registrations: number
    people: number
    failed_mailings: number
    /** Champs de contenu sans leur anglais. */
    missing_translations: number
  }
  /** Ponctuel : sa séance unique. Cycle : la prochaine, ou nulle. */
  focus_session_id: SessionId | null
  alerts: WebinarAlert[]
  journal: WebinarSyncEntry[]
}

/** `PATCH /admin/webinars/{id}` : seuls les champs présents changent. */
export interface UpdateWebinarPayload {
  title?: I18nText
  subtitle?: I18nText | null
  slug?: Slug
  is_listed?: boolean
  /** `announced` publie, `draft` retire. */
  status?: EventStatus
  /** Change la règle : émet `event.webinar.scheduled`, les séances futures sont recalées. */
  schedule?: WebinarSchedule
  connection?: WebinarConnectionSettings
  capacity?: number | null
  waitlist_enabled?: boolean
  registration_closes_before_minutes?: number | null
  asks_profile?: boolean
  auto_publish_replay?: boolean
  /** Déposé par `MediaImageField` ; rattaché en `banner` à l'événement. Nul : retiré. */
  banner_asset_id?: AssetId | null
  format?: ParticipationMode
  target_audiences?: I18nText[]
  /** Liste complète, dans l'ordre (`sort_order`). */
  partners?: { organization_id: OrganizationId; role_code: TaxonomyTermCode }[]
}

// ---------------------------------------------------------------------------
// Séances
// ---------------------------------------------------------------------------

export interface WebinarSessionRow {
  session_id: SessionId
  /** Rang dans le cycle, 1 pour la première ; nul pour une séance retirée. */
  rank: number | null
  local_date: IsoDate
  starts_at: IsoDateTime
  ends_at: IsoDateTime
  title: I18nText | null
  phase: WebinarSessionPhase
  provider: WebinarProvider
  meeting_sync: ZoomSyncState | null
  registrations: number
  present: number | null
  /** Déplacée : d'où elle vient. */
  moved_from: IsoDateTime | null
  speakers: number
  speaker_links_pending: number
  links_failed: number
  attendance_report_missing: boolean
  replay_published: boolean
  registrations_open: boolean
}

export interface AddWebinarSessionPayload {
  local_date: IsoDate
  local_start: string
}

export interface RescheduleWebinarSessionPayload {
  local_date: IsoDate
  local_start: string
  notify_registrants: boolean
}

// ---------------------------------------------------------------------------
// Une séance
// ---------------------------------------------------------------------------

export type AttendanceState = 'measured' | 'report_missing' | 'automatic_pending' | 'after_meeting'

export interface AttendanceReportSummary {
  imported_at: IsoDateTime
  imported_by: string | null
  file_name: string | null
  rows_read: number
  matched: number
  walk_ins: number
  ignored: number
}

export interface WebinarAttendanceSummary {
  state: AttendanceState
  source: 'zoom' | 'teams_report' | null
  present: number | null
  registrants: number
  average_minutes: number | null
  duration_minutes: number
  peak: { count: number; at: IsoDateTime } | null
  replay_views: number | null
  report: AttendanceReportSummary | null
}

export interface WebinarSpeakerPreview {
  speaker_id: Uuid
  display_name: string
  role: SpeakerRole
  photo: AttachedImage | null
}

export interface WebinarSessionDetail {
  session_id: SessionId
  event_id: EventId
  webinar_kind: WebinarKind
  webinar_title: I18nText
  timezone: TimeZoneName
  rank: number | null
  session_count: number
  previous_session_id: SessionId | null
  next_session_id: SessionId | null
  title: I18nText | null
  starts_at: IsoDateTime
  ends_at: IsoDateTime
  phase: WebinarSessionPhase
  capacity: number | null
  registrations: number
  connection: WebinarSessionConnection
  attendance: WebinarAttendanceSummary
  replay: { state: 'none' | 'pending' | 'published'; published_at: IsoDateTime | null; absentees_notified: number | null }
  speakers: WebinarSpeakerPreview[]
  journal: WebinarSyncEntry[]
}

/** Un axe thématique : `programme.webinar_session_themes` (titre, une phrase). */
export interface WebinarTheme {
  title: I18nText
  body: I18nText | null
}

/** Contenu de la page publique d'une séance (`programme.sessions` + `webinar_session_pages`). */
export interface WebinarSessionContent {
  /** `sessions.title`. */
  title: I18nText | null
  /** `sessions.summary`. */
  subtitle: I18nText | null
  /** Titre court de la frise du cycle. */
  short_title: I18nText | null
  /** Au-dessus du titre (« Finance climat »). */
  edition_label: I18nText | null
  /** Proposé d'office : le rang dans le cycle. */
  series_number: number | null
  /** Rattachée en `banner` à la séance. */
  banner: AttachedImage | null
  /** Reprise du webinaire quand la séance n'a pas d'image propre. */
  inherited_banner: AttachedImage | null
  /** `sessions.format`. */
  format: ParticipationMode
  /** `language_codes` (`fr`, `en`), au moins un. */
  language_codes: string[]
  /** `sessions.description`. */
  context: I18nText | null
  general_objective: I18nText | null
  specific_objectives: I18nText[]
  themes: WebinarTheme[]
  /** Nul : repris du webinaire. */
  target_audiences: I18nText[] | null
  inherited_target_audiences: I18nText[]
  /** Ceux du webinaire (`event.webinar_partners`), en lecture. */
  partners: WebinarPartner[]
}

export interface WebinarSessionContentPayload {
  title: I18nText | null
  subtitle: I18nText | null
  short_title: I18nText | null
  edition_label: I18nText | null
  series_number: number | null
  banner_asset_id: AssetId | null
  format: ParticipationMode
  language_codes: string[]
  context: I18nText | null
  general_objective: I18nText | null
  specific_objectives: I18nText[]
  themes: WebinarTheme[]
  target_audiences: I18nText[] | null
}

// ---------------------------------------------------------------------------
// Panélistes
// ---------------------------------------------------------------------------

export interface WebinarSpeaker {
  speaker_id: Uuid
  person_id: PersonId | null
  display_name: string
  position: I18nText | null
  organization_name: string | null
  country_name: I18nText | null
  biography: I18nText | null
  photo: AttachedImage | null
  role: SpeakerRole
  sort_order: number
  /** Zoom : lien de panéliste envoyé ou non ; Teams : sans objet. */
  link_state: 'sent' | 'pending' | 'not_applicable'
  /** Ses autres séances, pour « Aussi les 24 sept., 29 oct. ». */
  other_sessions: { session_id: SessionId; starts_at: IsoDateTime; webinar_title: I18nText }[]
}

export interface WebinarSpeakerGroup {
  session_id: SessionId
  starts_at: IsoDateTime
  title: I18nText | null
  provider: WebinarProvider
  speakers: WebinarSpeaker[]
}

/** Une personne déjà invitée, dans ce webinaire ou un autre. */
export interface WebinarSpeakerCandidate {
  candidate_id: Uuid
  display_name: string
  position: I18nText | null
  organization_name: string | null
  country_name: I18nText | null
  photo: AttachedImage | null
  last_seen: { webinar_title: I18nText; starts_at: IsoDateTime } | null
}

export type AddWebinarSpeakerPayload = (
  | { source: 'existing'; candidate_id: Uuid }
  | {
      source: 'new'
      first_name: string
      last_name: string
      position: I18nText | null
      organization_name: string | null
      country_code: string | null
      biography: I18nText | null
      photo_asset_id: AssetId | null
    }
) & { role: SpeakerRole; send_link: boolean }

export interface UpdateWebinarSpeakerPayload {
  role?: SpeakerRole
  position?: I18nText | null
  organization_name?: string | null
  biography?: I18nText | null
  photo_asset_id?: AssetId | null
}

// ---------------------------------------------------------------------------
// Inscrits
// ---------------------------------------------------------------------------

export type RegistrantFilter =
  | 'all'
  | 'present'
  | 'absent'
  | 'link_failed'
  | 'returning'
  | 'waitlist'
  | 'joined_page'
  | 'no_click'
  | 'walk_in'

export type RegistrantLinkState = 'opened' | 'sent' | 'failed' | 'joined_page' | 'no_click'

export interface WebinarRegistrant {
  registration_id: RegistrationId
  name: string
  email: string
  organization: string | null
  country_name: I18nText | null
  registered_at: IsoDateTime
  /** Libellé du lien `?via=` ou de la réponse « Comment avez-vous connu… ». */
  origin: I18nText | null
  link_state: RegistrantLinkState
  link_error: string | null
  attendance: { state: 'present' | 'absent' | 'unknown' | 'upcoming'; minutes: number | null }
  /** `link` : renvoyer le lien personnel ; `replay` : envoyer le replay à un absent. */
  resend: 'link' | 'replay' | null
}

export interface WebinarRegistrantPage {
  total: number
  /** Les filtres qui ont un sens pour cette séance, dans l'ordre, avec leur compte. */
  filters: { key: RegistrantFilter; count: number }[]
  rows: WebinarRegistrant[]
  page: number
  per_page: number
  /** Teams `gateway` : la colonne parle du lien du ePavillon, pas d'un lien Zoom. */
  link_kind: 'zoom' | 'gateway'
  /** Teams `external` : les inscrits sont dans Microsoft Forms. */
  external: boolean
  capacity: number | null
  /** Places restantes, pour « il reste 88 places ». */
  remaining: number | null
}

export interface ResendToRegistrantPayload {
  what: 'link' | 'replay'
}

export type CyclePeopleFilter = 'all' | 'loyal' | 'single'
export type CycleMark = 'present' | 'absent' | 'unknown' | 'upcoming' | 'none'

export interface WebinarCyclePeoplePage {
  people: number
  registrations: number
  filters: { key: CyclePeopleFilter; count: number }[]
  /** Les colonnes : une par séance ouverte aux inscriptions. */
  sessions: { session_id: SessionId; starts_at: IsoDateTime }[]
  rows: {
    person_key: string
    name: string
    email: string
    organization: string | null
    country_name: I18nText | null
    marks: CycleMark[]
  }[]
  page: number
  per_page: number
}

// ---------------------------------------------------------------------------
// Présence Teams
// ---------------------------------------------------------------------------

/** Une ligne du rapport de présence Teams, lue dans le navigateur (`utils/teams-attendance.ts`). */
export interface TeamsAttendanceRow {
  name: string
  email: string | null
  role: 'organizer' | 'presenter' | 'attendee' | null
  first_join: IsoDateTime | null
  last_leave: IsoDateTime | null
  duration_seconds: number | null
}

export interface TeamsAttendanceImport {
  source: 'teams_report'
  file_name: string
  /** Début et fin de la réunion d'après le résumé du rapport, s'il les donne. */
  meeting_started_at: IsoDateTime | null
  meeting_ended_at: IsoDateTime | null
  rows: TeamsAttendanceRow[]
}

export type AttendanceImportResult = AttendanceReportSummary

// ---------------------------------------------------------------------------
// Statistiques
// ---------------------------------------------------------------------------

/** Une part : `code` stable (code ISO, terme de taxonomie), `kind` pour « non renseigné » et « autres ». */
export interface WebinarStatSlice {
  code: string
  label: I18nText
  count: number
  kind: 'value' | 'unknown' | 'others'
}

export interface WebinarOrganizationStat {
  name: string
  /** « Sénégal ; 3 dénominations regroupées ». */
  hint: string | null
  /** Cycle : personnes ; séance : inscrits. */
  first: number
  /** Cycle : inscriptions ; séance : présents (nul si inconnu). */
  second: number | null
}

export interface WebinarProfileStats {
  respondents: number
  gender: WebinarStatSlice[]
  age_range: WebinarStatSlice[]
  professional_status: WebinarStatSlice[]
  countries: WebinarStatSlice[]
  country_count: number
  regions: WebinarStatSlice[]
  /** Nulle pour un ponctuel à formulaire externe : l'origine reste inconnue. */
  origins: WebinarStatSlice[] | null
  organizations: WebinarOrganizationStat[]
}

/** Inscriptions cumulées avant une séance ; `day` = jours avant J (0 = le jour J, négatif avant). */
export interface WebinarPaceSeries {
  session_id: SessionId
  starts_at: IsoDateTime
  /** Vrai pour la séance dont les inscriptions courent encore. */
  is_current: boolean
  points: { day: number; cumulative: number }[]
}

export interface WebinarCycleSessionStat {
  session_id: SessionId
  rank: number
  starts_at: IsoDateTime
  provider: WebinarProvider
  phase: WebinarSessionPhase
  /** Nul : inscriptions pas encore ouvertes. */
  registrations: number | null
  /** Nul : présence inconnue (Teams sans rapport) ou à venir. */
  present: number | null
  average_minutes: number | null
  replay_views: number | null
}

export interface WebinarCycleStats {
  people: number
  registrations: number
  country_count: number
  oif_member_countries: number
  /** Taux de la dernière séance mesurée, et laquelle. */
  last_measured: { session_id: SessionId; starts_at: IsoDateTime; rate: number; average_minutes: number; duration_minutes: number } | null
  replay_views: number
  replays_published: number
  /** Avance (ou retard) d'inscriptions de la séance en cours sur la précédente au même stade. */
  lead_vs_previous: number | null
  sessions: WebinarCycleSessionStat[]
  pace: WebinarPaceSeries[]
  loyalty: { one: number; two: number; three_plus: number }
  /** Parmi les inscrits de la prochaine séance, ceux déjà venus. */
  returning_next: { registrations: number; returning: number } | null
  profile: WebinarProfileStats
  replay_absentee_views: number | null
}

export interface WebinarSessionStats {
  phase: WebinarSessionPhase
  provider: WebinarProvider
  timezone: TimeZoneName
  registrations: number
  capacity: number | null
  /** Nul tant que la présence est inconnue. */
  present: number | null
  walk_ins: number | null
  average_minutes: number | null
  duration_minutes: number
  /** Teams ne le donne pas : nul. */
  peak: { count: number; at: IsoDateTime } | null
  replay_views: number | null
  replay_absentee_views: number | null
  returning: number
  questions: number
  lead_vs_previous: number | null
  days_left: number | null
  /** Personnes connectées minute par minute (Zoom seulement). */
  connections: { at: IsoDateTime; count: number }[] | null
  duration_buckets: WebinarStatSlice[] | null
  pace: { day: number; cumulative: number }[]
  /** Envois qui ont déclenché des inscriptions. */
  pace_marks: { day: number; label: string }[]
  presence_by_status: { label: I18nText; present: number; total: number }[] | null
  profile: WebinarProfileStats
  /** Ponctuel à formulaire externe : rien à compter sur le ePavillon. */
  external_registration: boolean
}

/** Un CSV prêt à télécharger, tel que la route `.csv` le sert. */
export interface WebinarCsvExport {
  file_name: string
  content: string
}
