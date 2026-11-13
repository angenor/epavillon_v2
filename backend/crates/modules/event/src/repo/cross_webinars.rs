//! Lectures hors du schéma `event` pour le back-office des webinaires : les
//! séances (`programme`), leurs réunions (`live`), les organisations partenaires
//! (`org`) et les images (`media`). Question de ce module : « où en est ce
//! webinaire ? ». **Aucune écriture.**
//!
//! La phase d'une séance (`WebinarSessionPhase`) suit une définition commune aux
//! modules event, programme et analytics : une séance née de la règle porte pour
//! adresse sa date d'origine (`YYYY-MM-DD`), clé de `event.webinar_date_exceptions`.

use kernel::error::Result;
use serde_json::Value;
use sqlx::PgExecutor;
use time::Date;
use uuid::Uuid;

/// Les lignes de la liste et leurs alertes. `event_id` nul : tous les webinaires.
pub async fn liste<'e>(
    executor: impl PgExecutor<'e>,
    event_id: Option<Uuid>,
) -> Result<(Value, Value)> {
    let l = sqlx::query!(
        r#"WITH w AS (
               SELECT e.id, e.slug::text AS slug, e.title, e.status::text AS statut,
                      e.timezone::text AS fuseau, e.ends_at, ws.*,
                      COALESCE(sr.kind = 'webinar_series', false) AS est_cycle
                 FROM event.webinar_settings ws
                 JOIN event.events e ON e.id = ws.event_id
                 LEFT JOIN event.event_series sr ON sr.id = e.series_id
                WHERE $1::uuid IS NULL OR e.id = $1
           ),
           se AS (
               SELECT s.id, s.event_id, s.starts_at, s.ends_at, s.title, s.status,
                      w.provider,
                      CASE
                        WHEN s.status = 'cancelled' THEN
                             CASE WHEN EXISTS (SELECT 1 FROM event.webinar_date_exceptions x
                                                WHERE x.event_id = s.event_id AND x.new_date IS NULL
                                                  AND to_char(x.original_date, 'YYYY-MM-DD') = s.slug::text)
                                  THEN 'removed' ELSE 'cancelled' END
                        WHEN s.ends_at < now() THEN 'held'
                        WHEN s.id = (SELECT n.id FROM programme.sessions n
                                      WHERE n.event_id = s.event_id AND n.status <> 'cancelled'
                                        AND n.ends_at >= now()
                                      ORDER BY n.starts_at LIMIT 1) THEN 'next'
                        WHEN s.status = 'postponed' OR EXISTS (SELECT 1 FROM event.webinar_date_exceptions x
                                                WHERE x.event_id = s.event_id AND x.new_date IS NOT NULL
                                                  AND to_char(x.original_date, 'YYYY-MM-DD') = s.slug::text)
                             THEN 'postponed'
                        WHEN s.published_at IS NULL THEN 'draft'
                        ELSE 'upcoming'
                      END AS phase,
                      (SELECT count(*) FROM programme.registrations r
                        WHERE r.session_id = s.id AND r.status <> 'cancelled') AS inscrits,
                      (SELECT count(*) FROM programme.registrations r
                        WHERE r.session_id = s.id AND r.status <> 'cancelled'
                          AND (r.joined_at IS NOT NULL OR r.status = 'attended')) AS presents,
                      CASE WHEN w.provider = 'zoom' THEN
                           (SELECT CASE WHEN m.status = 'ended' THEN 'ended'
                                        WHEN m.status = 'failed' OR m.sync_status IN ('failed', 'abandoned') THEN 'failed'
                                        WHEN m.sync_status IN ('pending', 'in_progress') THEN 'queued'
                                        ELSE 'synced' END
                              FROM live.meetings m
                             WHERE m.session_id = s.id AND m.status <> 'cancelled'
                             ORDER BY m.created_at DESC LIMIT 1)
                      END AS reunion
                 FROM programme.sessions s
                 JOIN w ON w.id = s.event_id
           ),
           sync AS (
               SELECT se.*, CASE WHEN se.provider = 'zoom' AND se.status <> 'cancelled' AND se.ends_at >= now()
                                 THEN COALESCE(se.reunion, 'missing') END AS etat
                 FROM se
           ),
           alertes AS (
               SELECT jsonb_build_object('kind', CASE s.etat WHEN 'failed' THEN 'meeting_failed' ELSE 'meeting_queued' END,
                                         'event_id', w.id, 'session_id', s.id, 'webinar_title', w.title,
                                         'session_starts_at', s.starts_at, 'timezone', w.fuseau,
                                         'count', 1, 'person_name', NULL, 'at', NULL) AS a, s.starts_at AS quand
                 FROM sync s JOIN w ON w.id = s.event_id
                WHERE s.etat IN ('failed', 'queued')
               UNION ALL
               SELECT jsonb_build_object('kind', 'attendance_report_missing', 'event_id', w.id,
                                         'session_id', s.id, 'webinar_title', w.title,
                                         'session_starts_at', s.starts_at, 'timezone', w.fuseau,
                                         'count', 1, 'person_name', NULL, 'at', s.ends_at), s.starts_at
                 FROM se s JOIN w ON w.id = s.event_id
                WHERE s.provider = 'teams' AND s.phase = 'held' AND s.presents = 0 AND s.inscrits > 0
               UNION ALL
               SELECT jsonb_build_object('kind', 'speaker_photo_missing', 'event_id', w.id,
                                         'session_id', s.id, 'webinar_title', w.title,
                                         'session_starts_at', s.starts_at, 'timezone', w.fuseau,
                                         'count', 1,
                                         'person_name', COALESCE(p.display_name, btrim(sp.first_name || ' ' || sp.last_name)),
                                         'at', NULL), s.starts_at
                 FROM se s
                 JOIN w ON w.id = s.event_id
                 JOIN programme.session_speakers sp ON sp.session_id = s.id
                 LEFT JOIN identity.people p ON p.id = sp.person_id
                WHERE s.status <> 'cancelled' AND s.ends_at >= now()
                  AND media.attached_image('programme', 'session_speakers', sp.id, 'avatar') IS NULL
                  AND (sp.person_id IS NULL
                       OR media.attached_image('identity', 'people', sp.person_id, 'avatar') IS NULL)
           )
           SELECT
             COALESCE((SELECT jsonb_agg(jsonb_build_object(
                 'event_id', w.id,
                 'kind', CASE WHEN w.est_cycle THEN 'cycle' ELSE 'standalone' END,
                 'slug', w.slug,
                 'title', w.title,
                 'status', w.statut,
                 'is_listed', w.is_listed,
                 'timezone', w.fuseau,
                 'provider', w.provider,
                 'teams_mode', w.teams_mode,
                 'rule', CASE WHEN w.est_cycle THEN jsonb_build_object(
                             'kind', w.recurrence_kind, 'weekday', w.weekday,
                             'week_interval', w.week_interval, 'month_rank', w.month_rank,
                             'first_date', w.first_date, 'last_date', w.last_date,
                             'occurrence_count', w.occurrence_count, 'dates', to_jsonb(w.dates)) END,
                 'local_start', to_char(w.local_start_time, 'HH24:MI'),
                 'session_count', (SELECT count(*) FROM se WHERE se.event_id = w.id AND se.status <> 'cancelled'),
                 'focus_session', (SELECT jsonb_build_object('session_id', se.id, 'starts_at', se.starts_at,
                                                             'title', se.title, 'registrations', se.inscrits)
                                     FROM se WHERE se.event_id = w.id AND se.status <> 'cancelled'
                                    ORDER BY (se.ends_at >= now()) DESC,
                                             CASE WHEN se.ends_at >= now() THEN se.starts_at END,
                                             se.starts_at DESC
                                    LIMIT 1),
                 'timeline', COALESCE((SELECT jsonb_agg(se.phase ORDER BY se.starts_at)
                                         FROM se WHERE se.event_id = w.id), '[]'::jsonb),
                 'meeting_sync', (SELECT s.etat FROM sync s WHERE s.event_id = w.id AND s.etat IS NOT NULL
                                   ORDER BY array_position(ARRAY['failed', 'queued', 'missing', 'synced', 'ended'], s.etat)
                                   LIMIT 1),
                 'registrations_total', (SELECT COALESCE(sum(se.inscrits), 0) FROM se WHERE se.event_id = w.id),
                 'people_total', (SELECT count(DISTINCT r.person_id) FROM programme.registrations r
                                    JOIN programme.sessions s ON s.id = r.session_id
                                   WHERE s.event_id = w.id AND r.status <> 'cancelled'),
                 'attended_total', (SELECT sum(se.presents) FROM se
                                     WHERE se.event_id = w.id AND se.phase = 'held'),
                 'attendance_report_missing', (SELECT count(*) FROM se
                                                WHERE se.event_id = w.id AND se.provider = 'teams'
                                                  AND se.phase = 'held' AND se.presents = 0 AND se.inscrits > 0),
                 'replay_published', EXISTS (SELECT 1 FROM live.streams ls
                                              JOIN programme.sessions s ON s.id = ls.session_id
                                             WHERE s.event_id = w.id AND ls.status <> 'cancelled'
                                               AND (ls.kind = 'replay' OR ls.replay_url IS NOT NULL)),
                 'ends_at', w.ends_at
               ) ORDER BY w.ends_at < now(), w.ends_at) FROM w), '[]'::jsonb) AS "lignes!",
             COALESCE((SELECT jsonb_agg(a ORDER BY quand) FROM alertes), '[]'::jsonb) AS "alertes!""#,
        event_id
    )
    .fetch_one(executor)
    .await?;
    Ok((l.lignes, l.alertes))
}

/// Le détail d'un webinaire, sans `public_url` ni `alerts` (posés par le service).
pub async fn detail<'e>(executor: impl PgExecutor<'e>, event_id: Uuid) -> Result<Option<Value>> {
    let d = sqlx::query_scalar!(
        r#"SELECT jsonb_build_object(
               'event_id', e.id,
               'kind', CASE WHEN sr.kind = 'webinar_series' THEN 'cycle' ELSE 'standalone' END,
               'slug', e.slug,
               'title', e.title,
               'subtitle', w.subtitle,
               'status', e.status,
               'is_listed', w.is_listed,
               'timezone', e.timezone,
               'schedule', jsonb_build_object(
                   'rule', jsonb_build_object(
                       'kind', w.recurrence_kind, 'weekday', w.weekday,
                       'week_interval', w.week_interval, 'month_rank', w.month_rank,
                       'first_date', w.first_date, 'last_date', w.last_date,
                       'occurrence_count', w.occurrence_count, 'dates', to_jsonb(w.dates)),
                   'local_start', to_char(w.local_start_time, 'HH24:MI'),
                   'duration_minutes', w.duration_minutes,
                   'timezone', e.timezone),
               'connection', CASE WHEN w.provider = 'zoom'
                   THEN jsonb_build_object('provider', 'zoom', 'zoom_format', w.zoom_format,
                                           'records_to_cloud', w.records_to_cloud)
                   ELSE jsonb_build_object('provider', 'teams', 'teams_mode', w.teams_mode,
                                           'teams_join_url', w.teams_join_url,
                                           'teams_registration_url', w.teams_registration_url) END,
               'capacity', w.capacity,
               'waitlist_enabled', w.waitlist_enabled,
               'registration_closes_before_minutes', w.registration_closes_before_minutes,
               'asks_profile', w.asks_profile,
               'auto_publish_replay', w.auto_publish_replay,
               'banner', media.attached_image('event', 'events', e.id, 'banner'),
               'format', e.participation_mode,
               'target_audiences', to_jsonb(w.target_audiences),
               'partners', COALESCE((SELECT jsonb_agg(jsonb_build_object(
                               'organization_id', o.id, 'name', o.legal_name, 'acronym', o.acronym,
                               'logo', media.attached_image('org', 'organizations', o.id, 'logo'),
                               'role_code', t.code, 'sort_order', p.sort_order)
                               ORDER BY p.sort_order, o.legal_name)
                             FROM event.webinar_partners p
                             JOIN org.organizations o ON o.id = p.organization_id
                             JOIN reference.taxonomy_terms t ON t.id = p.role_term_id
                            WHERE p.event_id = e.id), '[]'::jsonb),
               'partner_roles', COALESCE((SELECT jsonb_agg(jsonb_build_object('code', t.code, 'label', t.label)
                                                           ORDER BY t.sort_order)
                                            FROM reference.taxonomy_terms t
                                           WHERE t.taxonomy_code = 'track_partner_role' AND t.is_active), '[]'::jsonb),
               'share_links', COALESCE((SELECT jsonb_agg(jsonb_build_object('code', t.code, 'label', t.label)
                                                         ORDER BY t.sort_order)
                                          FROM reference.taxonomy_terms t
                                         WHERE t.taxonomy_code = 'referral_source' AND t.is_active), '[]'::jsonb),
               'counts', jsonb_build_object(
                   'sessions', (SELECT count(*) FROM programme.sessions s
                                 WHERE s.event_id = e.id AND s.status <> 'cancelled'),
                   'held', (SELECT count(*) FROM programme.sessions s
                             WHERE s.event_id = e.id AND s.status <> 'cancelled' AND s.ends_at < now()),
                   'removed', (SELECT count(*) FROM event.webinar_occurrences(e.id) o WHERE o.is_removed),
                   'speakers', (SELECT count(DISTINCT COALESCE(sp.person_id::text,
                                                               lower(sp.first_name || ' ' || sp.last_name)))
                                  FROM programme.session_speakers sp
                                  JOIN programme.sessions s ON s.id = sp.session_id
                                 WHERE s.event_id = e.id AND s.status <> 'cancelled'),
                   'registrations', (SELECT count(*) FROM programme.registrations r
                                       JOIN programme.sessions s ON s.id = r.session_id
                                      WHERE s.event_id = e.id AND r.status <> 'cancelled'),
                   'people', (SELECT count(DISTINCT r.person_id) FROM programme.registrations r
                                JOIN programme.sessions s ON s.id = r.session_id
                               WHERE s.event_id = e.id AND r.status <> 'cancelled'),
                   'failed_mailings', 0,
                   'missing_translations',
                       (CASE WHEN e.title::jsonb ? 'en' THEN 0 ELSE 1 END)
                     + (CASE WHEN w.subtitle IS NULL OR w.subtitle::jsonb ? 'en' THEN 0 ELSE 1 END)
                     + (SELECT count(*) FROM programme.sessions s
                         WHERE s.event_id = e.id AND s.status <> 'cancelled' AND s.published_at IS NOT NULL
                           AND NOT (s.title::jsonb ? 'en'))),
               'focus_session_id', (SELECT s.id FROM programme.sessions s
                                     WHERE s.event_id = e.id AND s.status <> 'cancelled'
                                     ORDER BY (s.ends_at >= now()) DESC,
                                              CASE WHEN s.ends_at >= now() THEN s.starts_at END,
                                              s.starts_at DESC
                                     LIMIT 1),
               'journal', '[]'::jsonb) AS "detail!"
             FROM event.events e
             JOIN event.webinar_settings w ON w.event_id = e.id
             LEFT JOIN event.event_series sr ON sr.id = e.series_id
            WHERE e.id = $1"#,
        event_id
    )
    .fetch_optional(executor)
    .await?;
    Ok(d)
}

/// La séance née de cette date de la règle, sous la forme `WebinarSessionRow`,
/// avec les instants que la règle lui donne désormais. Nulle : pas encore créée.
pub async fn ligne_de_seance<'e>(
    executor: impl PgExecutor<'e>,
    event_id: Uuid,
    date_origine: Date,
) -> Result<Option<Value>> {
    let l = sqlx::query_scalar!(
        r#"SELECT jsonb_build_object(
               'session_id', s.id,
               'rank', o.sequence_number,
               'local_date', o.local_date,
               'starts_at', COALESCE(o.starts_at, s.starts_at),
               'ends_at', COALESCE(o.ends_at, s.ends_at),
               'title', s.title,
               'phase', CASE WHEN o.is_removed THEN 'removed'
                             WHEN o.is_moved THEN 'postponed'
                             WHEN s.published_at IS NULL THEN 'draft'
                             ELSE 'upcoming' END,
               'provider', w.provider,
               'meeting_sync', NULL,
               'registrations', (SELECT count(*) FROM programme.registrations r
                                  WHERE r.session_id = s.id AND r.status <> 'cancelled'),
               'present', NULL,
               'moved_from', NULL,
               'speakers', (SELECT count(*) FROM programme.session_speakers sp WHERE sp.session_id = s.id),
               'speaker_links_pending', 0,
               'links_failed', 0,
               'attendance_report_missing', false,
               'replay_published', false,
               'registrations_open', s.published_at IS NOT NULL AND NOT o.is_removed) AS "ligne!"
             FROM programme.sessions s
             JOIN event.webinar_settings w ON w.event_id = s.event_id
             JOIN event.webinar_occurrences($1) o ON o.original_date = $2
            WHERE s.event_id = $1 AND s.slug::text = to_char($2::date, 'YYYY-MM-DD')"#,
        event_id,
        date_origine
    )
    .fetch_optional(executor)
    .await?;
    Ok(l)
}
