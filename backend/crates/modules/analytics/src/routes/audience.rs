//! L'audience des activités. Chemins plats : `/admin` est un préfixe partagé.

use actix_web::{web, HttpMessage, HttpRequest, HttpResponse};
use kernel::auth::Perimeter;
use kernel::context::RequestContext;
use kernel::error::{ApiError, Result};
use serde::Deserialize;
use time::Date;
use uuid::Uuid;

use crate::domain::audience::ActivityViewInput;
use crate::service::audience::{self, Visiteur};
use crate::state::AnalyticsState;

pub fn configurer(cfg: &mut web::ServiceConfig) {
    cfg.route(
        "/audience/sessions/{session_id}/views",
        web::post().to(vue_dactivite),
    );
    cfg.route("/admin/audience", web::get().to(audience_de_ledition));
    cfg.route(
        "/admin/audience/sessions/{session_id}",
        web::get().to(audience_de_lactivite),
    );
}

#[derive(Debug, Deserialize)]
pub struct PeriodeQuery {
    #[serde(default)]
    pub from: Option<String>,
    #[serde(default)]
    pub to: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct EditionQuery {
    pub event_id: Uuid,
    #[serde(default)]
    pub from: Option<String>,
    #[serde(default)]
    pub to: Option<String>,
}

fn jour(valeur: Option<String>, champ: &str) -> Result<Option<Date>> {
    let format = time::macros::format_description!("[year]-[month]-[day]");
    valeur
        .filter(|v| !v.is_empty())
        .map(|v| {
            Date::parse(&v, &format)
                .map_err(|_| ApiError::validation("Date attendue au format AAAA-MM-JJ.", champ))
        })
        .transpose()
}

#[utoipa::path(
    post,
    description = "Une vue de la page publique d'une activité (`ActivityViewInput`). Toujours 204 : un robot, une activité inconnue ou non publiée ne laissent aucune trace. Ni adresse IP ni compte conservés : une empreinte salée chaque jour.",
    path = "/audience/sessions/{session_id}/views",
    tag = "Audience",
    operation_id = "audience_vue_dactivite",
    params(("session_id" = Uuid, Path, description = "Activité vue")),
    request_body(content = Object, description = "ActivityViewInput"),
    responses((status = 204, description = "Vue reçue, enregistrée ou ignorée")),
)]
pub(crate) async fn vue_dactivite(
    state: web::Data<AnalyticsState>,
    requete: HttpRequest,
    chemin: web::Path<Uuid>,
    corps: web::Json<ActivityViewInput>,
) -> Result<HttpResponse> {
    let ctx = requete
        .extensions()
        .get::<RequestContext>()
        .cloned()
        .unwrap_or_else(|| {
            RequestContext::new(
                RequestContext::generated_request_id(),
                crate::routes::locale_de(&requete),
            )
        });
    let agent = requete
        .headers()
        .get(actix_web::http::header::USER_AGENT)
        .and_then(|v| v.to_str().ok());
    let hote = state
        .config()
        .app_public_url
        .split_once("://")
        .map(|(_, r)| r.split(['/', ':']).next().unwrap_or(r));
    let visiteur = Visiteur {
        ip: kernel::net::client_ip(&requete, &state.config().trusted_proxies),
        agent,
        own_host: hote,
    };
    audience::enregistrer(
        &state,
        &ctx,
        chemin.into_inner(),
        corps.into_inner(),
        visiteur,
    )
    .await?;
    Ok(HttpResponse::NoContent().finish())
}

#[utoipa::path(
    get,
    description = "`EventAudience` : vues et visiteurs distincts de chaque activité publiée de l'édition, leur total, et les journées spéciales avec leurs activités. Période facultative en jours de l'édition. Gardée par le périmètre et `analytics.dashboard.read` sur l'édition.",
    path = "/admin/audience",
    tag = "Back-office : audience",
    operation_id = "admin_audience_edition",
    params(
        ("event_id" = Uuid, Query, description = "Édition"),
        ("from" = Option<String>, Query, description = "Premier jour (AAAA-MM-JJ), compris"),
        ("to" = Option<String>, Query, description = "Dernier jour (AAAA-MM-JJ), compris"),
    ),
    responses(
        (status = 200, description = "EventAudience", body = Object),
        (status = 401, description = "Aucune session, ou session close", body = crate::routes::openapi::ApiErrorBody),
        (status = 403, description = "Périmètre vide, ou `analytics.dashboard.read` absente sur l'édition", body = crate::routes::openapi::ApiErrorBody),
        (status = 404, description = "Édition inexistante ou hors périmètre : indiscernables", body = crate::routes::openapi::ApiErrorBody),
        (status = 422, description = "Fin de période avant son début", body = crate::routes::openapi::ApiErrorBody),
    ),
    security(("session" = []))
)]
pub(crate) async fn audience_de_ledition(
    state: web::Data<AnalyticsState>,
    perimetre: Perimeter,
    query: web::Query<EditionQuery>,
) -> Result<HttpResponse> {
    let q = query.into_inner();
    let (du, au) = (jour(q.from, "from")?, jour(q.to, "to")?);
    let audience = audience::edition(&state, &perimetre, q.event_id, du, au).await?;
    Ok(HttpResponse::Ok().json(audience))
}

#[utoipa::path(
    get,
    description = "`SessionAudience` : l'audience d'une activité publiée, jour par jour et cumulée, avec son rang dans l'édition. Mêmes gardes que l'audience de l'édition.",
    path = "/admin/audience/sessions/{session_id}",
    tag = "Back-office : audience",
    operation_id = "admin_audience_activite",
    params(
        ("session_id" = Uuid, Path, description = "Activité"),
        ("from" = Option<String>, Query, description = "Premier jour (AAAA-MM-JJ), compris"),
        ("to" = Option<String>, Query, description = "Dernier jour (AAAA-MM-JJ), compris"),
    ),
    responses(
        (status = 200, description = "SessionAudience", body = Object),
        (status = 401, description = "Aucune session, ou session close", body = crate::routes::openapi::ApiErrorBody),
        (status = 403, description = "Périmètre vide, ou `analytics.dashboard.read` absente sur l'édition", body = crate::routes::openapi::ApiErrorBody),
        (status = 404, description = "Activité inconnue, non publiée ou hors périmètre : indiscernables", body = crate::routes::openapi::ApiErrorBody),
        (status = 422, description = "Fin de période avant son début", body = crate::routes::openapi::ApiErrorBody),
    ),
    security(("session" = []))
)]
pub(crate) async fn audience_de_lactivite(
    state: web::Data<AnalyticsState>,
    perimetre: Perimeter,
    chemin: web::Path<Uuid>,
    query: web::Query<PeriodeQuery>,
) -> Result<HttpResponse> {
    let q = query.into_inner();
    let (du, au) = (jour(q.from, "from")?, jour(q.to, "to")?);
    let audience = audience::activite(&state, &perimetre, chemin.into_inner(), du, au).await?;
    Ok(HttpResponse::Ok().json(audience))
}
