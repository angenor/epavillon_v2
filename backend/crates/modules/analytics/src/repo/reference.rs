//! `reference.taxonomy_terms` et `reference.countries` — **hors `cross/`**.
//!
//! Même raison que `settings.rs` : le principe III nomme `reference` comme
//! noyau partagé. Les libellés et les couleurs des répartitions viennent de là
//! et **jamais d'un fichier i18n** — figer les couleurs de thématique dans la
//! feuille de style est le défaut n° 1 de la v1.

use kernel::error::Result;
use serde_json::Value;
use sqlx::postgres::PgConnection;
use std::collections::HashMap;

/// Libellé et couleur d'un terme, par code.
pub struct LibelleDeTerme {
    pub label: Value,
    pub color_hex: Option<String>,
}

pub async fn thematiques(conn: &mut PgConnection) -> Result<HashMap<String, LibelleDeTerme>> {
    let lignes = sqlx::query!(
        r#"SELECT code, label AS "label!: Value", color_hex
             FROM reference.taxonomy_terms
            WHERE taxonomy_code = 'activity_theme'"#
    )
    .fetch_all(conn)
    .await?;

    Ok(lignes
        .into_iter()
        .map(|l| {
            (
                l.code,
                LibelleDeTerme {
                    label: l.label,
                    color_hex: l.color_hex,
                },
            )
        })
        .collect())
}

/// Libellé d'un pays, par code ISO 2. **Multilingue brut** : le site le résout.
pub async fn pays(conn: &mut PgConnection) -> Result<HashMap<String, Value>> {
    let lignes = sqlx::query!(
        r#"SELECT iso2 AS "iso2!", name AS "name!: Value"
             FROM reference.countries"#
    )
    .fetch_all(conn)
    .await?;

    Ok(lignes.into_iter().map(|l| (l.iso2, l.name)).collect())
}

/// Ce que le bilan d'un webinaire lit d'un pays.
pub struct PaysDuBilan {
    pub name: Value,
    pub continent: Option<String>,
    pub oif_member: bool,
}

/// Membres de plein droit et associés de l'OIF ; les observateurs n'en sont pas.
pub async fn pays_du_bilan(
    conn: &mut PgConnection,
    iso2: &[String],
) -> Result<HashMap<String, PaysDuBilan>> {
    let lignes = sqlx::query!(
        r#"SELECT iso2::text AS "iso2!", name AS "name!: Value", continent,
                  oif_status IN ('member', 'associate') AS "oif_member!"
             FROM reference.countries
            WHERE iso2::text = ANY($1)"#,
        iso2
    )
    .fetch_all(conn)
    .await?;

    Ok(lignes
        .into_iter()
        .map(|l| {
            (
                l.iso2,
                PaysDuBilan {
                    name: l.name,
                    continent: l.continent,
                    oif_member: l.oif_member,
                },
            )
        })
        .collect())
}

/// Libellés des termes de plusieurs taxonomies, par (taxonomie, code).
pub async fn termes(
    conn: &mut PgConnection,
    taxonomies: &[String],
) -> Result<HashMap<(String, String), Value>> {
    let lignes = sqlx::query!(
        r#"SELECT taxonomy_code, code, label AS "label!: Value"
             FROM reference.taxonomy_terms
            WHERE taxonomy_code = ANY($1)"#,
        taxonomies
    )
    .fetch_all(conn)
    .await?;

    Ok(lignes
        .into_iter()
        .map(|l| ((l.taxonomy_code, l.code), l.label))
        .collect())
}
