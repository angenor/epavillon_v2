//! Le replay d'une séance de webinaire, envoyé aux absents (12/11).
//!
//! Aucun événement ne dit « replay publié » : la ligne de rediffusion peut
//! naître d'une vidéo déposée, d'un lien YouTube ou d'un enregistrement Zoom.
//! Le travail regarde donc, à partir de la fin de la séance (plus trente
//! minutes), si `v_public_schedule` porte un replay : toutes les heures le
//! premier jour, puis toutes les six heures, quatorze jours au plus. Dès
//! qu'il y est, et si le cycle le veut (`auto_publish_replay`), chaque absent
//! reçoit l'avis `programme.session.replay_published`, une fois (clé
//! `replay:{séance}:{personne}`). Sinon, l'équipe l'envoie à la main avec le
//! critère `absentees` des envois.
//!
//! Mis en file par le consommateur `engagement.webinaires` à la création et au
//! déplacement d'une séance de webinaire.

use async_trait::async_trait;
use contracts::engagement::{WebinarReplayResend, EMAIL_QUEUE, SEND_WEBINAR_REPLAY};
use contracts::negotiation::{Notification, NotificationSubject, NotificationText};
use kernel::db::Db;
use kernel::error::{ApiError, Result};
use kernel::jobs::{self, ClaimedJob, JobHandler, NewJob};
use serde::{Deserialize, Serialize};
use sqlx::postgres::PgConnection;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use crate::jobs::{notification_email, send_reminder::QUEUE};
use crate::repo::cross::{self, SeanceDeWebinaire};

pub const WEBINAR_REPLAY: &str = "engagement.webinar_replay";
pub const TYPE_REPLAY: &str = "programme.session.replay_published";

const PREMIER_JOUR: i32 = 24;
const ESSAIS_MAX: i32 = PREMIER_JOUR + 13 * 4;

#[derive(Debug, Serialize, Deserialize)]
struct Charge {
    session_id: Uuid,
    /// La fin de séance que la chaîne surveille (secondes Unix) : une séance
    /// déplacée relance une chaîne à sa nouvelle fin.
    ends_at: i64,
    essai: i32,
}

fn delai(essai: i32) -> Duration {
    if essai < PREMIER_JOUR {
        Duration::hours(1)
    } else {
        Duration::hours(6)
    }
}

async fn enfiler(conn: &mut PgConnection, c: &Charge, quand: OffsetDateTime) -> Result<()> {
    let job = NewJob {
        queue: QUEUE,
        ..NewJob::new(
            WEBINAR_REPLAY,
            serde_json::to_value(c).map_err(ApiError::internal)?,
        )
    }
    .idempotent(format!("{}:{}:{}", c.session_id, c.ends_at, c.essai))
    .at(quand);
    jobs::enqueue(conn, job).await?;
    Ok(())
}

/// Première veille : trente minutes après la fin de la séance.
pub async fn poser(
    conn: &mut PgConnection,
    session_id: Uuid,
    ends_at: OffsetDateTime,
) -> Result<()> {
    let c = Charge {
        session_id,
        ends_at: ends_at.unix_timestamp(),
        essai: 0,
    };
    enfiler(conn, &c, ends_at + Duration::minutes(30)).await
}

/// L'avis aux absents, composé ici : le consommateur générique n'en voit pas
/// passer l'événement.
pub fn avis(s: &SeanceDeWebinaire, session_id: Uuid, absents: Vec<Uuid>) -> Notification {
    Notification {
        type_code: TYPE_REPLAY.to_owned(),
        recipients: absents,
        title: NotificationText {
            fr: format!("Le replay est disponible : {}", s.titre_fr),
            en: format!("The replay is available: {}", s.titre_en),
        },
        body: NotificationText {
            fr: format!(
                "Vous n'avez pas pu suivre « {} » le {} ({}). Le replay est en ligne :",
                s.titre_fr, s.date_fr, s.timezone
            ),
            en: format!(
                "You could not attend \"{}\" on {} ({}). The replay is online:",
                s.titre_en, s.date_en, s.timezone
            ),
        },
        link_path: format!("/webinaires/{}/{}", s.event_slug, s.slug),
        subject: NotificationSubject {
            schema: "programme".to_owned(),
            table: "sessions".to_owned(),
            id: session_id,
        },
        group_key: Some(format!("{TYPE_REPLAY}:{session_id}")),
        replace: false,
        variables: serde_json::json!({
            "titre_session": s.titre_fr,
            "date_session": s.date_fr,
        }),
    }
}

pub struct WebinarReplay {
    db: Db,
}

impl WebinarReplay {
    pub fn new(db: Db) -> Self {
        Self { db }
    }
}

#[async_trait]
impl JobHandler for WebinarReplay {
    fn task(&self) -> &'static str {
        WEBINAR_REPLAY
    }

    fn queue(&self) -> &'static str {
        QUEUE
    }

    async fn run(&self, job: &ClaimedJob) -> Result<()> {
        let c: Charge = serde_json::from_value(job.payload.clone())
            .map_err(|e| ApiError::internal(format!("charge de replay illisible : {e}")))?;
        let pool = self.db.pool();
        let Some(s) = cross::seance_de_webinaire(pool, c.session_id).await? else {
            return Ok(());
        };
        if s.status == "cancelled" || !s.auto_publish_replay {
            return Ok(());
        }
        let mut tx = self.db.write(&job.context()).await?;
        if s.ends_at.unix_timestamp() != c.ends_at {
            poser(&mut tx, c.session_id, s.ends_at).await?;
            return tx.commit().await;
        }
        if !s.replay_en_ligne {
            if c.essai < ESSAIS_MAX {
                let suite = Charge {
                    essai: c.essai + 1,
                    ..c
                };
                enfiler(&mut tx, &suite, OffsetDateTime::now_utc() + delai(c.essai)).await?;
            }
            return tx.commit().await;
        }
        let absents = cross::absents(pool, c.session_id).await?;
        if !absents.is_empty() {
            let n = avis(&s, c.session_id, absents);
            notification_email::poser_avec_cle(&mut tx, &format!("replay:{}", c.session_id), &n)
                .await?;
        }
        tx.commit().await
    }
}

/// Le renvoi à la main, à une personne (back-office, 13/11) : clé neuve à
/// chaque geste, sans quoi le renvoi se fondrait dans l'envoi automatique.
pub struct ResendWebinarReplay {
    db: Db,
}

impl ResendWebinarReplay {
    pub fn new(db: Db) -> Self {
        Self { db }
    }
}

#[async_trait]
impl JobHandler for ResendWebinarReplay {
    fn task(&self) -> &'static str {
        SEND_WEBINAR_REPLAY
    }

    fn queue(&self) -> &'static str {
        EMAIL_QUEUE
    }

    async fn run(&self, job: &ClaimedJob) -> Result<()> {
        let c: WebinarReplayResend = serde_json::from_value(job.payload.clone())
            .map_err(|e| ApiError::internal(format!("charge de renvoi illisible : {e}")))?;
        let Some(s) = cross::seance_de_webinaire(self.db.pool(), c.session_id).await? else {
            return Ok(());
        };
        if !s.replay_en_ligne {
            return Ok(());
        }
        let mut tx = self.db.write(&job.context()).await?;
        let n = avis(&s, c.session_id, vec![c.person_id]);
        notification_email::poser_avec_cle(&mut tx, &format!("replay-renvoi:{}", job.id), &n)
            .await?;
        tx.commit().await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn l_avis_mene_a_la_page_de_la_seance() {
        let s = SeanceDeWebinaire {
            event_id: Uuid::nil(),
            ends_at: OffsetDateTime::UNIX_EPOCH,
            status: "completed".to_owned(),
            auto_publish_replay: true,
            replay_en_ligne: true,
            event_slug: "paco".to_owned(),
            slug: "finance-climat".to_owned(),
            titre_fr: "Finance climat".to_owned(),
            titre_en: "Climate finance".to_owned(),
            date_fr: "26/11/2026 à 10h00".to_owned(),
            date_en: "2026-11-26 at 10:00".to_owned(),
            timezone: "Europe/Paris".to_owned(),
        };
        let n = avis(&s, Uuid::nil(), vec![Uuid::nil()]);
        assert_eq!(n.link_path, "/webinaires/paco/finance-climat");
        assert!(n.body.fr.contains("26/11/2026 à 10h00 (Europe/Paris)"));
        assert_eq!(n.type_code, "programme.session.replay_published");
        assert_eq!(delai(0), Duration::hours(1));
        assert_eq!(delai(PREMIER_JOUR), Duration::hours(6));
    }
}
