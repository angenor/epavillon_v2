//! Le bilan d'un webinaire, calculé par le modèle (`130_analytics.sql` § 13).

use kernel::error::Result;
use serde_json::Value;
use sqlx::postgres::PgConnection;
use uuid::Uuid;

pub async fn bilan_du_cycle(conn: &mut PgConnection, event_id: Uuid) -> Result<Option<Value>> {
    let bilan = sqlx::query_scalar!(
        r#"SELECT analytics.webinar_cycle_stats($1) AS "bilan?: Value""#,
        event_id
    )
    .fetch_one(conn)
    .await?;

    Ok(bilan)
}

pub async fn bilan_de_seance(conn: &mut PgConnection, session_id: Uuid) -> Result<Option<Value>> {
    let bilan = sqlx::query_scalar!(
        r#"SELECT analytics.webinar_session_stats($1) AS "bilan?: Value""#,
        session_id
    )
    .fetch_one(conn)
    .await?;

    Ok(bilan)
}
