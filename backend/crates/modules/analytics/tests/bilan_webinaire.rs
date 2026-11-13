//! Les deux routes du bilan d'un webinaire, montées comme `api` les monte :
//! 200 et la forme du site pour le responsable des webinaires, 403 sans la
//! permission, 404 pour une édition qui n'est pas un webinaire.

mod commun;

use actix_web::dev::Service;
use actix_web::{test, web, App, HttpMessage};
use commun::*;
use serde_json::Value;
use uuid::Uuid;

struct Webinaire {
    event_id: Uuid,
    tenue: Uuid,
    a_venir: Uuid,
}

async fn webinaire(bac: &Bac) -> Webinaire {
    let event_id = sqlx::query_scalar!(
        r#"WITH serie AS (
               INSERT INTO event.event_series (code, kind, name, slug)
               VALUES ('test_cycle', 'webinar_series', '{"fr":"Cycle d''essai"}'::jsonb,
                       'cycle-essai'::text::platform.slug)
               RETURNING id)
           INSERT INTO event.events
               (series_id, edition_year, title, slug, description, status, participation_mode,
                timezone, starts_at, ends_at, has_pavilion)
           SELECT serie.id, 2026, '{"fr":"Cycle d''essai"}'::jsonb, 'cycle-essai',
                  '{"fr":"Description."}'::jsonb, 'ongoing', 'online',
                  'Europe/Paris'::text::platform.timezone_name,
                  now() - interval '30 days', now() + interval '30 days', false
             FROM serie
        RETURNING id"#
    )
    .fetch_one(bac.pool())
    .await
    .expect("insertion du webinaire");

    sqlx::query!(
        r#"INSERT INTO event.webinar_settings
               (event_id, recurrence_kind, dates, local_start_time, duration_minutes, capacity)
           VALUES ($1, 'dates', ARRAY[(now() - interval '7 days')::date, (now() + interval '7 days')::date],
                   '10:00', 90, 300)"#,
        event_id
    )
    .execute(bac.pool())
    .await
    .expect("réglages du webinaire");

    let seance = |decalage: &'static str, slug: &'static str| async move {
        sqlx::query_scalar!(
            r#"INSERT INTO programme.sessions
                   (event_id, title, slug, status, starts_at, ends_at, is_streamed, format,
                    timezone, published_at)
               VALUES ($1, '{"fr":"Séance"}'::jsonb, $2::text::platform.slug, 'scheduled',
                       now() + $3::text::interval, now() + $3::text::interval + interval '90 minutes',
                       false, 'online', 'Europe/Paris', now() - interval '20 days')
            RETURNING id"#,
            event_id,
            slug,
            decalage
        )
        .fetch_one(bac.pool())
        .await
        .expect("insertion de la séance")
    };
    let tenue = seance("-7 days", "seance-tenue").await;
    let a_venir = seance("7 days", "seance-a-venir").await;

    Webinaire {
        event_id,
        tenue,
        a_venir,
    }
}

async fn appeler(bac: &Bac, acteur: Uuid, chemin: &str) -> (u16, Value) {
    let ctx = bac.ctx(acteur);
    let app = test::init_service(
        App::new()
            .app_data(web::Data::new(bac.state.clone()))
            .wrap_fn(move |req, srv| {
                req.extensions_mut().insert(ctx.clone());
                srv.call(req)
            })
            .service(web::scope("/admin/webinars").configure(analytics::webinar_routes))
            .service(
                web::scope("/admin/webinar-sessions").configure(analytics::webinar_session_routes),
            ),
    )
    .await;
    let reponse = test::call_service(&app, test::TestRequest::get().uri(chemin).to_request()).await;
    let statut = reponse.status().as_u16();
    let corps: Value = test::read_body_json(reponse).await;
    (statut, corps)
}

#[actix_web::test]
async fn le_responsable_lit_le_bilan_du_cycle_et_de_la_seance() {
    let bac = Bac::monter().await;
    let w = webinaire(&bac).await;
    let responsable = personne(&bac, "webinaires@ifdd.francophonie.org", "Awa", "Diallo").await;
    attribuer(&bac, responsable, "webinar_manager", "webinars", None).await;

    let (statut, cycle) = appeler(
        &bac,
        responsable,
        &format!("/admin/webinars/{}/stats", w.event_id),
    )
    .await;
    assert_eq!(statut, 200, "{cycle}");
    for champ in [
        "people",
        "registrations",
        "country_count",
        "oif_member_countries",
        "last_measured",
        "replay_views",
        "replays_published",
        "lead_vs_previous",
        "sessions",
        "pace",
        "loyalty",
        "returning_next",
        "profile",
        "replay_absentee_views",
    ] {
        assert!(cycle.get(champ).is_some(), "champ absent : {champ}");
    }
    let seances = cycle["sessions"].as_array().unwrap();
    assert_eq!(seances.len(), 2);
    assert_eq!(seances[0]["phase"], "held");
    assert_eq!(seances[0]["rank"], 1);
    assert_eq!(seances[0]["provider"], "zoom");
    assert_eq!(seances[1]["phase"], "next");
    assert_eq!(cycle["returning_next"]["registrations"], 0);
    assert!(cycle["profile"]["origins"].is_array());

    let (statut, seance) = appeler(
        &bac,
        responsable,
        &format!("/admin/webinar-sessions/{}/stats", w.a_venir),
    )
    .await;
    assert_eq!(statut, 200, "{seance}");
    assert_eq!(seance["phase"], "next");
    assert_eq!(seance["timezone"], "Europe/Paris");
    assert_eq!(seance["capacity"], 300);
    assert_eq!(seance["duration_minutes"], 90);
    assert_eq!(seance["days_left"], 7);
    assert!(
        seance["present"].is_null(),
        "présence inconnue avant la séance"
    );
    assert_eq!(seance["external_registration"], false);
    assert!(seance["pace_marks"].as_array().unwrap().is_empty());

    let (statut, tenue) = appeler(
        &bac,
        responsable,
        &format!("/admin/webinar-sessions/{}/stats", w.tenue),
    )
    .await;
    assert_eq!(statut, 200, "{tenue}");
    assert_eq!(tenue["phase"], "held");
    assert_eq!(
        tenue["present"], 0,
        "Zoom : présence mesurée une fois tenue"
    );
    assert!(tenue["days_left"].is_null());
}

#[actix_web::test]
async fn sans_la_permission_403_et_hors_webinaire_404() {
    let bac = Bac::monter().await;
    let w = webinaire(&bac).await;
    let decor = decor(&bac).await;
    let sans_droit = personne(&bac, "personne@exemple.org", "Jean", "Dupont").await;
    let responsable = personne(&bac, "webinaires@ifdd.francophonie.org", "Awa", "Diallo").await;
    attribuer(&bac, responsable, "webinar_manager", "webinars", None).await;

    let (statut, _) = appeler(
        &bac,
        sans_droit,
        &format!("/admin/webinars/{}/stats", w.event_id),
    )
    .await;
    assert_eq!(statut, 403);
    let (statut, _) = appeler(
        &bac,
        responsable,
        &format!("/admin/webinars/{}/stats", decor.event_id),
    )
    .await;
    assert_eq!(statut, 404, "une COP se refuse comme un inexistant");
    let (statut, _) = appeler(
        &bac,
        responsable,
        &format!("/admin/webinar-sessions/{}/stats", Uuid::now_v7()),
    )
    .await;
    assert_eq!(statut, 404);
}
