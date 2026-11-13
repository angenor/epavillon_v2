//! Formes de requête du back-office des séances de webinaire
//! (`types/admin-webinars.ts`). Les réponses sont composées en SQL.

use kernel::error::{ApiError, Result};
use serde::Deserialize;
use serde_json::Value;
use time::{Date, Time};
use uuid::Uuid;

pub const ROLES: [&str; 6] = [
    "speaker",
    "moderator",
    "panelist",
    "keynote",
    "facilitator",
    "interpreter",
];
pub const FORMATS: [&str; 3] = ["online", "in_person", "hybrid"];

#[derive(Debug, Clone, Deserialize)]
pub struct AddWebinarSessionPayload {
    pub local_date: Date,
    pub local_start: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RescheduleWebinarSessionPayload {
    pub local_date: Date,
    pub local_start: String,
    /// Le courriel aux inscrits part du module Engagement sur tout changement
    /// de créneau : lu, sans effet ici.
    #[serde(default)]
    pub notify_registrants: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct WebinarTheme {
    pub title: Value,
    #[serde(default)]
    pub body: Option<Value>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct WebinarSessionContentPayload {
    #[serde(default)]
    pub title: Option<Value>,
    #[serde(default)]
    pub subtitle: Option<Value>,
    #[serde(default)]
    pub short_title: Option<Value>,
    #[serde(default)]
    pub edition_label: Option<Value>,
    #[serde(default)]
    pub series_number: Option<i16>,
    /// L'image se pose par les routes du module Média : lue, sans effet ici.
    #[serde(default)]
    pub banner_asset_id: Option<Uuid>,
    pub format: String,
    pub language_codes: Vec<String>,
    #[serde(default)]
    pub context: Option<Value>,
    #[serde(default)]
    pub general_objective: Option<Value>,
    #[serde(default)]
    pub specific_objectives: Vec<Value>,
    #[serde(default)]
    pub themes: Vec<WebinarTheme>,
    #[serde(default)]
    pub target_audiences: Option<Vec<Value>>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "source", rename_all = "snake_case")]
pub enum OrigineDuPaneliste {
    Existing {
        candidate_id: Uuid,
    },
    New {
        first_name: String,
        last_name: String,
        #[serde(default)]
        position: Option<Value>,
        #[serde(default)]
        organization_name: Option<String>,
        #[serde(default)]
        country_code: Option<String>,
        #[serde(default)]
        biography: Option<Value>,
        /// La photo se pose par les routes du module Média : lue, sans effet ici.
        #[serde(default)]
        photo_asset_id: Option<Uuid>,
    },
}

#[derive(Debug, Clone, Deserialize)]
pub struct AddWebinarSpeakerPayload {
    #[serde(flatten)]
    pub origine: OrigineDuPaneliste,
    pub role: String,
    /// Le lien de panéliste Zoom appartient au module Live : lu, sans effet ici.
    #[serde(default)]
    pub send_link: bool,
}

fn present<'de, T, D>(d: D) -> std::result::Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: serde::Deserializer<'de>,
{
    Option::<T>::deserialize(d).map(Some)
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct UpdateWebinarSpeakerPayload {
    #[serde(default)]
    pub role: Option<String>,
    #[serde(default, deserialize_with = "present")]
    pub position: Option<Option<Value>>,
    #[serde(default, deserialize_with = "present")]
    pub organization_name: Option<Option<String>>,
    #[serde(default, deserialize_with = "present")]
    pub biography: Option<Option<Value>>,
    #[serde(default, deserialize_with = "present")]
    pub photo_asset_id: Option<Option<Uuid>>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SpeakerOrderPayload {
    pub speaker_ids: Vec<Uuid>,
}

/// `ResendToRegistrantPayload` : le lien personnel (séance à venir) ou le replay (absent).
#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ObjetDuRenvoi {
    Link,
    Replay,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ResendToRegistrantPayload {
    pub what: ObjetDuRenvoi,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ListeQuery {
    #[serde(default)]
    pub filter: Option<String>,
    #[serde(default)]
    pub q: Option<String>,
    #[serde(default)]
    pub page: Option<i32>,
}

impl ListeQuery {
    pub fn filtre(&self) -> &str {
        self.filter.as_deref().unwrap_or("all")
    }
    pub fn recherche(&self) -> &str {
        self.q.as_deref().map(str::trim).unwrap_or("")
    }
    pub fn page(&self) -> i32 {
        self.page.unwrap_or(1).max(1)
    }
}

/// « HH:MM », heure locale du fuseau de l'édition.
pub fn heure(champ: &str, valeur: &str) -> Result<Time> {
    let refus = || ApiError::validation("Heure attendue au format HH:MM.", champ);
    let (h, m) = valeur.trim().split_once(':').ok_or_else(refus)?;
    let h: u8 = h.parse().map_err(|_| refus())?;
    let m: u8 = m.get(..2).unwrap_or(m).parse().map_err(|_| refus())?;
    Time::from_hms(h, m, 0).map_err(|_| refus())
}

pub fn role_valide(role: &str) -> Result<()> {
    if ROLES.contains(&role) {
        Ok(())
    } else {
        Err(ApiError::validation("Rôle d'intervenant inconnu.", "role"))
    }
}

/// La fonction se saisit traduite, la colonne est un texte : son français.
pub fn francais(texte: Option<&Value>) -> Option<String> {
    texte
        .and_then(|t| t.get("fr"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_owned)
}

/// Un texte i18n vide (`{fr: ""}`) vaut absent : le domaine le refuserait.
pub fn i18n_ou_rien(texte: Option<&Value>) -> Option<Value> {
    texte.filter(|t| francais(Some(t)).is_some()).cloned()
}

/// Le contexte est du HTML restreint : chaque langue passe par l'assainisseur.
pub fn html_assaini(texte: Option<&Value>) -> Option<Value> {
    let objet = i18n_ou_rien(texte)?;
    let mut sortie = serde_json::Map::new();
    for (langue, valeur) in objet.as_object()? {
        if let Some(html) = valeur.as_str() {
            sortie.insert(
                langue.clone(),
                Value::String(super::sanitize::assainir(html)),
            );
        }
    }
    let sortie = Value::Object(sortie);
    francais(Some(&sortie)).is_some().then_some(sortie)
}

/// Une cellule de CSV au point-virgule.
pub fn cellule(valeur: &str) -> String {
    if valeur.contains([';', '"', '\n', '\r']) {
        format!("\"{}\"", valeur.replace('"', "\"\""))
    } else {
        valeur.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn paneliste_existant_ou_nouveau_par_sa_source() {
        let p: AddWebinarSpeakerPayload = serde_json::from_value(json!({
            "source": "existing", "candidate_id": "0190d3a4-0000-7000-8000-000000000001",
            "role": "panelist", "send_link": true
        }))
        .unwrap();
        assert!(matches!(p.origine, OrigineDuPaneliste::Existing { .. }));
        let p: AddWebinarSpeakerPayload = serde_json::from_value(json!({
            "source": "new", "first_name": "Awa", "last_name": "Diop", "position": null,
            "organization_name": null, "country_code": "SN", "biography": null,
            "photo_asset_id": null, "role": "moderator", "send_link": false
        }))
        .unwrap();
        assert!(matches!(p.origine, OrigineDuPaneliste::New { .. }));
    }

    #[test]
    fn cellule_echappee_au_besoin() {
        assert_eq!(cellule("IFDD"), "IFDD");
        assert_eq!(cellule("a;b"), "\"a;b\"");
        assert_eq!(cellule("dit \"oui\""), "\"dit \"\"oui\"\"\"");
    }

    #[test]
    fn texte_vide_vaut_absent() {
        assert_eq!(i18n_ou_rien(Some(&json!({"fr": " "}))), None);
        assert!(i18n_ou_rien(Some(&json!({"fr": "Titre"}))).is_some());
    }
}
