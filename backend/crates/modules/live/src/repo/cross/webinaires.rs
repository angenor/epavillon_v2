//! Les webinaires (12/11), en lecture seule : `event.webinar_settings` (la
//! plateforme d'un cycle), `platform.settings` (l'hôte Zoom des webinaires),
//! `programme.sessions` et `programme.registrations` (séances futures d'un
//! cycle, inscriptions à rapprocher d'un rapport de présence), `platform.jobs`
//! (liens de connexion envoyés).

use kernel::error::Result;
use sqlx::postgres::PgConnection;
use uuid::Uuid;

/// La connexion d'un webinaire, telle que le cycle la règle.
#[derive(Debug, Clone)]
pub struct ReglagesWebinaire {
    pub provider: String,
    pub teams_mode: Option<String>,
    pub teams_join_url: Option<String>,
    pub teams_registration_url: Option<String>,
}

impl ReglagesWebinaire {
    pub fn est_zoom(&self) -> bool {
        self.provider == "zoom"
    }
}

/// `None` : l'édition n'est pas un webinaire.
pub async fn reglages(
    conn: &mut PgConnection,
    event_id: Uuid,
) -> Result<Option<ReglagesWebinaire>> {
    let ligne = sqlx::query_as!(
        ReglagesWebinaire,
        r#"SELECT provider, teams_mode,
                  teams_join_url::text AS teams_join_url,
                  teams_registration_url::text AS teams_registration_url
             FROM event.webinar_settings
            WHERE event_id = $1"#,
        event_id
    )
    .fetch_optional(conn)
    .await?;
    Ok(ligne)
}

/// L'hôte Zoom des séances de cette édition quand c'est un webinaire et que le
/// réglage `live.zoom.webinar_host_user` en nomme un ; `None` : l'hôte habituel.
pub async fn hote_zoom(conn: &mut PgConnection, event_id: Uuid) -> Result<Option<String>> {
    let hote = sqlx::query_scalar!(
        r#"SELECT CASE WHEN event.is_webinar($1) THEN
                      (SELECT NULLIF(btrim(s.value #>> '{}'), '')
                         FROM platform.settings s
                        WHERE s.key = 'live.zoom.webinar_host_user')
                  END AS hote"#,
        event_id
    )
    .fetch_one(conn)
    .await?;
    Ok(hote)
}

/// Le rapport de participants Zoom en complément des notifications : réglage
/// `live.zoom.attendance_report`, absent ou faux par défaut (la portée
/// `report:read:admin` de l'application Zoom n'est pas vérifiée).
pub async fn rapport_zoom_demande(conn: &mut PgConnection) -> Result<bool> {
    let oui = sqlx::query_scalar!(
        r#"SELECT COALESCE((SELECT value = 'true'::jsonb FROM platform.settings
                             WHERE key = 'live.zoom.attendance_report'), false) AS "oui!""#
    )
    .fetch_one(conn)
    .await?;
    Ok(oui)
}

/// Les séances à venir et non annulées d'un webinaire : celles dont la
/// réunion suit la plateforme du cycle.
pub async fn seances_a_venir(conn: &mut PgConnection, event_id: Uuid) -> Result<Vec<Uuid>> {
    let ids = sqlx::query_scalar!(
        "SELECT id FROM programme.sessions
          WHERE event_id = $1 AND starts_at > now()
            AND status NOT IN ('cancelled', 'postponed')
          ORDER BY starts_at",
        event_id
    )
    .fetch_all(conn)
    .await?;
    Ok(ids)
}

/// Une inscription à rapprocher d'une ligne de rapport, par son adresse.
pub struct InscriptionARapprocher {
    pub registration_id: Uuid,
    pub email: String,
}

/// Les inscriptions de la séance, hors annulées, adresse en minuscules : la
/// plus récente par adresse.
pub async fn inscriptions_par_adresse(
    conn: &mut PgConnection,
    session_id: Uuid,
) -> Result<Vec<InscriptionARapprocher>> {
    let lignes = sqlx::query_as!(
        InscriptionARapprocher,
        r#"SELECT DISTINCT ON (lower(p.primary_email::text))
                  r.id AS registration_id, lower(p.primary_email::text) AS "email!"
             FROM programme.registrations r
             JOIN identity.people p ON p.id = r.person_id
            WHERE r.session_id = $1 AND r.status <> 'cancelled'
            ORDER BY lower(p.primary_email::text), r.created_at DESC"#,
        session_id
    )
    .fetch_all(conn)
    .await?;
    Ok(lignes)
}

/// Le nom de la personne qui importe, pour le bilan.
pub async fn nom_de(conn: &mut PgConnection, person_id: Uuid) -> Result<Option<String>> {
    let nom = sqlx::query_scalar!(
        "SELECT display_name FROM identity.people WHERE id = $1",
        person_id
    )
    .fetch_optional(conn)
    .await?
    .flatten();
    Ok(nom)
}

/// Inscriptions actives qui ont reçu leur lien (confirmation partie), et
/// celles qui sont passées par la page d'entrée du site.
pub async fn liens_et_passages(conn: &mut PgConnection, session_id: Uuid) -> Result<(i64, i64)> {
    let l = sqlx::query!(
        r#"SELECT count(*) FILTER (WHERE EXISTS (
                      SELECT 1 FROM platform.jobs j
                       WHERE j.task = 'engagement.send_registration'
                         AND j.status = 'succeeded'
                         AND j.idempotency_key LIKE r.id::text || ':%')) AS "liens!",
                  count(*) FILTER (WHERE r.joined_at IS NOT NULL) AS "passages!"
             FROM programme.registrations r
            WHERE r.session_id = $1 AND r.status IN ('registered', 'waitlisted', 'attended')"#,
        session_id
    )
    .fetch_one(conn)
    .await?;
    Ok((l.liens, l.passages))
}
