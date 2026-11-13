//! Le bilan des webinaires. Sans préfixe : `/admin/webinars` et
//! `/admin/webinar-sessions` sont partagés avec d'autres modules et composés
//! une seule fois par le crate `api`.

use actix_web::{web, HttpResponse};
use kernel::auth::Actor;
use kernel::error::Result;
use uuid::Uuid;

use crate::state::AnalyticsState;

pub fn configurer_cycle(cfg: &mut web::ServiceConfig) {
    cfg.route("/{event_id}/stats", web::get().to(bilan_du_cycle));
}

pub fn configurer_seance(cfg: &mut web::ServiceConfig) {
    cfg.route("/{session_id}/stats", web::get().to(bilan_de_seance));
}

#[utoipa::path(
    get,
    description = "`WebinarCycleStats` : bilan d'un cycle de webinaires (ou d'un ponctuel), calculé par `analytics.webinar_cycle_stats`. Exige `event.webinar.manage` sur l'édition.",
    path = "/admin/webinars/{event_id}/stats",
    tag = "Back-office : webinaires",
    operation_id = "admin_webinaire_bilan_du_cycle",
    params(("event_id" = Uuid, Path, description = "Édition du webinaire")),
    responses(
        (status = 200, description = "WebinarCycleStats", body = Object),
        (status = 401, description = "Aucune session, ou session close", body = crate::routes::openapi::ApiErrorBody),
        (status = 403, description = "`event.webinar.manage` absente sur l'édition", body = crate::routes::openapi::ApiErrorBody),
        (status = 404, description = "Édition inexistante ou qui n'est pas un webinaire : indiscernables", body = crate::routes::openapi::ApiErrorBody),
    ),
    security(("session" = []))
)]
pub(crate) async fn bilan_du_cycle(
    state: web::Data<AnalyticsState>,
    acteur: Actor,
    chemin: web::Path<Uuid>,
) -> Result<HttpResponse> {
    let bilan =
        crate::service::webinars::bilan_du_cycle(&state, acteur.0, chemin.into_inner()).await?;
    Ok(HttpResponse::Ok().json(bilan))
}

#[utoipa::path(
    get,
    description = "`WebinarSessionStats` : bilan d'une séance de webinaire, calculé par `analytics.webinar_session_stats`. Exige `event.webinar.manage` sur l'édition de la séance.",
    path = "/admin/webinar-sessions/{session_id}/stats",
    tag = "Back-office : webinaires",
    operation_id = "admin_webinaire_bilan_de_seance",
    params(("session_id" = Uuid, Path, description = "Séance du webinaire")),
    responses(
        (status = 200, description = "WebinarSessionStats", body = Object),
        (status = 401, description = "Aucune session, ou session close", body = crate::routes::openapi::ApiErrorBody),
        (status = 403, description = "`event.webinar.manage` absente sur l'édition de la séance", body = crate::routes::openapi::ApiErrorBody),
        (status = 404, description = "Séance inexistante ou hors d'un webinaire : indiscernables", body = crate::routes::openapi::ApiErrorBody),
    ),
    security(("session" = []))
)]
pub(crate) async fn bilan_de_seance(
    state: web::Data<AnalyticsState>,
    acteur: Actor,
    chemin: web::Path<Uuid>,
) -> Result<HttpResponse> {
    let bilan =
        crate::service::webinars::bilan_de_seance(&state, acteur.0, chemin.into_inner()).await?;
    Ok(HttpResponse::Ok().json(bilan))
}
