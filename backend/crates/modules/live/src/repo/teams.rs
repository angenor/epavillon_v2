//! Les réunions Teams des webinaires (12/11) : une ligne de `live.meetings`
//! saisie à la main, `sync_status = 'not_required'`, sans identifiant chez le
//! fournisseur. Rien ne part en file : le déclencheur ne regarde que `pending`
//! et `failed`.
//!
//! Le lien de connexion ne sort d'ici que vers l'accès d'un inscrit reconnu et
//! vers le back-office : `live.meetings_public` le cache.

use kernel::error::{ApiError, Result};
use serde_json::Value;
use sqlx::postgres::PgConnection;
use time::OffsetDateTime;
use uuid::Uuid;

pub struct NouvelleReunionTeams<'a> {
    pub session_id: Uuid,
    pub event_id: Uuid,
    pub topic: &'a str,
    pub scheduled_start_at: OffsetDateTime,
    pub duration_minutes: i32,
    pub timezone: &'a str,
    pub join_url: Option<&'a str>,
    pub registration_url: Option<&'a str>,
}

/// Crée la réunion Teams de la séance, ou rend celle qui vit déjà.
pub async fn creer(conn: &mut PgConnection, r: &NouvelleReunionTeams<'_>) -> Result<Uuid> {
    let cree = sqlx::query_scalar!(
        r#"INSERT INTO live.meetings
               (session_id, event_id, provider, topic, scheduled_start_at, duration_minutes,
                timezone, join_url, registration_url, requires_registration, status,
                sync_status, created_by)
           VALUES ($1, $2, 'teams', $3, $4, $5, $6::text::platform.timezone_name,
                   $7::text::platform.url, $8::text::platform.url, $8::text IS NULL,
                   'scheduled', 'not_required', platform.current_actor_id())
           ON CONFLICT (session_id) WHERE session_id IS NOT NULL
                                     AND status NOT IN ('cancelled', 'failed')
           DO NOTHING
           RETURNING id"#,
        r.session_id,
        r.event_id,
        r.topic,
        r.scheduled_start_at,
        r.duration_minutes,
        r.timezone,
        r.join_url,
        r.registration_url
    )
    .fetch_optional(&mut *conn)
    .await?;
    match cree {
        Some(id) => Ok(id),
        None => crate::repo::meetings::reunion_active(conn, r.session_id)
            .await?
            .map(|m| m.id)
            .ok_or_else(|| ApiError::internal("réunion Teams ni créée ni trouvée")),
    }
}

/// La réunion Teams vivante d'une séance.
pub struct ReunionTeams {
    pub id: Uuid,
    pub join_url: Option<String>,
    pub registration_url: Option<String>,
    /// Posée par le consommateur (aucun acteur) : elle suit le cycle. Posée
    /// par une personne : choix propre à la séance, que le cycle ne défait pas.
    pub automatique: bool,
    pub provider_payload: Value,
}

pub async fn active(conn: &mut PgConnection, session_id: Uuid) -> Result<Option<ReunionTeams>> {
    let ligne = sqlx::query_as!(
        ReunionTeams,
        r#"SELECT id, join_url::text AS join_url, registration_url::text AS registration_url,
                  created_by IS NULL AS "automatique!", provider_payload
             FROM live.meetings
            WHERE session_id = $1 AND provider = 'teams'
              AND status NOT IN ('cancelled', 'failed')"#,
        session_id
    )
    .fetch_optional(conn)
    .await?;
    Ok(ligne)
}

/// Les liens changent ; `garder_auteur` faux rend la réunion à la séance
/// (choix d'une personne), vrai la laisse suivre le cycle.
pub async fn modifier_liens(
    conn: &mut PgConnection,
    meeting_id: Uuid,
    join_url: Option<&str>,
    registration_url: Option<&str>,
    garder_auteur: bool,
) -> Result<()> {
    sqlx::query!(
        "UPDATE live.meetings
            SET join_url = $2::text::platform.url,
                registration_url = $3::text::platform.url,
                requires_registration = $3::text IS NULL,
                created_by = CASE WHEN $4 THEN created_by
                                  ELSE COALESCE(platform.current_actor_id(), created_by) END
          WHERE id = $1",
        meeting_id,
        join_url,
        registration_url,
        garder_auteur
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// Le bilan du dernier import de présence, gardé dans `provider_payload`
/// (`attendance_report`), et les heures que le rapport donne.
pub async fn noter_import(
    conn: &mut PgConnection,
    meeting_id: Uuid,
    bilan: &Value,
    debut: Option<OffsetDateTime>,
    fin: Option<OffsetDateTime>,
) -> Result<()> {
    let (debut, fin) = match (debut, fin) {
        (Some(d), Some(f)) if f < d => (Some(d), None),
        autre => autre,
    };
    sqlx::query!(
        "UPDATE live.meetings
            SET provider_payload = provider_payload || jsonb_build_object('attendance_report', $2::jsonb),
                actual_start_at = COALESCE($3, actual_start_at),
                actual_end_at = CASE
                    WHEN $4::timestamptz >= COALESCE($3, actual_start_at, $4) THEN $4
                    WHEN actual_end_at >= COALESCE($3, actual_start_at, actual_end_at)
                    THEN actual_end_at
                END
          WHERE id = $1",
        meeting_id,
        bilan,
        debut,
        fin
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// Vrai si la réunion (Zoom ou Teams) a été posée d'office, sans acteur.
pub async fn automatique(conn: &mut PgConnection, meeting_id: Uuid) -> Result<bool> {
    let oui = sqlx::query_scalar!(
        r#"SELECT created_by IS NULL AS "oui!" FROM live.meetings WHERE id = $1"#,
        meeting_id
    )
    .fetch_optional(conn)
    .await?;
    Ok(oui.unwrap_or(false))
}
