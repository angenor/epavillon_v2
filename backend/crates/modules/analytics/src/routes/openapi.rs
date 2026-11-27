//! Documentation OpenAPI du module — **engendrée**, jamais écrite à la main.
//!
//! Les routes s'annotent auprès du gestionnaire qu'elles décrivent, les formes
//! de réponse sont désignées par leur nom TypeScript — leur source unique est
//! `frontend/app/types/` —, et le catalogue d'erreurs vient du noyau.

use utoipa::{OpenApi, ToSchema};

/// Forme du corps d'erreur, référencée par chaque route. Le schéma réel est
/// celui qu'engendre le noyau : l'API le repose après avoir fusionné les
/// documents des modules.
#[derive(ToSchema)]
#[schema(as = ApiError)]
#[allow(dead_code)]
pub struct ApiErrorBody {
    pub code: String,
    pub message: String,
    pub field: Option<String>,
    pub request_id: Option<String>,
}

/// Les chemins s'ajoutent ici **au fil des histoires**, jamais d'avance : un
/// chemin décrit et non monté ferait rendre 404 à la documentation.
#[derive(OpenApi)]
#[openapi(
    paths(
        crate::routes::admin::tableau_de_bord,
        crate::routes::webinars::bilan_du_cycle,
        crate::routes::webinars::bilan_de_seance,
        crate::routes::audience::vue_dactivite,
        crate::routes::audience::audience_de_ledition,
        crate::routes::audience::audience_de_lactivite,
    ),
    components(schemas(ApiErrorBody)),
    tags(
        (name = "Back-office — tableau de bord", description = "Où en est cette édition : ce qui demande une action, les chiffres, la santé opérationnelle. Une réponse, un instant. Gardé par le périmètre et par `analytics.dashboard.read` sur l'édition demandée."),
        (name = "Audience", description = "Vues des pages publiques, sans donnée personnelle : ni adresse IP ni compte, une empreinte salée chaque jour."),
        (name = "Back-office : audience", description = "Vues et visiteurs distincts des activités d'une édition, mesurés et estimés. Gardé par le périmètre et par `analytics.dashboard.read` sur l'édition."),
        (name = "Back-office : webinaires", description = "Bilan d'un cycle et d'une séance de webinaire. Gardé par `event.webinar.manage` sur l'édition ; un non-webinaire rend 404."),
    )
)]
pub struct AnalyticsApi;
