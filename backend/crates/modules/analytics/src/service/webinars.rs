//! Le bilan d'un cycle et d'une séance de webinaire : le calcul est celui du
//! modèle (`analytics.webinar_*_stats`), le service y ajoute la phase, la
//! présence connue ou non, les libellés et ce que le jsonb ne porte pas.

use kernel::auth::{require_permission, Scope};
use kernel::error::{ApiError, Result};
use serde_json::Value;
use sqlx::postgres::PgConnection;
use std::collections::HashMap;
use uuid::Uuid;

use crate::domain::webinars::{self as d, Libelles, PaysConnu};
use crate::repo;
use crate::repo::cross::event::{self, ReglagesWebinaire};
use crate::repo::cross::live;
use crate::repo::cross::programme::{self, SeanceWebinaire};
use crate::state::AnalyticsState;

pub const PERMISSION: &str = "event.webinar.manage";
const ORGANISATIONS_AFFICHEES: i64 = 10;

/// Un non-webinaire se refuse comme un inexistant (404), avant la permission.
async fn garde(state: &AnalyticsState, acteur: Uuid, event_id: Uuid) -> Result<()> {
    let mut conn = state.pool().acquire().await?;
    if !event::est_un_webinaire(&mut conn, event_id).await? {
        return Err(ApiError::not_found());
    }
    drop(conn);
    require_permission(state.pool(), acteur, PERMISSION, Scope::Event(event_id)).await
}

/// Présence connue d'une séance tenue : Zoom la mesure ; Teams seulement par
/// son rapport importé.
fn presence(
    seance: &SeanceWebinaire,
    reglages: &ReglagesWebinaire,
    bilan: &Value,
    teams: &HashMap<Uuid, i64>,
) -> Option<i64> {
    if !seance.held {
        return None;
    }
    if reglages.provider == "teams" {
        teams.get(&seance.id).copied()
    } else {
        Some(d::entier(bilan, "attended"))
    }
}

async fn libelles(
    conn: &mut PgConnection,
    session_ids: &[Uuid],
    profil: &Value,
) -> Result<Libelles> {
    let mut champs: HashMap<String, String> = [
        ("gender", "respondent_gender"),
        ("age_range", "age_range"),
        ("professional_status", "professional_status"),
    ]
    .into_iter()
    .map(|(c, t)| (c.to_owned(), t.to_owned()))
    .collect();
    champs.extend(programme::taxonomies_des_champs(&mut *conn, session_ids).await?);

    let taxonomies: Vec<String> = champs.values().cloned().collect();
    let termes = repo::reference::termes(&mut *conn, &taxonomies).await?;
    let mut par_champ: HashMap<String, HashMap<String, Value>> = HashMap::new();
    for (champ, taxonomie) in &champs {
        let codes = termes
            .iter()
            .filter(|((t, _), _)| t == taxonomie)
            .map(|((_, code), label)| (code.clone(), label.clone()))
            .collect();
        par_champ.insert(champ.clone(), codes);
    }

    let pays = repo::reference::pays_du_bilan(&mut *conn, &d::pays_repondus(profil))
        .await?
        .into_iter()
        .map(|(iso, p)| {
            (
                iso,
                PaysConnu {
                    name: p.name,
                    continent: p.continent,
                    oif_member: p.oif_member,
                },
            )
        })
        .collect();

    Ok(Libelles {
        termes: par_champ,
        pays,
    })
}

pub async fn bilan_du_cycle(
    state: &AnalyticsState,
    acteur: Uuid,
    event_id: Uuid,
) -> Result<d::WebinarCycleStats> {
    garde(state, acteur, event_id).await?;

    let mut tx = repo::lecture(state.pool()).await?;
    let conn: &mut PgConnection = &mut tx;
    let reglages = event::reglages_webinaire(&mut *conn, event_id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    let bilan = repo::webinars::bilan_du_cycle(&mut *conn, event_id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    let seances: Vec<SeanceWebinaire> = programme::seances_webinaire(&mut *conn, event_id, None)
        .await?
        .into_iter()
        .filter(|s| !s.cancelled)
        .collect();
    let ids: Vec<Uuid> = seances.iter().map(|s| s.id).collect();
    let teams = live::presents_rapport_teams(&mut *conn, &ids).await?;
    let profil_brut = bilan.get("profile").cloned().unwrap_or(Value::Null);
    let libelles = libelles(&mut *conn, &ids, &profil_brut).await?;
    let organisations = programme::organisations(&mut *conn, &ids, ORGANISATIONS_AFFICHEES).await?;
    let fidelite = programme::fidelite_du_cycle(&mut *conn, event_id).await?;
    let prochaine = seances.iter().find(|s| s.phase == "next");
    let avance = match prochaine {
        Some(s) => programme::avance_sur_precedente(&mut *conn, s.id).await?,
        None => None,
    };
    tx.commit().await?;

    let par_seance = d::seances_du_cycle(&bilan);
    let vide = Value::Null;
    let bilan_de = |id: &Uuid| par_seance.get(id).copied().unwrap_or(&vide);

    let mut sessions = Vec::with_capacity(seances.len());
    let mut pace = Vec::new();
    let mut last_measured = None;
    let (mut replay_views, mut replays_published) = (0, 0);
    for s in &seances {
        let b = bilan_de(&s.id);
        let present = presence(s, &reglages, b, &teams);
        let moyenne = present.and(d::duree_moyenne(b));
        let inscrits = d::entier(b, "registered");
        let replay = b.get("replay_views").and_then(Value::as_i64);
        if let Some(vues) = replay {
            replay_views += vues;
            replays_published += 1;
        }
        if let (Some(p), Some(m)) = (present, moyenne) {
            if inscrits > 0 {
                last_measured = Some(d::LastMeasured {
                    session_id: s.id,
                    starts_at: s.starts_at,
                    rate: p as f64 / inscrits as f64,
                    average_minutes: m,
                    duration_minutes: s.duration_minutes,
                });
            }
        }
        let courante = s.phase == "next";
        if inscrits > 0 && (s.held || courante) {
            pace.push(d::WebinarPaceSeries {
                session_id: s.id,
                starts_at: s.starts_at,
                is_current: courante,
                points: d::rythme(b, s.days_left),
            });
        }
        sessions.push(d::WebinarCycleSessionStat {
            session_id: s.id,
            rank: s.rank.unwrap_or_default(),
            starts_at: s.starts_at,
            provider: reglages.provider.clone(),
            phase: s.phase.clone(),
            registrations: s.registrations_open.then_some(inscrits),
            present,
            average_minutes: moyenne,
            replay_views: replay,
        });
    }

    let returning_next = prochaine.map(|s| {
        let b = bilan_de(&s.id);
        d::ReturningNext {
            registrations: d::entier(b, "registered"),
            returning: d::revenants(b),
        }
    });

    let organisations = organisations
        .into_iter()
        .map(|o| d::WebinarOrganizationStat {
            name: o.name,
            hint: None,
            first: o.persons,
            second: Some(o.registrations),
        })
        .collect();
    let profile = d::profil(
        &profil_brut,
        &libelles,
        !reglages.inscription_externe(),
        organisations,
    );

    Ok(d::WebinarCycleStats {
        people: d::entier(&bilan, "unique_registrants"),
        registrations: d::entier(&bilan, "registrations"),
        country_count: profile.country_count,
        oif_member_countries: d::membres_oif(&profil_brut, &libelles),
        last_measured,
        replay_views,
        replays_published,
        lead_vs_previous: avance,
        sessions,
        pace,
        loyalty: d::Loyalty {
            one: fidelite.one,
            two: fidelite.two,
            three_plus: fidelite.three_plus,
        },
        returning_next,
        profile,
        replay_absentee_views: None,
    })
}

pub async fn bilan_de_seance(
    state: &AnalyticsState,
    acteur: Uuid,
    session_id: Uuid,
) -> Result<d::WebinarSessionStats> {
    let event_id = {
        let mut conn = state.pool().acquire().await?;
        programme::edition_de_seance(&mut conn, session_id)
            .await?
            .ok_or_else(ApiError::not_found)?
    };
    garde(state, acteur, event_id).await?;

    let mut tx = repo::lecture(state.pool()).await?;
    let conn: &mut PgConnection = &mut tx;
    let reglages = event::reglages_webinaire(&mut *conn, event_id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    let seance = programme::seances_webinaire(&mut *conn, event_id, Some(session_id))
        .await?
        .into_iter()
        .next()
        .ok_or_else(ApiError::not_found)?;
    let bilan = repo::webinars::bilan_de_seance(&mut *conn, session_id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    let teams = live::presents_rapport_teams(&mut *conn, &[session_id]).await?;
    let profil_brut = bilan.get("profile").cloned().unwrap_or(Value::Null);
    let libelles = libelles(&mut *conn, &[session_id], &profil_brut).await?;
    let organisations =
        programme::organisations(&mut *conn, &[session_id], ORGANISATIONS_AFFICHEES).await?;
    let questions = programme::questions(&mut *conn, session_id).await?;
    let avance = if seance.held {
        None
    } else {
        programme::avance_sur_precedente(&mut *conn, session_id).await?
    };
    tx.commit().await?;

    let present = presence(&seance, &reglages, &bilan, &teams);
    let externe = reglages.inscription_externe();
    let connections = d::connexions(&bilan, seance.starts_at);
    let organisations = organisations
        .into_iter()
        .map(|o| d::WebinarOrganizationStat {
            name: o.name,
            hint: None,
            first: o.registrations,
            second: present.map(|_| o.present),
        })
        .collect();

    Ok(d::WebinarSessionStats {
        phase: seance.phase.clone(),
        provider: reglages.provider.clone(),
        timezone: reglages.timezone.clone(),
        registrations: d::entier(&bilan, "registered"),
        capacity: seance.capacity.or(reglages.capacity),
        present,
        walk_ins: None,
        average_minutes: present.and(d::duree_moyenne(&bilan)),
        duration_minutes: seance.duration_minutes,
        peak: connections.as_deref().and_then(d::pic),
        replay_views: bilan.get("replay_views").and_then(Value::as_i64),
        replay_absentee_views: None,
        returning: d::revenants(&bilan),
        questions,
        lead_vs_previous: avance,
        days_left: seance.days_left,
        connections,
        duration_buckets: present.and(d::tranches_de_duree(&bilan)),
        pace: if externe {
            Vec::new()
        } else {
            d::rythme(&bilan, seance.days_left)
        },
        pace_marks: Vec::new(),
        presence_by_status: present.map(|_| d::presence_par_statut(&profil_brut, &libelles)),
        profile: d::profil(&profil_brut, &libelles, !externe, organisations),
        external_registration: externe,
    })
}
