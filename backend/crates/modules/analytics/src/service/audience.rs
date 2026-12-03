//! L'audience des activités : une vue enregistrée à l'ouverture d'une page
//! publique, et sa lecture par l'équipe, par édition puis par activité.

use kernel::auth::{require_permission, Perimeter, PermissionSpec, Scope};
use kernel::context::RequestContext;
use kernel::error::{ApiError, Result};
use std::collections::HashMap;
use std::net::IpAddr;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

use crate::authz::DashboardRead;
use crate::domain::audience::{self as d, ActivityAudience, AudienceCount, AudiencePeriod, DayRow};
use crate::repo;
use crate::repo::cross::{event, programme};
use crate::state::AnalyticsState;

pub struct Visiteur<'a> {
    pub ip: Option<IpAddr>,
    pub agent: Option<&'a str>,
    pub own_host: Option<&'a str>,
}

/// Une vue de la page d'une activité. **Silencieuse** : robot, activité
/// inconnue ou non publiée, chemin illisible ne laissent aucune trace et ne
/// rendent aucune erreur, la page n'a rien à en faire.
pub async fn enregistrer(
    state: &AnalyticsState,
    ctx: &RequestContext,
    session_id: Uuid,
    entree: d::ActivityViewInput,
    visiteur: Visiteur<'_>,
) -> Result<()> {
    if d::is_robot(visiteur.agent) {
        return Ok(());
    }
    let Some(chemin) = d::normalized_path(&entree.path) else {
        return Ok(());
    };
    let mut conn = state.pool().acquire().await?;
    if programme::edition_dune_activite_publiee(&mut conn, session_id)
        .await?
        .is_none()
    {
        return Ok(());
    }
    drop(conn);

    let agent = visiteur.agent.unwrap_or_default();
    let ip = visiteur.ip.map(|ip| ip.to_string()).unwrap_or_default();
    let sel = d::daily_salt(state.visitor_secret(), OffsetDateTime::now_utc().date());
    let referent = d::referrer_host(entree.referrer.as_deref(), visiteur.own_host);
    let (source, support, campagne) = (
        d::campaign_value(entree.utm_source.as_deref()),
        d::campaign_value(entree.utm_medium.as_deref()),
        d::campaign_value(entree.utm_campaign.as_deref()),
    );

    let mut tx = state.db().write(ctx).await?;
    repo::audience::enregistrer(
        &mut tx,
        repo::audience::NouvelleVue {
            session_id,
            path: &chemin,
            locale: &ctx.locale,
            empreinte_brute: &format!("{ip} {agent}"),
            sel: &sel,
            referrer_host: referent.as_deref(),
            utm_source: source.as_deref(),
            utm_medium: support.as_deref(),
            utm_campaign: campagne.as_deref(),
            device_kind: d::device_kind(agent),
            is_authenticated: ctx.actor_id.is_some(),
        },
    )
    .await?;
    tx.commit().await
}

async fn garde(state: &AnalyticsState, perimetre: &Perimeter, event_id: Uuid) -> Result<()> {
    if perimetre.scope.is_empty() {
        return Err(ApiError::forbidden());
    }
    perimetre.ensure(event_id)?;
    require_permission(
        state.pool(),
        perimetre.person_id,
        DashboardRead::CODE,
        Scope::Event(event_id),
    )
    .await
}

fn periode(du: Option<Date>, au: Option<Date>) -> Result<AudiencePeriod> {
    if let (Some(du), Some(au)) = (du, au) {
        if du > au {
            return Err(ApiError::validation(
                "La fin de la période précède son début.",
                "to",
            ));
        }
    }
    Ok(AudiencePeriod {
        from: du.map(|j| j.to_string()),
        to: au.map(|j| j.to_string()),
    })
}

/// L'audience de chaque activité publiée d'une édition.
pub async fn edition(
    state: &AnalyticsState,
    perimetre: &Perimeter,
    event_id: Uuid,
    du: Option<Date>,
    au: Option<Date>,
) -> Result<d::EventAudience> {
    let period = periode(du, au)?;
    garde(state, perimetre, event_id).await?;
    let mut tx = repo::lecture(state.pool()).await?;
    let fuseau = event::edition(&mut tx, event_id)
        .await?
        .ok_or_else(ApiError::not_found)?
        .timezone;
    let activites = composer(&mut tx, event_id, &fuseau, du, au).await?;
    let measured_since = repo::audience::premiere_vue(&mut tx).await?;
    let tracks = programme::journees_speciales(&mut tx, event_id)
        .await?
        .into_iter()
        .map(|j| d::AudienceTrack {
            track_id: j.id,
            title: j.title,
            color_hex: j.color_hex,
            session_ids: j.session_ids,
        })
        .collect();
    tx.commit().await?;

    let totals = activites.iter().fold(
        AudienceCount {
            views: 0,
            visitors: Some(0),
        },
        |t, a| t.add(&a.count),
    );
    let last_view_at = activites.iter().filter_map(|a| a.last_view_at).max();
    Ok(d::EventAudience {
        event_id,
        timezone: fuseau,
        period,
        measured_since,
        last_view_at,
        totals,
        activities: activites,
        tracks,
    })
}

/// Les activités publiées de l'édition, les plus vues d'abord.
async fn composer(
    conn: &mut sqlx::PgConnection,
    event_id: Uuid,
    fuseau: &str,
    du: Option<Date>,
    au: Option<Date>,
) -> Result<Vec<ActivityAudience>> {
    let publiques = programme::activites_publiques(conn, event_id).await?;
    let ids: Vec<Uuid> = publiques.iter().map(|a| a.id).collect();
    let mesures: HashMap<Uuid, repo::audience::Mesure> =
        repo::audience::mesures(conn, &ids, fuseau, du, au)
            .await?
            .into_iter()
            .map(|m| (m.session_id, m))
            .collect();
    let comptes: HashMap<Uuid, repo::audience::Compte> =
        repo::audience::comptes(conn, &ids, du, au)
            .await?
            .into_iter()
            .map(|c| (c.session_id, c))
            .collect();

    let mut activites: Vec<ActivityAudience> = publiques
        .into_iter()
        .map(|a| {
            let m = mesures.get(&a.id);
            let c = comptes.get(&a.id);
            ActivityAudience {
                session_id: a.id,
                slug: a.slug,
                title: a.title,
                organization_name: a.organization_name,
                starts_at: a.starts_at,
                timezone: a.timezone,
                status: a.status,
                count: AudienceCount {
                    views: m.map_or(0, |m| m.views) + c.map_or(0, |c| c.views),
                    visitors: c
                        .map_or(Some(0), |c| c.visitors)
                        .map(|v| v + m.map_or(0, |m| m.visitors)),
                },
                live_views: m.map_or(0, |m| m.live_views),
                last_view_at: m.and_then(|m| m.last_view_at),
            }
        })
        .collect();
    // Tri stable : à vues égales, l'ordre du programme.
    activites.sort_by_key(|a| std::cmp::Reverse(a.count.views));
    Ok(activites)
}

/// L'audience d'une activité, jour par jour et cumulée, avec son rang.
pub async fn activite(
    state: &AnalyticsState,
    perimetre: &Perimeter,
    session_id: Uuid,
    du: Option<Date>,
    au: Option<Date>,
) -> Result<d::SessionAudience> {
    let period = periode(du, au)?;
    let mut conn = state.pool().acquire().await?;
    let event_id = programme::edition_dune_activite_publiee(&mut conn, session_id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    drop(conn);
    garde(state, perimetre, event_id).await?;

    let mut tx = repo::lecture(state.pool()).await?;
    let fuseau = event::edition(&mut tx, event_id)
        .await?
        .ok_or_else(ApiError::not_found)?
        .timezone;
    let activites = composer(&mut tx, event_id, &fuseau, du, au).await?;
    let mesures = repo::audience::jours_mesures(&mut tx, session_id, &fuseau, du, au).await?;
    let comptes = repo::audience::jours_comptes(&mut tx, session_id, du, au).await?;
    tx.commit().await?;

    let position = activites
        .iter()
        .position(|a| a.session_id == session_id)
        .ok_or_else(ApiError::not_found)?;
    let total: i64 = activites.iter().map(|a| a.count.views).sum();
    let activity = activites[position].clone();
    let share = (total > 0).then(|| activity.count.views as f64 / total as f64);

    let mut jours: HashMap<Date, DayRow> = HashMap::new();
    let vide = |day| DayRow {
        day,
        count: AudienceCount {
            views: 0,
            visitors: Some(0),
        },
    };
    for jour in mesures
        .into_iter()
        .map(|m| {
            (
                m.day,
                AudienceCount {
                    views: m.views,
                    visitors: Some(m.visitors),
                },
            )
        })
        .chain(comptes.into_iter().map(|c| {
            (
                c.day,
                AudienceCount {
                    views: c.views,
                    visitors: c.visitors,
                },
            )
        }))
    {
        let j = jours.entry(jour.0).or_insert_with(|| vide(jour.0));
        j.count = j.count.add(&jour.1);
    }

    Ok(d::SessionAudience {
        event_id,
        timezone: fuseau,
        period,
        rank: position as i64 + 1,
        ranked_of: activites.len() as i64,
        share,
        days: d::daily_series(jours.into_values().collect(), du, au),
        activity,
    })
}
