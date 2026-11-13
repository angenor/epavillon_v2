//! Les pages publiques des webinaires (`types/webinar.ts`). Publicité : celle
//! de `event.v_public_editions` (ni brouillon, ni annulé) ; la liste ne montre
//! que les webinaires `is_listed`. Une séance ouverte est publiée ; une
//! occurrence de la règle sans séance publiée est « prévue », sans lien.
//!
//! Le modèle n'a ni couleur de cycle, ni rôle d'image ou de document sur une
//! séance : `color` vaut nul, `thumbnail` et `documents` sont vides.

use kernel::error::Result;
use serde_json::Value;
use sqlx::PgExecutor;
use uuid::Uuid;

/// Cartes de séances à venir, ouvertes et prévues, par date. `event_id` nul :
/// tous les webinaires listés.
pub async fn cartes<'e>(
    executor: impl PgExecutor<'e>,
    event_id: Option<Uuid>,
    limite: i64,
) -> Result<Vec<Value>> {
    let lignes = sqlx::query_scalar!(
        r#"WITH w AS (
               SELECT ws.provider, ws.teams_mode, ws.teams_registration_url, ws.subtitle,
                      e.id AS eid, e.slug::text AS eslug, e.title AS etitle, e.timezone::text AS tz,
                      COALESCE(sr.kind = 'webinar_series', false) AS est_cycle
                 FROM event.webinar_settings ws
                 JOIN event.events e ON e.id = ws.event_id
                 LEFT JOIN event.event_series sr ON sr.id = e.series_id
                WHERE EXISTS (SELECT 1 FROM event.v_public_editions v WHERE v.id = e.id)
                  AND (($1::uuid IS NULL AND ws.is_listed) OR e.id = $1)
           ),
           c AS (
               SELECT s.id, s.slug::text AS slug, w.eslug, w.etitle, w.est_cycle, w.provider, w.teams_mode,
                      w.teams_registration_url, s.title, s.summary, s.starts_at, s.ends_at, w.tz,
                      'open' AS dispo
                 FROM programme.sessions s JOIN w ON w.eid = s.event_id
                WHERE s.published_at IS NOT NULL AND s.status <> 'cancelled' AND s.ends_at >= now()
               UNION ALL
               SELECT NULL, NULL, w.eslug, w.etitle, w.est_cycle, w.provider, w.teams_mode,
                      w.teams_registration_url, w.etitle, w.subtitle, o.starts_at, o.ends_at, w.tz,
                      'planned'
                 FROM w CROSS JOIN LATERAL event.webinar_occurrences(w.eid) o
                WHERE NOT o.is_removed AND o.starts_at >= now()
                  AND NOT EXISTS (SELECT 1 FROM programme.sessions s
                                   WHERE s.event_id = w.eid AND s.published_at IS NOT NULL
                                     AND s.slug::text = to_char(o.original_date, 'YYYY-MM-DD'))
           )
           SELECT jsonb_build_object(
                      'session_id', c.id, 'slug', c.slug, 'event_slug', c.eslug,
                      'cycle_title', CASE WHEN c.est_cycle THEN c.etitle END,
                      'title', c.title, 'subtitle', c.summary,
                      'starts_at', c.starts_at, 'ends_at', c.ends_at, 'timezone', c.tz,
                      'availability', c.dispo,
                      'platform', jsonb_build_object(
                          'provider', c.provider,
                          'teams_mode', CASE WHEN c.provider = 'teams' THEN c.teams_mode END,
                          'external_registration_url', CASE WHEN c.teams_mode = 'external'
                                                            THEN c.teams_registration_url END),
                      'speakers', COALESCE((SELECT jsonb_agg(jsonb_build_object(
                                      'person_key', platform.slugify(n.nom), 'display_name', n.nom,
                                      'avatar', n.photo) ORDER BY n.sort_order)
                                    FROM (SELECT sp.sort_order,
                                                 COALESCE(p.display_name, btrim(sp.first_name || ' ' || sp.last_name)) AS nom,
                                                 COALESCE(media.attached_image('programme', 'session_speakers', sp.id, 'avatar'),
                                                          media.attached_image('identity', 'people', sp.person_id, 'avatar')) AS photo
                                            FROM programme.session_speakers sp
                                            LEFT JOIN identity.people p ON p.id = sp.person_id
                                           WHERE sp.session_id = c.id AND sp.is_listed) n), '[]'::jsonb)
                  ) AS "carte!"
             FROM c
            ORDER BY c.starts_at
            LIMIT $2"#,
        event_id,
        limite
    )
    .fetch_all(executor)
    .await?;
    Ok(lignes)
}

/// Les cartes des cycles listés, sans leur prochaine séance (posée par le service).
pub async fn cycles<'e>(executor: impl PgExecutor<'e>) -> Result<Vec<(Uuid, Value)>> {
    let lignes = sqlx::query!(
        r#"SELECT e.id AS "id!", jsonb_build_object(
                      'event_id', e.id, 'slug', e.slug, 'title', e.title, 'tagline', w.subtitle,
                      'cover', media.attached_image('event', 'events', e.id, 'cover'),
                      'color', NULL,
                      'recurrence', CASE WHEN w.recurrence_kind = 'dates' THEN NULL ELSE jsonb_build_object(
                          'frequency', CASE WHEN w.recurrence_kind = 'weekly' THEN 'weekly' ELSE 'monthly' END,
                          'weekday', w.weekday,
                          'week_of_month', CASE w.recurrence_kind WHEN 'monthly_last_weekday' THEN -1
                                                                  WHEN 'monthly_nth_weekday' THEN w.month_rank END,
                          'local_start', to_char(w.local_start_time, 'HH24:MI'),
                          'local_end', to_char(w.local_start_time + make_interval(mins => w.duration_minutes), 'HH24:MI'),
                          'timezone', e.timezone) END,
                      'next_session', NULL,
                      'replay_count', (SELECT count(DISTINCT ls.session_id) FROM live.streams ls
                                         JOIN programme.sessions s ON s.id = ls.session_id
                                        WHERE s.event_id = e.id AND s.published_at IS NOT NULL
                                          AND ls.status <> 'cancelled'
                                          AND (ls.kind = 'replay' OR ls.replay_url IS NOT NULL))
                  ) AS "carte!"
             FROM event.webinar_settings w
             JOIN event.events e ON e.id = w.event_id
             JOIN event.event_series sr ON sr.id = e.series_id AND sr.kind = 'webinar_series'
            WHERE w.is_listed AND EXISTS (SELECT 1 FROM event.v_public_editions v WHERE v.id = e.id)
            ORDER BY e.ends_at DESC"#
    )
    .fetch_all(executor)
    .await?;
    Ok(lignes.into_iter().map(|l| (l.id, l.carte)).collect())
}

/// L'édition publique d'un webinaire par son adresse : cycle ou ponctuel.
pub async fn webinaire_public<'e>(
    executor: impl PgExecutor<'e>,
    slug: &str,
) -> Result<Option<(Uuid, bool)>> {
    let l = sqlx::query!(
        r#"SELECT e.id AS "id!", COALESCE(sr.kind = 'webinar_series', false) AS "cycle!"
             FROM event.events e
             JOIN event.webinar_settings w ON w.event_id = e.id
             LEFT JOIN event.event_series sr ON sr.id = e.series_id
            WHERE e.slug::text = $1
              AND EXISTS (SELECT 1 FROM event.v_public_editions v WHERE v.id = e.id)"#,
        slug
    )
    .fetch_optional(executor)
    .await?;
    Ok(l.map(|l| (l.id, l.cycle)))
}

/// Le cycle, ses chiffres et ses partenaires (`WebinarCyclePage` sans les listes).
pub async fn cycle<'e>(executor: impl PgExecutor<'e>, event_id: Uuid) -> Result<Value> {
    let c = sqlx::query_scalar!(
        r#"WITH tenues AS (
               SELECT s.id, s.starts_at FROM programme.sessions s
                WHERE s.event_id = $1 AND s.status <> 'cancelled' AND s.ends_at < now()
                  AND s.published_at IS NOT NULL
           ),
           prochaine AS (
               SELECT s.id FROM programme.sessions s
                WHERE s.event_id = $1 AND s.status <> 'cancelled' AND s.ends_at >= now()
                  AND s.published_at IS NOT NULL
                ORDER BY s.starts_at LIMIT 1
           )
           SELECT jsonb_build_object(
               'cycle', jsonb_build_object(
                   'event_id', e.id, 'slug', e.slug, 'title', e.title, 'color', NULL,
                   -- Nulle tant qu'elle ne fait que reprendre le titre (création) : le site masque le bloc.
                   'tagline', w.subtitle,
                   'about', CASE WHEN e.description::jsonb <> e.title::jsonb THEN e.description END,
                   'banner', media.attached_image('event', 'events', e.id, 'banner'),
                   'recurrence', CASE WHEN w.recurrence_kind = 'dates' THEN NULL ELSE jsonb_build_object(
                       'frequency', CASE WHEN w.recurrence_kind = 'weekly' THEN 'weekly' ELSE 'monthly' END,
                       'weekday', w.weekday,
                       'week_of_month', CASE w.recurrence_kind WHEN 'monthly_last_weekday' THEN -1
                                                               WHEN 'monthly_nth_weekday' THEN w.month_rank END,
                       'local_start', to_char(w.local_start_time, 'HH24:MI'),
                       'local_end', to_char(w.local_start_time + make_interval(mins => w.duration_minutes), 'HH24:MI'),
                       'timezone', e.timezone) END,
                   'platform', jsonb_build_object(
                       'provider', w.provider,
                       'teams_mode', CASE WHEN w.provider = 'teams' THEN w.teams_mode END,
                       'external_registration_url', CASE WHEN w.teams_mode = 'external'
                                                         THEN w.teams_registration_url END)),
               'figures', jsonb_build_object(
                   'session_count', (SELECT count(*) FROM tenues),
                   'first_session_at', (SELECT min(starts_at) FROM tenues),
                   'participant_count', (SELECT count(*) FROM programme.registrations r
                                          WHERE r.session_id IN (SELECT id FROM tenues)
                                            AND r.status <> 'cancelled'
                                            AND (r.joined_at IS NOT NULL OR r.status = 'attended')),
                   'country_count', (SELECT count(DISTINCT upper(r.answers ->> 'country'))
                                       FROM programme.registrations r
                                      WHERE r.session_id IN (SELECT id FROM tenues)
                                        AND r.status <> 'cancelled' AND r.answers ->> 'country' IS NOT NULL)),
               'next_session_country_count', (SELECT count(DISTINCT sp.country_id)
                                                FROM programme.session_speakers sp
                                               WHERE sp.session_id = (SELECT id FROM prochaine)
                                                 AND sp.is_listed),
               'partners', COALESCE((SELECT jsonb_agg(jsonb_build_object(
                               'organization_id', o.id, 'name', o.legal_name, 'acronym', o.acronym,
                               'logo', media.attached_image('org', 'organizations', o.id, 'logo'),
                               'role', t.label) ORDER BY p.sort_order, o.legal_name)
                             FROM event.webinar_partners p
                             JOIN org.organizations o ON o.id = p.organization_id
                             JOIN reference.taxonomy_terms t ON t.id = p.role_term_id
                            WHERE p.event_id = e.id), '[]'::jsonb)) AS "cycle!"
             FROM event.events e
             JOIN event.webinar_settings w ON w.event_id = e.id
            WHERE e.id = $1"#,
        event_id
    )
    .fetch_one(executor)
    .await?;
    Ok(c)
}

/// La frise : séances publiées, passées et à venir, puis occurrences prévues.
pub async fn frise<'e>(executor: impl PgExecutor<'e>, event_id: Uuid) -> Result<Vec<Value>> {
    let lignes = sqlx::query_scalar!(
        r#"WITH e AS (SELECT ev.title, ev.timezone::text AS tz FROM event.events ev WHERE ev.id = $1),
           items AS (
               SELECT s.id, s.slug::text AS slug, COALESCE(p.short_title, s.title) AS court, s.title,
                      s.starts_at, s.ends_at, p.series_number,
                      EXISTS (SELECT 1 FROM live.streams ls
                               WHERE ls.session_id = s.id AND ls.status <> 'cancelled'
                                 AND (ls.kind = 'replay' OR ls.replay_url IS NOT NULL)) AS replay
                 FROM programme.sessions s
                 LEFT JOIN programme.webinar_session_pages p ON p.session_id = s.id
                WHERE s.event_id = $1 AND s.published_at IS NOT NULL AND s.status <> 'cancelled'
               UNION ALL
               SELECT NULL, NULL, e.title, e.title, o.starts_at, o.ends_at, NULL, false
                 FROM e, event.webinar_occurrences($1) o
                WHERE NOT o.is_removed AND o.starts_at >= now()
                  AND NOT EXISTS (SELECT 1 FROM programme.sessions s
                                   WHERE s.event_id = $1 AND s.published_at IS NOT NULL
                                     AND s.slug::text = to_char(o.original_date, 'YYYY-MM-DD'))
           )
           SELECT jsonb_build_object(
                      'session_id', i.id, 'slug', i.slug, 'short_title', i.court, 'title', i.title,
                      'starts_at', i.starts_at, 'ends_at', i.ends_at, 'timezone', e.tz,
                      'series_number', i.series_number, 'has_replay', i.replay) AS "item!"
             FROM items i, e
            ORDER BY i.starts_at"#,
        event_id
    )
    .fetch_all(executor)
    .await?;
    Ok(lignes)
}

/// Les replays, du plus récent au plus ancien.
pub async fn replays<'e>(executor: impl PgExecutor<'e>, event_id: Uuid) -> Result<Vec<Value>> {
    let lignes = sqlx::query_scalar!(
        r#"SELECT jsonb_build_object(
                      'session_id', s.id, 'slug', s.slug, 'title', s.title,
                      'starts_at', s.starts_at, 'timezone', s.timezone, 'series_number', p.series_number,
                      'thumbnail', NULL,
                      'youtube_id', CASE WHEN r.provider::text = 'youtube' THEN r.embed_id END,
                      'duration_seconds', NULL,
                      'has_documents', false,
                      'speakers', COALESCE((SELECT jsonb_agg(jsonb_build_object(
                                      'person_key', platform.slugify(n.nom), 'display_name', n.nom,
                                      'avatar', n.photo) ORDER BY n.sort_order)
                                    FROM (SELECT sp.sort_order,
                                                 COALESCE(pe.display_name, btrim(sp.first_name || ' ' || sp.last_name)) AS nom,
                                                 COALESCE(media.attached_image('programme', 'session_speakers', sp.id, 'avatar'),
                                                          media.attached_image('identity', 'people', sp.person_id, 'avatar')) AS photo
                                            FROM programme.session_speakers sp
                                            LEFT JOIN identity.people pe ON pe.id = sp.person_id
                                           WHERE sp.session_id = s.id AND sp.is_listed) n), '[]'::jsonb)
                  ) AS "replay!"
             FROM programme.sessions s
             JOIN LATERAL (SELECT ls.* FROM live.streams ls
                            WHERE ls.session_id = s.id AND ls.status <> 'cancelled'
                              AND (ls.kind = 'replay' OR ls.replay_url IS NOT NULL)
                            ORDER BY ls.created_at DESC LIMIT 1) r ON true
             LEFT JOIN programme.webinar_session_pages p ON p.session_id = s.id
            WHERE s.event_id = $1 AND s.published_at IS NOT NULL AND s.status <> 'cancelled'
            ORDER BY s.starts_at DESC"#,
        event_id
    )
    .fetch_all(executor)
    .await?;
    Ok(lignes)
}

/// Une séance publiée de ce webinaire, par son adresse.
pub async fn seance_publiee<'e>(
    executor: impl PgExecutor<'e>,
    event_id: Uuid,
    slug: &str,
) -> Result<Option<Uuid>> {
    let id = sqlx::query_scalar!(
        r#"SELECT s.id FROM programme.sessions s
            WHERE s.event_id = $1 AND s.slug::text = $2 AND s.published_at IS NOT NULL"#,
        event_id,
        slug
    )
    .fetch_optional(executor)
    .await?;
    Ok(id)
}

/// `PublicEditionRow` : la ligne de `event.v_public_editions`, et ce que la
/// lecture des éditions du module event y joint.
pub async fn edition<'e>(executor: impl PgExecutor<'e>, event_id: Uuid) -> Result<Option<Value>> {
    let e = sqlx::query_scalar!(
        r#"SELECT to_jsonb(v) || jsonb_build_object(
                      'address', e.address, 'latitude', e.latitude, 'longitude', e.longitude,
                      'created_by', e.created_by, 'created_at', e.created_at, 'updated_at', e.updated_at,
                      'published_session_count', COALESCE(st.published_session_count, 0),
                      'streamed_session_count', COALESCE(st.streamed_session_count, 0),
                      'organization_count', COALESCE(st.organization_count, 0),
                      'programme_starts_at', st.programme_starts_at,
                      'programme_ends_at', st.programme_ends_at,
                      'country_count', COALESCE(st.country_count, 0),
                      'programme_updated_at', st.programme_updated_at,
                      'logo', media.attached_image('event', 'events', v.id, 'logo'),
                      'logo_inverse', media.attached_image('event', 'events', v.id, 'logo_inverse')) AS "ligne!"
             FROM event.v_public_editions v
             JOIN event.events e ON e.id = v.id
             LEFT JOIN programme.v_edition_stats st ON st.event_id = v.id
            WHERE v.id = $1"#,
        event_id
    )
    .fetch_optional(executor)
    .await?;
    Ok(e)
}

/// Ce que la page d'une séance ajoute à sa ligne de programme : cycle, contexte,
/// contenu, plateforme, replay, voisines.
pub async fn complements<'e>(executor: impl PgExecutor<'e>, session_id: Uuid) -> Result<Value> {
    let c = sqlx::query_scalar!(
        r#"WITH s AS (
               SELECT se.*, e.slug::text AS eslug, e.title AS etitle,
                      COALESCE(sr.kind = 'webinar_series', false) AS est_cycle,
                      w.provider, w.teams_mode, w.teams_registration_url, w.target_audiences AS publics_cycle
                 FROM programme.sessions se
                 JOIN event.events e ON e.id = se.event_id
                 JOIN event.webinar_settings w ON w.event_id = se.event_id
                 LEFT JOIN event.event_series sr ON sr.id = e.series_id
                WHERE se.id = $1
           ),
           voisines AS (
               SELECT n.id, n.slug::text AS slug, n.title, n.starts_at, n.timezone,
                      n.published_at IS NOT NULL AND n.ends_at > now()
                        AND (n.registration_closes_at IS NULL OR n.registration_closes_at > now()) AS ouverte,
                      lag(n.id) OVER (ORDER BY n.starts_at) AS avant,
                      lead(n.id) OVER (ORDER BY n.starts_at) AS apres
                 FROM programme.sessions n, s
                WHERE n.event_id = s.event_id AND n.status <> 'cancelled' AND n.published_at IS NOT NULL
           ),
           r AS (
               SELECT ls.* FROM live.streams ls, s
                WHERE ls.session_id = s.id AND ls.status <> 'cancelled'
                  AND (ls.kind = 'replay' OR ls.replay_url IS NOT NULL)
                ORDER BY ls.created_at DESC LIMIT 1
           )
           SELECT jsonb_build_object(
               'cycle', CASE WHEN s.est_cycle THEN jsonb_build_object(
                             'event_id', s.event_id, 'slug', s.eslug, 'title', s.etitle, 'color', NULL) END,
               'context', s.description,
               'content', jsonb_build_object(
                   'edition_label', p.edition_label,
                   'series_number', p.series_number,
                   'general_objective', p.general_objective,
                   'specific_objectives', to_jsonb(COALESCE(p.specific_objectives, '{}'::platform.i18n_text[])),
                   'target_audience', to_jsonb(COALESCE(p.target_audiences, s.publics_cycle)),
                   'themes', COALESCE((SELECT jsonb_agg(jsonb_build_object('title', t.title, 'description', t.body)
                                                        ORDER BY t.sort_order, t.created_at)
                                         FROM programme.webinar_session_themes t
                                        WHERE t.session_id = s.id), '[]'::jsonb)),
               'platform', jsonb_build_object(
                   'provider', s.provider,
                   'teams_mode', CASE WHEN s.provider = 'teams' THEN s.teams_mode END,
                   'external_registration_url', CASE WHEN s.teams_mode = 'external'
                                                     THEN s.teams_registration_url END),
               'replay', (SELECT CASE
                              WHEN r.provider::text = 'youtube' AND r.embed_id IS NOT NULL THEN
                                   jsonb_build_object('source', 'youtube', 'youtube_id', r.embed_id,
                                                      'duration_seconds', NULL)
                              WHEN r.recording_asset_id IS NOT NULL THEN
                                   (SELECT jsonb_build_object('source', 'file',
                                                              'url', media.object_url(a.bucket, a.object_key),
                                                              'mime_type', a.mime_type, 'duration_seconds', NULL)
                                      FROM media.assets a
                                     WHERE a.id = r.recording_asset_id AND a.deleted_at IS NULL
                                       AND a.status = 'ready' AND a.visibility = 'public')
                              WHEN r.replay_url IS NOT NULL THEN
                                   jsonb_build_object('source', 'file', 'url', r.replay_url,
                                                      'mime_type', 'video/mp4', 'duration_seconds', NULL)
                          END FROM r),
               'previous', (SELECT jsonb_build_object('slug', b.slug, 'title', b.title, 'starts_at', b.starts_at,
                                                      'timezone', b.timezone, 'registration_open', b.ouverte)
                              FROM voisines v JOIN voisines b ON b.id = v.avant WHERE v.id = s.id),
               'next', (SELECT jsonb_build_object('slug', b.slug, 'title', b.title, 'starts_at', b.starts_at,
                                                  'timezone', b.timezone, 'registration_open', b.ouverte)
                          FROM voisines v JOIN voisines b ON b.id = v.apres WHERE v.id = s.id)
           ) AS "complements!"
             FROM s
             LEFT JOIN programme.webinar_session_pages p ON p.session_id = s.id"#,
        session_id
    )
    .fetch_one(executor)
    .await?;
    Ok(c)
}

/// Clé publique et nombre de séances du cycle de chaque panéliste d'une séance.
pub async fn suivi_des_intervenants<'e>(
    executor: impl PgExecutor<'e>,
    session_id: Uuid,
) -> Result<Vec<(Uuid, String, i64)>> {
    let lignes = sqlx::query!(
        r#"SELECT sp.id AS "id!",
                  COALESCE(platform.slugify(COALESCE(p.display_name, btrim(sp.first_name || ' ' || sp.last_name))),
                           sp.id::text) AS "cle!",
                  (SELECT count(DISTINCT o.session_id) FROM programme.session_speakers o
                     JOIN programme.sessions so ON so.id = o.session_id
                    WHERE so.event_id = s.event_id AND so.status <> 'cancelled' AND so.published_at IS NOT NULL
                      AND (o.person_id = sp.person_id
                           OR (sp.person_id IS NULL AND o.person_id IS NULL
                               AND lower(o.first_name) = lower(sp.first_name)
                               AND lower(o.last_name) = lower(sp.last_name)))) AS "nombre!"
             FROM programme.session_speakers sp
             JOIN programme.sessions s ON s.id = sp.session_id
             LEFT JOIN identity.people p ON p.id = sp.person_id
            WHERE sp.session_id = $1"#,
        session_id
    )
    .fetch_all(executor)
    .await?;
    Ok(lignes
        .into_iter()
        .map(|l| (l.id, l.cle, l.nombre))
        .collect())
}
