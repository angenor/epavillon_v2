//! Le back-office des séances de webinaire. Trois préfixes partagés, composés
//! une fois par l'API : `/admin/webinars`, `/admin/webinar-sessions`,
//! `/admin/webinar-speakers`. Les chemins littéraux (`/speakers/order`,
//! `/registrants.csv`) précèdent les chemins paramétrés de même méthode.

use actix_web::{web, HttpRequest, HttpResponse};
use kernel::auth::Actor;
use kernel::error::Result;
use serde::Deserialize;
use serde_json::json;
use uuid::Uuid;

use crate::domain::webinaires::{
    AddWebinarSessionPayload, AddWebinarSpeakerPayload, ListeQuery,
    RescheduleWebinarSessionPayload, ResendToRegistrantPayload, SpeakerOrderPayload,
    UpdateWebinarSpeakerPayload, WebinarSessionContentPayload,
};
use crate::routes::contexte_de;
use crate::service::{webinaires as service, webinaires_pages as pages};
use crate::state::ProgrammeState;

pub fn sous_webinars(cfg: &mut web::ServiceConfig) {
    cfg.route("/{event_id}/sessions", web::get().to(seances))
        .route("/{event_id}/sessions", web::post().to(ajouter_seance))
        .route("/{event_id}/speakers", web::get().to(groupes))
        .route("/{event_id}/registrants.csv", web::get().to(personnes_csv))
        .route("/{event_id}/registrants", web::get().to(personnes));
}

pub fn sous_webinar_sessions(cfg: &mut web::ServiceConfig) {
    cfg.route("/{session_id}", web::get().to(detail))
        .route("/{session_id}/schedule", web::patch().to(deplacer))
        .route("/{session_id}/withdraw", web::post().to(retirer))
        .route("/{session_id}/content", web::get().to(contenu))
        .route("/{session_id}/content", web::put().to(enregistrer_contenu))
        .route("/{session_id}/speakers/order", web::put().to(ordonner))
        .route("/{session_id}/speakers", web::get().to(panelistes))
        .route("/{session_id}/speakers", web::post().to(ajouter_paneliste))
        .route(
            "/{session_id}/speakers/{speaker_id}",
            web::patch().to(modifier_paneliste),
        )
        .route(
            "/{session_id}/speakers/{speaker_id}",
            web::delete().to(retirer_paneliste),
        )
        .route(
            "/{session_id}/registrants/{registration_id}/resend",
            web::post().to(renvoyer),
        )
        .route("/{session_id}/registrants.csv", web::get().to(inscrits_csv))
        .route("/{session_id}/registrants", web::get().to(inscrits));
}

pub fn sous_webinar_speakers(cfg: &mut web::ServiceConfig) {
    cfg.route("/candidates", web::get().to(candidats));
}

#[utoipa::path(get, path = "/admin/webinars/{event_id}/sessions", tag = "Back-office : webinaires",
    operation_id = "admin_webinaire_seances",
    description = "`WebinarSessionRow[]` : toutes les séances du webinaire, retirées et annulées comprises, avec leur phase, leur rang, l'état de leur réunion et leurs décomptes.",
    params(("event_id" = Uuid, Path, description = "Édition du webinaire")),
    responses((status = 200, description = "WebinarSessionRow[]", body = Object),
              (status = 403, description = "Permission absente", body = crate::routes::openapi::ApiErrorBody),
              (status = 404, description = "Inexistant ou pas un webinaire", body = crate::routes::openapi::ApiErrorBody)))]
pub(crate) async fn seances(
    state: web::Data<ProgrammeState>,
    acteur: Actor,
    chemin: web::Path<Uuid>,
) -> Result<HttpResponse> {
    let id = chemin.into_inner();
    service::garde_webinaire(state.pool(), acteur.0, id).await?;
    Ok(HttpResponse::Ok().json(service::seances(&state, id).await?))
}

#[utoipa::path(post, path = "/admin/webinars/{event_id}/sessions", tag = "Back-office : webinaires",
    operation_id = "admin_webinaire_ajouter_seance",
    description = "`AddWebinarSessionPayload` → `WebinarSessionRow`. Une séance hors règle, en brouillon, dans la salle en ligne ; le recalage du cycle ne la touche jamais.",
    params(("event_id" = Uuid, Path, description = "Édition du webinaire")), request_body = Object,
    responses((status = 200, description = "WebinarSessionRow", body = Object),
              (status = 404, description = "Inexistant ou pas un webinaire", body = crate::routes::openapi::ApiErrorBody),
              (status = 422, description = "Date ou heure invalides", body = crate::routes::openapi::ApiErrorBody)))]
pub(crate) async fn ajouter_seance(
    requete: HttpRequest,
    state: web::Data<ProgrammeState>,
    acteur: Actor,
    chemin: web::Path<Uuid>,
    corps: web::Json<AddWebinarSessionPayload>,
) -> Result<HttpResponse> {
    let id = chemin.into_inner();
    service::garde_webinaire(state.pool(), acteur.0, id).await?;
    let ctx = contexte_de(&requete, acteur.0);
    Ok(HttpResponse::Ok().json(service::ajouter(&state, &ctx, id, corps.into_inner()).await?))
}

#[utoipa::path(get, path = "/admin/webinars/{event_id}/speakers", tag = "Back-office : webinaires",
    operation_id = "admin_webinaire_panelistes",
    description = "`WebinarSpeakerGroup[]` : les panélistes, séance par séance.",
    params(("event_id" = Uuid, Path, description = "Édition du webinaire")),
    responses((status = 200, description = "WebinarSpeakerGroup[]", body = Object),
              (status = 404, description = "Inexistant ou pas un webinaire", body = crate::routes::openapi::ApiErrorBody)))]
pub(crate) async fn groupes(
    state: web::Data<ProgrammeState>,
    acteur: Actor,
    chemin: web::Path<Uuid>,
) -> Result<HttpResponse> {
    let id = chemin.into_inner();
    service::garde_webinaire(state.pool(), acteur.0, id).await?;
    Ok(HttpResponse::Ok().json(service::groupes(&state, id).await?))
}

#[utoipa::path(get, path = "/admin/webinars/{event_id}/registrants", tag = "Back-office : webinaires",
    operation_id = "admin_webinaire_personnes",
    description = "`WebinarCyclePeoplePage` : une ligne par personne, une marque par séance publiée. `filter` : `all`, `loyal` (deux séances ou plus), `single`.",
    params(("event_id" = Uuid, Path, description = "Édition du webinaire"),
           ("filter" = Option<String>, Query, description = "CyclePeopleFilter"),
           ("q" = Option<String>, Query, description = "Nom, adresse, organisation"),
           ("page" = Option<i32>, Query, description = "Page, à partir de 1")),
    responses((status = 200, description = "WebinarCyclePeoplePage", body = Object),
              (status = 404, description = "Inexistant ou pas un webinaire", body = crate::routes::openapi::ApiErrorBody)))]
pub(crate) async fn personnes(
    state: web::Data<ProgrammeState>,
    acteur: Actor,
    chemin: web::Path<Uuid>,
    q: web::Query<ListeQuery>,
) -> Result<HttpResponse> {
    let id = chemin.into_inner();
    service::garde_webinaire(state.pool(), acteur.0, id).await?;
    Ok(HttpResponse::Ok().json(pages::personnes_du_cycle(&state, id, &q).await?))
}

#[utoipa::path(get, path = "/admin/webinars/{event_id}/registrants.csv", tag = "Back-office : webinaires",
    operation_id = "admin_webinaire_personnes_csv",
    description = "`WebinarCsvExport` : les personnes du cycle en CSV (BOM UTF-8, point-virgule), une colonne par séance.",
    params(("event_id" = Uuid, Path, description = "Édition du webinaire")),
    responses((status = 200, description = "WebinarCsvExport", body = Object),
              (status = 404, description = "Inexistant ou pas un webinaire", body = crate::routes::openapi::ApiErrorBody)))]
pub(crate) async fn personnes_csv(
    state: web::Data<ProgrammeState>,
    acteur: Actor,
    chemin: web::Path<Uuid>,
) -> Result<HttpResponse> {
    let id = chemin.into_inner();
    service::garde_webinaire(state.pool(), acteur.0, id).await?;
    Ok(HttpResponse::Ok().json(pages::csv_du_cycle(&state, id).await?))
}

#[utoipa::path(get, path = "/admin/webinar-sessions/{session_id}", tag = "Back-office : webinaires",
    operation_id = "admin_seance_webinaire_detail",
    description = "`WebinarSessionDetail` : la séance, sa réunion, sa présence, son replay, ses panélistes.",
    params(("session_id" = Uuid, Path, description = "Séance")),
    responses((status = 200, description = "WebinarSessionDetail", body = Object),
              (status = 404, description = "Inexistante ou pas d'un webinaire", body = crate::routes::openapi::ApiErrorBody)))]
pub(crate) async fn detail(
    state: web::Data<ProgrammeState>,
    acteur: Actor,
    chemin: web::Path<Uuid>,
) -> Result<HttpResponse> {
    let id = chemin.into_inner();
    service::garde_seance(state.pool(), acteur.0, id).await?;
    Ok(HttpResponse::Ok().json(service::detail(&state, id).await?))
}

#[utoipa::path(patch, path = "/admin/webinar-sessions/{session_id}/schedule", tag = "Back-office : webinaires",
    operation_id = "admin_seance_webinaire_deplacer",
    description = "`RescheduleWebinarSessionPayload` → `WebinarSessionRow`. La séance bouge tout de suite ; née de la règle, sa date est consignée en exception (module event). Une séance tenue ou retirée rend 409. `notify_registrants` est sans effet : le courriel suit tout changement de créneau (module engagement).",
    params(("session_id" = Uuid, Path, description = "Séance")), request_body = Object,
    responses((status = 200, description = "WebinarSessionRow", body = Object),
              (status = 404, description = "Inexistante ou pas d'un webinaire", body = crate::routes::openapi::ApiErrorBody),
              (status = 409, description = "Séance tenue ou retirée", body = crate::routes::openapi::ApiErrorBody)))]
pub(crate) async fn deplacer(
    requete: HttpRequest,
    state: web::Data<ProgrammeState>,
    acteur: Actor,
    chemin: web::Path<Uuid>,
    corps: web::Json<RescheduleWebinarSessionPayload>,
) -> Result<HttpResponse> {
    let id = chemin.into_inner();
    service::garde_seance(state.pool(), acteur.0, id).await?;
    let ctx = contexte_de(&requete, acteur.0);
    Ok(HttpResponse::Ok().json(service::deplacer(&state, &ctx, id, corps.into_inner()).await?))
}

#[utoipa::path(post, path = "/admin/webinar-sessions/{session_id}/withdraw", tag = "Back-office : webinaires",
    operation_id = "admin_seance_webinaire_retirer",
    description = "→ `WebinarSessionRow`. Retire (annule) une séance à venir ; née de la règle, sa date est consignée retirée et se rétablit par `POST /admin/webinars/{event_id}/occurrences/{original_date}/restore`.",
    params(("session_id" = Uuid, Path, description = "Séance")),
    responses((status = 200, description = "WebinarSessionRow", body = Object),
              (status = 404, description = "Inexistante ou pas d'un webinaire", body = crate::routes::openapi::ApiErrorBody),
              (status = 409, description = "Séance tenue ou déjà retirée", body = crate::routes::openapi::ApiErrorBody)))]
pub(crate) async fn retirer(
    requete: HttpRequest,
    state: web::Data<ProgrammeState>,
    acteur: Actor,
    chemin: web::Path<Uuid>,
) -> Result<HttpResponse> {
    let id = chemin.into_inner();
    service::garde_seance(state.pool(), acteur.0, id).await?;
    let ctx = contexte_de(&requete, acteur.0);
    Ok(HttpResponse::Ok().json(service::retirer(&state, &ctx, id).await?))
}

#[utoipa::path(get, path = "/admin/webinar-sessions/{session_id}/content", tag = "Back-office : webinaires",
    operation_id = "admin_seance_webinaire_contenu",
    description = "`WebinarSessionContent` : le contenu de la page publique de la séance, et ce qu'elle reprend du webinaire.",
    params(("session_id" = Uuid, Path, description = "Séance")),
    responses((status = 200, description = "WebinarSessionContent", body = Object),
              (status = 404, description = "Inexistante ou pas d'un webinaire", body = crate::routes::openapi::ApiErrorBody)))]
pub(crate) async fn contenu(
    state: web::Data<ProgrammeState>,
    acteur: Actor,
    chemin: web::Path<Uuid>,
) -> Result<HttpResponse> {
    let id = chemin.into_inner();
    service::garde_seance(state.pool(), acteur.0, id).await?;
    Ok(HttpResponse::Ok().json(service::contenu(&state, id).await?))
}

#[utoipa::path(put, path = "/admin/webinar-sessions/{session_id}/content", tag = "Back-office : webinaires",
    operation_id = "admin_seance_webinaire_enregistrer_contenu",
    description = "`WebinarSessionContentPayload` → `WebinarSessionContent`. Écriture totale. Un titre donné publie la séance (inscriptions ouvertes) ; sans titre, elle reste un brouillon. Le contexte est assaini. `banner_asset_id` est sans effet : le modèle n'a pas d'image propre à une séance.",
    params(("session_id" = Uuid, Path, description = "Séance")), request_body = Object,
    responses((status = 200, description = "WebinarSessionContent", body = Object),
              (status = 404, description = "Inexistante ou pas d'un webinaire", body = crate::routes::openapi::ApiErrorBody),
              (status = 422, description = "Valeur refusée", body = crate::routes::openapi::ApiErrorBody)))]
pub(crate) async fn enregistrer_contenu(
    requete: HttpRequest,
    state: web::Data<ProgrammeState>,
    acteur: Actor,
    chemin: web::Path<Uuid>,
    corps: web::Json<WebinarSessionContentPayload>,
) -> Result<HttpResponse> {
    let id = chemin.into_inner();
    service::garde_seance(state.pool(), acteur.0, id).await?;
    let ctx = contexte_de(&requete, acteur.0);
    Ok(HttpResponse::Ok()
        .json(service::enregistrer_contenu(&state, &ctx, id, corps.into_inner()).await?))
}

#[utoipa::path(get, path = "/admin/webinar-sessions/{session_id}/speakers", tag = "Back-office : webinaires",
    operation_id = "admin_seance_webinaire_panelistes",
    description = "`WebinarSpeaker[]`, dans l'ordre réglé.",
    params(("session_id" = Uuid, Path, description = "Séance")),
    responses((status = 200, description = "WebinarSpeaker[]", body = Object),
              (status = 404, description = "Inexistante ou pas d'un webinaire", body = crate::routes::openapi::ApiErrorBody)))]
pub(crate) async fn panelistes(
    state: web::Data<ProgrammeState>,
    acteur: Actor,
    chemin: web::Path<Uuid>,
) -> Result<HttpResponse> {
    let id = chemin.into_inner();
    service::garde_seance(state.pool(), acteur.0, id).await?;
    Ok(HttpResponse::Ok().json(service::panelistes(&state, id).await?))
}

#[utoipa::path(post, path = "/admin/webinar-sessions/{session_id}/speakers", tag = "Back-office : webinaires",
    operation_id = "admin_seance_webinaire_ajouter_paneliste",
    description = "`AddWebinarSpeakerPayload` → `WebinarSpeaker`. Une personne déjà invitée (sa ligne est recopiée) ou une nouvelle. `photo_asset_id` et `send_link` sont sans effet ici (modules média et live). 409 si la personne intervient déjà avec ce rôle.",
    params(("session_id" = Uuid, Path, description = "Séance")), request_body = Object,
    responses((status = 200, description = "WebinarSpeaker", body = Object),
              (status = 404, description = "Inexistante ou pas d'un webinaire", body = crate::routes::openapi::ApiErrorBody),
              (status = 409, description = "Déjà intervenant avec ce rôle", body = crate::routes::openapi::ApiErrorBody),
              (status = 422, description = "Valeur refusée", body = crate::routes::openapi::ApiErrorBody)))]
pub(crate) async fn ajouter_paneliste(
    requete: HttpRequest,
    state: web::Data<ProgrammeState>,
    acteur: Actor,
    chemin: web::Path<Uuid>,
    corps: web::Json<AddWebinarSpeakerPayload>,
) -> Result<HttpResponse> {
    let id = chemin.into_inner();
    service::garde_seance(state.pool(), acteur.0, id).await?;
    let ctx = contexte_de(&requete, acteur.0);
    Ok(HttpResponse::Ok()
        .json(service::ajouter_paneliste(&state, &ctx, id, corps.into_inner()).await?))
}

#[utoipa::path(patch, path = "/admin/webinar-sessions/{session_id}/speakers/{speaker_id}", tag = "Back-office : webinaires",
    operation_id = "admin_seance_webinaire_modifier_paneliste",
    description = "`UpdateWebinarSpeakerPayload` → `WebinarSpeaker`. Seuls les champs présents changent.",
    params(("session_id" = Uuid, Path, description = "Séance"), ("speaker_id" = Uuid, Path, description = "Ligne du panéliste")),
    request_body = Object,
    responses((status = 200, description = "WebinarSpeaker", body = Object),
              (status = 404, description = "Inconnu", body = crate::routes::openapi::ApiErrorBody)))]
pub(crate) async fn modifier_paneliste(
    requete: HttpRequest,
    state: web::Data<ProgrammeState>,
    acteur: Actor,
    chemin: web::Path<(Uuid, Uuid)>,
    corps: web::Json<UpdateWebinarSpeakerPayload>,
) -> Result<HttpResponse> {
    let (id, intervenant) = chemin.into_inner();
    service::garde_seance(state.pool(), acteur.0, id).await?;
    let ctx = contexte_de(&requete, acteur.0);
    Ok(HttpResponse::Ok().json(
        service::modifier_paneliste(&state, &ctx, id, intervenant, corps.into_inner()).await?,
    ))
}

#[utoipa::path(delete, path = "/admin/webinar-sessions/{session_id}/speakers/{speaker_id}", tag = "Back-office : webinaires",
    operation_id = "admin_seance_webinaire_retirer_paneliste",
    description = "→ `{ removed: boolean }`.",
    params(("session_id" = Uuid, Path, description = "Séance"), ("speaker_id" = Uuid, Path, description = "Ligne du panéliste")),
    responses((status = 200, description = "objet `{ removed }`", body = Object),
              (status = 404, description = "Séance inconnue", body = crate::routes::openapi::ApiErrorBody)))]
pub(crate) async fn retirer_paneliste(
    requete: HttpRequest,
    state: web::Data<ProgrammeState>,
    acteur: Actor,
    chemin: web::Path<(Uuid, Uuid)>,
) -> Result<HttpResponse> {
    let (id, intervenant) = chemin.into_inner();
    service::garde_seance(state.pool(), acteur.0, id).await?;
    let ctx = contexte_de(&requete, acteur.0);
    let retire = service::retirer_paneliste(&state, &ctx, id, intervenant).await?;
    Ok(HttpResponse::Ok().json(json!({ "removed": retire })))
}

#[utoipa::path(put, path = "/admin/webinar-sessions/{session_id}/speakers/order", tag = "Back-office : webinaires",
    operation_id = "admin_seance_webinaire_ordonner",
    description = "`{ speaker_ids }` → `WebinarSpeaker[]` dans le nouvel ordre ; les absents de la liste passent après.",
    params(("session_id" = Uuid, Path, description = "Séance")), request_body = Object,
    responses((status = 200, description = "WebinarSpeaker[]", body = Object),
              (status = 404, description = "Séance inconnue", body = crate::routes::openapi::ApiErrorBody)))]
pub(crate) async fn ordonner(
    requete: HttpRequest,
    state: web::Data<ProgrammeState>,
    acteur: Actor,
    chemin: web::Path<Uuid>,
    corps: web::Json<SpeakerOrderPayload>,
) -> Result<HttpResponse> {
    let id = chemin.into_inner();
    service::garde_seance(state.pool(), acteur.0, id).await?;
    let ctx = contexte_de(&requete, acteur.0);
    Ok(HttpResponse::Ok().json(service::ordonner(&state, &ctx, id, &corps.speaker_ids).await?))
}

#[utoipa::path(get, path = "/admin/webinar-sessions/{session_id}/registrants", tag = "Back-office : webinaires",
    operation_id = "admin_seance_webinaire_inscrits",
    description = "`WebinarRegistrantPage`, cinquante par page. `filter` : une clé de `RegistrantFilter` ; `filters` ne porte que celles qui ont un sens pour la séance.",
    params(("session_id" = Uuid, Path, description = "Séance"),
           ("filter" = Option<String>, Query, description = "RegistrantFilter"),
           ("q" = Option<String>, Query, description = "Nom, adresse, organisation"),
           ("page" = Option<i32>, Query, description = "Page, à partir de 1")),
    responses((status = 200, description = "WebinarRegistrantPage", body = Object),
              (status = 404, description = "Inexistante ou pas d'un webinaire", body = crate::routes::openapi::ApiErrorBody)))]
pub(crate) async fn inscrits(
    state: web::Data<ProgrammeState>,
    acteur: Actor,
    chemin: web::Path<Uuid>,
    q: web::Query<ListeQuery>,
) -> Result<HttpResponse> {
    let id = chemin.into_inner();
    service::garde_seance(state.pool(), acteur.0, id).await?;
    Ok(HttpResponse::Ok().json(pages::inscrits_de_la_seance(&state, id, &q).await?))
}

#[utoipa::path(get, path = "/admin/webinar-sessions/{session_id}/registrants.csv", tag = "Back-office : webinaires",
    operation_id = "admin_seance_webinaire_inscrits_csv",
    description = "`WebinarCsvExport` : les inscrits de la séance en CSV (BOM UTF-8, point-virgule).",
    params(("session_id" = Uuid, Path, description = "Séance")),
    responses((status = 200, description = "WebinarCsvExport", body = Object),
              (status = 404, description = "Inexistante ou pas d'un webinaire", body = crate::routes::openapi::ApiErrorBody)))]
pub(crate) async fn inscrits_csv(
    state: web::Data<ProgrammeState>,
    acteur: Actor,
    chemin: web::Path<Uuid>,
) -> Result<HttpResponse> {
    let id = chemin.into_inner();
    service::garde_seance(state.pool(), acteur.0, id).await?;
    Ok(HttpResponse::Ok().json(pages::csv_de_la_seance(&state, id).await?))
}

#[utoipa::path(post, path = "/admin/webinar-sessions/{session_id}/registrants/{registration_id}/resend", tag = "Back-office : webinaires",
    operation_id = "admin_seance_webinaire_renvoyer",
    description = "`ResendToRegistrantPayload` → `{ sent: boolean }`. `link` : le courriel de confirmation repart avec un lien personnel neuf (l'ancien cesse de valoir). `replay` : l'avis de replay repart à cette personne seule.",
    params(("session_id" = Uuid, Path, description = "Séance"),
           ("registration_id" = Uuid, Path, description = "Inscription")), request_body = Object,
    responses((status = 200, description = "{ sent: boolean }", body = Object),
              (status = 404, description = "Inscription absente de cette séance", body = crate::routes::openapi::ApiErrorBody),
              (status = 409, description = "Inscription annulée", body = crate::routes::openapi::ApiErrorBody)))]
pub(crate) async fn renvoyer(
    requete: HttpRequest,
    state: web::Data<ProgrammeState>,
    acteur: Actor,
    chemin: web::Path<(Uuid, Uuid)>,
    corps: web::Json<ResendToRegistrantPayload>,
) -> Result<HttpResponse> {
    let (seance, inscription) = chemin.into_inner();
    service::garde_seance(state.pool(), acteur.0, seance).await?;
    let ctx = contexte_de(&requete, acteur.0);
    Ok(HttpResponse::Ok()
        .json(service::renvoyer(&state, &ctx, seance, inscription, corps.what).await?))
}

#[derive(Debug, Deserialize)]
pub struct CandidatsQuery {
    #[serde(default)]
    pub q: String,
}

#[utoipa::path(get, path = "/admin/webinar-speakers/candidates", tag = "Back-office : webinaires",
    operation_id = "admin_webinaires_candidats",
    description = "`WebinarSpeakerCandidate[]` : les personnes déjà invitées dans un webinaire, la plus récente apparition de chacune, vingt au plus.",
    params(("q" = Option<String>, Query, description = "Nom ou organisation")),
    responses((status = 200, description = "WebinarSpeakerCandidate[]", body = Object),
              (status = 403, description = "Permission absente", body = crate::routes::openapi::ApiErrorBody)))]
pub(crate) async fn candidats(
    state: web::Data<ProgrammeState>,
    acteur: Actor,
    q: web::Query<CandidatsQuery>,
) -> Result<HttpResponse> {
    service::garde_globale(state.pool(), acteur.0).await?;
    Ok(HttpResponse::Ok().json(service::candidats(&state, &q.q).await?))
}
