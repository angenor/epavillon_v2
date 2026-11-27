//! La mesure d'audience des activités (`analytics.page_views`) et ses
//! estimations (`analytics.page_view_estimates`). Les deux se lisent à part :
//! le service les additionne en gardant la part estimée.
//!
//! **Les jours sont ceux du fuseau de l'édition.** Un visiteur distinct l'est
//! par jour : l'empreinte change de sel à minuit UTC, on ne peut donc pas le
//! reconnaître d'un jour à l'autre, et c'est voulu.

use kernel::error::Result;
use sqlx::postgres::PgConnection;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

pub struct NouvelleVue<'a> {
    pub session_id: Uuid,
    pub path: &'a str,
    pub locale: &'a str,
    pub empreinte_brute: &'a str,
    pub sel: &'a str,
    pub referrer_host: Option<&'a str>,
    pub utm_source: Option<&'a str>,
    pub utm_medium: Option<&'a str>,
    pub utm_campaign: Option<&'a str>,
    pub device_kind: &'a str,
    pub is_authenticated: bool,
}

pub async fn enregistrer(conn: &mut PgConnection, vue: NouvelleVue<'_>) -> Result<()> {
    sqlx::query!(
        r#"
INSERT INTO analytics.page_views
       (content_schema, content_table, content_id, path, locale, visitor_hash,
        referrer_host, utm_source, utm_medium, utm_campaign, device_kind, is_authenticated)
VALUES ('programme', 'sessions', $1, $2, $3, analytics.visitor_fingerprint($4, $5),
        $6, $7, $8, $9, $10, $11)"#,
        vue.session_id,
        vue.path,
        vue.locale,
        vue.empreinte_brute,
        vue.sel,
        vue.referrer_host,
        vue.utm_source,
        vue.utm_medium,
        vue.utm_campaign,
        vue.device_kind,
        vue.is_authenticated
    )
    .execute(conn)
    .await?;
    Ok(())
}

pub struct Mesure {
    pub session_id: Uuid,
    pub views: i64,
    pub visitors: i64,
    pub live_views: i64,
    pub last_view_at: Option<OffsetDateTime>,
}

/// Vues mesurées par activité, bornes de période comprises (jours de l'édition).
pub async fn mesures(
    conn: &mut PgConnection,
    ids: &[Uuid],
    fuseau: &str,
    du: Option<Date>,
    au: Option<Date>,
) -> Result<Vec<Mesure>> {
    let lignes = sqlx::query!(
        r#"SELECT pv.content_id AS "session_id!",
                  count(*) AS "views!",
                  count(DISTINCT ((pv.viewed_at AT TIME ZONE $2)::date, pv.visitor_hash)) AS "visitors!",
                  count(*) FILTER (WHERE pv.path ~ '/(direct|live)$') AS "live_views!",
                  max(pv.viewed_at) AS last_view_at
             FROM analytics.page_views pv
            WHERE pv.content_schema = 'programme' AND pv.content_table = 'sessions'
              AND pv.content_id = ANY($1)
              AND ($3::date IS NULL OR (pv.viewed_at AT TIME ZONE $2)::date >= $3)
              AND ($4::date IS NULL OR (pv.viewed_at AT TIME ZONE $2)::date <= $4)
            GROUP BY pv.content_id"#,
        ids,
        fuseau,
        du,
        au
    )
    .fetch_all(conn)
    .await?;
    Ok(lignes
        .into_iter()
        .map(|l| Mesure {
            session_id: l.session_id,
            views: l.views,
            visitors: l.visitors,
            live_views: l.live_views,
            last_view_at: l.last_view_at,
        })
        .collect())
}

pub struct Estimation {
    pub session_id: Uuid,
    pub views: i64,
    /// Nul dès qu'un jour estimé ne porte pas de visiteurs.
    pub visitors: Option<i64>,
}

pub async fn estimations(
    conn: &mut PgConnection,
    ids: &[Uuid],
    du: Option<Date>,
    au: Option<Date>,
) -> Result<Vec<Estimation>> {
    let lignes = sqlx::query!(
        r#"SELECT e.content_id AS "session_id!",
                  sum(e.views)::int8 AS "views!",
                  CASE WHEN bool_and(e.visitors IS NOT NULL) THEN sum(e.visitors)::int8 END AS visitors
             FROM analytics.page_view_estimates e
            WHERE e.content_schema = 'programme' AND e.content_table = 'sessions'
              AND e.content_id = ANY($1)
              AND ($2::date IS NULL OR e.day >= $2)
              AND ($3::date IS NULL OR e.day <= $3)
            GROUP BY e.content_id"#,
        ids,
        du,
        au
    )
    .fetch_all(conn)
    .await?;
    Ok(lignes
        .into_iter()
        .map(|l| Estimation {
            session_id: l.session_id,
            views: l.views,
            visitors: l.visitors,
        })
        .collect())
}

/// Les méthodes d'estimation en jeu, réunies : une seule en pratique.
pub async fn methodes(conn: &mut PgConnection, ids: &[Uuid], du: Option<Date>, au: Option<Date>) -> Result<Option<String>> {
    let methode = sqlx::query_scalar!(
        r#"SELECT string_agg(DISTINCT e.basis, ' ; ')
             FROM analytics.page_view_estimates e
            WHERE e.content_schema = 'programme' AND e.content_table = 'sessions'
              AND e.content_id = ANY($1)
              AND ($2::date IS NULL OR e.day >= $2)
              AND ($3::date IS NULL OR e.day <= $3)"#,
        ids,
        du,
        au
    )
    .fetch_one(conn)
    .await?;
    Ok(methode)
}

/// La première vue mesurée de la plateforme : le début du comptage.
pub async fn premiere_vue(conn: &mut PgConnection) -> Result<Option<OffsetDateTime>> {
    let premiere = sqlx::query_scalar!(r#"SELECT min(viewed_at) FROM analytics.page_views"#)
        .fetch_one(conn)
        .await?;
    Ok(premiere)
}

pub struct JourMesure {
    pub day: Date,
    pub views: i64,
    pub visitors: i64,
}

pub async fn jours_mesures(
    conn: &mut PgConnection,
    session_id: Uuid,
    fuseau: &str,
    du: Option<Date>,
    au: Option<Date>,
) -> Result<Vec<JourMesure>> {
    let lignes = sqlx::query!(
        r#"SELECT (pv.viewed_at AT TIME ZONE $2)::date AS "day!",
                  count(*) AS "views!",
                  count(DISTINCT pv.visitor_hash) AS "visitors!"
             FROM analytics.page_views pv
            WHERE pv.content_schema = 'programme' AND pv.content_table = 'sessions'
              AND pv.content_id = $1
              AND ($3::date IS NULL OR (pv.viewed_at AT TIME ZONE $2)::date >= $3)
              AND ($4::date IS NULL OR (pv.viewed_at AT TIME ZONE $2)::date <= $4)
            GROUP BY 1"#,
        session_id,
        fuseau,
        du,
        au
    )
    .fetch_all(conn)
    .await?;
    Ok(lignes
        .into_iter()
        .map(|l| JourMesure {
            day: l.day,
            views: l.views,
            visitors: l.visitors,
        })
        .collect())
}

pub struct JourEstime {
    pub day: Date,
    pub views: i64,
    pub visitors: Option<i64>,
}

pub async fn jours_estimes(
    conn: &mut PgConnection,
    session_id: Uuid,
    du: Option<Date>,
    au: Option<Date>,
) -> Result<Vec<JourEstime>> {
    let lignes = sqlx::query!(
        r#"SELECT e.day, e.views::int8 AS "views!", e.visitors::int8 AS visitors
             FROM analytics.page_view_estimates e
            WHERE e.content_schema = 'programme' AND e.content_table = 'sessions'
              AND e.content_id = $1
              AND ($2::date IS NULL OR e.day >= $2)
              AND ($3::date IS NULL OR e.day <= $3)"#,
        session_id,
        du,
        au
    )
    .fetch_all(conn)
    .await?;
    Ok(lignes
        .into_iter()
        .map(|l| JourEstime {
            day: l.day,
            views: l.views,
            visitors: l.visitors,
        })
        .collect())
}
