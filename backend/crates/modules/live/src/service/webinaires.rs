//! La réunion d'une séance de webinaire (12/11) : Zoom (une réunion par
//! séance, créée avec elle) ou Teams (lien collé, `not_required`).
//!
//! La plateforme du cycle (`event.webinar_settings.provider`) décide pour les
//! séances à venir dont la réunion a été posée d'office. Une réunion posée par
//! une personne (lien Teams collé, réunion Zoom recréée) est un choix propre à
//! la séance : le cycle ne la défait pas. Une séance commencée ne change jamais
//! de plateforme.

use kernel::auth::Perimeter;
use kernel::context::RequestContext;
use kernel::error::{ApiError, ErrorCode, Result};
use sqlx::postgres::PgConnection;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::domain::webinaire::{TeamsMeetingPayload, WebinarSessionConnection};
use crate::repo::cross::programme::{self, Seance};
use crate::repo::cross::webinaires::{self, ReglagesWebinaire};
use crate::repo::meetings;
use crate::repo::teams::{self, NouvelleReunionTeams};
use crate::service::{inscrits, meeting};
use crate::state::LiveState;

/// Met la réunion d'une séance de webinaire d'accord avec son cycle. Rien pour
/// une séance qui n'est pas d'un webinaire, passée, annulée ou reportée.
/// `zoom` faux : Zoom n'est pas configuré, aucune réunion Zoom ne naît.
pub async fn aligner_seance(conn: &mut PgConnection, session_id: Uuid, zoom: bool) -> Result<()> {
    let Some(seance) = programme::seance(conn, session_id).await? else {
        return Ok(());
    };
    let Some(reglages) = webinaires::reglages(conn, seance.event_id).await? else {
        return Ok(());
    };
    let maintenant = OffsetDateTime::now_utc();
    if matches!(seance.status.as_str(), "cancelled" | "postponed") || seance.ends_at <= maintenant {
        return Ok(());
    }
    let Some(active) = meetings::reunion_active(conn, session_id).await? else {
        return creer_selon_le_cycle(conn, &seance, &reglages, zoom).await;
    };
    if active.est_zoom() == reglages.est_zoom() {
        if !active.est_zoom() {
            suivre_les_liens_du_cycle(conn, session_id, &reglages).await?;
        }
        return Ok(());
    }
    if seance.starts_at <= maintenant || !teams::automatique(conn, active.id).await? {
        return Ok(());
    }
    if !reglages.est_zoom() || zoom {
        meetings::annuler_pour_changer(conn, session_id).await?;
        creer_selon_le_cycle(conn, &seance, &reglages, zoom).await?;
    }
    Ok(())
}

async fn creer_selon_le_cycle(
    conn: &mut PgConnection,
    seance: &Seance,
    reglages: &ReglagesWebinaire,
    zoom: bool,
) -> Result<()> {
    if reglages.est_zoom() {
        if zoom {
            inscrits::naitre_avec_ses_inscrits(conn, seance).await?;
        }
        return Ok(());
    }
    creer_teams(
        conn,
        seance,
        reglages.teams_join_url.as_deref(),
        reglages.teams_registration_url.as_deref(),
    )
    .await?;
    Ok(())
}

pub(crate) async fn creer_teams(
    conn: &mut PgConnection,
    seance: &Seance,
    join_url: Option<&str>,
    registration_url: Option<&str>,
) -> Result<Uuid> {
    let topic = inscrits::intitule(&seance.title);
    teams::creer(
        conn,
        &NouvelleReunionTeams {
            session_id: seance.id,
            event_id: seance.event_id,
            topic: &topic,
            scheduled_start_at: seance.starts_at,
            duration_minutes: inscrits::duree_minutes(seance),
            timezone: &seance.timezone,
            join_url,
            registration_url,
        },
    )
    .await
}

/// Une réunion Teams posée d'office reprend les liens du cycle quand ils changent.
async fn suivre_les_liens_du_cycle(
    conn: &mut PgConnection,
    session_id: Uuid,
    reglages: &ReglagesWebinaire,
) -> Result<()> {
    let Some(t) = teams::active(conn, session_id).await? else {
        return Ok(());
    };
    let differe = t.join_url != reglages.teams_join_url
        || t.registration_url != reglages.teams_registration_url;
    if t.automatique && differe {
        teams::modifier_liens(
            conn,
            t.id,
            reglages.teams_join_url.as_deref(),
            reglages.teams_registration_url.as_deref(),
            true,
        )
        .await?;
    }
    Ok(())
}

/// Un lien Teams saisi : `https://`, sans espace, 2 048 caractères au plus
/// (`platform.url`). Vide : aucun lien.
fn lien(brut: Option<&str>, champ: &str) -> Result<Option<String>> {
    let Some(l) = brut.map(str::trim).filter(|l| !l.is_empty()) else {
        return Ok(None);
    };
    let valable = l.starts_with("https://")
        && l.len() > "https://".len()
        && l.len() <= 2048
        && !l.chars().any(char::is_whitespace);
    if !valable {
        return Err(ApiError::validation(
            "Le lien doit commencer par https:// et ne contenir aucun espace.",
            champ,
        ));
    }
    Ok(Some(l.to_owned()))
}

/// `PUT /admin/sessions/{id}/meeting/teams` : la séance se tient sur Teams,
/// avec ce lien (nul : à coller plus tard). Une réunion Zoom à venir est
/// supprimée chez Zoom sans avis à ses inscrits : leur lien du site reste bon.
pub async fn definir_teams(
    state: &LiveState,
    ctx: &RequestContext,
    perimetre: &Perimeter,
    session_id: Uuid,
    entree: &TeamsMeetingPayload,
) -> Result<WebinarSessionConnection> {
    meeting::autoriser(state, perimetre, session_id).await?;
    let join_url = lien(entree.teams_join_url.as_deref(), "teams_join_url")?;
    let saisi = lien(
        entree.teams_registration_url.as_deref(),
        "teams_registration_url",
    )?;

    let mut tx = state.db().write(ctx).await?;
    let seance = programme::seance(&mut tx, session_id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    let reglages = webinaires::reglages(&mut tx, seance.event_id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    if seance.status == "cancelled" {
        return Err(ApiError::new(ErrorCode::LiveMeetingCancelled));
    }
    let registration_url = saisi.or_else(|| reglages.teams_registration_url.clone());

    match meetings::reunion_active(&mut tx, session_id).await? {
        Some(r) if r.est_zoom() => {
            if seance.starts_at <= OffsetDateTime::now_utc() {
                return Err(ApiError::with_message(
                    ErrorCode::Conflict,
                    "La séance a commencé sur Zoom : elle ne change plus de plateforme.",
                ));
            }
            meetings::annuler_pour_changer(&mut tx, session_id).await?;
            creer_teams(
                &mut tx,
                &seance,
                join_url.as_deref(),
                registration_url.as_deref(),
            )
            .await?;
        }
        Some(r) => {
            teams::modifier_liens(
                &mut tx,
                r.id,
                join_url.as_deref(),
                registration_url.as_deref(),
                false,
            )
            .await?;
        }
        None => {
            creer_teams(
                &mut tx,
                &seance,
                join_url.as_deref(),
                registration_url.as_deref(),
            )
            .await?;
        }
    }
    let connexion = connexion_teams(&mut tx, session_id, &reglages).await?;
    tx.commit().await?;
    Ok(connexion)
}

/// La connexion Teams d'une séance, telle que le back-office la montre.
async fn connexion_teams(
    conn: &mut PgConnection,
    session_id: Uuid,
    reglages: &ReglagesWebinaire,
) -> Result<WebinarSessionConnection> {
    let t = teams::active(conn, session_id)
        .await?
        .ok_or_else(|| ApiError::internal("réunion Teams introuvable après écriture"))?;
    let (links_sent, joined_page) = webinaires::liens_et_passages(conn, session_id).await?;
    Ok(WebinarSessionConnection {
        provider: "teams",
        // Une séance passée sur Teams dans un cycle Zoom : la passerelle.
        teams_mode: reglages
            .teams_mode
            .clone()
            .unwrap_or_else(|| "gateway".to_owned()),
        teams_join_url: t.join_url,
        teams_registration_url: t.registration_url,
        links_sent,
        joined_page,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_lien_teams_est_en_https_et_sans_espace() {
        let bon = "https://teams.microsoft.com/l/meetup-join/19%3ameeting";
        assert_eq!(lien(Some(bon), "x").unwrap().as_deref(), Some(bon));
        assert_eq!(lien(Some("  "), "x").unwrap(), None);
        assert_eq!(lien(None, "x").unwrap(), None);
        assert!(lien(Some("http://teams.microsoft.com/x"), "x").is_err());
        assert!(lien(Some("https://teams.microsoft.com/a b"), "x").is_err());
        assert!(lien(Some("https://"), "x").is_err());
    }
}
