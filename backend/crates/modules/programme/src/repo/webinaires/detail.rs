//! `WebinarSessionDetail` : l'écran d'une séance de webinaire en une lecture.
//! Réunion, présence importée et replay se lisent dans `live` (lecture seule) ;
//! les absents prévenus du replay, dans les travaux `engagement.notification_email`
//! de clé `replay:{séance}:…`.

use kernel::error::Result;
use serde_json::Value;
use sqlx::PgExecutor;
use uuid::Uuid;

pub async fn lire<'e>(executor: impl PgExecutor<'e>, session_id: Uuid) -> Result<Option<Value>> {
    let d = sqlx::query_scalar!(
        r#"WITH s AS (
               SELECT se.*, e.title AS titre_cycle, e.timezone::text AS fuseau,
                      COALESCE(sr.kind = 'webinar_series', false) AS est_cycle,
                      w.provider, w.teams_mode, w.teams_join_url AS lien_teams,
                      w.teams_registration_url, w.records_to_cloud,
                      se.ends_at < now() AS tenue,
                      (SELECT count(*) FROM programme.registrations r
                        WHERE r.session_id = se.id AND r.status <> 'cancelled') AS inscrits,
                      (SELECT count(*) FROM programme.registrations r
                        WHERE r.session_id = se.id AND r.status <> 'cancelled'
                          AND (r.joined_at IS NOT NULL OR r.status = 'attended')) AS presents,
                      (SELECT round(avg(r.attendance_minutes))::int FROM programme.registrations r
                        WHERE r.session_id = se.id AND r.status <> 'cancelled'
                          AND r.attendance_minutes IS NOT NULL) AS moyenne
                 FROM programme.sessions se
                 JOIN event.events e ON e.id = se.event_id
                 JOIN event.webinar_settings w ON w.event_id = se.event_id
                 LEFT JOIN event.event_series sr ON sr.id = e.series_id
                WHERE se.id = $1
           ),
           voisines AS (
               SELECT n.id, n.starts_at,
                      row_number() OVER (ORDER BY n.starts_at) AS rang,
                      lag(n.id) OVER (ORDER BY n.starts_at) AS avant,
                      lead(n.id) OVER (ORDER BY n.starts_at) AS apres
                 FROM programme.sessions n, s
                WHERE n.event_id = s.event_id AND (n.status <> 'cancelled' OR n.id = s.id)
           ),
           m AS (
               SELECT mt.* FROM live.meetings mt, s
                WHERE mt.session_id = s.id AND mt.status <> 'cancelled'
                ORDER BY mt.created_at DESC LIMIT 1
           ),
           replay AS (
               SELECT ls.* FROM live.streams ls, s
                WHERE ls.session_id = s.id AND ls.status <> 'cancelled'
                  AND (ls.kind = 'replay' OR ls.replay_url IS NOT NULL)
                ORDER BY ls.created_at DESC LIMIT 1
           )
           SELECT jsonb_build_object(
               'session_id', s.id,
               'event_id', s.event_id,
               'webinar_kind', CASE WHEN s.est_cycle THEN 'cycle' ELSE 'standalone' END,
               'webinar_title', s.titre_cycle,
               'timezone', s.fuseau,
               'rank', CASE WHEN s.status <> 'cancelled' THEN (SELECT v.rang FROM voisines v WHERE v.id = s.id) END,
               'session_count', (SELECT count(*) FROM programme.sessions n
                                  WHERE n.event_id = s.event_id AND n.status <> 'cancelled'),
               'previous_session_id', (SELECT v.avant FROM voisines v WHERE v.id = s.id),
               'next_session_id', (SELECT v.apres FROM voisines v WHERE v.id = s.id),
               'title', CASE WHEN s.published_at IS NULL AND s.title::jsonb = s.titre_cycle::jsonb
                             THEN NULL ELSE s.title END,
               'starts_at', s.starts_at,
               'ends_at', s.ends_at,
               'phase', CASE
                   WHEN s.status = 'cancelled' THEN
                        CASE WHEN EXISTS (SELECT 1 FROM event.webinar_date_exceptions x
                                           WHERE x.event_id = s.event_id AND x.new_date IS NULL
                                             AND to_char(x.original_date, 'YYYY-MM-DD') = s.slug::text)
                             THEN 'removed' ELSE 'cancelled' END
                   WHEN s.tenue THEN 'held'
                   WHEN s.id = (SELECT n.id FROM programme.sessions n
                                 WHERE n.event_id = s.event_id AND n.status <> 'cancelled' AND n.ends_at >= now()
                                 ORDER BY n.starts_at LIMIT 1) THEN 'next'
                   WHEN s.status = 'postponed' OR EXISTS (SELECT 1 FROM event.webinar_date_exceptions x
                                           WHERE x.event_id = s.event_id AND x.new_date IS NOT NULL
                                             AND to_char(x.original_date, 'YYYY-MM-DD') = s.slug::text)
                        THEN 'postponed'
                   WHEN s.published_at IS NULL THEN 'draft'
                   ELSE 'upcoming' END,
               'capacity', s.capacity,
               'registrations', s.inscrits,
               'connection', CASE WHEN s.provider = 'zoom' THEN jsonb_build_object(
                   'provider', 'zoom',
                   'sync', CASE WHEN (SELECT id FROM m) IS NULL THEN 'missing'
                                WHEN (SELECT status FROM m) = 'ended' THEN 'ended'
                                WHEN (SELECT status = 'failed' OR sync_status IN ('failed', 'abandoned') FROM m) THEN 'failed'
                                WHEN (SELECT sync_status IN ('pending', 'in_progress') FROM m) THEN 'queued'
                                ELSE 'synced' END,
                   'meeting_number', (SELECT external_id FROM m),
                   'checked_at', (SELECT last_synced_at FROM m),
                   'requested_start', (SELECT scheduled_start_at FROM m
                                        WHERE sync_status IN ('pending', 'in_progress', 'failed', 'abandoned')),
                   'requested_at', (SELECT updated_at FROM m
                                     WHERE sync_status IN ('pending', 'in_progress', 'failed', 'abandoned')),
                   'remote_start', NULL,
                   'attempts', COALESCE((SELECT sync_attempts FROM m), 0),
                   'last_attempt_at', (SELECT last_synced_at FROM m),
                   'failure_detail', (SELECT last_sync_error FROM m),
                   'ended_at', (SELECT actual_end_at FROM m),
                   'links', jsonb_build_object(
                       'sent', (SELECT count(*) FROM live.meeting_participants mp, m
                                 WHERE mp.meeting_id = m.id AND mp.personal_join_url IS NOT NULL),
                       'delivered', (SELECT count(*) FROM live.meeting_participants mp, m
                                      WHERE mp.meeting_id = m.id AND mp.sync_status = 'synced'),
                       'failed', (SELECT count(*) FROM live.meeting_participants mp, m
                                   WHERE mp.meeting_id = m.id AND mp.sync_status IN ('failed', 'abandoned'))),
                   'reminders', '[]'::jsonb)
                 ELSE jsonb_build_object(
                   'provider', 'teams',
                   'teams_mode', s.teams_mode,
                   'teams_join_url', COALESCE((SELECT join_url FROM m), s.lien_teams),
                   'teams_registration_url', s.teams_registration_url,
                   'links_sent', CASE WHEN s.teams_mode = 'gateway' THEN s.inscrits ELSE 0 END,
                   'joined_page', (SELECT count(*) FROM programme.registrations r
                                    WHERE r.session_id = s.id AND r.joined_at IS NOT NULL)) END,
               'attendance', jsonb_build_object(
                   'state', CASE WHEN NOT s.tenue THEN 'after_meeting'
                                 WHEN s.presents > 0 THEN 'measured'
                                 WHEN s.provider = 'teams' THEN 'report_missing'
                                 ELSE 'automatic_pending' END,
                   'source', CASE WHEN s.tenue AND s.presents > 0 THEN
                                  CASE WHEN s.provider = 'zoom' THEN 'zoom' ELSE 'teams_report' END END,
                   'present', CASE WHEN s.tenue AND s.presents > 0 THEN s.presents END,
                   'registrants', s.inscrits,
                   'average_minutes', CASE WHEN s.tenue THEN s.moyenne END,
                   'duration_minutes', (extract(epoch FROM s.ends_at - s.starts_at) / 60)::int,
                   'peak', NULL,
                   'replay_views', NULL,
                   'report', (SELECT provider_payload -> 'attendance_report' FROM m)),
               'replay', jsonb_build_object(
                   'state', CASE WHEN EXISTS (SELECT 1 FROM replay) THEN 'published'
                                 WHEN s.tenue AND s.provider = 'zoom' AND s.records_to_cloud THEN 'pending'
                                 ELSE 'none' END,
                   'published_at', (SELECT COALESCE(replay_available_at, created_at) FROM replay),
                   'absentees_notified', CASE WHEN EXISTS (SELECT 1 FROM replay) THEN
                       (SELECT count(*) FROM platform.jobs j
                         WHERE j.task = 'engagement.notification_email'
                           AND j.idempotency_key LIKE 'replay:' || s.id::text || ':%'
                           AND j.status <> 'cancelled') END),
               'speakers', COALESCE((SELECT jsonb_agg(jsonb_build_object(
                               'speaker_id', sp.id,
                               'display_name', COALESCE(p.display_name, btrim(sp.first_name || ' ' || sp.last_name)),
                               'role', sp.role,
                               'photo', COALESCE(media.attached_image('programme', 'session_speakers', sp.id, 'avatar'),
                                                 media.attached_image('identity', 'people', sp.person_id, 'avatar')))
                               ORDER BY sp.sort_order, sp.created_at)
                             FROM programme.session_speakers sp
                             LEFT JOIN identity.people p ON p.id = sp.person_id
                            WHERE sp.session_id = s.id), '[]'::jsonb),
               'journal', '[]'::jsonb) AS "detail!"
             FROM s"#,
        session_id
    )
    .fetch_optional(executor)
    .await?;
    Ok(d)
}
