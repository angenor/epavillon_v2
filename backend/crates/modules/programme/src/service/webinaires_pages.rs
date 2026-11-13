//! Inscrits et exports du back-office des webinaires, et les trois pages
//! publiques (`/webinars`, un cycle, une séance).

use kernel::error::{ApiError, Result};
use serde_json::{json, Value};
use uuid::Uuid;

use crate::domain::ids::{EventId, SessionId};
use crate::domain::webinaires::{cellule, ListeQuery};
use crate::repo::webinaires::{inscrits, public};
use crate::repo::{public_schedule, session_parts};
use crate::state::ProgrammeState;

pub async fn inscrits_de_la_seance(
    state: &ProgrammeState,
    session_id: Uuid,
    q: &ListeQuery,
) -> Result<Value> {
    inscrits::de_la_seance(
        state.pool(),
        session_id,
        q.filtre(),
        q.recherche(),
        q.page(),
        Some(inscrits::PAR_PAGE),
    )
    .await?
    .ok_or_else(ApiError::not_found)
}

pub async fn personnes_du_cycle(
    state: &ProgrammeState,
    event_id: Uuid,
    q: &ListeQuery,
) -> Result<Value> {
    inscrits::du_cycle(
        state.pool(),
        event_id,
        q.filtre(),
        q.recherche(),
        q.page(),
        Some(inscrits::PAR_PAGE),
    )
    .await
}

fn texte(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        Value::Object(o) => o
            .get("fr")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        autre => autre.to_string(),
    }
}

/// BOM UTF-8 et point-virgule : ce qu'Excel ouvre sans assistant d'import.
fn csv(entetes: &[&str], lignes: impl Iterator<Item = Vec<String>>) -> String {
    let mut sortie = String::from('\u{feff}');
    sortie.push_str(&entetes.join(";"));
    sortie.push_str("\r\n");
    for ligne in lignes {
        let cellules: Vec<String> = ligne.iter().map(|c| cellule(c)).collect();
        sortie.push_str(&cellules.join(";"));
        sortie.push_str("\r\n");
    }
    sortie
}

/// `WebinarCsvExport` des inscrits d'une séance.
pub async fn csv_de_la_seance(state: &ProgrammeState, session_id: Uuid) -> Result<Value> {
    let page = inscrits::de_la_seance(state.pool(), session_id, "all", "", 1, None)
        .await?
        .ok_or_else(ApiError::not_found)?;
    let lignes = page["rows"].as_array().cloned().unwrap_or_default();
    let contenu = csv(
        &[
            "Nom",
            "Courriel",
            "Organisation",
            "Pays",
            "Inscription",
            "Origine",
            "Présence",
            "Minutes",
        ],
        lignes.iter().map(|r| {
            vec![
                texte(&r["name"]),
                texte(&r["email"]),
                texte(&r["organization"]),
                texte(&r["country_name"]),
                texte(&r["registered_at"]),
                texte(&r["origin"]),
                texte(&r["attendance"]["state"]),
                texte(&r["attendance"]["minutes"]),
            ]
        }),
    );
    Ok(json!({ "file_name": format!("inscrits-{session_id}.csv"), "content": contenu }))
}

/// `WebinarCsvExport` des personnes d'un cycle, une colonne par séance.
pub async fn csv_du_cycle(state: &ProgrammeState, event_id: Uuid) -> Result<Value> {
    let page = inscrits::du_cycle(state.pool(), event_id, "all", "", 1, None).await?;
    let seances: Vec<String> = page["sessions"]
        .as_array()
        .map(|s| s.iter().map(|x| texte(&x["starts_at"])).collect())
        .unwrap_or_default();
    let mut entetes = vec!["Nom", "Courriel", "Organisation", "Pays"];
    entetes.extend(seances.iter().map(String::as_str));
    let lignes = page["rows"].as_array().cloned().unwrap_or_default();
    let contenu = csv(
        &entetes,
        lignes.iter().map(|r| {
            let mut l = vec![
                texte(&r["name"]),
                texte(&r["email"]),
                texte(&r["organization"]),
                texte(&r["country_name"]),
            ];
            if let Some(marques) = r["marks"].as_array() {
                l.extend(marques.iter().map(texte));
            }
            l
        }),
    );
    Ok(json!({ "file_name": format!("personnes-{event_id}.csv"), "content": contenu }))
}

// -----------------------------------------------------------------------------
// Pages publiques
// -----------------------------------------------------------------------------

const A_VENIR: i64 = 24;

pub async fn liste_publique(state: &ProgrammeState) -> Result<Value> {
    let upcoming = public::cartes(state.pool(), None, A_VENIR).await?;
    let mut cycles = Vec::new();
    for (event_id, mut carte) in public::cycles(state.pool()).await? {
        let prochaine = public::cartes(state.pool(), Some(event_id), 1).await?.pop();
        if let Some(objet) = carte.as_object_mut() {
            objet.insert("next_session".into(), prochaine.unwrap_or(Value::Null));
        }
        cycles.push(carte);
    }
    Ok(json!({ "upcoming": upcoming, "cycles": cycles }))
}

/// Nul : inconnu, non public, ou réunion ponctuelle (elle n'a pas de page de cycle).
pub async fn page_du_cycle(state: &ProgrammeState, slug: &str) -> Result<Option<Value>> {
    let Some((event_id, true)) = public::webinaire_public(state.pool(), slug).await? else {
        return Ok(None);
    };
    let mut page = public::cycle(state.pool(), event_id).await?;
    let mut a_venir = public::cartes(state.pool(), Some(event_id), 200).await?;
    let prochaine = a_venir
        .iter()
        .position(|c| c["availability"] == "open")
        .map(|i| a_venir.remove(i));
    if let Some(objet) = page.as_object_mut() {
        objet.insert("next_session".into(), prochaine.unwrap_or(Value::Null));
        objet.insert("upcoming".into(), Value::Array(a_venir));
        objet.insert(
            "timeline".into(),
            Value::Array(public::frise(state.pool(), event_id).await?),
        );
        objet.insert(
            "replays".into(),
            Value::Array(public::replays(state.pool(), event_id).await?),
        );
    }
    Ok(Some(page))
}

/// Nulle : webinaire ou séance inconnus, ou non publiés.
pub async fn page_de_seance(
    state: &ProgrammeState,
    slug: &str,
    seance: &str,
) -> Result<Option<Value>> {
    let Some((event_id, cycle)) = public::webinaire_public(state.pool(), slug).await? else {
        return Ok(None);
    };
    let Some(session_id) = public::seance_publiee(state.pool(), event_id, seance).await? else {
        return Ok(None);
    };
    let Some(edition) = public::edition(state.pool(), event_id).await? else {
        return Ok(None);
    };
    let Some(ligne) =
        public_schedule::des_seances(state.pool(), EventId::from(event_id), &[session_id])
            .await?
            .pop()
    else {
        return Ok(None);
    };

    let suivi = public::suivi_des_intervenants(state.pool(), session_id).await?;
    let mut intervenants =
        session_parts::intervenants_publics(state.pool(), SessionId::from(session_id)).await?;
    for i in &mut intervenants {
        let id = i["id"].as_str().and_then(|s| s.parse::<Uuid>().ok());
        let (cle, nombre) = suivi
            .iter()
            .find(|(sid, _, _)| Some(*sid) == id)
            .map(|(_, c, n)| (c.clone(), *n))
            .unwrap_or_default();
        if let Some(objet) = i.as_object_mut() {
            objet.insert("person_key".into(), json!(cle));
            objet.insert("cycle_session_count".into(), json!(nombre));
        }
    }
    let partenaires: Vec<Value> =
        session_parts::organisations_publiques(state.pool(), SessionId::from(session_id))
            .await?
            .into_iter()
            .filter(|o| o["role"] == "partner")
            .collect();

    let mut page = public::complements(state.pool(), session_id).await?;
    let frise = if cycle {
        public::frise(state.pool(), event_id).await?
    } else {
        Vec::new()
    };
    if let Some(objet) = page.as_object_mut() {
        objet.insert("edition".into(), edition);
        objet.insert(
            "session".into(),
            serde_json::to_value(ligne).map_err(ApiError::internal)?,
        );
        objet.insert("speakers".into(), Value::Array(intervenants));
        objet.insert("partners".into(), Value::Array(partenaires));
        objet.insert("documents".into(), json!([]));
        objet.insert("timeline".into(), Value::Array(frise));
    }
    Ok(Some(page))
}
