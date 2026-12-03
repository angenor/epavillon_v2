//! L'audience des activités : ce qui est compté, ce qui ne l'est pas, les vues
//! comptées avant la mesure tenues à part, et qui peut lire.

mod commun;

use analytics::domain::audience::ActivityViewInput;
use analytics::service::audience::{self, Visiteur};
use commun::*;
use kernel::context::RequestContext;
use kernel::error::ErrorCode;
use std::net::{IpAddr, Ipv4Addr};
use uuid::Uuid;

const NAVIGATEUR: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) Chrome/130.0";
const TELEPHONE: &str = "Mozilla/5.0 (iPhone; CPU iPhone OS 17_0) Mobile/15E148";

async fn publier(bac: &Bac, session_id: Uuid) {
    // Une activité sans lieu n'est jamais publiée (`tg_sessions_unplaced`).
    sqlx::query!(
        r#"UPDATE programme.sessions SET location_note = '{"fr":"Pavillon"}', published_at = now() WHERE id = $1"#,
        session_id
    )
        .execute(bac.pool())
        .await
        .expect("publication");
}

async fn voir(bac: &Bac, session_id: Uuid, chemin: &str, agent: Option<&str>, ip: u8) {
    let ctx = RequestContext::new(format!("test-{}", Uuid::now_v7()), "fr");
    audience::enregistrer(
        &bac.state,
        &ctx,
        session_id,
        ActivityViewInput {
            path: chemin.to_owned(),
            referrer: Some("https://www.linkedin.com/feed".to_owned()),
            utm_source: None,
            utm_medium: None,
            utm_campaign: None,
        },
        Visiteur {
            ip: Some(IpAddr::V4(Ipv4Addr::new(10, 0, 0, ip))),
            agent,
            own_host: None,
        },
    )
    .await
    .expect("vue");
}

async fn lignes(bac: &Bac) -> i64 {
    sqlx::query_scalar!(r#"SELECT count(*) AS "n!" FROM analytics.page_views"#)
        .fetch_one(bac.pool())
        .await
        .expect("comptage")
}

#[tokio::test]
async fn vues_et_visiteurs_distincts_robots_exclus() {
    let bac = Bac::monter().await;
    let decor = decor(&bac).await;
    let comptes = comptes(&bac, &decor).await;
    publier(&bac, decor.session_id).await;

    let page = "/programmations/cop31-belem/atelier-de-negociation?utm_source=x";
    for _ in 0..3 {
        voir(&bac, decor.session_id, page, Some(NAVIGATEUR), 1).await;
    }
    voir(
        &bac,
        decor.session_id,
        "/programmations/cop31-belem/atelier-de-negociation/direct",
        Some(TELEPHONE),
        2,
    )
    .await;
    voir(&bac, decor.session_id, page, Some("Googlebot/2.1"), 3).await;
    voir(&bac, decor.session_id, page, None, 4).await;
    // Non publiée : aucune trace.
    voir(&bac, decor.autre_session_id, page, Some(NAVIGATEUR), 1).await;
    assert_eq!(lignes(&bac).await, 4);

    let chemin_stocke = sqlx::query_scalar!("SELECT path FROM analytics.page_views LIMIT 1")
        .fetch_one(bac.pool())
        .await
        .expect("chemin");
    assert!(!chemin_stocke.contains('?'), "paramètres retirés du chemin");

    let perimetre = perimetre_de(&bac, comptes.globale).await;
    let ecran = audience::edition(&bac.state, &perimetre, decor.event_id, None, None)
        .await
        .expect("audience de l'édition");
    assert_eq!(
        ecran.activities.len(),
        1,
        "seules les activités publiées ont une page"
    );
    let a = &ecran.activities[0];
    assert_eq!(
        (a.count.views, a.count.visitors, a.live_views),
        (4, Some(2), 1)
    );
    assert_eq!(ecran.totals.views, 4);
    assert!(ecran.measured_since.is_some());
}

#[tokio::test]
async fn vues_comptees_avant_la_mesure_tenues_a_part() {
    let bac = Bac::monter().await;
    let decor = decor(&bac).await;
    let comptes = comptes(&bac, &decor).await;
    publier(&bac, decor.session_id).await;
    voir(
        &bac,
        decor.session_id,
        "/programmations/cop31-belem/atelier-de-negociation",
        Some(NAVIGATEUR),
        1,
    )
    .await;

    sqlx::query!(
        r#"INSERT INTO analytics.page_view_counts (content_schema, content_table, content_id, day, views, visitors)
           VALUES ('programme', 'sessions', $1, $2::date - 2, 100, NULL),
                  ('programme', 'sessions', $1, $2::date - 1, 50, NULL)"#,
        decor.session_id,
        decor.jour_date
    )
    .execute(bac.pool())
    .await
    .expect("vues comptées");

    let perimetre = perimetre_de(&bac, comptes.globale).await;
    let ecran = audience::edition(&bac.state, &perimetre, decor.event_id, None, None)
        .await
        .expect("audience de l'édition");
    let c = &ecran.activities[0].count;
    assert_eq!(c.views, 151);
    assert_eq!(
        c.visitors, None,
        "jours sans visiteurs : total inconnu, pas inventé"
    );
    assert_eq!(
        lignes(&bac).await,
        1,
        "les vues comptées n'entrent pas dans page_views"
    );

    let detail = audience::activite(&bac.state, &perimetre, decor.session_id, None, None)
        .await
        .expect("audience de l'activité");
    assert_eq!((detail.rank, detail.ranked_of), (1, 1));
    let vues: Vec<i64> = detail.days.iter().map(|j| j.views).collect();
    assert_eq!(vues, vec![100, 50, 1]);
    assert_eq!(detail.days.last().map(|j| j.cumulative_views), Some(151));

    let periode = audience::edition(
        &bac.state,
        &perimetre,
        decor.event_id,
        Some(decor.jour_date),
        None,
    )
    .await
    .expect("période");
    assert_eq!(
        periode.activities[0].count,
        analytics::domain::audience::AudienceCount {
            views: 1,
            visitors: Some(1)
        }
    );
}

#[tokio::test]
async fn lecture_gardee_par_le_perimetre() {
    let bac = Bac::monter().await;
    let decor = decor(&bac).await;
    let comptes = comptes(&bac, &decor).await;
    publier(&bac, decor.session_id).await;

    let refus = audience::edition(
        &bac.state,
        &perimetre_vide(comptes.sans_droit),
        decor.event_id,
        None,
        None,
    )
    .await;
    assert_eq!(refus.err().map(|e| e.code), Some(ErrorCode::Forbidden));

    let detache = perimetre_de(&bac, comptes.detache).await;
    assert!(
        audience::edition(&bac.state, &detache, decor.event_id, None, None)
            .await
            .is_ok()
    );
    let ailleurs = audience::edition(&bac.state, &detache, decor.autre_event_id, None, None).await;
    assert_eq!(ailleurs.err().map(|e| e.code), Some(ErrorCode::NotFound));
    let non_publiee =
        audience::activite(&bac.state, &detache, decor.autre_session_id, None, None).await;
    assert_eq!(non_publiee.err().map(|e| e.code), Some(ErrorCode::NotFound));
}

#[tokio::test]
async fn journees_speciales_servies_avec_leurs_activites() {
    let bac = Bac::monter().await;
    let decor = decor(&bac).await;
    let comptes = comptes(&bac, &decor).await;
    publier(&bac, decor.session_id).await;
    let journee = sqlx::query_scalar!(
        r#"INSERT INTO event.programme_tracks (event_id, code, slug, title)
           VALUES ($1, 'finance', 'finance-durable', '{"fr":"Journée finance durable"}')
           RETURNING id"#,
        decor.event_id
    )
    .fetch_one(bac.pool())
    .await
    .expect("journée spéciale");
    sqlx::query!(
        "INSERT INTO programme.session_tracks (session_id, track_id) VALUES ($1, $2)",
        decor.session_id,
        journee
    )
    .execute(bac.pool())
    .await
    .expect("rattachement");

    let perimetre = perimetre_de(&bac, comptes.globale).await;
    let ecran = audience::edition(&bac.state, &perimetre, decor.event_id, None, None)
        .await
        .expect("audience de l'édition");
    assert_eq!(ecran.tracks.len(), 1);
    assert_eq!(ecran.tracks[0].track_id, journee);
    assert_eq!(ecran.tracks[0].session_ids, vec![decor.session_id]);
}
