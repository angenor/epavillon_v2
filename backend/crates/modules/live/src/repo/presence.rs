//! `live.attendance_segments` (12/11) : un passage dans la salle par ligne.
//! Chaque écriture recalcule la présence de l'inscription rapprochée
//! (`live.tg_attendance_segments_record`, qui appelle
//! `programme.record_attendance`) : rien à faire ici de plus.

use kernel::error::Result;
use serde_json::Value;
use sqlx::postgres::PgConnection;
use time::OffsetDateTime;
use uuid::Uuid;

pub const TEAMS_REPORT: &str = "teams_report";
pub const ZOOM_WEBHOOK: &str = "zoom_webhook";
pub const ZOOM_REPORT: &str = "zoom_report";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Segment {
    pub registration_id: Option<Uuid>,
    pub participant_key: String,
    pub display_name: Option<String>,
    /// Déjà vérifiée contre la forme de `platform.email` : une adresse mal
    /// formée ferait échouer tout l'import.
    pub email: Option<String>,
    pub joined_at: OffsetDateTime,
    pub left_at: Option<OffsetDateTime>,
}

/// La forme de `platform.email` (000_bootstrap.sql), en minuscules.
pub fn adresse_valable(brut: &str) -> Option<String> {
    let a = brut.trim().to_lowercase();
    let (local, domaine) = a.split_once('@')?;
    let (_, tld) = domaine.rsplit_once('.')?;
    let propre = |t: &str| !t.is_empty() && !t.contains('@') && !t.chars().any(char::is_whitespace);
    (propre(local) && propre(domaine) && tld.chars().count() >= 2 && a.len() <= 320).then_some(a)
}

/// Réimporter remplace : les passages de cette source sont effacés puis
/// réécrits, dans la transaction de l'appelant.
pub async fn remplacer(
    conn: &mut PgConnection,
    meeting_id: Uuid,
    source: &str,
    segments: &[Segment],
) -> Result<()> {
    sqlx::query!(
        "DELETE FROM live.attendance_segments WHERE meeting_id = $1 AND source = $2",
        meeting_id,
        source
    )
    .execute(&mut *conn)
    .await?;
    ajouter(conn, meeting_id, source, segments).await
}

/// Ajoute sans rien effacer ; un passage déjà connu est laissé tel quel.
pub async fn ajouter(
    conn: &mut PgConnection,
    meeting_id: Uuid,
    source: &str,
    segments: &[Segment],
) -> Result<()> {
    if segments.is_empty() {
        return Ok(());
    }
    let inscriptions: Vec<Option<Uuid>> = segments.iter().map(|s| s.registration_id).collect();
    let cles: Vec<String> = segments.iter().map(|s| s.participant_key.clone()).collect();
    let noms: Vec<Option<String>> = segments.iter().map(|s| s.display_name.clone()).collect();
    let adresses: Vec<Option<String>> = segments.iter().map(|s| s.email.clone()).collect();
    let entrees: Vec<OffsetDateTime> = segments.iter().map(|s| s.joined_at).collect();
    let sorties: Vec<Option<OffsetDateTime>> = segments.iter().map(|s| s.left_at).collect();
    sqlx::query!(
        r#"INSERT INTO live.attendance_segments
               (meeting_id, source, registration_id, participant_key, display_name, email,
                joined_at, left_at)
           SELECT $1, $2, x.registration_id, x.participant_key, x.display_name,
                  x.email::platform.email, x.joined_at, x.left_at
             FROM unnest($3::uuid[], $4::text[], $5::text[], $6::text[],
                         $7::timestamptz[], $8::timestamptz[])
                  AS x(registration_id, participant_key, display_name, email, joined_at, left_at)
           ON CONFLICT ON CONSTRAINT ux_attendance_segments DO NOTHING"#,
        meeting_id,
        source,
        &inscriptions as &[Option<Uuid>],
        &cles,
        &noms as &[Option<String>],
        &adresses as &[Option<String>],
        &entrees,
        &sorties as &[Option<OffsetDateTime>]
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// Une notification d'entrée ou de sortie déjà appliquée à la réunion.
pub struct Mouvement {
    pub event_type: String,
    pub payload: Value,
}

/// Les entrées et sorties journalisées par les notifications Zoom, dans
/// l'ordre de réception. Seules les notifications vérifiées et appliquées.
pub async fn mouvements(conn: &mut PgConnection, meeting_id: Uuid) -> Result<Vec<Mouvement>> {
    let lignes = sqlx::query_as!(
        Mouvement,
        r#"SELECT event_type, payload
             FROM live.provider_webhook_events
            WHERE meeting_id = $1 AND signature_verified AND status = 'processed'
              AND event_type IN ('meeting.participant_joined', 'meeting.participant_left')
            ORDER BY received_at, id"#,
        meeting_id
    )
    .fetch_all(conn)
    .await?;
    Ok(lignes)
}

/// Les places de la réunion : de quoi rattacher une connexion à son
/// inscription, par l'identifiant d'inscrit Zoom ou par l'adresse.
pub struct PlaceConnue {
    pub registration_id: Uuid,
    pub external_registrant_id: Option<String>,
    pub email: String,
}

pub async fn places(conn: &mut PgConnection, meeting_id: Uuid) -> Result<Vec<PlaceConnue>> {
    let lignes = sqlx::query_as!(
        PlaceConnue,
        r#"SELECT registration_id AS "registration_id!", external_registrant_id,
                  lower(email::text) AS "email!"
             FROM live.meeting_participants
            WHERE meeting_id = $1 AND registration_id IS NOT NULL"#,
        meeting_id
    )
    .fetch_all(conn)
    .await?;
    Ok(lignes)
}

/// La réunion Zoom d'une séance, de quoi relire sa présence.
pub struct ReunionDeSeance {
    pub session_id: Uuid,
    pub event_id: Uuid,
    pub external_id: Option<String>,
    pub external_uuid: Option<String>,
    pub actual_end_at: Option<OffsetDateTime>,
}

pub async fn reunion_de_seance(
    conn: &mut PgConnection,
    meeting_id: Uuid,
) -> Result<Option<ReunionDeSeance>> {
    let ligne = sqlx::query_as!(
        ReunionDeSeance,
        r#"SELECT session_id AS "session_id!", event_id AS "event_id!", external_id,
                  external_uuid, actual_end_at
             FROM live.meetings
            WHERE id = $1 AND provider = 'zoom' AND session_id IS NOT NULL"#,
        meeting_id
    )
    .fetch_optional(conn)
    .await?;
    Ok(ligne)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn une_adresse_suit_la_forme_du_modele() {
        assert_eq!(
            adresse_valable(" Awa@Example.ORG "),
            Some("awa@example.org".to_owned())
        );
        assert_eq!(adresse_valable("awa@example"), None);
        assert_eq!(adresse_valable("awa@example.o"), None);
        assert_eq!(adresse_valable("a wa@example.org"), None);
        assert_eq!(adresse_valable("Awa Diallo"), None);
    }
}
