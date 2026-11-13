//! Les webinaires côté `event` : la règle, les réglages, les partenaires, et
//! l'annonce `event.webinar.scheduled` que le module programme consomme pour
//! créer et recaler les séances futures.
//!
//! Gardes : créer exige `event.webinar.manage` en portée `webinars` (aucune
//! édition n'existe encore) ; le reste se teste en portée de l'édition, que la
//! base accepte pour un webinaire et refuse pour une COP.

use contracts::event::{WebinarScheduled, AGGREGATE_SCHEMA, AGGREGATE_WEBINAR, WEBINAR_SCHEDULED};
use kernel::auth::Scope;
use kernel::context::RequestContext;
use kernel::error::{ApiError, ErrorCode, Result};
use kernel::events::{emit, DomainEvent};
use serde_json::{json, Value};
use sqlx::postgres::PgConnection;
use sqlx::PgPool;
use time::Date;
use uuid::Uuid;

use crate::domain::permissions::EVENT_WEBINAR_MANAGE;
use crate::domain::webinar::{
    self as forme, CreateWebinarPayload, UpdateWebinarPayload, WebinarSchedule, KIND_CYCLE,
};
use crate::repo::{cross_webinars, webinars as depot};
use crate::state::EventState;

/// Fuseau de l'horloge du bandeau de la liste.
const FUSEAU_IFDD: &str = "Europe/Paris";

pub async fn garde_creation(pool: &PgPool, personne: Uuid) -> Result<()> {
    kernel::auth::require_permission(pool, personne, EVENT_WEBINAR_MANAGE, Scope::Webinars).await
}

/// Un identifiant qui n'est pas un webinaire est indiscernable d'un inexistant.
pub async fn garde(pool: &PgPool, personne: Uuid, event_id: Uuid) -> Result<()> {
    if !depot::est_un_webinaire(pool, event_id).await? {
        return Err(ApiError::not_found());
    }
    kernel::auth::require_permission(pool, personne, EVENT_WEBINAR_MANAGE, Scope::Event(event_id))
        .await
}

async fn regle_valide(pool: &PgPool, schedule: &WebinarSchedule) -> Result<()> {
    forme::verifier_regle(schedule)?;
    if !depot::fuseau_valide(pool, &schedule.timezone).await? {
        return Err(ApiError::validation(
            "Fuseau horaire inconnu.",
            "schedule.timezone",
        ));
    }
    if !(15..=480).contains(&schedule.duration_minutes) {
        return Err(ApiError::validation(
            "La durée d'une séance va de 15 minutes à 8 heures.",
            "schedule.duration_minutes",
        ));
    }
    Ok(())
}

pub async fn apercu(state: &EventState, schedule: &WebinarSchedule) -> Result<Vec<Value>> {
    regle_valide(state.pool(), schedule).await?;
    let regle = depot::Regle::de(schedule, schedule.heure_locale()?);
    depot::apercu(state.pool(), &regle).await
}

pub async fn creer(
    state: &EventState,
    ctx: &RequestContext,
    acteur: Uuid,
    payload: CreateWebinarPayload,
) -> Result<Value> {
    forme::verifier_creation(&payload)?;
    regle_valide(state.pool(), &payload.schedule).await?;
    let francais = titre_francais(&payload.title)?;

    let regle = depot::Regle::de(&payload.schedule, payload.schedule.heure_locale()?);
    let (seances, debut, fin) = depot::bornes(state.pool(), &regle, &payload.removed_dates).await?;
    let (Some(debut), Some(fin)) = (debut, fin) else {
        return Err(ApiError::validation(
            "Cette règle ne produit aucune séance.",
            "schedule.rule",
        ));
    };

    let mut tx = state.db().write(ctx).await?;
    let slug = adresse_libre(&mut tx, &francais).await?;
    let series_id = if payload.kind == KIND_CYCLE {
        depot::creer_serie(&mut tx, &slug, &payload.title).await?
    } else {
        depot::serie_des_ponctuels(&mut tx)
            .await?
            .ok_or_else(|| ApiError::internal("série webinaires_ponctuels absente du semis"))?
    };
    let annee = debut
        .to_offset(time::UtcOffset::UTC)
        .year()
        .clamp(2000, 2100) as i16;

    let edition = depot::NouvelleEdition {
        series_id,
        annee,
        titre: &payload.title,
        slug: &slug,
        fuseau: &payload.schedule.timezone,
        debut,
        fin,
        auteur: acteur,
    };
    let event_id = depot::creer_edition(&mut tx, &edition).await?;
    let reglages = depot::Reglages {
        regle: &regle,
        connexion: payload.connection.colonnes(),
        waitlist_enabled: payload.waitlist_enabled,
    };
    depot::creer_reglages(&mut tx, event_id, &reglages).await?;
    if !payload.removed_dates.is_empty() {
        depot::retirer_des_dates(&mut tx, event_id, &payload.removed_dates).await?;
    }
    annoncer(&mut tx, event_id, true).await?;
    tx.commit().await?;

    let zoom = matches!(
        payload.connection,
        crate::domain::webinar::WebinarConnectionSettings::Zoom { .. }
    );
    Ok(json!({
        "event_id": event_id,
        "kind": payload.kind,
        "session_count": seances,
        "meetings_queued": if zoom { seances } else { 0 },
    }))
}

pub async fn lister(state: &EventState) -> Result<Value> {
    let (rows, alerts) = cross_webinars::liste(state.pool(), None).await?;
    Ok(json!({ "rows": rows, "alerts": alerts, "timezone": FUSEAU_IFDD }))
}

pub async fn detail(state: &EventState, event_id: Uuid) -> Result<Value> {
    let mut detail = cross_webinars::detail(state.pool(), event_id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    let (_, alertes) = cross_webinars::liste(state.pool(), Some(event_id)).await?;
    let slug = detail["slug"].as_str().unwrap_or_default().to_owned();
    let base = state
        .config()
        .app_public_url
        .trim_end_matches('/')
        .to_owned();
    if let Some(objet) = detail.as_object_mut() {
        objet.insert(
            "public_url".into(),
            json!(format!("{base}/webinaires/{slug}")),
        );
        objet.insert("alerts".into(), alertes);
    }
    Ok(detail)
}

pub async fn occurrences(state: &EventState, event_id: Uuid) -> Result<Vec<Value>> {
    depot::occurrences(state.pool(), event_id).await
}

pub async fn modifier(
    state: &EventState,
    ctx: &RequestContext,
    event_id: Uuid,
    p: UpdateWebinarPayload,
) -> Result<Value> {
    if let Some(schedule) = &p.schedule {
        regle_valide(state.pool(), schedule).await?;
    }
    if let Some(titre) = &p.title {
        titre_francais(titre)?;
    }
    if let Some(statut) = &p.status {
        if ![
            "draft",
            "announced",
            "ongoing",
            "completed",
            "cancelled",
            "suspended",
        ]
        .contains(&statut.as_str())
        {
            return Err(ApiError::validation("Statut inconnu.", "status"));
        }
    }

    let mut tx = state.db().write(ctx).await?;
    let edition = depot::Edition {
        titre: p.title.as_ref(),
        slug: p.slug.as_deref(),
        statut: p.status.as_deref(),
        mode: p.format.as_deref(),
    };
    depot::modifier_edition(&mut tx, event_id, &edition).await?;

    let champs = depot::Champs {
        poser_sous_titre: p.subtitle.is_some(),
        sous_titre: p.subtitle.as_ref().and_then(Option::as_ref),
        is_listed: p.is_listed,
        poser_jauge: p.capacity.is_some(),
        jauge: p.capacity.flatten(),
        waitlist_enabled: p.waitlist_enabled,
        poser_cloture: p.registration_closes_before_minutes.is_some(),
        cloture: p.registration_closes_before_minutes.flatten(),
        asks_profile: p.asks_profile,
        auto_publish_replay: p.auto_publish_replay,
        publics: p.target_audiences.as_deref(),
    };
    depot::modifier_champs(&mut tx, event_id, &champs).await?;

    if let Some(connexion) = &p.connection {
        depot::modifier_connexion(&mut tx, event_id, &connexion.colonnes()).await?;
    }
    if let Some(partenaires) = &p.partners {
        let orgs: Vec<Uuid> = partenaires.iter().map(|x| x.organization_id).collect();
        let roles: Vec<String> = partenaires.iter().map(|x| x.role_code.clone()).collect();
        let inconnus = depot::remplacer_partenaires(&mut tx, event_id, &orgs, &roles).await?;
        if !inconnus.is_empty() {
            return Err(ApiError::validation(
                format!("Rôle de partenaire inconnu : {}.", inconnus.join(", ")),
                "partners",
            ));
        }
    }
    if let Some(schedule) = &p.schedule {
        let regle = depot::Regle::de(schedule, schedule.heure_locale()?);
        depot::modifier_regle(&mut tx, event_id, &regle).await?;
        depot::recaler_bornes(&mut tx, event_id).await?;
    }
    // Une plateforme changée fait suivre les réunions des séances futures (module live).
    if p.schedule.is_some() || p.connection.is_some() {
        annoncer(&mut tx, event_id, false).await?;
    }
    tx.commit().await?;

    detail(state, event_id).await
}

/// Lève l'exception d'une date (retirée ou déplacée) : la séance revient à la
/// règle au prochain recalage, que l'annonce déclenche.
pub async fn restaurer(
    state: &EventState,
    ctx: &RequestContext,
    event_id: Uuid,
    date_origine: Date,
) -> Result<Value> {
    let mut tx = state.db().write(ctx).await?;
    if !depot::lever_exception(&mut tx, event_id, date_origine).await? {
        return Err(ApiError::not_found());
    }
    depot::recaler_bornes(&mut tx, event_id).await?;
    annoncer(&mut tx, event_id, false).await?;
    let ligne = cross_webinars::ligne_de_seance(&mut *tx, event_id, date_origine).await?;
    tx.commit().await?;
    ligne.ok_or_else(|| {
        ApiError::with_message(
            ErrorCode::Conflict,
            "La date est rétablie ; sa séance sera créée dans un instant.",
        )
    })
}

/// Consigne une exception décidée depuis l'écran d'une séance (consommateur de
/// `programme.webinar_session.rescheduled`). Aucune annonce : la séance a déjà bougé.
pub async fn consigner_exception(
    conn: &mut PgConnection,
    charge: &contracts::programme::WebinarSessionRescheduled,
) -> Result<()> {
    let heure = match charge.new_start_time.as_deref() {
        Some(h) => Some(forme::heure("new_start_time", h)?),
        None => None,
    };
    depot::poser_exception(
        conn,
        charge.event_id,
        charge.original_date,
        charge.new_date,
        heure,
    )
    .await?;
    depot::recaler_bornes(conn, charge.event_id).await
}

async fn annoncer(conn: &mut PgConnection, event_id: Uuid, is_new: bool) -> Result<()> {
    let charge =
        serde_json::to_value(WebinarScheduled { event_id, is_new }).map_err(ApiError::internal)?;
    emit(
        conn,
        DomainEvent {
            aggregate_schema: AGGREGATE_SCHEMA,
            aggregate_type: AGGREGATE_WEBINAR,
            aggregate_id: event_id,
            event_type: WEBINAR_SCHEDULED,
            payload: charge,
        },
    )
    .await?;
    Ok(())
}

fn titre_francais(titre: &Value) -> Result<String> {
    titre
        .get("fr")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| ApiError::validation("Le titre en français est obligatoire.", "title"))
}

/// L'adresse du titre, suffixée sur collision.
async fn adresse_libre(conn: &mut PgConnection, titre: &str) -> Result<String> {
    let base = depot::slugifier(&mut *conn, titre)
        .await?
        .filter(|s| s.len() >= 2)
        .unwrap_or_else(|| "webinaire".to_owned());
    let base: String = base.chars().take(150).collect();
    let base = base.trim_end_matches('-').to_owned();
    for n in 1..=20u8 {
        let candidat = if n == 1 {
            base.clone()
        } else {
            format!("{base}-{n}")
        };
        if depot::adresse_libre(&mut *conn, &candidat).await? {
            return Ok(candidat);
        }
    }
    Err(ApiError::with_message(
        ErrorCode::Conflict,
        "Trop de webinaires portent déjà ce titre : changez-le légèrement.",
    )
    .field("title"))
}
