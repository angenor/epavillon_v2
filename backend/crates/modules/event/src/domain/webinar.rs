//! Les webinaires : formes de requête du back-office (`types/admin-webinars.ts`).
//!
//! Les réponses sont composées en SQL (`repo/webinars.rs`) sous la forme exacte
//! du site : un cycle compte une douzaine de séances, et recopier ici chaque
//! champ du contrat ne ferait qu'ajouter une seconde vérité.

use kernel::error::{ApiError, Result};
use serde::Deserialize;
use serde_json::Value;
use time::{Date, Time};
use uuid::Uuid;

pub const KIND_CYCLE: &str = "cycle";
pub const KIND_STANDALONE: &str = "standalone";
/// Série partagée des réunions ponctuelles (`900_seed.sql`).
pub const SERIE_PONCTUELS: &str = "webinaires_ponctuels";

#[derive(Debug, Clone, Deserialize)]
pub struct WebinarRecurrence {
    pub kind: String,
    #[serde(default)]
    pub weekday: Option<i16>,
    #[serde(default = "un")]
    pub week_interval: i16,
    #[serde(default)]
    pub month_rank: Option<i16>,
    #[serde(default)]
    pub first_date: Option<Date>,
    #[serde(default)]
    pub last_date: Option<Date>,
    #[serde(default)]
    pub occurrence_count: Option<i16>,
    #[serde(default)]
    pub dates: Vec<Date>,
}

fn un() -> i16 {
    1
}

#[derive(Debug, Clone, Deserialize)]
pub struct WebinarSchedule {
    pub rule: WebinarRecurrence,
    pub local_start: String,
    pub duration_minutes: i16,
    pub timezone: String,
}

impl WebinarSchedule {
    pub fn heure_locale(&self) -> Result<Time> {
        heure("local_start", &self.local_start)
    }
}

/// « HH:MM », l'heure locale de début.
pub fn heure(champ: &str, valeur: &str) -> Result<Time> {
    let refus = || ApiError::validation("Heure attendue au format HH:MM.", champ);
    let (h, m) = valeur.trim().split_once(':').ok_or_else(refus)?;
    let h: u8 = h.parse().map_err(|_| refus())?;
    let m: u8 = m.get(..2).unwrap_or(m).parse().map_err(|_| refus())?;
    Time::from_hms(h, m, 0).map_err(|_| refus())
}

/// Colonnes de connexion de `event.webinar_settings`.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "provider", rename_all = "snake_case")]
pub enum WebinarConnectionSettings {
    Zoom {
        #[serde(default = "format_reunion")]
        zoom_format: String,
        #[serde(default = "vrai")]
        records_to_cloud: bool,
    },
    Teams {
        teams_mode: String,
        #[serde(default)]
        teams_join_url: Option<String>,
        #[serde(default)]
        teams_registration_url: Option<String>,
    },
}

fn format_reunion() -> String {
    "meeting".to_owned()
}

fn vrai() -> bool {
    true
}

/// Les colonnes de `event.webinar_settings` qu'une connexion pose, à plat.
pub struct Connexion<'a> {
    pub provider: &'a str,
    pub zoom_format: &'a str,
    pub records_to_cloud: bool,
    pub teams_mode: Option<&'a str>,
    pub teams_join_url: Option<&'a str>,
    pub teams_registration_url: Option<&'a str>,
}

impl WebinarConnectionSettings {
    pub fn colonnes(&self) -> Connexion<'_> {
        match self {
            Self::Zoom {
                zoom_format,
                records_to_cloud,
            } => Connexion {
                provider: "zoom",
                zoom_format,
                records_to_cloud: *records_to_cloud,
                teams_mode: None,
                teams_join_url: None,
                teams_registration_url: None,
            },
            Self::Teams {
                teams_mode,
                teams_join_url,
                teams_registration_url,
            } => Connexion {
                provider: "teams",
                zoom_format: "meeting",
                records_to_cloud: false,
                teams_mode: Some(teams_mode),
                teams_join_url: teams_join_url.as_deref().filter(|u| !u.trim().is_empty()),
                teams_registration_url: teams_registration_url
                    .as_deref()
                    .filter(|u| !u.trim().is_empty()),
            },
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct CreateWebinarPayload {
    pub kind: String,
    pub title: Value,
    pub schedule: WebinarSchedule,
    #[serde(default)]
    pub removed_dates: Vec<Date>,
    pub connection: WebinarConnectionSettings,
    #[serde(default = "vrai")]
    pub waitlist_enabled: bool,
    /// Les règles de rappel appartiennent au module Engagement : lu, sans effet ici.
    #[serde(default)]
    pub with_reminders: bool,
}

/// Distingue un champ absent (`None`) d'un champ envoyé à nul (`Some(None)`).
fn present<'de, T, D>(d: D) -> std::result::Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: serde::Deserializer<'de>,
{
    Option::<T>::deserialize(d).map(Some)
}

#[derive(Debug, Clone, Deserialize)]
pub struct PartnerPayload {
    pub organization_id: Uuid,
    pub role_code: String,
}

/// `PATCH /admin/webinars/{id}` : seuls les champs présents changent.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct UpdateWebinarPayload {
    #[serde(default)]
    pub title: Option<Value>,
    #[serde(default, deserialize_with = "present")]
    pub subtitle: Option<Option<Value>>,
    #[serde(default)]
    pub slug: Option<String>,
    #[serde(default)]
    pub is_listed: Option<bool>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub schedule: Option<WebinarSchedule>,
    #[serde(default)]
    pub connection: Option<WebinarConnectionSettings>,
    #[serde(default, deserialize_with = "present")]
    pub capacity: Option<Option<i32>>,
    #[serde(default)]
    pub waitlist_enabled: Option<bool>,
    #[serde(default, deserialize_with = "present")]
    pub registration_closes_before_minutes: Option<Option<i32>>,
    #[serde(default)]
    pub asks_profile: Option<bool>,
    #[serde(default)]
    pub auto_publish_replay: Option<bool>,
    #[serde(default, deserialize_with = "present")]
    pub banner_asset_id: Option<Option<Uuid>>,
    #[serde(default)]
    pub format: Option<String>,
    #[serde(default)]
    pub target_audiences: Option<Vec<Value>>,
    #[serde(default)]
    pub partners: Option<Vec<PartnerPayload>>,
}

/// Contrôles que la base ne fait pas, ou fait avec un message qui ne nomme
/// pas le champ : la forme du ponctuel, et une règle qui produit au moins une date.
pub fn verifier_creation(payload: &CreateWebinarPayload) -> Result<()> {
    if payload.kind != KIND_CYCLE && payload.kind != KIND_STANDALONE {
        return Err(ApiError::validation(
            "Un webinaire est un cycle ou une réunion ponctuelle.",
            "kind",
        ));
    }
    if payload.kind == KIND_STANDALONE
        && (payload.schedule.rule.kind != "dates" || payload.schedule.rule.dates.len() != 1)
    {
        return Err(ApiError::validation(
            "Une réunion ponctuelle a une seule date.",
            "schedule.rule.dates",
        ));
    }
    verifier_regle(&payload.schedule)
}

pub fn verifier_regle(schedule: &WebinarSchedule) -> Result<()> {
    schedule.heure_locale()?;
    let r = &schedule.rule;
    let champ = |c: &str| format!("schedule.rule.{c}");
    match r.kind.as_str() {
        "dates" if r.dates.is_empty() => Err(ApiError::validation(
            "Indiquez au moins une date.",
            champ("dates"),
        )),
        "dates" => Ok(()),
        "weekly" | "monthly_last_weekday" | "monthly_nth_weekday" => {
            if r.weekday.is_none() {
                return Err(ApiError::validation(
                    "Choisissez le jour de la semaine.",
                    champ("weekday"),
                ));
            }
            if r.kind == "monthly_nth_weekday" && r.month_rank.is_none() {
                return Err(ApiError::validation(
                    "Choisissez le rang du jour dans le mois.",
                    champ("month_rank"),
                ));
            }
            if r.first_date.is_none() {
                return Err(ApiError::validation(
                    "Indiquez la première date.",
                    champ("first_date"),
                ));
            }
            if r.last_date.is_none() && r.occurrence_count.is_none() {
                return Err(ApiError::validation(
                    "Indiquez la dernière date ou le nombre de séances.",
                    champ("last_date"),
                ));
            }
            Ok(())
        }
        _ => Err(ApiError::validation(
            "Rythme de récurrence inconnu.",
            champ("kind"),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heure_locale_lue_au_format_hh_mm() {
        assert_eq!(
            heure("x", "10:00").unwrap(),
            Time::from_hms(10, 0, 0).unwrap()
        );
        assert_eq!(
            heure("x", "09:30:00").unwrap(),
            Time::from_hms(9, 30, 0).unwrap()
        );
        assert!(heure("x", "25:00").is_err());
        assert!(heure("x", "dix").is_err());
    }

    #[test]
    fn connexion_teams_lue_par_son_fournisseur() {
        let c: WebinarConnectionSettings = serde_json::from_value(serde_json::json!({
            "provider": "teams", "teams_mode": "gateway", "teams_join_url": null,
            "teams_registration_url": ""
        }))
        .unwrap();
        let col = c.colonnes();
        assert_eq!(col.provider, "teams");
        assert_eq!(col.teams_registration_url, None);
    }

    #[test]
    fn champ_envoye_a_nul_distinct_de_champ_absent() {
        let p: UpdateWebinarPayload =
            serde_json::from_value(serde_json::json!({ "capacity": null })).unwrap();
        assert_eq!(p.capacity, Some(None));
        assert_eq!(p.registration_closes_before_minutes, None);
    }

    #[test]
    fn ponctuel_a_une_seule_date() {
        let p: CreateWebinarPayload = serde_json::from_value(serde_json::json!({
            "kind": "standalone", "title": {"fr": "Réunion"},
            "schedule": {"rule": {"kind": "weekly", "weekday": 4, "week_interval": 1,
                "month_rank": null, "first_date": "2026-11-26", "last_date": null,
                "occurrence_count": 3, "dates": []},
                "local_start": "10:00", "duration_minutes": 90, "timezone": "Europe/Paris"},
            "removed_dates": [], "connection": {"provider": "zoom", "zoom_format": "meeting",
                "records_to_cloud": true},
            "waitlist_enabled": true, "with_reminders": true
        }))
        .unwrap();
        assert!(verifier_creation(&p).is_err());
    }
}
