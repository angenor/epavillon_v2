//! Les inscrits d'une séance et les personnes d'un cycle, pour le back-office
//! et ses exports. Présent : `joined_at` posé ou statut `attended`, comme dans
//! `analytics.webinar_*_stats`.

use kernel::error::Result;
use serde_json::Value;
use sqlx::PgExecutor;
use uuid::Uuid;

pub const PAR_PAGE: i64 = 50;

/// `WebinarRegistrantPage`. `filtre` : une clé de `RegistrantFilter` ;
/// `limite` nulle : toutes les lignes (export).
pub async fn de_la_seance<'e>(
    executor: impl PgExecutor<'e>,
    session_id: Uuid,
    filtre: &str,
    q: &str,
    page: i32,
    limite: Option<i64>,
) -> Result<Option<Value>> {
    let p = sqlx::query_scalar!(
        r#"WITH s AS (
               SELECT se.*, w.provider, w.teams_mode, se.ends_at < now() AS tenue,
                      EXISTS (SELECT 1 FROM programme.registrations x
                               WHERE x.session_id = se.id AND x.joined_at IS NOT NULL) AS presence_connue,
                      EXISTS (SELECT 1 FROM live.streams ls
                               WHERE ls.session_id = se.id AND ls.status <> 'cancelled'
                                 AND (ls.kind = 'replay' OR ls.replay_url IS NOT NULL)) AS a_replay
                 FROM programme.sessions se
                 JOIN event.webinar_settings w ON w.event_id = se.event_id
                WHERE se.id = $1
           ),
           base AS (
               SELECT r.id, r.created_at, r.status, r.joined_at, r.attendance_minutes,
                      p.display_name AS nom, p.primary_email::text AS courriel,
                      COALESCE(NULLIF(btrim(r.answers ->> 'organization'), ''), o.legal_name) AS organisation,
                      c.name AS pays,
                      COALESCE(tv.label, td.label) AS origine,
                      (r.joined_at IS NOT NULL OR r.status = 'attended') AS present,
                      mp.sync_status::text AS sync, mp.last_error,
                      EXISTS (SELECT 1 FROM programme.registrations a
                                JOIN programme.sessions sa ON sa.id = a.session_id
                               WHERE a.person_id = r.person_id AND a.status <> 'cancelled'
                                 AND sa.event_id = s.event_id AND sa.starts_at < s.starts_at) AS revenant,
                      s.provider, s.tenue, s.presence_connue, s.a_replay
                 FROM s
                 JOIN programme.registrations r ON r.session_id = s.id AND r.status <> 'cancelled'
                 JOIN identity.people p ON p.id = r.person_id
                 LEFT JOIN org.organizations o ON o.id = r.organization_id
                 LEFT JOIN reference.countries c ON c.iso2 = upper(r.answers ->> 'country')
                 LEFT JOIN reference.taxonomy_terms tv
                        ON tv.taxonomy_code = 'referral_source' AND tv.code = r.acquisition_via
                 LEFT JOIN reference.taxonomy_terms td
                        ON td.taxonomy_code = 'referral_source' AND td.code = r.answers ->> 'referral_source'
                 LEFT JOIN LATERAL (
                     SELECT mp.sync_status, mp.last_error FROM live.meeting_participants mp
                       JOIN live.meetings m ON m.id = mp.meeting_id
                      WHERE m.session_id = s.id AND mp.registration_id = r.id
                      ORDER BY mp.created_at DESC LIMIT 1) mp ON true
           ),
           lignes AS (
               SELECT b.*,
                      CASE WHEN b.provider = 'zoom' THEN
                                CASE WHEN b.sync IN ('failed', 'abandoned') THEN 'failed'
                                     WHEN b.joined_at IS NOT NULL THEN 'opened'
                                     ELSE 'sent' END
                           WHEN b.joined_at IS NOT NULL THEN 'joined_page'
                           ELSE 'no_click' END AS lien,
                      CASE WHEN NOT b.tenue THEN 'upcoming'
                           WHEN b.present THEN 'present'
                           WHEN b.provider = 'zoom' OR b.presence_connue THEN 'absent'
                           ELSE 'unknown' END AS presence
                 FROM base b
           ),
           filtrees AS (
               SELECT l.* FROM lignes l
                WHERE CASE $2
                        WHEN 'present' THEN l.presence = 'present'
                        WHEN 'absent' THEN l.presence = 'absent'
                        WHEN 'link_failed' THEN l.lien = 'failed'
                        WHEN 'returning' THEN l.revenant
                        WHEN 'waitlist' THEN l.status = 'waitlisted'
                        WHEN 'joined_page' THEN l.lien = 'joined_page'
                        WHEN 'no_click' THEN l.lien = 'no_click'
                        WHEN 'walk_in' THEN false
                        ELSE true END
                  AND ($3 = '' OR platform.immutable_unaccent(lower(l.nom || ' ' || l.courriel || ' '
                                                                    || COALESCE(l.organisation, '')))
                                  LIKE '%' || platform.immutable_unaccent(lower($3)) || '%')
           )
           SELECT jsonb_build_object(
               'total', (SELECT count(*) FROM filtrees),
               'filters', (SELECT jsonb_agg(jsonb_build_object('key', f.k, 'count', f.n) ORDER BY f.o)
                             FROM (SELECT 'all' AS k, count(*) AS n, 1 AS o FROM lignes
                                   UNION ALL SELECT 'present', count(*) FILTER (WHERE presence = 'present'), 2
                                     FROM lignes WHERE (SELECT tenue FROM s)
                                   UNION ALL SELECT 'absent', count(*) FILTER (WHERE presence = 'absent'), 3
                                     FROM lignes WHERE (SELECT tenue FROM s)
                                   UNION ALL SELECT 'link_failed', count(*) FILTER (WHERE lien = 'failed'), 4
                                     FROM lignes WHERE (SELECT provider = 'zoom' AND NOT tenue FROM s)
                                   UNION ALL SELECT 'returning', count(*) FILTER (WHERE revenant), 5 FROM lignes
                                   UNION ALL SELECT 'waitlist', count(*) FILTER (WHERE status = 'waitlisted'), 6
                                     FROM lignes WHERE (SELECT NOT tenue AND waitlist_enabled FROM s)
                                   UNION ALL SELECT 'joined_page', count(*) FILTER (WHERE lien = 'joined_page'), 7
                                     FROM lignes WHERE (SELECT provider = 'teams' FROM s)
                                   UNION ALL SELECT 'no_click', count(*) FILTER (WHERE lien = 'no_click'), 8
                                     FROM lignes WHERE (SELECT provider = 'teams' FROM s)) f),
               'rows', COALESCE((SELECT jsonb_agg(jsonb_build_object(
                           'registration_id', x.id, 'name', x.nom, 'email', x.courriel,
                           'organization', x.organisation, 'country_name', x.pays,
                           'registered_at', x.created_at, 'origin', x.origine,
                           'link_state', x.lien, 'link_error', x.last_error,
                           'attendance', jsonb_build_object('state', x.presence, 'minutes', x.attendance_minutes),
                           'resend', CASE WHEN x.presence = 'upcoming' THEN 'link'
                                          WHEN x.presence = 'absent' AND x.a_replay THEN 'replay' END)
                           ORDER BY x.created_at DESC)
                          FROM (SELECT * FROM filtrees ORDER BY created_at DESC
                                LIMIT $5 OFFSET CASE WHEN $5::bigint IS NULL THEN 0 ELSE ($4 - 1) * $5 END) x),
                         '[]'::jsonb),
               'page', $4,
               'per_page', COALESCE($5, (SELECT count(*) FROM filtrees)),
               'link_kind', CASE WHEN (SELECT provider FROM s) = 'zoom' THEN 'zoom' ELSE 'gateway' END,
               'external', COALESCE((SELECT teams_mode = 'external' FROM s), false),
               'capacity', (SELECT capacity FROM s),
               'remaining', (SELECT GREATEST(s.capacity - (SELECT count(*) FROM lignes
                                                           WHERE status NOT IN ('waitlisted', 'cancelled')), 0)
                               FROM s)) AS "page!"
            WHERE EXISTS (SELECT 1 FROM s)"#,
        session_id,
        filtre,
        q,
        page,
        limite
    )
    .fetch_optional(executor)
    .await?;
    Ok(p)
}

/// `WebinarCyclePeoplePage` : une ligne par personne, une marque par séance publiée.
pub async fn du_cycle<'e>(
    executor: impl PgExecutor<'e>,
    event_id: Uuid,
    filtre: &str,
    q: &str,
    page: i32,
    limite: Option<i64>,
) -> Result<Value> {
    let p = sqlx::query_scalar!(
        r#"WITH w AS (SELECT * FROM event.webinar_settings WHERE event_id = $1),
           cols AS (
               SELECT s.id, s.starts_at, s.ends_at,
                      EXISTS (SELECT 1 FROM programme.registrations x
                               WHERE x.session_id = s.id AND x.joined_at IS NOT NULL) AS presence_connue
                 FROM programme.sessions s
                WHERE s.event_id = $1 AND s.status <> 'cancelled' AND s.published_at IS NOT NULL
           ),
           regs AS (
               SELECT r.* FROM programme.registrations r
                 JOIN cols c ON c.id = r.session_id
                WHERE r.status <> 'cancelled'
           ),
           pers AS (
               SELECT r.person_id, count(*) AS n,
                      (array_agg(r.answers ORDER BY r.created_at DESC))[1] AS answers,
                      (array_agg(r.organization_id ORDER BY r.created_at DESC))[1] AS org
                 FROM regs r GROUP BY r.person_id
           ),
           lignes AS (
               SELECT pe.*, p.display_name AS nom, p.primary_email::text AS courriel,
                      COALESCE(NULLIF(btrim(pe.answers ->> 'organization'), ''), o.legal_name) AS organisation,
                      c.name AS pays
                 FROM pers pe
                 JOIN identity.people p ON p.id = pe.person_id
                 LEFT JOIN org.organizations o ON o.id = pe.org
                 LEFT JOIN reference.countries c ON c.iso2 = upper(pe.answers ->> 'country')
           ),
           filtrees AS (
               SELECT l.* FROM lignes l
                WHERE CASE $2 WHEN 'loyal' THEN l.n >= 2 WHEN 'single' THEN l.n = 1 ELSE true END
                  AND ($3 = '' OR platform.immutable_unaccent(lower(l.nom || ' ' || l.courriel || ' '
                                                                    || COALESCE(l.organisation, '')))
                                  LIKE '%' || platform.immutable_unaccent(lower($3)) || '%')
           )
           SELECT jsonb_build_object(
               'people', (SELECT count(*) FROM pers),
               'registrations', (SELECT count(*) FROM regs),
               'filters', jsonb_build_array(
                   jsonb_build_object('key', 'all', 'count', (SELECT count(*) FROM pers)),
                   jsonb_build_object('key', 'loyal', 'count', (SELECT count(*) FROM pers WHERE n >= 2)),
                   jsonb_build_object('key', 'single', 'count', (SELECT count(*) FROM pers WHERE n = 1))),
               'sessions', COALESCE((SELECT jsonb_agg(jsonb_build_object('session_id', c.id, 'starts_at', c.starts_at)
                                                      ORDER BY c.starts_at) FROM cols c), '[]'::jsonb),
               'rows', COALESCE((SELECT jsonb_agg(jsonb_build_object(
                           'person_key', x.person_id, 'name', x.nom, 'email', x.courriel,
                           'organization', x.organisation, 'country_name', x.pays,
                           'marks', (SELECT COALESCE(jsonb_agg(
                                         CASE WHEN r.id IS NULL THEN 'none'
                                              WHEN c.ends_at >= now() THEN 'upcoming'
                                              WHEN r.joined_at IS NOT NULL OR r.status = 'attended' THEN 'present'
                                              WHEN (SELECT provider FROM w) = 'zoom' OR c.presence_connue THEN 'absent'
                                              ELSE 'unknown' END ORDER BY c.starts_at), '[]'::jsonb)
                                       FROM cols c
                                       LEFT JOIN regs r ON r.session_id = c.id AND r.person_id = x.person_id))
                           ORDER BY x.nom)
                          FROM (SELECT * FROM filtrees ORDER BY nom
                                LIMIT $5 OFFSET CASE WHEN $5::bigint IS NULL THEN 0 ELSE ($4 - 1) * $5 END) x),
                         '[]'::jsonb),
               'page', $4,
               'per_page', COALESCE($5, (SELECT count(*) FROM filtrees))) AS "page!""#,
        event_id,
        filtre,
        q,
        page,
        limite
    )
    .fetch_one(executor)
    .await?;
    Ok(p)
}
