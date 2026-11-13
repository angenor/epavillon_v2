//! `event.webinar.scheduled` → les séances futures du webinaire sont créées,
//! recalées, annulées ou retirées d'après `event.webinar_occurrences()`, relue
//! à jour : deux annonces rapprochées produisent le même calendrier, et le
//! rejeu est sans effet. Une séance tenue n'est jamais touchée.

use async_trait::async_trait;
use contracts::event::{WebinarScheduled, WEBINAR_SCHEDULED};
use kernel::error::{ApiError, Result};
use kernel::events::{EventConsumer, OutboxEvent};
use sqlx::postgres::PgConnection;

pub struct WebinairesConsumer;

#[async_trait]
impl EventConsumer for WebinairesConsumer {
    /// Inscrit dans `platform.inbox_events` : ne se renomme pas.
    fn name(&self) -> &'static str {
        "programme.webinaires"
    }

    fn handles(&self, event_type: &str) -> bool {
        event_type == WEBINAR_SCHEDULED
    }

    async fn handle(&self, conn: &mut PgConnection, event: &OutboxEvent) -> Result<()> {
        let charge: WebinarScheduled =
            serde_json::from_value(event.payload.clone()).map_err(ApiError::internal)?;
        if !crate::repo::webinaires::est_un_webinaire(&mut *conn, charge.event_id).await? {
            return Ok(());
        }
        crate::repo::webinaires::materialiser(conn, charge.event_id).await?;
        Ok(())
    }
}
