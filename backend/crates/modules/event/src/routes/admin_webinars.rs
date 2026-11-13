//! Le back-office des webinaires, part du module `event` : la liste, la
//! création, l'aperçu d'une règle, le détail, la mise à jour, les occurrences.
//!
//! Le préfixe `/admin/webinars` est partagé avec `programme` et `analytics` :
//! l'API le compose une seule fois, ce fichier n'y dépose que ses routes. Le
//! chemin littéral `/preview` précède `/{event_id}`.

use actix_web::{web, HttpRequest, HttpResponse};
use kernel::auth::Actor;
use kernel::error::Result;
use time::Date;
use uuid::Uuid;

use crate::domain::webinar::{CreateWebinarPayload, UpdateWebinarPayload, WebinarSchedule};
use crate::routes::contexte;
use crate::service::webinars as service;
use crate::state::EventState;

pub fn configurer(cfg: &mut web::ServiceConfig) {
    cfg.route("", web::get().to(lister))
        .route("", web::post().to(creer))
        .route("/preview", web::post().to(apercu))
        .route("/{event_id}", web::get().to(detail))
        .route("/{event_id}", web::patch().to(modifier))
        .route("/{event_id}/occurrences", web::get().to(occurrences))
        .route(
            "/{event_id}/occurrences/{original_date}/restore",
            web::post().to(restaurer),
        );
}

#[utoipa::path(
    get,
    description = "`WebinarListScreen` : tous les webinaires (cycles et réunions ponctuelles), leur frise de phases, l'état Zoom le plus grave des séances à venir, leurs décomptes et les alertes. Gardée par `event.webinar.manage` en portée `webinars` (ou globale).",
    path = "/admin/webinars",
    tag = "Back-office : webinaires",
    operation_id = "admin_webinaires_lister",
    responses(
        (status = 200, description = "WebinarListScreen", body = Object),
        (status = 401, description = "Aucune session", body = crate::routes::openapi::ApiErrorBody),
        (status = 403, description = "Permission absente", body = crate::routes::openapi::ApiErrorBody),
    )
)]
pub(crate) async fn lister(state: web::Data<EventState>, acteur: Actor) -> Result<HttpResponse> {
    service::garde_creation(state.pool(), acteur.0).await?;
    Ok(HttpResponse::Ok().json(service::lister(&state).await?))
}

#[utoipa::path(
    post,
    description = "`CreateWebinarPayload` → `WebinarCreated`. Un cycle crée sa série (`webinar_series`) et son édition ; une réunion ponctuelle rejoint la série partagée. Édition en ligne, sans pavillon, en brouillon ; réglages, dates retirées. Émet `event.webinar.scheduled` : les séances sont créées par le module programme, d'où `session_count` calculé sur la règle. `with_reminders` est lu sans effet ici (rappels : module engagement).",
    path = "/admin/webinars",
    tag = "Back-office : webinaires",
    operation_id = "admin_webinaires_creer",
    request_body = Object,
    responses(
        (status = 200, description = "WebinarCreated", body = Object),
        (status = 401, description = "Aucune session", body = crate::routes::openapi::ApiErrorBody),
        (status = 403, description = "Permission absente", body = crate::routes::openapi::ApiErrorBody),
        (status = 422, description = "Règle, fuseau, connexion ou titre invalides", body = crate::routes::openapi::ApiErrorBody),
    )
)]
pub(crate) async fn creer(
    requete: HttpRequest,
    state: web::Data<EventState>,
    acteur: Actor,
    corps: web::Json<CreateWebinarPayload>,
) -> Result<HttpResponse> {
    service::garde_creation(state.pool(), acteur.0).await?;
    let ctx = contexte(&requete, acteur);
    let cree = service::creer(&state, &ctx, acteur.0, corps.into_inner()).await?;
    Ok(HttpResponse::Ok().json(cree))
}

#[utoipa::path(
    post,
    description = "`WebinarSchedule` → `WebinarOccurrence[]` : les séances qu'une règle produit (`event.webinar_rule_occurrences`), sans exception ni séance, avant l'enregistrement.",
    path = "/admin/webinars/preview",
    tag = "Back-office : webinaires",
    operation_id = "admin_webinaires_apercu",
    request_body = Object,
    responses(
        (status = 200, description = "WebinarOccurrence[]", body = Object),
        (status = 401, description = "Aucune session", body = crate::routes::openapi::ApiErrorBody),
        (status = 403, description = "Permission absente", body = crate::routes::openapi::ApiErrorBody),
        (status = 422, description = "Règle ou fuseau invalides", body = crate::routes::openapi::ApiErrorBody),
    )
)]
pub(crate) async fn apercu(
    state: web::Data<EventState>,
    acteur: Actor,
    corps: web::Json<WebinarSchedule>,
) -> Result<HttpResponse> {
    service::garde_creation(state.pool(), acteur.0).await?;
    Ok(HttpResponse::Ok().json(service::apercu(&state, &corps).await?))
}

#[utoipa::path(
    get,
    description = "`WebinarDetail` : réglages, règle, connexion, partenaires, liens de partage, décomptes, alertes. Un événement qui n'est pas un webinaire rend 404.",
    path = "/admin/webinars/{event_id}",
    tag = "Back-office : webinaires",
    operation_id = "admin_webinaire_detail",
    params(("event_id" = Uuid, Path, description = "Édition du webinaire")),
    responses(
        (status = 200, description = "WebinarDetail", body = Object),
        (status = 401, description = "Aucune session", body = crate::routes::openapi::ApiErrorBody),
        (status = 403, description = "Permission absente", body = crate::routes::openapi::ApiErrorBody),
        (status = 404, description = "Inexistant ou pas un webinaire", body = crate::routes::openapi::ApiErrorBody),
    )
)]
pub(crate) async fn detail(
    state: web::Data<EventState>,
    acteur: Actor,
    chemin: web::Path<Uuid>,
) -> Result<HttpResponse> {
    let id = chemin.into_inner();
    service::garde(state.pool(), acteur.0, id).await?;
    Ok(HttpResponse::Ok().json(service::detail(&state, id).await?))
}

#[utoipa::path(
    patch,
    description = "`UpdateWebinarPayload` → `WebinarDetail`. Seuls les champs présents changent ; `null` efface un champ facultatif. Une règle ou une connexion changée émet `event.webinar.scheduled` : les séances futures sont recalées, leurs réunions suivent. `banner_asset_id` est ignoré : l'image se pose par les routes du module média.",
    path = "/admin/webinars/{event_id}",
    tag = "Back-office : webinaires",
    operation_id = "admin_webinaire_modifier",
    params(("event_id" = Uuid, Path, description = "Édition du webinaire")),
    request_body = Object,
    responses(
        (status = 200, description = "WebinarDetail", body = Object),
        (status = 401, description = "Aucune session", body = crate::routes::openapi::ApiErrorBody),
        (status = 403, description = "Permission absente", body = crate::routes::openapi::ApiErrorBody),
        (status = 404, description = "Inexistant ou pas un webinaire", body = crate::routes::openapi::ApiErrorBody),
        (status = 409, description = "Adresse déjà prise", body = crate::routes::openapi::ApiErrorBody),
        (status = 422, description = "Valeur refusée, sur son champ", body = crate::routes::openapi::ApiErrorBody),
    )
)]
pub(crate) async fn modifier(
    requete: HttpRequest,
    state: web::Data<EventState>,
    acteur: Actor,
    chemin: web::Path<Uuid>,
    corps: web::Json<UpdateWebinarPayload>,
) -> Result<HttpResponse> {
    let id = chemin.into_inner();
    service::garde(state.pool(), acteur.0, id).await?;
    let ctx = contexte(&requete, acteur);
    Ok(HttpResponse::Ok().json(service::modifier(&state, &ctx, id, corps.into_inner()).await?))
}

#[utoipa::path(
    get,
    description = "`WebinarOccurrence[]` : `event.webinar_occurrences`, la règle et ses exceptions ; une date retirée reste, sans instants ni rang.",
    path = "/admin/webinars/{event_id}/occurrences",
    tag = "Back-office : webinaires",
    operation_id = "admin_webinaire_occurrences",
    params(("event_id" = Uuid, Path, description = "Édition du webinaire")),
    responses(
        (status = 200, description = "WebinarOccurrence[]", body = Object),
        (status = 401, description = "Aucune session", body = crate::routes::openapi::ApiErrorBody),
        (status = 403, description = "Permission absente", body = crate::routes::openapi::ApiErrorBody),
        (status = 404, description = "Inexistant ou pas un webinaire", body = crate::routes::openapi::ApiErrorBody),
    )
)]
pub(crate) async fn occurrences(
    state: web::Data<EventState>,
    acteur: Actor,
    chemin: web::Path<Uuid>,
) -> Result<HttpResponse> {
    let id = chemin.into_inner();
    service::garde(state.pool(), acteur.0, id).await?;
    Ok(HttpResponse::Ok().json(service::occurrences(&state, id).await?))
}

#[utoipa::path(
    post,
    description = "→ `WebinarSessionRow`. Lève l'exception d'une date (retirée ou déplacée) et émet `event.webinar.scheduled` : la séance revient à la règle. La ligne rendue porte les instants de la règle ; 409 si la séance n'a pas encore été créée par le recalage.",
    path = "/admin/webinars/{event_id}/occurrences/{original_date}/restore",
    tag = "Back-office : webinaires",
    operation_id = "admin_webinaire_retablir_date",
    params(
        ("event_id" = Uuid, Path, description = "Édition du webinaire"),
        ("original_date" = String, Path, description = "Date produite par la règle, AAAA-MM-JJ"),
    ),
    responses(
        (status = 200, description = "WebinarSessionRow", body = Object),
        (status = 401, description = "Aucune session", body = crate::routes::openapi::ApiErrorBody),
        (status = 403, description = "Permission absente", body = crate::routes::openapi::ApiErrorBody),
        (status = 404, description = "Aucune exception à cette date", body = crate::routes::openapi::ApiErrorBody),
        (status = 409, description = "Séance pas encore créée", body = crate::routes::openapi::ApiErrorBody),
    )
)]
pub(crate) async fn restaurer(
    requete: HttpRequest,
    state: web::Data<EventState>,
    acteur: Actor,
    chemin: web::Path<(Uuid, String)>,
) -> Result<HttpResponse> {
    let (id, date) = chemin.into_inner();
    let format = time::macros::format_description!("[year]-[month]-[day]");
    let date = Date::parse(&date, format).map_err(|_| kernel::error::ApiError::not_found())?;
    service::garde(state.pool(), acteur.0, id).await?;
    let ctx = contexte(&requete, acteur);
    Ok(HttpResponse::Ok().json(service::restaurer(&state, &ctx, id, date).await?))
}
