//! Les séances des webinaires.
//!
//! CONVENTION DU LOT : une séance née de la règle porte pour adresse sa date
//! d'origine (`YYYY-MM-DD`), clé de `event.webinar_date_exceptions` ; une séance
//! hors règle a une autre adresse et le recalage ne la touche jamais. Les
//! lectures de `event.webinar_occurrences`, `event.webinar_settings` et
//! `live.meetings` sont des lectures seules hors schéma : la question reste
//! celle de ce module (« quelles séances ce webinaire doit-il avoir ? »).

pub mod contenu;
pub mod detail;
pub mod inscrits;
pub mod intervenants;
pub mod public;

use kernel::error::Result;
use serde_json::Value;
use sqlx::postgres::PgConnection;
use sqlx::PgExecutor;
use time::{Date, Time};
use uuid::Uuid;

/// L'édition d'une séance, si cette édition est un webinaire.
pub async fn webinaire_de_seance<'e>(
    executor: impl PgExecutor<'e>,
    session_id: Uuid,
) -> Result<Option<Uuid>> {
    let id = sqlx::query_scalar!(
        r#"SELECT s.event_id AS "id!" FROM programme.sessions s
            WHERE s.id = $1 AND event.is_webinar(s.event_id)"#,
        session_id
    )
    .fetch_optional(executor)
    .await?;
    Ok(id)
}

pub async fn est_un_webinaire<'e>(executor: impl PgExecutor<'e>, event_id: Uuid) -> Result<bool> {
    let oui = sqlx::query_scalar!(r#"SELECT event.is_webinar($1) AS "oui!""#, event_id)
        .fetch_one(executor)
        .await?;
    Ok(oui)
}

/// Crée, recale, annule ou retire les séances FUTURES nées de la règle. Une
/// séance tenue garde son créneau, ses inscrits et sa présence. Rend les
/// séances créées.
pub async fn materialiser(conn: &mut PgConnection, event_id: Uuid) -> Result<Vec<Uuid>> {
    // Recaler, et rétablir une date que la règle produit de nouveau.
    sqlx::query!(
        r#"UPDATE programme.sessions s
              SET starts_at = o.starts_at,
                  ends_at = o.ends_at,
                  sequence_number = o.sequence_number,
                  registration_closes_at = CASE WHEN w.registration_closes_before_minutes IS NULL THEN NULL
                      ELSE o.starts_at - make_interval(mins => w.registration_closes_before_minutes) END,
                  status = CASE WHEN s.status <> 'cancelled' THEN s.status
                                WHEN s.published_at IS NOT NULL THEN 'scheduled'::programme.session_status
                                ELSE 'planned'::programme.session_status END
             FROM event.webinar_occurrences($1) o, event.webinar_settings w
            WHERE w.event_id = $1 AND s.event_id = $1
              AND s.slug::text = to_char(o.original_date, 'YYYY-MM-DD')
              AND NOT o.is_removed AND s.ends_at >= now() AND o.starts_at >= now()
              AND (s.starts_at <> o.starts_at OR s.ends_at <> o.ends_at
                   OR s.status = 'cancelled' OR s.sequence_number <> o.sequence_number)"#,
        event_id
    )
    .execute(&mut *conn)
    .await?;

    // Retirées par exception.
    sqlx::query!(
        r#"UPDATE programme.sessions s SET status = 'cancelled'
             FROM event.webinar_occurrences($1) o
            WHERE s.event_id = $1 AND o.is_removed
              AND s.slug::text = to_char(o.original_date, 'YYYY-MM-DD')
              AND s.status <> 'cancelled' AND s.ends_at >= now()"#,
        event_id
    )
    .execute(&mut *conn)
    .await?;

    // Dates que la règle ne produit plus : supprimées sans inscrit, annulées sinon.
    sqlx::query!(
        r#"DELETE FROM programme.sessions s
            WHERE s.event_id = $1 AND s.slug::text ~ '^\d{4}-\d{2}-\d{2}$' AND s.ends_at >= now()
              AND NOT EXISTS (SELECT 1 FROM event.webinar_occurrences($1) o
                               WHERE to_char(o.original_date, 'YYYY-MM-DD') = s.slug::text)
              AND NOT EXISTS (SELECT 1 FROM programme.registrations r WHERE r.session_id = s.id)"#,
        event_id
    )
    .execute(&mut *conn)
    .await?;
    sqlx::query!(
        r#"UPDATE programme.sessions s SET status = 'cancelled'
            WHERE s.event_id = $1 AND s.slug::text ~ '^\d{4}-\d{2}-\d{2}$' AND s.ends_at >= now()
              AND s.status <> 'cancelled'
              AND NOT EXISTS (SELECT 1 FROM event.webinar_occurrences($1) o
                               WHERE to_char(o.original_date, 'YYYY-MM-DD') = s.slug::text)"#,
        event_id
    )
    .execute(&mut *conn)
    .await?;

    // Créer les manquantes. Une date retirée naît annulée : l'écran la montre
    // barrée et peut la rétablir. Salle « en-ligne » de l'édition (sans salle,
    // une séance n'est jamais publiée), hors règle « un seul direct ».
    let creees = sqlx::query_scalar!(
        r#"WITH regle AS (
               SELECT w.*, e.title, e.timezone,
                      (SELECT r.id FROM event.rooms r JOIN event.venues v ON v.id = r.venue_id
                        WHERE v.event_id = e.id AND r.code = 'en-ligne' LIMIT 1) AS salle,
                      CASE WHEN w.asks_profile
                           THEN (SELECT f.id FROM programme.registration_forms f WHERE f.code = 'webinar_default')
                      END AS formulaire
                 FROM event.webinar_settings w
                 JOIN event.events e ON e.id = w.event_id
                WHERE w.event_id = $1
           ),
           dates AS (
               SELECT o.*, g.*,
                      COALESCE(o.starts_at, (o.original_date + g.local_start_time) AT TIME ZONE g.timezone) AS debut
                 FROM event.webinar_occurrences($1) o, regle g
           )
           INSERT INTO programme.sessions
               (event_id, title, slug, status, format, starts_at, ends_at, timezone, room_id,
                registration_required, registration_closes_at, capacity, waitlist_enabled,
                registration_form_id, is_streamed, sequence_number)
           SELECT $1, d.title, to_char(d.original_date, 'YYYY-MM-DD'),
                  CASE WHEN d.is_removed THEN 'cancelled' ELSE 'planned' END::programme.session_status,
                  'online', d.debut,
                  COALESCE(d.ends_at, d.debut + make_interval(mins => d.duration_minutes)),
                  d.timezone, d.salle, true,
                  CASE WHEN d.registration_closes_before_minutes IS NOT NULL
                       THEN d.debut - make_interval(mins => d.registration_closes_before_minutes) END,
                  d.capacity, d.waitlist_enabled, d.formulaire, false,
                  COALESCE(d.sequence_number, 1)
             FROM dates d
            WHERE d.debut >= now()
              AND NOT EXISTS (SELECT 1 FROM programme.sessions s
                               WHERE s.event_id = $1
                                 AND s.slug::text = to_char(d.original_date, 'YYYY-MM-DD'))
           RETURNING id"#,
        event_id
    )
    .fetch_all(&mut *conn)
    .await?;

    if !creees.is_empty() {
        recopier_partenaires(&mut *conn, event_id, &creees).await?;
    }
    Ok(creees)
}

/// Les partenaires du cycle, recopiés sur des séances.
pub async fn recopier_partenaires(
    conn: &mut PgConnection,
    event_id: Uuid,
    seances: &[Uuid],
) -> Result<()> {
    sqlx::query!(
        r#"INSERT INTO programme.session_organizations (session_id, organization_id, role, sort_order)
           SELECT s, p.organization_id, 'partner', p.sort_order
             FROM unnest($2::uuid[]) AS s, event.webinar_partners p
            WHERE p.event_id = $1
           ON CONFLICT DO NOTHING"#,
        event_id,
        seances
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// Une séance hors règle : adresse `YYYY-MM-DD-hors-regle`, suffixée au besoin.
pub async fn ajouter_hors_regle(
    conn: &mut PgConnection,
    event_id: Uuid,
    jour: Date,
    heure: Time,
) -> Result<Uuid> {
    let id = sqlx::query_scalar!(
        r#"WITH regle AS (
               SELECT w.*, e.title, e.timezone,
                      ($2::date + $3::time) AT TIME ZONE e.timezone AS debut,
                      (SELECT r.id FROM event.rooms r JOIN event.venues v ON v.id = r.venue_id
                        WHERE v.event_id = e.id AND r.code = 'en-ligne' LIMIT 1) AS salle,
                      CASE WHEN w.asks_profile
                           THEN (SELECT f.id FROM programme.registration_forms f WHERE f.code = 'webinar_default')
                      END AS formulaire
                 FROM event.webinar_settings w JOIN event.events e ON e.id = w.event_id
                WHERE w.event_id = $1
           ),
           adresse AS (
               SELECT a FROM (
                   SELECT to_char($2::date, 'YYYY-MM-DD') || '-hors-regle'
                          || CASE WHEN n = 1 THEN '' ELSE '-' || n END AS a, n
                     FROM generate_series(1, 50) AS n) c
                WHERE NOT EXISTS (SELECT 1 FROM programme.sessions s WHERE s.event_id = $1 AND s.slug::text = c.a)
                ORDER BY n LIMIT 1
           )
           INSERT INTO programme.sessions
               (event_id, title, slug, status, format, starts_at, ends_at, timezone, room_id,
                registration_required, registration_closes_at, capacity, waitlist_enabled,
                registration_form_id, is_streamed, sequence_number)
           SELECT $1, g.title, a.a, 'planned', 'online', g.debut,
                  g.debut + make_interval(mins => g.duration_minutes), g.timezone, g.salle, true,
                  CASE WHEN g.registration_closes_before_minutes IS NOT NULL
                       THEN g.debut - make_interval(mins => g.registration_closes_before_minutes) END,
                  g.capacity, g.waitlist_enabled, g.formulaire, false, 1
             FROM regle g, adresse a
           RETURNING id"#,
        event_id,
        jour,
        heure
    )
    .fetch_one(&mut *conn)
    .await?;
    recopier_partenaires(conn, event_id, &[id]).await?;
    Ok(id)
}

/// Ce qu'un déplacement doit savoir d'une séance : son édition, sa date
/// d'origine si elle est née de la règle, et si elle est déjà tenue.
pub struct Origine {
    pub event_id: Uuid,
    pub date_regle: Option<Date>,
    pub tenue: bool,
    pub annulee: bool,
}

pub async fn origine(conn: &mut PgConnection, session_id: Uuid) -> Result<Option<Origine>> {
    let l = sqlx::query!(
        r#"SELECT s.event_id, s.ends_at < now() AS "tenue!", s.status = 'cancelled' AS "annulee!",
                  CASE WHEN s.slug::text ~ '^\d{4}-\d{2}-\d{2}$' THEN s.slug::text::date END AS date_regle
             FROM programme.sessions s WHERE s.id = $1 FOR UPDATE"#,
        session_id
    )
    .fetch_optional(conn)
    .await?;
    Ok(l.map(|l| Origine {
        event_id: l.event_id,
        date_regle: l.date_regle,
        tenue: l.tenue,
        annulee: l.annulee,
    }))
}

/// Déplace une séance à une date et une heure locales du fuseau de l'édition ;
/// la clôture des inscriptions suit.
pub async fn deplacer(
    conn: &mut PgConnection,
    session_id: Uuid,
    jour: Date,
    heure: Time,
) -> Result<()> {
    sqlx::query!(
        r#"UPDATE programme.sessions s
              SET starts_at = ($2::date + $3::time) AT TIME ZONE e.timezone,
                  ends_at = (($2::date + $3::time) AT TIME ZONE e.timezone) + (s.ends_at - s.starts_at),
                  registration_closes_at = CASE WHEN s.registration_closes_at IS NULL THEN NULL
                      ELSE (($2::date + $3::time) AT TIME ZONE e.timezone)
                           - (s.starts_at - s.registration_closes_at) END
             FROM event.events e
            WHERE s.id = $1 AND e.id = s.event_id"#,
        session_id,
        jour,
        heure
    )
    .execute(conn)
    .await?;
    Ok(())
}

pub async fn annuler(conn: &mut PgConnection, session_id: Uuid) -> Result<()> {
    sqlx::query!(
        "UPDATE programme.sessions SET status = 'cancelled' WHERE id = $1 AND status <> 'cancelled'",
        session_id
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// Les séances d'un webinaire sous la forme `WebinarSessionRow`, ou l'une d'elles.
pub async fn seances<'e>(
    executor: impl PgExecutor<'e>,
    event_id: Uuid,
    session_id: Option<Uuid>,
) -> Result<Vec<Value>> {
    let lignes = sqlx::query_scalar!(
        r#"WITH w AS (
               SELECT ws.*, e.title AS titre_cycle, e.timezone::text AS fuseau
                 FROM event.webinar_settings ws JOIN event.events e ON e.id = ws.event_id
                WHERE ws.event_id = $1
           ),
           se AS (
               SELECT s.*,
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
                      CASE WHEN s.status <> 'cancelled'
                           THEN row_number() OVER (PARTITION BY s.status = 'cancelled' ORDER BY s.starts_at) END AS rang,
                      (SELECT count(*) FROM programme.registrations r
                        WHERE r.session_id = s.id AND r.status <> 'cancelled') AS inscrits,
                      (SELECT count(*) FROM programme.registrations r
                        WHERE r.session_id = s.id AND r.status <> 'cancelled'
                          AND (r.joined_at IS NOT NULL OR r.status = 'attended')) AS presents
                 FROM programme.sessions s
                WHERE s.event_id = $1
           )
           SELECT jsonb_build_object(
                      'session_id', se.id,
                      'rank', se.rang,
                      'local_date', (se.starts_at AT TIME ZONE se.timezone)::date,
                      'starts_at', se.starts_at,
                      'ends_at', se.ends_at,
                      'title', CASE WHEN se.published_at IS NULL AND se.title::jsonb = w.titre_cycle::jsonb
                                    THEN NULL ELSE se.title END,
                      'phase', se.phase,
                      'provider', w.provider,
                      'meeting_sync', CASE WHEN w.provider = 'zoom' AND se.status <> 'cancelled' THEN
                          COALESCE((SELECT CASE WHEN m.status = 'ended' THEN 'ended'
                                                WHEN m.status = 'failed' OR m.sync_status IN ('failed', 'abandoned') THEN 'failed'
                                                WHEN m.sync_status IN ('pending', 'in_progress') THEN 'queued'
                                                ELSE 'synced' END
                                      FROM live.meetings m
                                     WHERE m.session_id = se.id AND m.status <> 'cancelled'
                                     ORDER BY m.created_at DESC LIMIT 1),
                                   CASE WHEN se.ends_at >= now() THEN 'missing' END) END,
                      'registrations', se.inscrits,
                      'present', CASE WHEN se.phase = 'held' AND (w.provider = 'zoom' OR se.presents > 0)
                                      THEN se.presents END,
                      'moved_from', (SELECT (x.original_date + w.local_start_time) AT TIME ZONE w.fuseau
                                       FROM event.webinar_date_exceptions x
                                      WHERE x.event_id = se.event_id AND x.new_date IS NOT NULL
                                        AND to_char(x.original_date, 'YYYY-MM-DD') = se.slug::text),
                      'speakers', (SELECT count(*) FROM programme.session_speakers sp WHERE sp.session_id = se.id),
                      'speaker_links_pending', 0,
                      'links_failed', (SELECT count(*) FROM live.meeting_participants mp
                                         JOIN live.meetings m ON m.id = mp.meeting_id
                                        WHERE m.session_id = se.id AND mp.sync_status IN ('failed', 'abandoned')),
                      'attendance_report_missing', w.provider = 'teams' AND se.phase = 'held'
                                                   AND se.presents = 0 AND se.inscrits > 0,
                      'replay_published', EXISTS (SELECT 1 FROM live.streams ls
                                                   WHERE ls.session_id = se.id AND ls.status <> 'cancelled'
                                                     AND (ls.kind = 'replay' OR ls.replay_url IS NOT NULL)),
                      'registrations_open', se.published_at IS NOT NULL AND se.status <> 'cancelled'
                                            AND se.ends_at > now()
                                            AND (se.registration_closes_at IS NULL OR se.registration_closes_at > now())
                  ) AS "ligne!"
             FROM se, w
            WHERE $2::uuid IS NULL OR se.id = $2
            ORDER BY se.starts_at"#,
        event_id,
        session_id
    )
    .fetch_all(executor)
    .await?;
    Ok(lignes)
}
