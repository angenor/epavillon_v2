//! Les séances des webinaires : back-office et pages publiques.
//!
//! Garde unique : `event.webinar.manage` sur l'édition, après avoir vérifié
//! qu'elle est un webinaire (sinon 404, indiscernable d'un inexistant).
//! Déplacer ou retirer une séance née de la règle la fait bouger tout de suite
//! et annonce `programme.webinar_session.rescheduled`, que le module event
//! consigne en exception de date : le prochain recalage du cycle la respecte.

use contracts::engagement::{WebinarReplayResend, EMAIL_QUEUE, SEND_WEBINAR_REPLAY};
use contracts::programme::{
    WebinarSessionRescheduled, AGGREGATE_SCHEMA, AGGREGATE_SESSION, WEBINAR_SESSION_RESCHEDULED,
};
use kernel::auth::Scope;
use kernel::context::RequestContext;
use kernel::error::{ApiError, ErrorCode, Result};
use kernel::events::{emit, DomainEvent};
use kernel::jobs::{self, NewJob};
use serde_json::{json, Value};
use sqlx::postgres::PgConnection;
use sqlx::PgPool;
use time::{Date, OffsetDateTime, Time};
use uuid::Uuid;

use crate::domain::permissions::EVENT_WEBINAR_MANAGE;
use crate::domain::webinaires::{
    self as forme, AddWebinarSessionPayload, AddWebinarSpeakerPayload, OrigineDuPaneliste,
    RescheduleWebinarSessionPayload, UpdateWebinarSpeakerPayload, WebinarSessionContentPayload,
};
use crate::repo::registrations;
use crate::repo::webinaires::{self as depot, contenu, detail, intervenants};
use crate::state::ProgrammeState;

pub async fn garde_webinaire(pool: &PgPool, personne: Uuid, event_id: Uuid) -> Result<()> {
    if !depot::est_un_webinaire(pool, event_id).await? {
        return Err(ApiError::not_found());
    }
    kernel::auth::require_permission(pool, personne, EVENT_WEBINAR_MANAGE, Scope::Event(event_id))
        .await
}

/// Rend l'édition de la séance.
pub async fn garde_seance(pool: &PgPool, personne: Uuid, session_id: Uuid) -> Result<Uuid> {
    let event_id = depot::webinaire_de_seance(pool, session_id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    kernel::auth::require_permission(pool, personne, EVENT_WEBINAR_MANAGE, Scope::Event(event_id))
        .await?;
    Ok(event_id)
}

/// Les responsables des webinaires, hors de toute édition.
pub async fn garde_globale(pool: &PgPool, personne: Uuid) -> Result<()> {
    kernel::auth::require_permission(pool, personne, EVENT_WEBINAR_MANAGE, Scope::Webinars).await
}

pub async fn seances(state: &ProgrammeState, event_id: Uuid) -> Result<Vec<Value>> {
    depot::seances(state.pool(), event_id, None).await
}

async fn ligne(conn: &mut PgConnection, event_id: Uuid, session_id: Uuid) -> Result<Value> {
    depot::seances(conn, event_id, Some(session_id))
        .await?
        .pop()
        .ok_or_else(ApiError::not_found)
}

pub async fn ajouter(
    state: &ProgrammeState,
    ctx: &RequestContext,
    event_id: Uuid,
    p: AddWebinarSessionPayload,
) -> Result<Value> {
    let heure = forme::heure("local_start", &p.local_start)?;
    let mut tx = state.db().write(ctx).await?;
    let id = depot::ajouter_hors_regle(&mut tx, event_id, p.local_date, heure).await?;
    let ligne = ligne(&mut tx, event_id, id).await?;
    tx.commit().await?;
    Ok(ligne)
}

pub async fn deplacer(
    state: &ProgrammeState,
    ctx: &RequestContext,
    session_id: Uuid,
    p: RescheduleWebinarSessionPayload,
) -> Result<Value> {
    let heure = forme::heure("local_start", &p.local_start)?;
    let mut tx = state.db().write(ctx).await?;
    let origine = seance_modifiable(&mut tx, session_id).await?;
    depot::deplacer(&mut tx, session_id, p.local_date, heure).await?;
    if let Some(date) = origine.date_regle {
        annoncer(
            &mut tx,
            origine.event_id,
            session_id,
            date,
            Some((p.local_date, heure)),
        )
        .await?;
    }
    let ligne = ligne(&mut tx, origine.event_id, session_id).await?;
    tx.commit().await?;
    Ok(ligne)
}

pub async fn retirer(
    state: &ProgrammeState,
    ctx: &RequestContext,
    session_id: Uuid,
) -> Result<Value> {
    let mut tx = state.db().write(ctx).await?;
    let origine = seance_modifiable(&mut tx, session_id).await?;
    depot::annuler(&mut tx, session_id).await?;
    if let Some(date) = origine.date_regle {
        annoncer(&mut tx, origine.event_id, session_id, date, None).await?;
    }
    let ligne = ligne(&mut tx, origine.event_id, session_id).await?;
    tx.commit().await?;
    Ok(ligne)
}

/// Renvoie à un inscrit son lien personnel (nouveau jeton : l'ancien lien
/// cesse de valoir) ou, absent, le replay.
pub async fn renvoyer(
    state: &ProgrammeState,
    ctx: &RequestContext,
    session_id: Uuid,
    registration_id: Uuid,
    quoi: forme::ObjetDuRenvoi,
) -> Result<Value> {
    let mut tx = state.db().write(ctx).await?;
    let inscription = registrations::pour_renvoi(&mut tx, session_id, registration_id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    if inscription.status == "cancelled" {
        return Err(ApiError::with_message(
            ErrorCode::Conflict,
            "Cette inscription est annulée : il n'y a rien à renvoyer.",
        ));
    }
    match quoi {
        forme::ObjetDuRenvoi::Link => {
            crate::service::registration::donner_le_lien(&mut tx, registration_id, true).await?;
        }
        forme::ObjetDuRenvoi::Replay => {
            let charge = WebinarReplayResend {
                session_id,
                person_id: inscription.person_id,
            };
            let mut job = NewJob::new(
                SEND_WEBINAR_REPLAY,
                serde_json::to_value(&charge).map_err(ApiError::internal)?,
            )
            .idempotent(format!(
                "{registration_id}:replay:{}",
                OffsetDateTime::now_utc().unix_timestamp_nanos()
            ));
            job.queue = EMAIL_QUEUE;
            jobs::enqueue(&mut tx, job).await?;
        }
    }
    tx.commit().await?;
    Ok(json!({ "sent": true }))
}

async fn seance_modifiable(conn: &mut PgConnection, session_id: Uuid) -> Result<depot::Origine> {
    let origine = depot::origine(conn, session_id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    if origine.tenue {
        return Err(ApiError::with_message(
            ErrorCode::Conflict,
            "Une séance tenue garde son créneau.",
        ));
    }
    if origine.annulee {
        return Err(ApiError::with_message(
            ErrorCode::Conflict,
            "Cette séance est retirée : rétablissez sa date depuis le calendrier du webinaire.",
        ));
    }
    Ok(origine)
}

async fn annoncer(
    conn: &mut PgConnection,
    event_id: Uuid,
    session_id: Uuid,
    date_origine: Date,
    nouvelle: Option<(Date, Time)>,
) -> Result<()> {
    let charge = WebinarSessionRescheduled {
        event_id,
        session_id,
        original_date: date_origine,
        new_date: nouvelle.map(|(d, _)| d),
        new_start_time: nouvelle.map(|(_, h)| format!("{:02}:{:02}", h.hour(), h.minute())),
    };
    emit(
        conn,
        DomainEvent {
            aggregate_schema: AGGREGATE_SCHEMA,
            aggregate_type: AGGREGATE_SESSION,
            aggregate_id: session_id,
            event_type: WEBINAR_SESSION_RESCHEDULED,
            payload: serde_json::to_value(charge).map_err(ApiError::internal)?,
        },
    )
    .await?;
    Ok(())
}

// -----------------------------------------------------------------------------
// Contenu
// -----------------------------------------------------------------------------

pub async fn contenu(state: &ProgrammeState, session_id: Uuid) -> Result<Value> {
    contenu::lire(state.pool(), session_id)
        .await?
        .ok_or_else(ApiError::not_found)
}

pub async fn enregistrer_contenu(
    state: &ProgrammeState,
    ctx: &RequestContext,
    session_id: Uuid,
    p: WebinarSessionContentPayload,
) -> Result<Value> {
    if !forme::FORMATS.contains(&p.format.as_str()) {
        return Err(ApiError::validation("Format inconnu.", "format"));
    }
    let langues: Vec<String> = p
        .language_codes
        .iter()
        .map(|l| l.trim().to_lowercase())
        .filter(|l| !l.is_empty())
        .collect();
    if langues.is_empty() {
        return Err(ApiError::validation(
            "Indiquez au moins une langue.",
            "language_codes",
        ));
    }
    if p.series_number.is_some_and(|n| n <= 0) {
        return Err(ApiError::validation(
            "Le numéro de série est positif.",
            "series_number",
        ));
    }
    let titre = forme::i18n_ou_rien(p.title.as_ref());
    let sous_titre = forme::i18n_ou_rien(p.subtitle.as_ref());
    let contexte = forme::html_assaini(p.context.as_ref());
    let titre_court = forme::i18n_ou_rien(p.short_title.as_ref());
    let libelle = forme::i18n_ou_rien(p.edition_label.as_ref());
    let objectif = forme::i18n_ou_rien(p.general_objective.as_ref());
    let objectifs: Vec<Value> = p
        .specific_objectives
        .iter()
        .filter_map(|o| forme::i18n_ou_rien(Some(o)))
        .collect();
    let publics: Option<Vec<Value>> = p.target_audiences.as_ref().map(|liste| {
        liste
            .iter()
            .filter_map(|o| forme::i18n_ou_rien(Some(o)))
            .collect()
    });
    let themes: Vec<_> = p
        .themes
        .iter()
        .filter_map(|t| {
            forme::i18n_ou_rien(Some(&t.title))
                .map(|titre| (titre, forme::i18n_ou_rien(t.body.as_ref())))
        })
        .collect();
    let themes_titres: Vec<Value> = themes.iter().map(|(t, _)| t.clone()).collect();
    let themes_corps: Vec<Option<Value>> = themes.iter().map(|(_, c)| c.clone()).collect();

    let c = contenu::Contenu {
        titre: titre.as_ref(),
        sous_titre: sous_titre.as_ref(),
        contexte: contexte.as_ref(),
        format: &p.format,
        titre_court: titre_court.as_ref(),
        libelle: libelle.as_ref(),
        numero: p.series_number,
        objectif: objectif.as_ref(),
        objectifs: &objectifs,
        publics: publics.as_deref(),
        langues: &langues,
        themes_titres: &themes_titres,
        themes_corps: &themes_corps,
    };
    let mut tx = state.db().write(ctx).await?;
    contenu::enregistrer(&mut tx, session_id, &c).await?;
    tx.commit().await?;
    contenu(state, session_id).await
}

// -----------------------------------------------------------------------------
// Panélistes
// -----------------------------------------------------------------------------

pub async fn panelistes(state: &ProgrammeState, session_id: Uuid) -> Result<Vec<Value>> {
    intervenants::des_seances(state.pool(), &[session_id]).await
}

pub async fn groupes(state: &ProgrammeState, event_id: Uuid) -> Result<Vec<Value>> {
    let mut groupes = intervenants::groupes(state.pool(), event_id).await?;
    let ids: Vec<Uuid> = groupes
        .iter()
        .filter_map(|g| g["session_id"].as_str()?.parse().ok())
        .collect();
    let tous = intervenants::des_seances(state.pool(), &ids).await?;
    for groupe in &mut groupes {
        let id = groupe["session_id"].clone();
        let siens: Vec<Value> = tous
            .iter()
            .filter(|s| s["session_id"] == id)
            .cloned()
            .collect();
        if let Some(objet) = groupe.as_object_mut() {
            objet.insert("speakers".into(), Value::Array(siens));
        }
    }
    Ok(groupes)
}

pub async fn candidats(state: &ProgrammeState, q: &str) -> Result<Vec<Value>> {
    intervenants::candidats(state.pool(), q.trim()).await
}

async fn paneliste(conn: &mut PgConnection, session_id: Uuid, speaker_id: Uuid) -> Result<Value> {
    let id = json!(speaker_id);
    intervenants::des_seances(conn, &[session_id])
        .await?
        .into_iter()
        .find(|s| s["speaker_id"] == id)
        .ok_or_else(ApiError::not_found)
}

pub async fn ajouter_paneliste(
    state: &ProgrammeState,
    ctx: &RequestContext,
    session_id: Uuid,
    p: AddWebinarSpeakerPayload,
) -> Result<Value> {
    forme::role_valide(&p.role)?;
    let mut tx = state.db().write(ctx).await?;
    let id = match &p.origine {
        OrigineDuPaneliste::Existing { candidate_id } => {
            intervenants::ajouter_existant(&mut tx, session_id, *candidate_id, &p.role)
                .await
                .map_err(deja_la)?
                .ok_or_else(|| ApiError::validation("Personne inconnue.", "candidate_id"))?
        }
        OrigineDuPaneliste::New {
            first_name,
            last_name,
            position,
            organization_name,
            country_code,
            biography,
            ..
        } => {
            if first_name.trim().is_empty() || last_name.trim().is_empty() {
                return Err(ApiError::validation(
                    "Prénom et nom sont obligatoires.",
                    "last_name",
                ));
            }
            let fonction = forme::francais(position.as_ref());
            let bio = forme::i18n_ou_rien(biography.as_ref());
            let nouveau = intervenants::Nouveau {
                prenom: first_name,
                nom: last_name,
                fonction: fonction.as_deref(),
                organisation: organization_name
                    .as_deref()
                    .map(str::trim)
                    .filter(|o| !o.is_empty()),
                pays: country_code.as_deref(),
                bio: bio.as_ref(),
                role: &p.role,
            };
            intervenants::ajouter_nouveau(&mut tx, session_id, &nouveau)
                .await
                .map_err(deja_la)?
        }
    };
    let ligne = paneliste(&mut tx, session_id, id).await?;
    tx.commit().await?;
    Ok(ligne)
}

fn deja_la(e: ApiError) -> ApiError {
    if e.code == ErrorCode::Conflict {
        ApiError::with_message(
            ErrorCode::Conflict,
            "Cette personne intervient déjà dans cette séance avec ce rôle.",
        )
    } else {
        e
    }
}

pub async fn modifier_paneliste(
    state: &ProgrammeState,
    ctx: &RequestContext,
    session_id: Uuid,
    speaker_id: Uuid,
    p: UpdateWebinarSpeakerPayload,
) -> Result<Value> {
    if let Some(role) = &p.role {
        forme::role_valide(role)?;
    }
    let fonction = p.position.as_ref().map(|f| forme::francais(f.as_ref()));
    let organisation = p.organization_name.as_ref().map(|o| {
        o.as_deref()
            .map(str::trim)
            .filter(|o| !o.is_empty())
            .map(str::to_owned)
    });
    let bio = p
        .biography
        .as_ref()
        .map(|b| forme::i18n_ou_rien(b.as_ref()));
    let m = intervenants::Modification {
        role: p.role.as_deref(),
        poser_fonction: fonction.is_some(),
        fonction: fonction.as_ref().and_then(|f| f.as_deref()),
        poser_organisation: organisation.is_some(),
        organisation: organisation.as_ref().and_then(|o| o.as_deref()),
        poser_bio: bio.is_some(),
        bio: bio.as_ref().and_then(Option::as_ref),
    };
    let mut tx = state.db().write(ctx).await?;
    if !intervenants::modifier(&mut tx, session_id, speaker_id, &m)
        .await
        .map_err(deja_la)?
    {
        return Err(ApiError::not_found());
    }
    let ligne = paneliste(&mut tx, session_id, speaker_id).await?;
    tx.commit().await?;
    Ok(ligne)
}

pub async fn retirer_paneliste(
    state: &ProgrammeState,
    ctx: &RequestContext,
    session_id: Uuid,
    speaker_id: Uuid,
) -> Result<bool> {
    let mut tx = state.db().write(ctx).await?;
    let retire = intervenants::retirer(&mut tx, session_id, speaker_id).await?;
    tx.commit().await?;
    Ok(retire)
}

pub async fn ordonner(
    state: &ProgrammeState,
    ctx: &RequestContext,
    session_id: Uuid,
    ids: &[Uuid],
) -> Result<Vec<Value>> {
    let mut tx = state.db().write(ctx).await?;
    intervenants::ordonner(&mut tx, session_id, ids).await?;
    tx.commit().await?;
    panelistes(state, session_id).await
}

// -----------------------------------------------------------------------------
// Séance, inscrits
// -----------------------------------------------------------------------------

pub async fn detail(state: &ProgrammeState, session_id: Uuid) -> Result<Value> {
    detail::lire(state.pool(), session_id)
        .await?
        .ok_or_else(ApiError::not_found)
}
