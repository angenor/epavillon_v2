//! L'audience des activités dans la forme du site
//! (`frontend/app/types/audience.ts`), et ce qui se décide sans base : robot ou
//! non, catégorie d'appareil, hôte du référent, sel du jour, séries continues.
//!
//! Chaque chiffre garde séparées sa part **mesurée** et sa part **estimée** :
//! l'écran les additionne et dit, ligne par ligne, ce qui est estimé.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use time::{Date, OffsetDateTime};
use uuid::Uuid;

/// Ce que le navigateur annonce en ouvrant la page d'une activité.
#[derive(Debug, Clone, Deserialize)]
pub struct ActivityViewInput {
    pub path: String,
    #[serde(default)]
    pub referrer: Option<String>,
    #[serde(default)]
    pub utm_source: Option<String>,
    #[serde(default)]
    pub utm_medium: Option<String>,
    #[serde(default)]
    pub utm_campaign: Option<String>,
}

/// Vues et visiteurs, mesurés et estimés. `estimated_visitors` est nul quand une
/// estimation ne porte que sur les vues : le total des visiteurs l'est alors aussi.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct AudienceCount {
    pub views: i64,
    pub visitors: Option<i64>,
    pub measured_views: i64,
    pub measured_visitors: i64,
    pub estimated_views: i64,
    pub estimated_visitors: Option<i64>,
}

impl AudienceCount {
    pub fn new(measured_views: i64, measured_visitors: i64, estimated_views: i64, estimated_visitors: Option<i64>) -> Self {
        Self {
            views: measured_views + estimated_views,
            visitors: estimated_visitors.map(|e| e + measured_visitors),
            measured_views,
            measured_visitors,
            estimated_views,
            estimated_visitors,
        }
    }

    pub fn add(&self, other: &AudienceCount) -> AudienceCount {
        AudienceCount::new(
            self.measured_views + other.measured_views,
            self.measured_visitors + other.measured_visitors,
            self.estimated_views + other.estimated_views,
            self.estimated_visitors.zip(other.estimated_visitors).map(|(a, b)| a + b),
        )
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ActivityAudience {
    pub session_id: Uuid,
    pub slug: String,
    pub title: Value,
    pub organization_name: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    pub starts_at: OffsetDateTime,
    pub timezone: String,
    pub status: String,
    pub count: AudienceCount,
    /// Vues mesurées de la page de direct, comprises dans `count`.
    pub live_views: i64,
    #[serde(with = "time::serde::rfc3339::option")]
    pub last_view_at: Option<OffsetDateTime>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AudiencePeriod {
    pub from: Option<String>,
    pub to: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct EventAudience {
    pub event_id: Uuid,
    pub timezone: String,
    pub period: AudiencePeriod,
    /// Première vue mesurée de la plateforme : rien n'est compté avant.
    #[serde(with = "time::serde::rfc3339::option")]
    pub measured_since: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub last_view_at: Option<OffsetDateTime>,
    /// Méthode des estimations de la période, `None` sans estimation.
    pub estimate_basis: Option<String>,
    pub totals: AudienceCount,
    pub activities: Vec<ActivityAudience>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AudienceDay {
    pub day: String,
    pub views: i64,
    pub visitors: Option<i64>,
    pub estimated: bool,
    pub cumulative_views: i64,
    pub cumulative_visitors: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SessionAudience {
    pub event_id: Uuid,
    pub timezone: String,
    pub period: AudiencePeriod,
    pub activity: ActivityAudience,
    /// Rang par vues dans l'édition, et le nombre d'activités classées.
    pub rank: i64,
    pub ranked_of: i64,
    /// Part des vues de l'édition, de 0 à 1 ; nulle si l'édition n'a aucune vue.
    pub share: Option<f64>,
    pub estimate_basis: Option<String>,
    pub days: Vec<AudienceDay>,
}

/// Un jour lu en base : vues et visiteurs, et la part estimée.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DayRow {
    pub day: Date,
    pub measured_views: i64,
    pub measured_visitors: i64,
    pub estimated_views: i64,
    pub estimated_visitors: Option<i64>,
    pub has_estimate: bool,
}

/// La série jour par jour, **continue** entre le premier et le dernier jour
/// (les jours sans vue valent zéro) et cumulée.
pub fn daily_series(mut rows: Vec<DayRow>, from: Option<Date>, to: Option<Date>) -> Vec<AudienceDay> {
    rows.sort_by_key(|r| r.day);
    let (Some(first), Some(last)) = (
        from.or_else(|| rows.first().map(|r| r.day)),
        to.or_else(|| rows.last().map(|r| r.day)),
    ) else {
        return Vec::new();
    };
    let mut series = Vec::new();
    let (mut cumul_vues, mut cumul_visiteurs) = (0i64, Some(0i64));
    let mut jour = first;
    let mut lignes = rows.into_iter().peekable();
    while jour <= last {
        while lignes.peek().is_some_and(|r| r.day < jour) {
            lignes.next();
        }
        let ligne = lignes.next_if(|r| r.day == jour);
        let (vues, visiteurs, estime) = match ligne {
            Some(r) => (
                r.measured_views + r.estimated_views,
                if r.has_estimate { r.estimated_visitors.map(|e| e + r.measured_visitors) } else { Some(r.measured_visitors) },
                r.has_estimate,
            ),
            None => (0, Some(0), false),
        };
        cumul_vues += vues;
        cumul_visiteurs = cumul_visiteurs.zip(visiteurs).map(|(a, b)| a + b);
        series.push(AudienceDay {
            day: jour.to_string(),
            views: vues,
            visitors: visiteurs,
            estimated: estime,
            cumulative_views: cumul_vues,
            cumulative_visitors: cumul_visiteurs,
        });
        match jour.next_day() {
            Some(suivant) => jour = suivant,
            None => break,
        }
    }
    series
}

const ROBOTS: [&str; 14] = [
    "bot", "crawl", "spider", "slurp", "headless", "lighthouse", "preview", "facebookexternalhit",
    "curl", "wget", "python-requests", "httpclient", "monitor", "scan",
];

/// Un agent absent compte comme un robot : un navigateur en annonce toujours un.
pub fn is_robot(agent: Option<&str>) -> bool {
    match agent {
        None => true,
        Some(a) if a.trim().is_empty() => true,
        Some(a) => {
            let a = a.to_ascii_lowercase();
            ROBOTS.iter().any(|mot| a.contains(mot))
        }
    }
}

/// Valeurs de `ck` de `analytics.page_views.device_kind`.
pub fn device_kind(agent: &str) -> &'static str {
    let a = agent.to_ascii_lowercase();
    if a.contains("ipad") || a.contains("tablet") || (a.contains("android") && !a.contains("mobile")) {
        "tablet"
    } else if a.contains("mobi") || a.contains("iphone") || a.contains("android") {
        "mobile"
    } else if a.contains("windows") || a.contains("macintosh") || a.contains("linux") || a.contains("cros") {
        "desktop"
    } else {
        "other"
    }
}

/// Le seul nom d'hôte du référent ; `None` s'il est illisible ou si c'est le
/// site lui-même (une navigation interne n'est pas une provenance).
pub fn referrer_host(referrer: Option<&str>, own_host: Option<&str>) -> Option<String> {
    let reste = referrer?.trim().split_once("://")?.1;
    let hote = reste.split(['/', '?', '#']).next()?;
    let hote = hote.rsplit_once('@').map_or(hote, |(_, h)| h);
    let hote = hote.split(':').next()?.to_ascii_lowercase();
    if hote.is_empty() || hote.len() > 253 || own_host.is_some_and(|o| o.eq_ignore_ascii_case(&hote)) {
        return None;
    }
    Some(hote)
}

/// Chemin sans paramètres ni fragment, borné : il est fourni par le navigateur.
pub fn normalized_path(path: &str) -> Option<String> {
    let chemin = path.split(['?', '#']).next()?.trim();
    (chemin.starts_with('/') && chemin.len() <= 300).then(|| chemin.to_owned())
}

/// Un paramètre de campagne, borné et sans valeur vide.
pub fn campaign_value(valeur: Option<&str>) -> Option<String> {
    let v = valeur?.trim();
    (!v.is_empty()).then(|| v.chars().take(100).collect())
}

/// Le sel du jour UTC, dérivé du secret : il change à minuit UTC, et la base ne
/// le voit qu'en paramètre, jamais stocké.
pub fn daily_salt(secret: &str, jour: Date) -> String {
    let mut h = Sha256::new();
    h.update(secret.as_bytes());
    h.update(b":");
    h.update(jour.to_string().as_bytes());
    h.finalize().iter().map(|o| format!("{o:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::date;

    #[test]
    fn robots_et_appareils() {
        assert!(is_robot(None));
        assert!(is_robot(Some("Mozilla/5.0 (compatible; Googlebot/2.1)")));
        assert!(!is_robot(Some("Mozilla/5.0 (iPhone; CPU iPhone OS 17_0) Mobile/15E148")));
        assert_eq!(device_kind("Mozilla/5.0 (iPhone; CPU iPhone OS 17_0) Mobile/15E148"), "mobile");
        assert_eq!(device_kind("Mozilla/5.0 (iPad; CPU OS 17_0)"), "tablet");
        assert_eq!(device_kind("Mozilla/5.0 (Windows NT 10.0; Win64; x64)"), "desktop");
    }

    #[test]
    fn referent_reduit_a_son_hote() {
        assert_eq!(referrer_host(Some("https://www.linkedin.com/feed?x=1"), None).as_deref(), Some("www.linkedin.com"));
        assert_eq!(referrer_host(Some("https://site.org/a"), Some("site.org")), None);
        assert_eq!(referrer_host(Some("n'importe quoi"), None), None);
    }

    #[test]
    fn chemin_sans_parametres() {
        assert_eq!(normalized_path("/programmations/cop/a?utm_source=x").as_deref(), Some("/programmations/cop/a"));
        assert_eq!(normalized_path("https://ailleurs"), None);
    }

    #[test]
    fn sel_qui_change_chaque_jour() {
        assert_ne!(daily_salt("s", date!(2026 - 12 - 01)), daily_salt("s", date!(2026 - 12 - 02)));
        assert_eq!(daily_salt("s", date!(2026 - 12 - 01)), daily_salt("s", date!(2026 - 12 - 01)));
    }

    #[test]
    fn serie_continue_et_cumulee() {
        let mesure = |day, v, u| DayRow { day, measured_views: v, measured_visitors: u, estimated_views: 0, estimated_visitors: Some(0), has_estimate: false };
        let serie = daily_series(vec![mesure(date!(2026 - 12 - 03), 5, 3), mesure(date!(2026 - 12 - 01), 10, 6)], None, None);
        assert_eq!(serie.len(), 3);
        assert_eq!((serie[1].views, serie[1].cumulative_views), (0, 10));
        assert_eq!((serie[2].cumulative_views, serie[2].cumulative_visitors), (15, Some(9)));
    }

    #[test]
    fn estimation_sans_visiteurs_rend_le_cumul_inconnu() {
        let serie = daily_series(
            vec![DayRow { day: date!(2026 - 11 - 10), measured_views: 0, measured_visitors: 0, estimated_views: 40, estimated_visitors: None, has_estimate: true }],
            None,
            None,
        );
        assert!(serie[0].estimated);
        assert_eq!((serie[0].views, serie[0].visitors, serie[0].cumulative_visitors), (40, None, None));
    }
}
