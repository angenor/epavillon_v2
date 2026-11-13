//! Les webinaires dans le schéma `event` : réglages, partenaires, exceptions de
//! date, et l'édition qui les porte. Les lectures composées pour l'écran (liste,
//! détail) lisent aussi `programme` et `live` : elles sont dans `cross_webinars.rs`.

use kernel::error::{ApiError, ErrorCode, Result};
use kernel::pg_error;
use serde_json::Value;
use sqlx::postgres::PgConnection;
use sqlx::PgExecutor;
use time::{Date, OffsetDateTime, Time};
use uuid::Uuid;

use crate::domain::webinar::{Connexion, WebinarSchedule};

/// Les paramètres de `event.webinar_rule_occurrences`, dans son ordre.
pub struct Regle<'a> {
    pub kind: &'a str,
    pub weekday: Option<i32>,
    pub week_interval: i32,
    pub month_rank: Option<i32>,
    pub first_date: Option<Date>,
    pub last_date: Option<Date>,
    pub occurrence_count: Option<i32>,
    pub dates: &'a [Date],
    pub heure: Time,
    pub duree: i32,
    pub fuseau: &'a str,
}

impl<'a> Regle<'a> {
    pub fn de(s: &'a WebinarSchedule, heure: Time) -> Self {
        Self {
            kind: &s.rule.kind,
            weekday: s.rule.weekday.map(i32::from),
            week_interval: i32::from(s.rule.week_interval),
            month_rank: s.rule.month_rank.map(i32::from),
            first_date: s.rule.first_date,
            last_date: s.rule.last_date,
            occurrence_count: s.rule.occurrence_count.map(i32::from),
            dates: &s.rule.dates,
            heure,
            duree: i32::from(s.duration_minutes),
            fuseau: &s.timezone,
        }
    }
}

pub async fn fuseau_valide<'e>(executor: impl PgExecutor<'e>, fuseau: &str) -> Result<bool> {
    let ok = sqlx::query_scalar!(r#"SELECT platform.is_valid_timezone($1) AS "ok!""#, fuseau)
        .fetch_one(executor)
        .await?;
    Ok(ok)
}

/// L'aperçu d'une règle, sans exception ni séance (`WebinarOccurrence[]`).
pub async fn apercu<'e>(executor: impl PgExecutor<'e>, r: &Regle<'_>) -> Result<Vec<Value>> {
    let lignes = sqlx::query_scalar!(
        r#"SELECT jsonb_build_object(
                      'sequence_number', row_number() OVER (ORDER BY o.local_date),
                      'original_date', o.local_date,
                      'local_date', o.local_date,
                      'starts_at', o.starts_at,
                      'ends_at', o.ends_at,
                      'is_moved', false,
                      'is_removed', false) AS "ligne!"
             FROM event.webinar_rule_occurrences($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11) o
            ORDER BY o.local_date"#,
        r.kind,
        r.weekday,
        r.week_interval,
        r.month_rank,
        r.first_date,
        r.last_date,
        r.occurrence_count,
        r.dates,
        r.heure,
        r.duree,
        r.fuseau
    )
    .fetch_all(executor)
    .await?;
    Ok(lignes)
}

/// Nombre de séances d'une règle, dates retirées exclues, et leurs bornes.
pub async fn bornes<'e>(
    executor: impl PgExecutor<'e>,
    r: &Regle<'_>,
    retirees: &[Date],
) -> Result<(i64, Option<OffsetDateTime>, Option<OffsetDateTime>)> {
    let l = sqlx::query!(
        r#"SELECT count(*) AS "n!", min(o.starts_at) AS debut, max(o.ends_at) AS fin
             FROM event.webinar_rule_occurrences($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11) o
            WHERE o.local_date <> ALL ($12::date[])"#,
        r.kind,
        r.weekday,
        r.week_interval,
        r.month_rank,
        r.first_date,
        r.last_date,
        r.occurrence_count,
        r.dates,
        r.heure,
        r.duree,
        r.fuseau,
        retirees
    )
    .fetch_one(executor)
    .await?;
    Ok((l.n, l.debut, l.fin))
}

/// Les séances d'un webinaire enregistré (`event.webinar_occurrences`).
pub async fn occurrences<'e>(executor: impl PgExecutor<'e>, event_id: Uuid) -> Result<Vec<Value>> {
    let lignes = sqlx::query_scalar!(
        r#"SELECT jsonb_build_object(
                      'sequence_number', o.sequence_number,
                      'original_date', o.original_date,
                      'local_date', o.local_date,
                      'starts_at', o.starts_at,
                      'ends_at', o.ends_at,
                      'is_moved', o.is_moved,
                      'is_removed', o.is_removed) AS "ligne!"
             FROM event.webinar_occurrences($1) o"#,
        event_id
    )
    .fetch_all(executor)
    .await?;
    Ok(lignes)
}

pub async fn slugifier<'e>(executor: impl PgExecutor<'e>, texte: &str) -> Result<Option<String>> {
    let s = sqlx::query_scalar!(r#"SELECT platform.slugify($1)::text AS s"#, texte)
        .fetch_one(executor)
        .await?;
    Ok(s)
}

/// Une adresse est libre si aucune édition ni aucune série ne la porte : la
/// série d'un cycle prend la même que son édition.
pub async fn adresse_libre<'e>(executor: impl PgExecutor<'e>, slug: &str) -> Result<bool> {
    let libre = sqlx::query_scalar!(
        r#"SELECT NOT EXISTS (SELECT 1 FROM event.events WHERE slug::text = $1)
              AND NOT EXISTS (SELECT 1 FROM event.event_series WHERE slug::text = $1
                                                              OR code = replace($1, '-', '_'))
               AS "libre!""#,
        slug
    )
    .fetch_one(executor)
    .await?;
    Ok(libre)
}

pub async fn serie_des_ponctuels(conn: &mut PgConnection) -> Result<Option<Uuid>> {
    let id = sqlx::query_scalar!(
        "SELECT id FROM event.event_series WHERE code = $1",
        crate::domain::webinar::SERIE_PONCTUELS
    )
    .fetch_optional(conn)
    .await?;
    Ok(id)
}

pub async fn creer_serie(conn: &mut PgConnection, slug: &str, titre: &Value) -> Result<Uuid> {
    let id = sqlx::query_scalar!(
        r#"INSERT INTO event.event_series (code, kind, name, slug)
           VALUES ('webinaire_' || replace($1, '-', '_'), 'webinar_series', $2::jsonb, $1)
           RETURNING id"#,
        slug,
        titre
    )
    .fetch_one(conn)
    .await?;
    Ok(id)
}

pub struct NouvelleEdition<'a> {
    pub series_id: Uuid,
    pub annee: i16,
    pub titre: &'a Value,
    pub slug: &'a str,
    pub fuseau: &'a str,
    pub debut: OffsetDateTime,
    pub fin: OffsetDateTime,
    pub auteur: Uuid,
}

/// La description est exigée par le modèle : elle reprend le titre jusqu'à ce
/// que l'équipe rédige « À propos du cycle ».
pub async fn creer_edition(conn: &mut PgConnection, e: &NouvelleEdition<'_>) -> Result<Uuid> {
    let id = sqlx::query_scalar!(
        r#"INSERT INTO event.events (series_id, edition_year, title, slug, description, status,
                                     participation_mode, timezone, starts_at, ends_at,
                                     has_pavilion, created_by)
           VALUES ($1, $2, $3::jsonb, $4, $3::jsonb, 'draft', 'online', $5, $6, $7, false, $8)
           RETURNING id"#,
        e.series_id,
        e.annee,
        e.titre,
        e.slug,
        e.fuseau,
        e.debut,
        e.fin,
        e.auteur
    )
    .fetch_one(conn)
    .await
    .map_err(refus)?;
    Ok(id)
}

pub struct Reglages<'a> {
    pub regle: &'a Regle<'a>,
    pub connexion: Connexion<'a>,
    pub waitlist_enabled: bool,
}

pub async fn creer_reglages(
    conn: &mut PgConnection,
    event_id: Uuid,
    r: &Reglages<'_>,
) -> Result<()> {
    let g = r.regle;
    let c = &r.connexion;
    sqlx::query!(
        r#"INSERT INTO event.webinar_settings
               (event_id, recurrence_kind, weekday, week_interval, month_rank, first_date,
                last_date, occurrence_count, dates, local_start_time, duration_minutes,
                provider, zoom_format, teams_mode, teams_join_url, teams_registration_url,
                records_to_cloud, waitlist_enabled)
           VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18)"#,
        event_id,
        g.kind,
        g.weekday.map(|v| v as i16),
        g.week_interval as i16,
        g.month_rank.map(|v| v as i16),
        g.first_date,
        g.last_date,
        g.occurrence_count.map(|v| v as i16),
        g.dates,
        g.heure,
        g.duree as i16,
        c.provider,
        c.zoom_format,
        c.teams_mode,
        c.teams_join_url,
        c.teams_registration_url,
        c.records_to_cloud,
        r.waitlist_enabled
    )
    .execute(conn)
    .await
    .map_err(refus)?;
    Ok(())
}

pub async fn retirer_des_dates(
    conn: &mut PgConnection,
    event_id: Uuid,
    dates: &[Date],
) -> Result<()> {
    sqlx::query!(
        "INSERT INTO event.webinar_date_exceptions (event_id, original_date)
         SELECT $1, d FROM unnest($2::date[]) AS d
         ON CONFLICT (event_id, original_date) DO UPDATE SET new_date = NULL, new_start_time = NULL",
        event_id,
        dates
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// Déplacer ou retirer une date (`new_date` nul), consigné après coup depuis
/// l'écran d'une séance.
pub async fn poser_exception(
    conn: &mut PgConnection,
    event_id: Uuid,
    original: Date,
    nouvelle: Option<Date>,
    heure: Option<Time>,
) -> Result<()> {
    sqlx::query!(
        "INSERT INTO event.webinar_date_exceptions (event_id, original_date, new_date, new_start_time)
         SELECT $1, $2, $3, $4 WHERE event.is_webinar($1)
         ON CONFLICT (event_id, original_date)
         DO UPDATE SET new_date = EXCLUDED.new_date, new_start_time = EXCLUDED.new_start_time",
        event_id,
        original,
        nouvelle,
        heure
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// Faux : aucune exception sur cette date.
pub async fn lever_exception(
    conn: &mut PgConnection,
    event_id: Uuid,
    original: Date,
) -> Result<bool> {
    let n = sqlx::query!(
        "DELETE FROM event.webinar_date_exceptions WHERE event_id = $1 AND original_date = $2",
        event_id,
        original
    )
    .execute(conn)
    .await?
    .rows_affected();
    Ok(n > 0)
}

pub async fn est_un_webinaire<'e>(executor: impl PgExecutor<'e>, event_id: Uuid) -> Result<bool> {
    let oui = sqlx::query_scalar!(r#"SELECT event.is_webinar($1) AS "oui!""#, event_id)
        .fetch_one(executor)
        .await?;
    Ok(oui)
}

/// Faux pour un ponctuel : sa série est partagée.
pub async fn est_un_cycle<'e>(executor: impl PgExecutor<'e>, event_id: Uuid) -> Result<bool> {
    let oui = sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM event.events e
                            JOIN event.event_series s ON s.id = e.series_id
                           WHERE e.id = $1 AND s.kind = 'webinar_series') AS "oui!""#,
        event_id
    )
    .fetch_one(executor)
    .await?;
    Ok(oui)
}

pub struct Edition<'a> {
    pub titre: Option<&'a Value>,
    pub slug: Option<&'a str>,
    pub statut: Option<&'a str>,
    pub mode: Option<&'a str>,
}

pub async fn modifier_edition(
    conn: &mut PgConnection,
    event_id: Uuid,
    e: &Edition<'_>,
) -> Result<()> {
    sqlx::query!(
        r#"UPDATE event.events
              SET title = COALESCE($2::jsonb, title::jsonb),
                  -- Une description qui ne fait que reprendre le titre le suit.
                  description = CASE WHEN description::jsonb = title::jsonb
                                     THEN COALESCE($2::jsonb, description::jsonb)
                                     ELSE description::jsonb END,
                  slug = COALESCE($3, slug::text),
                  status = COALESCE($4::text::event.event_status, status),
                  participation_mode = COALESCE($5::text::event.participation_mode, participation_mode)
            WHERE id = $1"#,
        event_id,
        e.titre,
        e.slug,
        e.statut,
        e.mode
    )
    .execute(&mut *conn)
    .await
    .map_err(refus)?;
    // La série d'un cycle porte son nom : elle suit le titre.
    if let Some(titre) = e.titre {
        sqlx::query!(
            r#"UPDATE event.event_series s SET name = $2::jsonb
                 FROM event.events e
                WHERE e.id = $1 AND s.id = e.series_id AND s.kind = 'webinar_series'"#,
            event_id,
            titre
        )
        .execute(conn)
        .await
        .map_err(refus)?;
    }
    Ok(())
}

/// Les champs simples des réglages. Un drapeau `poser_*` distingue « laisser »
/// de « mettre à nul ».
pub struct Champs<'a> {
    pub poser_sous_titre: bool,
    pub sous_titre: Option<&'a Value>,
    pub is_listed: Option<bool>,
    pub poser_jauge: bool,
    pub jauge: Option<i32>,
    pub waitlist_enabled: Option<bool>,
    pub poser_cloture: bool,
    pub cloture: Option<i32>,
    pub asks_profile: Option<bool>,
    pub auto_publish_replay: Option<bool>,
    pub publics: Option<&'a [Value]>,
}

pub async fn modifier_champs(
    conn: &mut PgConnection,
    event_id: Uuid,
    c: &Champs<'_>,
) -> Result<()> {
    sqlx::query!(
        r#"UPDATE event.webinar_settings
              SET subtitle = CASE WHEN $2 THEN $3::jsonb ELSE subtitle::jsonb END,
                  is_listed = COALESCE($4, is_listed),
                  capacity = CASE WHEN $5 THEN $6 ELSE capacity END,
                  waitlist_enabled = COALESCE($7, waitlist_enabled),
                  registration_closes_before_minutes = CASE WHEN $8 THEN $9
                                                            ELSE registration_closes_before_minutes END,
                  asks_profile = COALESCE($10, asks_profile),
                  auto_publish_replay = COALESCE($11, auto_publish_replay),
                  target_audiences = COALESCE($12::jsonb[]::platform.i18n_text[], target_audiences)
            WHERE event_id = $1"#,
        event_id,
        c.poser_sous_titre,
        c.sous_titre,
        c.is_listed,
        c.poser_jauge,
        c.jauge,
        c.waitlist_enabled,
        c.poser_cloture,
        c.cloture,
        c.asks_profile,
        c.auto_publish_replay,
        c.publics
    )
    .execute(conn)
    .await
    .map_err(refus)?;
    Ok(())
}

pub async fn modifier_regle(conn: &mut PgConnection, event_id: Uuid, r: &Regle<'_>) -> Result<()> {
    sqlx::query!(
        r#"UPDATE event.webinar_settings
              SET recurrence_kind = $2, weekday = $3, week_interval = $4, month_rank = $5,
                  first_date = $6, last_date = $7, occurrence_count = $8, dates = $9,
                  local_start_time = $10, duration_minutes = $11
            WHERE event_id = $1"#,
        event_id,
        r.kind,
        r.weekday.map(|v| v as i16),
        r.week_interval as i16,
        r.month_rank.map(|v| v as i16),
        r.first_date,
        r.last_date,
        r.occurrence_count.map(|v| v as i16),
        r.dates,
        r.heure,
        r.duree as i16
    )
    .execute(&mut *conn)
    .await
    .map_err(refus)?;
    sqlx::query!(
        "UPDATE event.events SET timezone = $2 WHERE id = $1",
        event_id,
        r.fuseau
    )
    .execute(conn)
    .await
    .map_err(refus)?;
    Ok(())
}

/// Les bornes de l'édition suivent ses séances.
pub async fn recaler_bornes(conn: &mut PgConnection, event_id: Uuid) -> Result<()> {
    sqlx::query!(
        r#"UPDATE event.events e
              SET starts_at = b.debut, ends_at = b.fin
             FROM (SELECT min(o.starts_at) AS debut, max(o.ends_at) AS fin
                     FROM event.webinar_occurrences($1) o WHERE NOT o.is_removed) b
            WHERE e.id = $1 AND b.debut IS NOT NULL"#,
        event_id
    )
    .execute(conn)
    .await?;
    Ok(())
}

pub async fn modifier_connexion(
    conn: &mut PgConnection,
    event_id: Uuid,
    c: &Connexion<'_>,
) -> Result<()> {
    sqlx::query!(
        r#"UPDATE event.webinar_settings
              SET provider = $2, zoom_format = $3, teams_mode = $4, teams_join_url = $5,
                  teams_registration_url = $6, records_to_cloud = $7
            WHERE event_id = $1"#,
        event_id,
        c.provider,
        c.zoom_format,
        c.teams_mode,
        c.teams_join_url,
        c.teams_registration_url,
        c.records_to_cloud
    )
    .execute(conn)
    .await
    .map_err(refus)?;
    Ok(())
}

/// Remplace les partenaires, dans l'ordre reçu. Rend les codes de rôle inconnus.
pub async fn remplacer_partenaires(
    conn: &mut PgConnection,
    event_id: Uuid,
    organisations: &[Uuid],
    roles: &[String],
) -> Result<Vec<String>> {
    let inconnus = sqlx::query_scalar!(
        r#"SELECT r AS "r!" FROM unnest($1::text[]) AS r
            WHERE NOT EXISTS (SELECT 1 FROM reference.taxonomy_terms t
                               WHERE t.taxonomy_code = 'track_partner_role' AND t.code = r)"#,
        roles
    )
    .fetch_all(&mut *conn)
    .await
    .map_err(refus)?;
    if !inconnus.is_empty() {
        return Ok(inconnus);
    }
    sqlx::query!(
        "DELETE FROM event.webinar_partners WHERE event_id = $1",
        event_id
    )
    .execute(&mut *conn)
    .await
    .map_err(refus)?;
    sqlx::query!(
        r#"INSERT INTO event.webinar_partners (event_id, organization_id, role_term_id, sort_order)
           SELECT DISTINCT ON (p.org) $1, p.org, t.id, (p.rang - 1)::smallint
             FROM unnest($2::uuid[], $3::text[]) WITH ORDINALITY AS p(org, role, rang)
             JOIN reference.taxonomy_terms t
               ON t.taxonomy_code = 'track_partner_role' AND t.code = p.role
            ORDER BY p.org, p.rang"#,
        event_id,
        organisations,
        roles
    )
    .execute(conn)
    .await
    .map_err(refus)?;
    Ok(Vec::new())
}

/// Traduit une erreur PostgreSQL des écritures de webinaire.
pub fn refus(err: sqlx::Error) -> ApiError {
    let err = &err;
    let message = match err {
        sqlx::Error::Database(db) => db.message().to_owned(),
        _ => String::new(),
    };
    match (
        pg_error::sqlstate(err).as_deref(),
        pg_error::constraint(err),
        pg_error::violated_domain(err),
    ) {
        (_, _, Some("slug")) => ApiError::validation(
            "Adresse invalide : lettres minuscules, chiffres et tirets.",
            "slug",
        ),
        (_, _, Some("url")) => ApiError::validation("Adresse web invalide.", "connection"),
        (_, _, Some("i18n_text")) => {
            ApiError::validation("Le texte en français est obligatoire.", "title")
        }
        (_, Some("ck_webinar_settings_teams"), _) => ApiError::validation(
            "Teams : choisissez le mode d'inscription ; le mode externe exige l'adresse du formulaire.",
            "connection",
        ),
        (_, Some("ck_webinar_settings_rule") | Some("ck_webinar_settings_period"), _) => {
            ApiError::validation("La règle de récurrence est incomplète.", "schedule.rule")
        }
        (_, Some("webinar_settings_capacity_check"), _) => {
            ApiError::validation("La jauge doit être positive.", "capacity")
        }
        (_, Some("webinar_settings_registration_closes_before_minutes_check"), _) => {
            ApiError::validation("Clôture hors limites (30 jours au plus).", "registration_closes_before_minutes")
        }
        (Some("23514"), None, None) if !message.is_empty() => {
            ApiError::with_message(ErrorCode::ValidationFailed, message)
        }
        _ => pg_error::translate(err),
    }
}
