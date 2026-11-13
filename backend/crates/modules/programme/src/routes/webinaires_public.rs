//! Les pages publiques des webinaires, sous `/webinars` (préfixe composé par
//! l'API). Aucune session exigée. L'inscription et l'accès au direct sont ceux
//! des activités (`/sessions/{id}/registrations`, `/sessions/{id}/meeting/access`).

use actix_web::{web, HttpRequest, HttpResponse};
use kernel::error::{ApiError, Result};

use crate::routes::json_revalide;
use crate::service::webinaires_pages as pages;
use crate::state::ProgrammeState;

const CACHE: &str = "public, max-age=0, must-revalidate";

pub fn configurer(cfg: &mut web::ServiceConfig) {
    cfg.route("", web::get().to(liste))
        .route("/{slug}", web::get().to(cycle))
        .route("/{slug}/sessions/{session}", web::get().to(seance));
}

#[utoipa::path(get, path = "/webinars", tag = "Webinaires",
    operation_id = "webinaires_liste",
    description = "`WebinarListPage` : les séances à venir (ouvertes, et occurrences prévues sans page) des webinaires listés, et les cartes des cycles listés.",
    responses((status = 200, description = "WebinarListPage", body = Object)))]
pub(crate) async fn liste(
    requete: HttpRequest,
    state: web::Data<ProgrammeState>,
) -> Result<HttpResponse> {
    json_revalide(&requete, &pages::liste_publique(&state).await?, CACHE)
}

#[utoipa::path(get, path = "/webinars/{slug}", tag = "Webinaires",
    operation_id = "webinaires_cycle",
    description = "`WebinarCyclePage`. 404 : cycle inconnu, non publié, ou réunion ponctuelle (elle n'a pas de page de cycle). Un cycle non listé reste accessible par son adresse.",
    params(("slug" = String, Path, description = "Adresse du cycle")),
    responses((status = 200, description = "WebinarCyclePage", body = Object),
              (status = 404, description = "Inconnu, non publié ou ponctuel", body = crate::routes::openapi::ApiErrorBody)))]
pub(crate) async fn cycle(
    requete: HttpRequest,
    state: web::Data<ProgrammeState>,
    chemin: web::Path<String>,
) -> Result<HttpResponse> {
    let page = pages::page_du_cycle(&state, &chemin)
        .await?
        .ok_or_else(ApiError::not_found)?;
    json_revalide(&requete, &page, CACHE)
}

#[utoipa::path(get, path = "/webinars/{slug}/sessions/{session}", tag = "Webinaires",
    operation_id = "webinaires_seance",
    description = "`WebinarSessionPage`. `{slug}` : le cycle ou la réunion ponctuelle ; `{session}` : l'adresse de la séance. 404 : inconnue ou non publiée.",
    params(("slug" = String, Path, description = "Adresse du webinaire"),
           ("session" = String, Path, description = "Adresse de la séance")),
    responses((status = 200, description = "WebinarSessionPage", body = Object),
              (status = 404, description = "Inconnue ou non publiée", body = crate::routes::openapi::ApiErrorBody)))]
pub(crate) async fn seance(
    requete: HttpRequest,
    state: web::Data<ProgrammeState>,
    chemin: web::Path<(String, String)>,
) -> Result<HttpResponse> {
    let (slug, seance) = chemin.into_inner();
    let page = pages::page_de_seance(&state, &slug, &seance)
        .await?
        .ok_or_else(ApiError::not_found)?;
    json_revalide(&requete, &page, CACHE)
}
