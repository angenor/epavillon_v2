//! Les séances de webinaires (12/11) : la veille du replay à envoyer aux
//! absents part avec la séance et la suit quand elle bouge
//! (`jobs/replay.rs`). Les rappels par défaut se posent dans
//! `engagement.reminders`, avant d'être matérialisés.

use async_trait::async_trait;
use contracts::programme::{SESSION_CREATED, SESSION_RESCHEDULED};
use kernel::error::Result;
use kernel::events::{EventConsumer, OutboxEvent};
use sqlx::postgres::PgConnection;
use time::format_description::well_known::Rfc3339;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::repo::cross;

pub struct WebinairesConsumer;

#[async_trait]
impl EventConsumer for WebinairesConsumer {
    /// Inscrit dans `platform.inbox_events` : ne se renomme pas.
    fn name(&self) -> &'static str {
        "engagement.webinaires"
    }

    fn handles(&self, event_type: &str) -> bool {
        matches!(event_type, SESSION_CREATED | SESSION_RESCHEDULED)
    }

    async fn handle(&self, conn: &mut PgConnection, event: &OutboxEvent) -> Result<()> {
        let texte = |cle: &str| event.payload.get(cle).and_then(|v| v.as_str());
        let Some(event_id) = texte("event_id").and_then(|v| v.parse::<Uuid>().ok()) else {
            return Ok(());
        };
        let Some(fin) = texte("ends_at").and_then(|v| OffsetDateTime::parse(v, &Rfc3339).ok())
        else {
            return Ok(());
        };
        if !cross::est_un_webinaire(conn, event_id).await? {
            return Ok(());
        }
        crate::jobs::replay::poser(conn, event.aggregate_id, fin).await
    }
}
