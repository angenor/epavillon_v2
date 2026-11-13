//! `live.webinar_attendance` : la réunion Zoom d'une séance de webinaire est
//! terminée, ses passages sont réécrits d'après les notifications reçues.
//! Dix minutes après la fin, le temps que les dernières sorties arrivent.
//!
//! Le rapport de participants Zoom ne vient qu'en complément, si le réglage
//! `live.zoom.attendance_report` le demande : sans la portée du rapport, Zoom
//! refuse, et le travail s'en tient aux notifications sans échouer.

use async_trait::async_trait;
use kernel::db::Db;
use kernel::error::{ApiError, Result};
use kernel::jobs::{self, ClaimedJob, JobHandler, NewJob};
use serde_json::json;
use sqlx::postgres::PgConnection;
use std::sync::Arc;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use crate::repo::cross::webinaires;
use crate::repo::meetings::FILE;
use crate::repo::presence;
use crate::service::presence::{complement_du_rapport, segments_des_notifications};
use crate::zoom::Zoom;

pub const WEBINAR_ATTENDANCE: &str = "live.webinar_attendance";

/// Met le relevé en file à la fin d'une réunion de webinaire ; rien pour une
/// autre réunion. Une réunion relancée puis terminée de nouveau a son relevé.
pub async fn poser(conn: &mut PgConnection, meeting_id: Uuid, fin: OffsetDateTime) -> Result<()> {
    let Some(r) = presence::reunion_de_seance(conn, meeting_id).await? else {
        return Ok(());
    };
    if webinaires::reglages(conn, r.event_id).await?.is_none() {
        return Ok(());
    }
    let mut job = NewJob::new(WEBINAR_ATTENDANCE, json!({ "meeting_id": meeting_id }))
        .idempotent(format!("{meeting_id}:{}", fin.unix_timestamp()))
        .at(OffsetDateTime::now_utc() + Duration::minutes(10));
    job.queue = FILE;
    jobs::enqueue(conn, job).await?;
    Ok(())
}

pub struct WebinarAttendance {
    db: Db,
    zoom: Arc<Zoom>,
}

impl WebinarAttendance {
    pub fn new(db: Db, zoom: Arc<Zoom>) -> Self {
        Self { db, zoom }
    }
}

#[async_trait]
impl JobHandler for WebinarAttendance {
    fn task(&self) -> &'static str {
        WEBINAR_ATTENDANCE
    }

    fn queue(&self) -> &'static str {
        FILE
    }

    async fn run(&self, job: &ClaimedJob) -> Result<()> {
        let meeting_id: Uuid = serde_json::from_value(job.payload["meeting_id"].clone())
            .map_err(ApiError::internal)?;

        let mut tx = self.db.write(&job.context()).await?;
        let Some(reunion) = presence::reunion_de_seance(&mut tx, meeting_id).await? else {
            return Ok(());
        };
        let mouvements = presence::mouvements(&mut tx, meeting_id).await?;
        let places = presence::places(&mut tx, meeting_id).await?;
        let segments = segments_des_notifications(&mouvements, &places, reunion.actual_end_at);
        presence::remplacer(&mut tx, meeting_id, presence::ZOOM_WEBHOOK, &segments).await?;
        let rapport = webinaires::rapport_zoom_demande(&mut tx).await?;
        tx.commit().await?;

        let occurrence = reunion.external_uuid.or(reunion.external_id);
        let (true, Some(occurrence)) = (rapport, occurrence) else {
            return Ok(());
        };
        let lignes = match self.zoom.client.participants_du_rapport(&occurrence).await {
            Ok(l) => l,
            Err(e) => {
                tracing::warn!(reunion = %meeting_id, erreur = %e, "rapport de participants Zoom indisponible : présence d'après les notifications seules");
                return Ok(());
            }
        };
        let complement = complement_du_rapport(&lignes, &places, &segments);
        let mut tx = self.db.write(&job.context()).await?;
        presence::remplacer(&mut tx, meeting_id, presence::ZOOM_REPORT, &complement).await?;
        tx.commit().await
    }
}
