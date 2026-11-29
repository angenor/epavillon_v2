//! La mesure d'audience des activités (`analytics.page_views`) et les vues
//! comptées avant elle (`analytics.page_view_counts`). Les deux se lisent à
//! part, le service les additionne.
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

pub struct Compte {
    pub session_id: Uuid,
    pub views: i64,
    /// Nul dès qu'un jour compté ne porte pas de visiteurs.
    pub visitors: Option<i64>,
}

pub async fn comptes(
    conn: &mut PgConnection,
    ids: &[Uuid],
    du: Option<Date>,
    au: Option<Date>,
) -> Result<Vec<Compte>> {
    let lignes = sqlx::query!(
        r#"SELECT c.content_id AS "session_id!",
                  sum(c.views)::int8 AS "views!",
                  CASE WHEN bool_and(c.visitors IS NOT NULL) THEN sum(c.visitors)::int8 END AS visitors
             FROM analytics.page_view_counts c
            WHERE c.content_schema = 'programme' AND c.content_table = 'sessions'
              AND c.content_id = ANY($1)
              AND ($2::date IS NULL OR c.day >= $2)
              AND ($3::date IS NULL OR c.day <= $3)
            GROUP BY c.content_id"#,
        ids,
        du,
        au
    )
    .fetch_all(conn)
    .await?;
    Ok(lignes
        .into_iter()
        .map(|l| Compte {
            session_id: l.session_id,
            views: l.views,
            visitors: l.visitors,
        })
        .collect())
}

/// Le début du comptage : première vue mesurée, ou premier jour compté avant
/// la mesure, pris à midi UTC pour tomber sur le bon jour dans tout fuseau.
pub async fn premiere_vue(conn: &mut PgConnection) -> Result<Option<OffsetDateTime>> {
    let premiere = sqlx::query_scalar!(
        r#"SELECT least((SELECT min(viewed_at) FROM analytics.page_views),
                        (SELECT (min(day) + time '12:00') AT TIME ZONE 'UTC' FROM analytics.page_view_counts))"#
    )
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

pub struct JourCompte {
    pub day: Date,
    pub views: i64,
    pub visitors: Option<i64>,
}

pub async fn jours_comptes(
    conn: &mut PgConnection,
    session_id: Uuid,
    du: Option<Date>,
    au: Option<Date>,
) -> Result<Vec<JourCompte>> {
    let lignes = sqlx::query!(
        r#"SELECT c.day, c.views::int8 AS "views!", c.visitors::int8 AS visitors
             FROM analytics.page_view_counts c
            WHERE c.content_schema = 'programme' AND c.content_table = 'sessions'
              AND c.content_id = $1
              AND ($2::date IS NULL OR c.day >= $2)
              AND ($3::date IS NULL OR c.day <= $3)"#,
        session_id,
        du,
        au
    )
    .fetch_all(conn)
    .await?;
    Ok(lignes
        .into_iter()
        .map(|l| JourCompte {
            day: l.day,
            views: l.views,
            visitors: l.visitors,
        })
        .collect())
}
