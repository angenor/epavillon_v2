//! `programme.v_public_schedule`, **telle quelle**.
//!
//! # Chaque colonne s'annote, une par une
//!
//! Une **vue** ne porte aucune contrainte de nullité, et SQLx le suppose : sans
//! annotation, chaque colonne traverserait en `Option`, y compris
//! l'identifiant. C'est la leçon de B3, et elle vaut ici deux fois — la vue est
//! la plus large du modèle.
//!
//! # Ce que la vue fait, et qu'on ne refait pas
//!
//! Le filtre sur `published_at`, le repli de couverture sur le dossier
//! d'origine, l'état temporel, l'agrégation des journées spéciales publiées, le
//! décompte des inscrits et les deux formes de thématiques. Les réécrire ici
//! produirait une seconde vérité, et c'est exactement ce que la vue existe pour
//! empêcher.

use kernel::error::Result;
use sqlx::PgExecutor;

use crate::domain::ids::{EventId, SessionId};
use crate::domain::sessions::PublicScheduleRow;

/// La programmation publique d'une édition.
///
/// **Vide — jamais une erreur — quand le programme n'est pas paru** : aucune
/// séance ne porte de date de publication, et la vue ne rend rien. C'est un état
/// normal, que l'écran annonce.
/// **Sans édition, ce sont les séances À VENIR de toutes les éditions.**
///
/// L'accueil du site compose une seule liste des prochaines séances, toutes COP
/// confondues : il n'a pas d'édition à nommer, et lui en faire choisir une le
/// ferait passer à côté de celles des autres. La lecture est alors bornée — les
/// séances passées sont écartées et le nombre de lignes est plafonné —, sans
/// quoi elle rendrait la programmation entière de toutes les éditions de
/// l'histoire de la plateforme à chaque affichage de la page d'accueil.
pub async fn programmation<'e>(
    executor: impl PgExecutor<'e>,
    event_id: Option<EventId>,
    // `limite` nulle = aucun plafond : `LIMIT NULL` vaut `LIMIT ALL` en
    // PostgreSQL, ce qui évite de composer deux requêtes pour une seule lecture.
    limite: Option<i64>,
) -> Result<Vec<PublicScheduleRow>> {
    lire(executor, event_id, limite, None).await
}

/// Les lignes publiées de ces séances, dans une édition : le déroulé d'un fil.
pub async fn des_seances<'e>(
    executor: impl PgExecutor<'e>,
    event_id: EventId,
    ids: &[uuid::Uuid],
) -> Result<Vec<PublicScheduleRow>> {
    lire(executor, Some(event_id), None, Some(ids)).await
}

async fn lire<'e>(
    executor: impl PgExecutor<'e>,
    event_id: Option<EventId>,
    limite: Option<i64>,
    ids: Option<&[uuid::Uuid]>,
) -> Result<Vec<PublicScheduleRow>> {
    let lignes = sqlx::query!(
        r#"SELECT v.id AS "id!", v.event_id AS "event_id!", v.event_day_id,
                  v.proposal_id, v.slug::text AS "slug!", v.title AS "title!",
                  v.summary, v.starts_at AS "starts_at!", v.ends_at AS "ends_at!",
                  v.timezone::text AS "timezone!", v.format::text AS "format!",
                  v.status::text AS "status!",
                  v.room_id, v.room_name, v.organization_id, v.organization_name,
                  v.organization_acronym, v.organization_country_code,
                  v.organization_country,
                  v.is_streamed AS "is_streamed!", v.broadcast_channel_id,
                  v.capacity::int4 AS "capacity?",
                  v.tracks AS "tracks!", v.cover,
                  v.temporal_state AS "temporal_state!",
                  v.registered_count AS "registered_count!",
                  v.theme_codes AS "theme_codes!", v.themes AS "themes!",
                  v.waitlist_enabled AS "waitlist_enabled!",
                  v.registration_required AS "registration_required!",
                  v.registration_opens_at, v.registration_closes_at,
                  v.waitlisted_count AS "waitlisted_count!",
                  v.listing_changed_at AS "listing_changed_at!",
                  v.language_codes::text[] AS "language_codes?",
                  v.replay_url, v.replay_duration_seconds,
                  v.organization_logo, v.organization_type_code,
                  v.proposals AS "proposals!",
                  v.organization_acronym_well_known AS "organization_acronym_well_known!",
                  v.organization_hosts_pavilion AS "organization_hosts_pavilion!"
             FROM programme.v_public_schedule v
            WHERE ($1::uuid IS NULL OR v.event_id = $1)
              AND ($1::uuid IS NOT NULL OR v.temporal_state IN ('upcoming', 'ongoing'))
              -- L'accueil et le bandeau du direct ne parlent que des COP (13/11).
              AND ($1::uuid IS NOT NULL OR NOT event.is_webinar(v.event_id))
              AND ($3::uuid[] IS NULL OR v.id = ANY($3))
            ORDER BY v.starts_at, v.id
            LIMIT $2"#,
        event_id.map(|e| e.0),
        limite,
        ids as Option<&[uuid::Uuid]>
    )
    .fetch_all(executor)
    .await?;

    Ok(lignes
        .into_iter()
        .map(|l| PublicScheduleRow {
            id: l.id,
            event_id: l.event_id,
            event_day_id: l.event_day_id,
            proposal_id: l.proposal_id,
            slug: l.slug,
            title: l.title,
            summary: l.summary,
            starts_at: l.starts_at,
            ends_at: l.ends_at,
            timezone: l.timezone,
            format: l.format,
            status: l.status,
            room_id: l.room_id,
            room_name: l.room_name,
            organization_id: l.organization_id,
            organization_name: l.organization_name,
            organization_acronym: l.organization_acronym,
            organization_country_code: l.organization_country_code,
            organization_country: l.organization_country,
            is_streamed: l.is_streamed,
            broadcast_channel_id: l.broadcast_channel_id,
            capacity: l.capacity,
            tracks: l.tracks,
            cover: l.cover,
            temporal_state: l.temporal_state,
            registered_count: l.registered_count,
            theme_codes: l.theme_codes,
            themes: l.themes,
            waitlist_enabled: l.waitlist_enabled,
            registration_required: l.registration_required,
            registration_opens_at: l.registration_opens_at,
            registration_closes_at: l.registration_closes_at,
            waitlisted_count: l.waitlisted_count,
            listing_changed_at: l.listing_changed_at,
            language_codes: l.language_codes,
            replay_url: l.replay_url,
            replay_duration_seconds: l.replay_duration_seconds,
            organization_logo: l.organization_logo,
            organization_type_code: l.organization_type_code,
            proposals: l.proposals,
            organization_acronym_well_known: l.organization_acronym_well_known,
            organization_hosts_pavilion: l.organization_hosts_pavilion,
        })
        .collect())
}

/// Une séance **publiée**, par son adresse d'URL dans son édition.
///
/// **Une adresse inconnue et une séance non publiée rendent le même refus** : la
/// vue filtre déjà sur `published_at`, et le service n'a donc rien à distinguer.
pub async fn par_adresse<'e>(
    executor: impl PgExecutor<'e>,
    event_id: EventId,
    slug: &str,
) -> Result<Option<PublicScheduleRow>> {
    // **Aucun plafond ici.** Cette lecture cherche une séance précise dans une
    // édition : la borner ferait rendre « introuvable » pour une séance qui
    // existe, simplement parce qu'elle arrive tard dans le programme.
    Ok(programmation(executor, Some(event_id), None)
        .await?
        .into_iter()
        .find(|s| s.slug == slug))
}

/// Ce que la page d'une séance ajoute à sa ligne de programme. Lue sur la
/// séance déjà trouvée dans la vue : elle est donc publiée.
pub struct ComplementDeSeance {
    pub description: Option<serde_json::Value>,
    /// Les objectifs du dossier de la séance, montrés sur sa page (02/11) ;
    /// nuls pour une séance sans dossier ou une séance commune.
    pub objectives: Option<serde_json::Value>,
    pub allows_questions: bool,
    pub is_recorded: bool,
    pub cancelled_reason: Option<serde_json::Value>,
}

pub async fn complement<'e>(
    executor: impl PgExecutor<'e>,
    session_id: SessionId,
) -> Result<Option<ComplementDeSeance>> {
    let ligne = sqlx::query_as!(
        ComplementDeSeance,
        r#"SELECT s.description AS "description: serde_json::Value",
                  p.objectives AS "objectives?: serde_json::Value",
                  s.allows_questions, s.is_recorded,
                  s.cancelled_reason AS "cancelled_reason: serde_json::Value"
             FROM programme.sessions s
             LEFT JOIN programme.proposals p ON p.id = s.proposal_id
            WHERE s.id = $1"#,
        session_id.as_uuid()
    )
    .fetch_optional(executor)
    .await?;

    Ok(ligne)
}
