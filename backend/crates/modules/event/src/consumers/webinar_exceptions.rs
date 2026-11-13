//! `programme.webinar_session.rescheduled` : une séance née de la règle a été
//! déplacée ou retirée depuis son écran. La séance a déjà bougé ; on consigne
//! l'exception de date pour que le prochain recalage du cycle la respecte.

use async_trait::async_trait;
use contracts::programme::{WebinarSessionRescheduled, WEBINAR_SESSION_RESCHEDULED};
use kernel::error::{ApiError, Result};
use kernel::events::{EventConsumer, OutboxEvent};
use sqlx::postgres::PgConnection;

pub struct WebinarExceptionsConsumer;

#[async_trait]
impl EventConsumer for WebinarExceptionsConsumer {
    /// Inscrit dans `platform.inbox_events` : ne se renomme pas.
    fn name(&self) -> &'static str {
        "event.webinar_exceptions"
    }

    fn handles(&self, event_type: &str) -> bool {
        event_type == WEBINAR_SESSION_RESCHEDULED
    }

    async fn handle(&self, conn: &mut PgConnection, event: &OutboxEvent) -> Result<()> {
        let charge: WebinarSessionRescheduled =
            serde_json::from_value(event.payload.clone()).map_err(ApiError::internal)?;
        crate::service::webinars::consigner_exception(conn, &charge).await
    }
}
