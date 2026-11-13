//! Les séances de webinaires (12/11) : leur réunion naît avec elles, Zoom ou
//! Teams selon le cycle, et suit le cycle quand il change de plateforme
//! (`event.webinar.scheduled`). Toujours monté, Zoom configuré ou non : une
//! réunion Teams n'a besoin d'aucun fournisseur.
//!
//! La réunion Zoom d'une séance déplacée ou annulée suit déjà par
//! `live.sessions` ; ici, seule la réunion Teams, qui n'a pas de file.

use async_trait::async_trait;
use contracts::event::WEBINAR_SCHEDULED;
use contracts::programme::{
    SESSION_CANCELLED, SESSION_CREATED, SESSION_RESCHEDULED, SESSION_SCHEDULED,
};
use kernel::error::Result;
use kernel::events::{EventConsumer, OutboxEvent};
use sqlx::postgres::PgConnection;

use crate::repo::cross::{programme, webinaires as lecture};
use crate::repo::meetings;
use crate::service::{inscrits, webinaires};

pub struct WebinairesConsumer {
    pub zoom: bool,
}

#[async_trait]
impl EventConsumer for WebinairesConsumer {
    /// Inscrit dans `platform.inbox_events` : ne se renomme pas.
    fn name(&self) -> &'static str {
        "live.webinaires"
    }

    fn handles(&self, event_type: &str) -> bool {
        matches!(
            event_type,
            WEBINAR_SCHEDULED
                | SESSION_CREATED
                | SESSION_SCHEDULED
                | SESSION_RESCHEDULED
                | SESSION_CANCELLED
        )
    }

    async fn handle(&self, conn: &mut PgConnection, event: &OutboxEvent) -> Result<()> {
        if event.event_type == WEBINAR_SCHEDULED {
            let event_id = event
                .payload
                .get("event_id")
                .and_then(|v| v.as_str())
                .and_then(|v| v.parse().ok())
                .unwrap_or(event.aggregate_id);
            for session_id in lecture::seances_a_venir(conn, event_id).await? {
                webinaires::aligner_seance(conn, session_id, self.zoom).await?;
            }
            return Ok(());
        }
        let session_id = event.aggregate_id;
        let teams = meetings::reunion_active(conn, session_id)
            .await?
            .filter(|r| !r.est_zoom());
        match (event.event_type.as_str(), teams) {
            (SESSION_CANCELLED, Some(_)) => meetings::annuler_reunion(conn, session_id).await,
            (SESSION_CANCELLED, None) => Ok(()),
            (SESSION_RESCHEDULED, Some(_)) => {
                let Some(seance) = programme::seance(conn, session_id).await? else {
                    return Ok(());
                };
                let minutes = inscrits::duree_minutes(&seance);
                meetings::recaler_reunion(conn, session_id, seance.starts_at, minutes).await
            }
            _ => webinaires::aligner_seance(conn, session_id, self.zoom).await,
        }
    }
}
