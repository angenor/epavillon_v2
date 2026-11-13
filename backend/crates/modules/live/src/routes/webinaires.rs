//! La réunion et la présence d'une séance de webinaire (12/11). Routes plates
//! sous `/admin/sessions/…`, comme celles de la réunion Zoom (voir `admin.rs`).

use actix_web::{web, HttpRequest, HttpResponse};
use kernel::auth::Perimeter;
use kernel::error::Result;
use uuid::Uuid;

use crate::domain::webinaire::{TeamsAttendanceImport, TeamsMeetingPayload};
use crate::service::{presence, webinaires};
use crate::state::LiveState;

pub fn chemins_admin(cfg: &mut web::ServiceConfig) {
    cfg.route(
        "/admin/sessions/{session_id}/meeting/teams",
        web::put().to(definir_teams),
    )
    .route(
        "/admin/sessions/{session_id}/attendance",
        web::post().to(importer_presence),
    );
}

#[utoipa::path(
    put,
    description = "`TeamsMeetingPayload` → `WebinarSessionConnection` (variante `teams`). La séance d'un webinaire se tient sur Teams, avec ce lien de connexion (`null` : à coller plus tard) ; `teams_registration_url`, hors contrat, colle le formulaire Microsoft d'une séance en mode `external` (absent : celui du cycle). Une réunion Zoom à venir est supprimée chez Zoom **sans avis à ses inscrits**, dont le lien du site reste valable. Aucun appel à Microsoft : `sync_status = not_required`.\n\nLe lien n'est jamais rendu par une lecture publique : seul l'accès d'un inscrit (`GET /sessions/{id}/meeting/access`) le donne. Le choix vaut pour la séance : un changement de plateforme du cycle ne le défait pas.\n\nExige `live.meeting.manage` sur l'édition (portée `webinars` comprise). **404** si la séance n'est pas d'un webinaire. `LIVE_MEETING_CANCELLED` (409) séance annulée, `CONFLICT` (409) séance commencée sur Zoom, 422 lien mal formé.",
    path = "/admin/sessions/{session_id}/meeting/teams",
    tag = "Back-office : réunions Zoom",
    operation_id = "admin_seance_reunion_teams",
    params(("session_id" = Uuid, Path, description = "Séance d'un webinaire")),
    request_body(content = Object, description = "TeamsMeetingPayload"),
    responses(
        (status = 200, description = "WebinarSessionConnection", body = Object),
        (status = 401, description = "Aucune session", body = crate::routes::openapi::ApiErrorBody),
        (status = 403, description = "Périmètre vide ou permission absente", body = crate::routes::openapi::ApiErrorBody),
        (status = 404, description = "Séance inconnue, hors périmètre, ou pas d'un webinaire", body = crate::routes::openapi::ApiErrorBody),
        (status = 409, description = "LIVE_MEETING_CANCELLED ou CONFLICT", body = crate::routes::openapi::ApiErrorBody),
        (status = 422, description = "Lien mal formé", body = crate::routes::openapi::ApiErrorBody),
    ),
    security(("session" = []))
)]
pub(crate) async fn definir_teams(
    state: web::Data<LiveState>,
    requete: HttpRequest,
    perimetre: Perimeter,
    chemin: web::Path<Uuid>,
    corps: web::Json<TeamsMeetingPayload>,
) -> Result<HttpResponse> {
    let connexion = webinaires::definir_teams(
        &state,
        &crate::routes::contexte_de(&requete, perimetre.person_id),
        &perimetre,
        chemin.into_inner(),
        &corps.into_inner(),
    )
    .await?;
    Ok(HttpResponse::Ok().json(connexion))
}

#[utoipa::path(
    post,
    description = "`TeamsAttendanceImport` → `AttendanceImportResult`. Les lignes du rapport de présence Teams, déjà lues par le site, deviennent des passages (`live.attendance_segments`, source `teams_report`), rapprochés des inscriptions de la séance par l'adresse ; la présence de chaque inscription rapprochée suit (`programme.record_attendance`). Organisateurs, présentateurs, lignes sans heure d'entrée et doublons sont ignorés.\n\n**Réimporter remplace** l'import précédent. Le bilan est gardé sur la réunion (`provider_payload.attendance_report`). Sans réunion (mode `external`), une réunion Teams sans lien est posée pour porter la présence.\n\nExige `live.meeting.manage` sur l'édition. **404** si la séance n'est pas d'un webinaire. `CONFLICT` (409) si elle se tient sur Zoom, `LIVE_MEETING_CANCELLED` (409) si elle est annulée, 422 pour une autre source ou plus de 10 000 lignes.",
    path = "/admin/sessions/{session_id}/attendance",
    tag = "Back-office : réunions Zoom",
    operation_id = "admin_seance_presence_importer",
    params(("session_id" = Uuid, Path, description = "Séance d'un webinaire")),
    request_body(content = Object, description = "TeamsAttendanceImport"),
    responses(
        (status = 200, description = "AttendanceImportResult", body = Object),
        (status = 401, description = "Aucune session", body = crate::routes::openapi::ApiErrorBody),
        (status = 403, description = "Périmètre vide ou permission absente", body = crate::routes::openapi::ApiErrorBody),
        (status = 404, description = "Séance inconnue, hors périmètre, ou pas d'un webinaire", body = crate::routes::openapi::ApiErrorBody),
        (status = 409, description = "CONFLICT ou LIVE_MEETING_CANCELLED", body = crate::routes::openapi::ApiErrorBody),
        (status = 422, description = "Source ou volume refusés", body = crate::routes::openapi::ApiErrorBody),
    ),
    security(("session" = []))
)]
pub(crate) async fn importer_presence(
    state: web::Data<LiveState>,
    requete: HttpRequest,
    perimetre: Perimeter,
    chemin: web::Path<Uuid>,
    corps: web::Json<TeamsAttendanceImport>,
) -> Result<HttpResponse> {
    let bilan = presence::importer_teams(
        &state,
        &crate::routes::contexte_de(&requete, perimetre.person_id),
        &perimetre,
        chemin.into_inner(),
        &corps.into_inner(),
    )
    .await?;
    Ok(HttpResponse::Ok().json(bilan))
}
