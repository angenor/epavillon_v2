//! Les webinaires à travers HTTP : chaque chemin monté une fois (quatre
//! préfixes composés par l'API à partir de trois modules), puis le parcours
//! d'un responsable des webinaires, de la création d'un cycle à sa page publique.

use actix_web::http::StatusCode;
use actix_web::test;
use api::state::AppState;
use kernel::crypto::Passwords;
use kernel::testing::TestDb;
use serde_json::{json, Value};
use uuid::Uuid;

const ADRESSE: &str = "webinaires@example.org";
const MOT_DE_PASSE: &str = "Paco2026!";

fn id() -> String {
    Uuid::now_v7().to_string()
}

/// Les routes de ce lot sous `/admin`, avec leur verbe.
fn chemins_admin() -> Vec<(&'static str, String)> {
    let (w, s, sp) = (id(), id(), id());
    vec![
        ("GET", "/api/admin/webinars".to_owned()),
        ("POST", "/api/admin/webinars".to_owned()),
        ("POST", "/api/admin/webinars/preview".to_owned()),
        ("GET", format!("/api/admin/webinars/{w}")),
        ("PATCH", format!("/api/admin/webinars/{w}")),
        ("GET", format!("/api/admin/webinars/{w}/occurrences")),
        (
            "POST",
            format!("/api/admin/webinars/{w}/occurrences/2026-12-31/restore"),
        ),
        ("GET", format!("/api/admin/webinars/{w}/sessions")),
        ("POST", format!("/api/admin/webinars/{w}/sessions")),
        ("GET", format!("/api/admin/webinars/{w}/speakers")),
        ("GET", format!("/api/admin/webinars/{w}/registrants")),
        ("GET", format!("/api/admin/webinars/{w}/registrants.csv")),
        ("GET", format!("/api/admin/webinars/{w}/stats")),
        ("GET", format!("/api/admin/webinar-sessions/{s}")),
        ("PATCH", format!("/api/admin/webinar-sessions/{s}/schedule")),
        ("POST", format!("/api/admin/webinar-sessions/{s}/withdraw")),
        ("GET", format!("/api/admin/webinar-sessions/{s}/content")),
        ("PUT", format!("/api/admin/webinar-sessions/{s}/content")),
        ("GET", format!("/api/admin/webinar-sessions/{s}/speakers")),
        ("POST", format!("/api/admin/webinar-sessions/{s}/speakers")),
        (
            "PUT",
            format!("/api/admin/webinar-sessions/{s}/speakers/order"),
        ),
        (
            "PATCH",
            format!("/api/admin/webinar-sessions/{s}/speakers/{sp}"),
        ),
        (
            "DELETE",
            format!("/api/admin/webinar-sessions/{s}/speakers/{sp}"),
        ),
        (
            "GET",
            format!("/api/admin/webinar-sessions/{s}/registrants"),
        ),
        (
            "GET",
            format!("/api/admin/webinar-sessions/{s}/registrants.csv"),
        ),
        (
            "POST",
            format!("/api/admin/webinar-sessions/{s}/registrants/{s}/resend"),
        ),
        ("GET", format!("/api/admin/webinar-sessions/{s}/stats")),
        (
            "GET",
            "/api/admin/webinar-speakers/candidates?q=a".to_owned(),
        ),
    ]
}

fn requete(verbe: &str) -> test::TestRequest {
    match verbe {
        "GET" => test::TestRequest::get(),
        "POST" => test::TestRequest::post(),
        "PUT" => test::TestRequest::put(),
        "PATCH" => test::TestRequest::patch(),
        "DELETE" => test::TestRequest::delete(),
        autre => panic!("verbe inattendu : {autre}"),
    }
}

#[actix_web::test]
async fn chaque_route_des_webinaires_est_montee() {
    let base = TestDb::new().await;
    let config = kernel::testing::test_config(base.url());
    let etat = AppState::new(base.db(), config).await.expect("état");
    let app = test::init_service(api::build_app(&etat)).await;

    let routes = chemins_admin();
    assert_eq!(routes.len(), 28, "vingt-huit routes de back-office");
    for (verbe, chemin) in routes {
        let reponse = test::call_service(&app, requete(verbe).uri(&chemin).to_request()).await;
        // Sans session : 401, ou 422 pour un corps absent. Jamais 404, signe
        // d'un scope muet.
        assert!(
            matches!(
                reponse.status(),
                StatusCode::UNAUTHORIZED | StatusCode::UNPROCESSABLE_ENTITY
            ),
            "{verbe} {chemin} a répondu {}",
            reponse.status()
        );
    }

    let liste = test::call_service(
        &app,
        test::TestRequest::get().uri("/api/webinars").to_request(),
    )
    .await;
    assert_eq!(
        liste.status(),
        StatusCode::OK,
        "la liste publique est servie sans session"
    );
}

macro_rules! avec_session {
    ($app:expr, $requete:expr, $cookies:expr) => {{
        let mut requete = $requete;
        for cookie in $cookies.iter() {
            requete = requete.cookie(cookie.clone());
        }
        test::call_service(&$app, requete.to_request()).await
    }};
}

#[actix_web::test]
async fn un_cycle_de_la_creation_a_sa_page_publique() {
    let base = TestDb::new().await;
    let config = kernel::testing::test_config(base.url());
    let etat = AppState::new(base.db(), config).await.expect("état");

    let empreinte = Passwords::new()
        .expect("Argon2id")
        .hash(MOT_DE_PASSE)
        .expect("empreinte");
    let responsable: Uuid = sqlx::query_scalar(
        "INSERT INTO identity.people (primary_email, first_name, last_name, email_verified_at)
         VALUES ($1::text::platform.email, 'Mariam', 'Touré', now()) RETURNING id",
    )
    .bind(ADRESSE)
    .fetch_one(base.pool())
    .await
    .expect("personne");
    sqlx::query(
        "INSERT INTO identity.accounts (person_id, provider, password_hash, password_changed_at)
         VALUES ($1, 'password', $2, now())",
    )
    .bind(responsable)
    .bind(&empreinte)
    .execute(base.pool())
    .await
    .expect("compte");
    sqlx::query(
        "INSERT INTO identity.role_assignments (person_id, role_code, scope_type)
         VALUES ($1, 'webinar_manager', 'webinars')",
    )
    .bind(responsable)
    .execute(base.pool())
    .await
    .expect("rôle de responsable des webinaires");
    let cop: Uuid = sqlx::query_scalar(
        "INSERT INTO event.events (edition_year, title, slug, description, participation_mode,
                                   timezone, starts_at, ends_at)
         VALUES (2027, '{\"fr\":\"COP32\"}', 'cop32', '{\"fr\":\"COP32\"}', 'online',
                 'Europe/Paris', now() + interval '300 days', now() + interval '310 days')
         RETURNING id",
    )
    .fetch_one(base.pool())
    .await
    .expect("une COP");

    let app = test::init_service(api::build_app(&etat)).await;
    let connexion = test::call_service(
        &app,
        test::TestRequest::post()
            .uri("/api/auth/login")
            .set_json(json!({ "email": ADRESSE, "password": MOT_DE_PASSE }))
            .to_request(),
    )
    .await;
    assert_eq!(connexion.status(), StatusCode::OK);
    let cookies: Vec<_> = connexion
        .response()
        .cookies()
        .map(|c| c.into_owned())
        .collect();

    // La liste s'ouvre avant le premier webinaire : la portée `webinars` suffit.
    let r = avec_session!(
        app,
        test::TestRequest::get().uri("/api/admin/webinars"),
        cookies
    );
    assert_eq!(r.status(), StatusCode::OK);

    let premiere = (time::OffsetDateTime::now_utc() + time::Duration::days(40)).date();
    let regle = json!({
        "rule": { "kind": "monthly_last_weekday", "weekday": 4, "week_interval": 1,
                  "month_rank": null, "first_date": premiere.to_string(), "last_date": null,
                  "occurrence_count": 4, "dates": [] },
        "local_start": "10:00", "duration_minutes": 90, "timezone": "Europe/Paris"
    });
    let r = avec_session!(
        app,
        test::TestRequest::post()
            .uri("/api/admin/webinars/preview")
            .set_json(&regle),
        cookies
    );
    assert_eq!(r.status(), StatusCode::OK);
    let apercu: Value = test::read_body_json(r).await;
    assert_eq!(
        apercu.as_array().map(Vec::len),
        Some(4),
        "quatre derniers jeudis"
    );

    let r = avec_session!(
        app,
        test::TestRequest::post()
            .uri("/api/admin/webinars")
            .set_json(json!({
                "kind": "cycle", "title": { "fr": "Adaptation locale" }, "schedule": regle,
                "removed_dates": [],
                "connection": { "provider": "teams", "teams_mode": "gateway",
                                "teams_join_url": null, "teams_registration_url": null },
                "waitlist_enabled": true, "with_reminders": false
            })),
        cookies
    );
    assert_eq!(r.status(), StatusCode::OK);
    let cree: Value = test::read_body_json(r).await;
    assert_eq!(cree["session_count"], 4);
    let webinaire: Uuid = serde_json::from_value(cree["event_id"].clone()).expect("identifiant");

    let annonces: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM platform.outbox_events
          WHERE aggregate_id = $1 AND event_type = 'event.webinar.scheduled'",
    )
    .bind(webinaire)
    .fetch_one(base.pool())
    .await
    .expect("annonce");
    assert_eq!(annonces, 1, "la création annonce le calendrier");

    // Le consommateur, joué ici comme le ferait le worker.
    let mut conn = base.pool().acquire().await.expect("connexion");
    let creees = programme::repo::webinaires::materialiser(&mut conn, webinaire)
        .await
        .expect("séances créées");
    assert_eq!(creees.len(), 4);
    let rejeu = programme::repo::webinaires::materialiser(&mut conn, webinaire)
        .await
        .expect("rejeu");
    assert!(rejeu.is_empty(), "rejouer ne crée rien");

    // Une COP reste hors de portée.
    let r = avec_session!(
        app,
        test::TestRequest::get().uri(&format!("/api/admin/webinars/{cop}")),
        cookies
    );
    assert_eq!(r.status(), StatusCode::NOT_FOUND);

    let r = avec_session!(
        app,
        test::TestRequest::get().uri(&format!("/api/admin/webinars/{webinaire}")),
        cookies
    );
    assert_eq!(r.status(), StatusCode::OK);
    let detail: Value = test::read_body_json(r).await;
    assert_eq!(detail["kind"], "cycle");
    assert_eq!(detail["counts"]["sessions"], 4);

    let r = avec_session!(
        app,
        test::TestRequest::get().uri(&format!("/api/admin/webinars/{webinaire}/sessions")),
        cookies
    );
    let seances: Value = test::read_body_json(r).await;
    let seances = seances.as_array().expect("séances").clone();
    assert_eq!(seances[0]["phase"], "next");
    assert_eq!(seances[1]["phase"], "draft");
    let premiere_seance = seances[0]["session_id"].as_str().expect("id").to_owned();
    let deuxieme = seances[1]["session_id"].as_str().expect("id").to_owned();

    // Le contenu titré publie la séance ; l'édition est annoncée.
    let r = avec_session!(
        app,
        test::TestRequest::put()
            .uri(&format!("/api/admin/webinar-sessions/{premiere_seance}/content"))
            .set_json(json!({
                "title": { "fr": "Financer l'adaptation" }, "subtitle": null, "short_title": null,
                "edition_label": null, "series_number": 1, "banner_asset_id": null,
                "format": "online", "language_codes": ["fr"], "context": { "fr": "<p>Contexte</p>" },
                "general_objective": null, "specific_objectives": [{ "fr": "Comprendre" }],
                "themes": [{ "title": { "fr": "Accès direct" }, "body": null }],
                "target_audiences": null
            })),
        cookies
    );
    assert_eq!(r.status(), StatusCode::OK);
    let r = avec_session!(
        app,
        test::TestRequest::patch()
            .uri(&format!("/api/admin/webinars/{webinaire}"))
            .set_json(json!({ "status": "announced" })),
        cookies
    );
    assert_eq!(r.status(), StatusCode::OK);

    // Un panéliste.
    let r = avec_session!(
        app,
        test::TestRequest::post()
            .uri(&format!(
                "/api/admin/webinar-sessions/{premiere_seance}/speakers"
            ))
            .set_json(json!({
                "source": "new", "first_name": "Awa", "last_name": "Diop",
                "position": { "fr": "Directrice" }, "organization_name": "ENDA",
                "country_code": "SN", "biography": null, "photo_asset_id": null,
                "role": "panelist", "send_link": false
            })),
        cookies
    );
    assert_eq!(r.status(), StatusCode::OK);

    // L'inscription : l'accord d'enregistrement exigé, le lien suivi gardé.
    let reponses = |accord: bool| {
        json!({
            "answers": { "gender": "female", "age_range": "from_25_to_34", "city": "Dakar",
                         "country": "SN", "professional_status": "civil_society",
                         "recording_consent": accord },
            "guest": { "email": "inscrite@example.org", "first_name": "Fatou", "last_name": "Sow" },
            "via": "ifdd_linkedin"
        })
    };
    let r = test::call_service(
        &app,
        test::TestRequest::post()
            .uri(&format!("/api/sessions/{premiere_seance}/registrations"))
            .set_json(reponses(false))
            .to_request(),
    )
    .await;
    assert_eq!(
        r.status(),
        StatusCode::UNPROCESSABLE_ENTITY,
        "sans accord, refus"
    );
    let r = test::call_service(
        &app,
        test::TestRequest::post()
            .uri(&format!("/api/sessions/{premiere_seance}/registrations"))
            .set_json(reponses(true))
            .to_request(),
    )
    .await;
    assert_eq!(r.status(), StatusCode::OK);
    let via: Option<String> = sqlx::query_scalar(
        "SELECT acquisition_via FROM programme.registrations WHERE session_id = $1::text::uuid",
    )
    .bind(&premiere_seance)
    .fetch_one(base.pool())
    .await
    .expect("inscription");
    assert_eq!(via.as_deref(), Some("ifdd_linkedin"));

    // Les pages publiques.
    let slug = detail["slug"].as_str().expect("adresse").to_owned();
    let r = test::call_service(
        &app,
        test::TestRequest::get().uri("/api/webinars").to_request(),
    )
    .await;
    let liste: Value = test::read_body_json(r).await;
    assert_eq!(liste["cycles"].as_array().map(Vec::len), Some(1));
    let r = test::call_service(
        &app,
        test::TestRequest::get()
            .uri(&format!("/api/webinars/{slug}"))
            .to_request(),
    )
    .await;
    assert_eq!(r.status(), StatusCode::OK);
    let page: Value = test::read_body_json(r).await;
    assert_eq!(page["next_session"]["availability"], "open");
    assert_eq!(page["timeline"].as_array().map(Vec::len), Some(4));
    let seance_slug = page["next_session"]["slug"]
        .as_str()
        .expect("adresse de séance")
        .to_owned();
    let r = test::call_service(
        &app,
        test::TestRequest::get()
            .uri(&format!("/api/webinars/{slug}/sessions/{seance_slug}"))
            .to_request(),
    )
    .await;
    assert_eq!(r.status(), StatusCode::OK);
    let page: Value = test::read_body_json(r).await;
    assert_eq!(page["speakers"][0]["person_key"], "awa-diop");
    assert_eq!(page["platform"]["provider"], "teams");

    // Déplacer une séance née de la règle : elle bouge, l'exception suit.
    let jour = (time::OffsetDateTime::now_utc() + time::Duration::days(100)).date();
    let r = avec_session!(
        app,
        test::TestRequest::patch()
            .uri(&format!("/api/admin/webinar-sessions/{deuxieme}/schedule"))
            .set_json(
                json!({ "local_date": jour.to_string(), "local_start": "15:00",
                              "notify_registrants": false })
            ),
        cookies
    );
    assert_eq!(r.status(), StatusCode::OK);
    let charge: Value = sqlx::query_scalar(
        "SELECT payload FROM platform.outbox_events
          WHERE event_type = 'programme.webinar_session.rescheduled' AND aggregate_id = $1::text::uuid",
    )
    .bind(&deuxieme)
    .fetch_one(base.pool())
    .await
    .expect("annonce du déplacement");
    let charge: contracts::programme::WebinarSessionRescheduled =
        serde_json::from_value(charge).expect("charge");
    event::service::webinars::consigner_exception(&mut conn, &charge)
        .await
        .expect("exception consignée");
    let deplacees: i64 =
        sqlx::query_scalar("SELECT count(*) FROM event.webinar_occurrences($1) WHERE is_moved")
            .bind(webinaire)
            .fetch_one(base.pool())
            .await
            .expect("occurrences");
    assert_eq!(deplacees, 1);
    let rejeu = programme::repo::webinaires::materialiser(&mut conn, webinaire)
        .await
        .expect("recalage");
    assert!(rejeu.is_empty());

    // Rétablir la date d'origine.
    let r = avec_session!(
        app,
        test::TestRequest::post().uri(&format!(
            "/api/admin/webinars/{webinaire}/occurrences/{}/restore",
            charge.original_date
        )),
        cookies
    );
    assert_eq!(r.status(), StatusCode::OK);

    for chemin in [
        format!("/api/admin/webinars/{webinaire}/stats"),
        format!("/api/admin/webinar-sessions/{premiere_seance}/stats"),
        format!("/api/admin/webinar-sessions/{premiere_seance}"),
        format!("/api/admin/webinar-sessions/{premiere_seance}/registrants"),
        format!("/api/admin/webinar-sessions/{premiere_seance}/registrants.csv"),
        format!("/api/admin/webinars/{webinaire}/registrants"),
        format!("/api/admin/webinars/{webinaire}/speakers"),
        "/api/admin/webinar-speakers/candidates?q=awa".to_owned(),
    ] {
        let r = avec_session!(app, test::TestRequest::get().uri(&chemin), cookies);
        assert_eq!(r.status(), StatusCode::OK, "{chemin}");
    }
}
