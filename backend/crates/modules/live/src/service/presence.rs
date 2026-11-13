//! La présence d'une séance de webinaire en passages (`live.attendance_segments`).
//!
//! Teams : le rapport est lu dans le navigateur, seules ses lignes arrivent ;
//! rapprochées des inscriptions par l'adresse. Zoom : les entrées et sorties
//! déjà journalisées par les notifications, converties à la fin de la
//! réunion ; le rapport de participants Zoom ne vient qu'en complément.
//! Dans les deux cas, réécrire une source la remplace entièrement.

use std::collections::{HashMap, HashSet};

use kernel::auth::Perimeter;
use kernel::context::RequestContext;
use kernel::error::{ApiError, ErrorCode, Result};
use serde_json::Value;
use time::format_description::well_known::Rfc3339;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use crate::domain::webinaire::{
    AttendanceReportSummary, TeamsAttendanceImport, TeamsAttendanceRow,
};
use crate::jobs::webhook::cle_de_connexion;
use crate::repo::cross::{programme, webinaires};
use crate::repo::presence::{self, adresse_valable, Mouvement, PlaceConnue, Segment};
use crate::repo::{meetings, teams};
use crate::service::meeting;
use crate::state::LiveState;

const LIGNES_MAX: usize = 10_000;
const CLE_MAX: usize = 320;

/// Ce que le rapport a donné, avant d'écrire.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Rapprochement {
    pub segments: Vec<Segment>,
    pub matched: i64,
    pub walk_ins: i64,
    pub ignored: i64,
}

fn cle(brut: &str) -> String {
    brut.trim().to_lowercase().chars().take(CLE_MAX).collect()
}

/// Les lignes d'un rapport Teams. Ignorées : organisateurs et présentateurs
/// (l'équipe, pas le public), lignes sans heure d'entrée ou sans nom ni
/// adresse, doublons. Rapprochées : l'adresse d'une inscription de la séance.
pub fn rapprocher_teams(
    lignes: &[TeamsAttendanceRow],
    inscriptions: &HashMap<String, Uuid>,
) -> Rapprochement {
    let mut r = Rapprochement::default();
    let mut vus = HashSet::new();
    let mut inscrits = HashSet::new();
    let mut hors_inscription = HashSet::new();
    for l in lignes {
        let equipe = matches!(l.role.as_deref(), Some("organizer" | "presenter"));
        let adresse = l.email.as_deref().and_then(adresse_valable);
        let participant_key = match &adresse {
            Some(a) => a.clone(),
            None => cle(&l.name),
        };
        let Some(entree) = l
            .first_join
            .filter(|_| !equipe && !participant_key.is_empty())
        else {
            r.ignored += 1;
            continue;
        };
        if !vus.insert((participant_key.clone(), entree)) {
            r.ignored += 1;
            continue;
        }
        let sortie = l
            .last_leave
            .or_else(|| {
                l.duration_seconds
                    .filter(|s| *s > 0)
                    .map(|s| entree + Duration::seconds(s))
            })
            .filter(|s| *s >= entree);
        let registration_id = adresse.as_ref().and_then(|a| inscriptions.get(a)).copied();
        match registration_id {
            Some(id) => {
                inscrits.insert(id);
            }
            None => {
                hors_inscription.insert(participant_key.clone());
            }
        }
        let nom = l.name.trim();
        r.segments.push(Segment {
            registration_id,
            participant_key,
            display_name: (!nom.is_empty()).then(|| nom.chars().take(300).collect()),
            email: adresse,
            joined_at: entree,
            left_at: sortie,
        });
    }
    r.matched = inscrits.len() as i64;
    r.walk_ins = hors_inscription.len() as i64;
    r
}

/// `POST /admin/sessions/{id}/attendance` : les lignes du rapport Teams
/// remplacent celles du dernier import ; le bilan est gardé sur la réunion.
pub async fn importer_teams(
    state: &LiveState,
    ctx: &RequestContext,
    perimetre: &Perimeter,
    session_id: Uuid,
    entree: &TeamsAttendanceImport,
) -> Result<AttendanceReportSummary> {
    meeting::autoriser(state, perimetre, session_id).await?;
    if entree.source != presence::TEAMS_REPORT {
        return Err(ApiError::validation(
            "Seul un rapport de présence Teams s'importe ici.",
            "source",
        ));
    }
    if entree.rows.len() > LIGNES_MAX {
        return Err(ApiError::validation(
            "Le rapport compte plus de 10 000 lignes.",
            "rows",
        ));
    }

    let mut tx = state.db().write(ctx).await?;
    let seance = programme::seance(&mut tx, session_id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    webinaires::reglages(&mut tx, seance.event_id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    if seance.status == "cancelled" {
        return Err(ApiError::new(ErrorCode::LiveMeetingCancelled));
    }
    let meeting_id =
        match meetings::reunion_active(&mut tx, session_id).await? {
            Some(r) if r.est_zoom() => return Err(ApiError::with_message(
                ErrorCode::Conflict,
                "La séance se tient sur Zoom : sa présence vient de Zoom, pas d'un rapport Teams.",
            )),
            Some(r) => r.id,
            // Mode « external » : aucune réunion posée, le rapport en crée la trace.
            None => crate::service::webinaires::creer_teams(&mut tx, &seance, None, None).await?,
        };

    let inscriptions: HashMap<String, Uuid> =
        webinaires::inscriptions_par_adresse(&mut tx, session_id)
            .await?
            .into_iter()
            .map(|i| (i.email, i.registration_id))
            .collect();
    let r = rapprocher_teams(&entree.rows, &inscriptions);
    presence::remplacer(&mut tx, meeting_id, presence::TEAMS_REPORT, &r.segments).await?;

    let nom = entree.file_name.trim();
    let bilan = AttendanceReportSummary {
        imported_at: OffsetDateTime::now_utc(),
        imported_by: match ctx.actor_id {
            Some(p) => webinaires::nom_de(&mut tx, p).await?,
            None => None,
        },
        file_name: (!nom.is_empty()).then(|| nom.chars().take(255).collect()),
        rows_read: entree.rows.len() as i64,
        matched: r.matched,
        walk_ins: r.walk_ins,
        ignored: r.ignored,
    };
    let trace = serde_json::to_value(&bilan).map_err(ApiError::internal)?;
    teams::noter_import(
        &mut tx,
        meeting_id,
        &trace,
        entree.meeting_started_at,
        entree.meeting_ended_at,
    )
    .await?;
    tx.commit().await?;
    Ok(bilan)
}

// ---------------------------------------------------------------------------
// Zoom
// ---------------------------------------------------------------------------

fn instant(v: &Value) -> Option<OffsetDateTime> {
    v.as_str()
        .and_then(|t| OffsetDateTime::parse(t, &Rfc3339).ok())
}

fn texte(v: &Value) -> Option<&str> {
    v.as_str().map(str::trim).filter(|t| !t.is_empty())
}

/// L'inscription d'une connexion : l'identifiant d'inscrit Zoom, à défaut
/// l'adresse.
fn inscription_de(participant: &Value, places: &[PlaceConnue]) -> Option<Uuid> {
    if let Some(r) = texte(&participant["registrant_id"]) {
        if let Some(p) = places
            .iter()
            .find(|p| p.external_registrant_id.as_deref() == Some(r))
        {
            return Some(p.registration_id);
        }
    }
    let adresse = texte(&participant["email"])
        .or_else(|| texte(&participant["user_email"]))
        .and_then(adresse_valable)?;
    places
        .iter()
        .find(|p| p.email == adresse)
        .map(|p| p.registration_id)
}

fn segment_de(
    participant: &Value,
    participant_key: String,
    entree: OffsetDateTime,
    sortie: Option<OffsetDateTime>,
    places: &[PlaceConnue],
) -> Segment {
    Segment {
        registration_id: inscription_de(participant, places),
        participant_key,
        display_name: texte(&participant["user_name"])
            .or_else(|| texte(&participant["name"]))
            .map(|n| n.chars().take(300).collect()),
        email: texte(&participant["email"])
            .or_else(|| texte(&participant["user_email"]))
            .and_then(adresse_valable),
        joined_at: entree,
        left_at: sortie.filter(|s| *s >= entree),
    }
}

/// Les passages, d'après les notifications d'entrée et de sortie dans leur
/// ordre de réception. Une sortie sans entrée est perdue ; une entrée sans
/// sortie se ferme à la fin constatée de la réunion, si on la connaît.
pub fn segments_des_notifications(
    mouvements: &[Mouvement],
    places: &[PlaceConnue],
    fin: Option<OffsetDateTime>,
) -> Vec<Segment> {
    let mut ouverts: HashMap<String, (OffsetDateTime, Value)> = HashMap::new();
    let mut segments = Vec::new();
    for m in mouvements {
        let participant = &m.payload["payload"]["object"]["participant"];
        let Some(cle) = cle_de_connexion(participant) else {
            continue;
        };
        let cle: String = cle.chars().take(CLE_MAX).collect();
        if m.event_type == "meeting.participant_joined" {
            if let Some(entree) = instant(&participant["join_time"]) {
                ouverts
                    .entry(cle)
                    .or_insert_with(|| (entree, participant.clone()));
            }
        } else if let Some((entree, p)) = ouverts.remove(&cle) {
            let sortie = instant(&participant["leave_time"]);
            segments.push(segment_de(&p, cle, entree, sortie, places));
        }
    }
    for (cle, (entree, p)) in ouverts {
        segments.push(segment_de(&p, cle, entree, fin, places));
    }
    segments
        .sort_by(|a, b| (a.joined_at, &a.participant_key).cmp(&(b.joined_at, &b.participant_key)));
    segments
}

/// Les lignes du rapport Zoom qui manquent aux notifications : une inscription
/// sans passage, ou une connexion inconnue dont l'adresse n'a pas été vue.
pub fn complement_du_rapport(
    lignes: &[Value],
    places: &[PlaceConnue],
    deja: &[Segment],
) -> Vec<Segment> {
    let inscrites: HashSet<Uuid> = deja.iter().filter_map(|s| s.registration_id).collect();
    let adresses: HashSet<&str> = deja.iter().filter_map(|s| s.email.as_deref()).collect();
    let mut vus = HashSet::new();
    let mut complement = Vec::new();
    for l in lignes {
        let Some(entree) = instant(&l["join_time"]) else {
            continue;
        };
        let s = {
            let base = ["id", "user_id", "user_email", "name"]
                .iter()
                .find_map(|c| texte(&l[*c]).map(|v| format!("rapport:{c}:{v}")));
            let Some(cle) = base else { continue };
            segment_de(
                l,
                cle.chars().take(CLE_MAX).collect(),
                entree,
                instant(&l["leave_time"]),
                places,
            )
        };
        let connu = match (s.registration_id, s.email.as_deref()) {
            (Some(r), _) => inscrites.contains(&r),
            (None, Some(a)) => adresses.contains(a),
            (None, None) => !deja.is_empty(),
        };
        if !connu && vus.insert((s.participant_key.clone(), s.joined_at)) {
            complement.push(s);
        }
    }
    complement
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn t(s: &str) -> OffsetDateTime {
        OffsetDateTime::parse(s, &Rfc3339).unwrap()
    }

    fn ligne(
        nom: &str,
        email: Option<&str>,
        role: Option<&str>,
        entree: Option<&str>,
    ) -> TeamsAttendanceRow {
        TeamsAttendanceRow {
            name: nom.to_owned(),
            email: email.map(str::to_owned),
            role: role.map(str::to_owned),
            first_join: entree.map(t),
            last_leave: None,
            duration_seconds: Some(1800),
        }
    }

    #[test]
    fn un_rapport_teams_se_rapproche_par_l_adresse() {
        let awa = Uuid::now_v7();
        let inscrits = HashMap::from([("awa@example.org".to_owned(), awa)]);
        let lignes = vec![
            ligne(
                "Awa",
                Some("AWA@example.org"),
                Some("attendee"),
                Some("2026-11-20T10:00:00Z"),
            ),
            ligne(
                "Awa",
                Some("awa@example.org"),
                Some("attendee"),
                Some("2026-11-20T10:00:00Z"),
            ),
            ligne("Invité", None, None, Some("2026-11-20T10:05:00Z")),
            ligne(
                "Hôte",
                Some("hote@ifdd.org"),
                Some("organizer"),
                Some("2026-11-20T09:50:00Z"),
            ),
            ligne("Sans heure", Some("x@example.org"), None, None),
        ];
        let r = rapprocher_teams(&lignes, &inscrits);
        assert_eq!((r.matched, r.walk_ins, r.ignored), (1, 1, 3));
        assert_eq!(r.segments.len(), 2);
        assert_eq!(r.segments[0].registration_id, Some(awa));
        assert_eq!(r.segments[0].left_at, Some(t("2026-11-20T10:30:00Z")));
        assert_eq!(r.segments[1].participant_key, "invité");
        assert_eq!(r.segments[1].email, None);
    }

    fn mouvement(genre: &str, uuid: &str, heure: &str) -> Mouvement {
        let champ = if genre == "meeting.participant_joined" {
            "join_time"
        } else {
            "leave_time"
        };
        Mouvement {
            event_type: genre.to_owned(),
            payload: json!({ "payload": { "object": { "participant": {
                "participant_uuid": uuid, "registrant_id": "r1", "user_name": "Awa",
                champ: heure,
            }}}}),
        }
    }

    #[test]
    fn les_notifications_donnent_un_passage_par_entree() {
        let reg = Uuid::now_v7();
        let places = vec![PlaceConnue {
            registration_id: reg,
            external_registrant_id: Some("r1".to_owned()),
            email: "awa@example.org".to_owned(),
        }];
        let m = vec![
            mouvement("meeting.participant_joined", "a", "2026-11-20T10:00:00Z"),
            mouvement("meeting.participant_left", "a", "2026-11-20T10:20:00Z"),
            mouvement("meeting.participant_joined", "a", "2026-11-20T10:25:00Z"),
            mouvement("meeting.participant_left", "b", "2026-11-20T10:26:00Z"),
        ];
        let s = segments_des_notifications(&m, &places, Some(t("2026-11-20T11:00:00Z")));
        assert_eq!(s.len(), 2);
        assert_eq!(s[0].registration_id, Some(reg));
        assert_eq!(s[0].left_at, Some(t("2026-11-20T10:20:00Z")));
        assert_eq!(s[1].left_at, Some(t("2026-11-20T11:00:00Z")));

        let rapport = vec![
            json!({ "id": "x", "registrant_id": "r1", "join_time": "2026-11-20T10:00:00Z" }),
            json!({ "id": "y", "user_email": "lea@example.org", "name": "Léa",
                    "join_time": "2026-11-20T10:02:00Z", "leave_time": "2026-11-20T10:40:00Z" }),
        ];
        let c = complement_du_rapport(&rapport, &places, &s);
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].email.as_deref(), Some("lea@example.org"));
    }
}
