//! Le contenu de la page publique d'une séance de webinaire :
//! `programme.sessions` (titre, sous-titre, contexte, format) et
//! `programme.webinar_session_pages` / `webinar_session_themes`.
//!
//! Le modèle n'a pas de rôle d'image `banner` sur une séance (`050_media.sql`) :
//! `banner` vaut nul, l'image reprise est celle du webinaire.

use kernel::error::Result;
use serde_json::Value;
use sqlx::postgres::PgConnection;
use sqlx::PgExecutor;
use uuid::Uuid;

/// `WebinarSessionContent` du back-office.
pub async fn lire<'e>(executor: impl PgExecutor<'e>, session_id: Uuid) -> Result<Option<Value>> {
    let c = sqlx::query_scalar!(
        r#"SELECT jsonb_build_object(
               'title', CASE WHEN s.published_at IS NULL AND s.title::jsonb = e.title::jsonb
                             THEN NULL ELSE s.title END,
               'subtitle', s.summary,
               'short_title', p.short_title,
               'edition_label', p.edition_label,
               'series_number', COALESCE(p.series_number,
                   CASE WHEN s.status <> 'cancelled' THEN
                        (SELECT count(*) FROM programme.sessions n
                          WHERE n.event_id = s.event_id AND n.status <> 'cancelled'
                            AND n.starts_at <= s.starts_at) END),
               'banner', NULL,
               'inherited_banner', media.attached_image('event', 'events', s.event_id, 'banner'),
               'format', s.format,
               'language_codes', to_jsonb(COALESCE(p.language_codes, '{fr}'::text[])),
               'context', s.description,
               'general_objective', p.general_objective,
               'specific_objectives', to_jsonb(COALESCE(p.specific_objectives, '{}'::platform.i18n_text[])),
               'themes', COALESCE((SELECT jsonb_agg(jsonb_build_object('title', t.title, 'body', t.body)
                                                    ORDER BY t.sort_order, t.created_at)
                                     FROM programme.webinar_session_themes t
                                    WHERE t.session_id = s.id), '[]'::jsonb),
               'target_audiences', to_jsonb(p.target_audiences),
               'inherited_target_audiences', to_jsonb(w.target_audiences),
               'partners', COALESCE((SELECT jsonb_agg(jsonb_build_object(
                               'organization_id', o.id, 'name', o.legal_name, 'acronym', o.acronym,
                               'logo', media.attached_image('org', 'organizations', o.id, 'logo'),
                               'role_code', t.code, 'sort_order', wp.sort_order)
                               ORDER BY wp.sort_order, o.legal_name)
                             FROM event.webinar_partners wp
                             JOIN org.organizations o ON o.id = wp.organization_id
                             JOIN reference.taxonomy_terms t ON t.id = wp.role_term_id
                            WHERE wp.event_id = s.event_id), '[]'::jsonb)) AS "contenu!"
             FROM programme.sessions s
             JOIN event.events e ON e.id = s.event_id
             JOIN event.webinar_settings w ON w.event_id = s.event_id
             LEFT JOIN programme.webinar_session_pages p ON p.session_id = s.id
            WHERE s.id = $1"#,
        session_id
    )
    .fetch_optional(executor)
    .await?;
    Ok(c)
}

pub struct Contenu<'a> {
    pub titre: Option<&'a Value>,
    pub sous_titre: Option<&'a Value>,
    pub contexte: Option<&'a Value>,
    pub format: &'a str,
    pub titre_court: Option<&'a Value>,
    pub libelle: Option<&'a Value>,
    pub numero: Option<i16>,
    pub objectif: Option<&'a Value>,
    pub objectifs: &'a [Value],
    pub publics: Option<&'a [Value]>,
    pub langues: &'a [String],
    pub themes_titres: &'a [Value],
    pub themes_corps: &'a [Option<Value>],
}

/// Un titre donné publie la séance : sans titre, elle reste un brouillon que le
/// public ne voit pas.
pub async fn enregistrer(conn: &mut PgConnection, session_id: Uuid, c: &Contenu<'_>) -> Result<()> {
    sqlx::query!(
        r#"UPDATE programme.sessions
              SET title = COALESCE($2::jsonb, title::jsonb),
                  summary = $3::jsonb,
                  description = $4::jsonb,
                  format = $5::text::event.participation_mode,
                  published_at = CASE WHEN $2::jsonb IS NOT NULL AND status <> 'cancelled'
                                      THEN COALESCE(published_at, now()) ELSE published_at END,
                  status = CASE WHEN $2::jsonb IS NOT NULL AND status = 'planned'
                                THEN 'scheduled'::programme.session_status ELSE status END
            WHERE id = $1"#,
        session_id,
        c.titre,
        c.sous_titre,
        c.contexte,
        c.format
    )
    .execute(&mut *conn)
    .await?;

    sqlx::query!(
        r#"INSERT INTO programme.webinar_session_pages
               (session_id, edition_label, short_title, series_number, general_objective,
                specific_objectives, target_audiences, language_codes)
           VALUES ($1, $2::jsonb, $3::jsonb, $4, $5::jsonb,
                   $6::jsonb[]::platform.i18n_text[], $7::jsonb[]::platform.i18n_text[], $8)
           ON CONFLICT (session_id) DO UPDATE
              SET edition_label = EXCLUDED.edition_label, short_title = EXCLUDED.short_title,
                  series_number = EXCLUDED.series_number, general_objective = EXCLUDED.general_objective,
                  specific_objectives = EXCLUDED.specific_objectives,
                  target_audiences = EXCLUDED.target_audiences, language_codes = EXCLUDED.language_codes"#,
        session_id,
        c.libelle,
        c.titre_court,
        c.numero,
        c.objectif,
        c.objectifs,
        c.publics,
        c.langues
    )
    .execute(&mut *conn)
    .await?;

    sqlx::query!(
        "DELETE FROM programme.webinar_session_themes WHERE session_id = $1",
        session_id
    )
    .execute(&mut *conn)
    .await?;
    sqlx::query!(
        r#"INSERT INTO programme.webinar_session_themes (session_id, title, body, sort_order)
           SELECT $1, t.titre::platform.i18n_text, t.corps::platform.i18n_text, (t.rang - 1)::smallint
             FROM unnest($2::jsonb[], $3::jsonb[]) WITH ORDINALITY AS t(titre, corps, rang)"#,
        session_id,
        c.themes_titres,
        c.themes_corps as &[Option<Value>]
    )
    .execute(conn)
    .await?;
    Ok(())
}
