//! Le bilan d'un webinaire dans la forme du site
//! (`frontend/app/types/admin-webinars.ts`, section « Statistiques »), et sa
//! conversion depuis le jsonb de `analytics.webinar_*_stats`.
//!
//! Les fonctions de conversion sont pures : le service lit, elles composent.

use serde::Serialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SliceKind {
    Value,
    Unknown,
    Others,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct WebinarStatSlice {
    pub code: String,
    pub label: Value,
    pub count: i64,
    pub kind: SliceKind,
}

#[derive(Debug, Clone, Serialize)]
pub struct WebinarOrganizationStat {
    pub name: String,
    pub hint: Option<String>,
    pub first: i64,
    pub second: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct WebinarProfileStats {
    pub respondents: i64,
    pub gender: Vec<WebinarStatSlice>,
    pub age_range: Vec<WebinarStatSlice>,
    pub professional_status: Vec<WebinarStatSlice>,
    pub countries: Vec<WebinarStatSlice>,
    pub country_count: i64,
    pub regions: Vec<WebinarStatSlice>,
    pub origins: Option<Vec<WebinarStatSlice>>,
    pub organizations: Vec<WebinarOrganizationStat>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct PacePoint {
    pub day: i64,
    pub cumulative: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct WebinarPaceSeries {
    pub session_id: Uuid,
    #[serde(with = "time::serde::rfc3339")]
    pub starts_at: OffsetDateTime,
    pub is_current: bool,
    pub points: Vec<PacePoint>,
}

#[derive(Debug, Clone, Serialize)]
pub struct WebinarCycleSessionStat {
    pub session_id: Uuid,
    pub rank: i64,
    #[serde(with = "time::serde::rfc3339")]
    pub starts_at: OffsetDateTime,
    pub provider: String,
    pub phase: String,
    pub registrations: Option<i64>,
    pub present: Option<i64>,
    pub average_minutes: Option<f64>,
    pub replay_views: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct LastMeasured {
    pub session_id: Uuid,
    #[serde(with = "time::serde::rfc3339")]
    pub starts_at: OffsetDateTime,
    pub rate: f64,
    pub average_minutes: f64,
    pub duration_minutes: i32,
}

#[derive(Debug, Clone, Serialize)]
pub struct Loyalty {
    pub one: i64,
    pub two: i64,
    pub three_plus: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ReturningNext {
    pub registrations: i64,
    pub returning: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct WebinarCycleStats {
    pub people: i64,
    pub registrations: i64,
    pub country_count: i64,
    pub oif_member_countries: i64,
    pub last_measured: Option<LastMeasured>,
    pub replay_views: i64,
    pub replays_published: i64,
    pub lead_vs_previous: Option<i64>,
    pub sessions: Vec<WebinarCycleSessionStat>,
    pub pace: Vec<WebinarPaceSeries>,
    pub loyalty: Loyalty,
    pub returning_next: Option<ReturningNext>,
    pub profile: WebinarProfileStats,
    pub replay_absentee_views: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Peak {
    pub count: i64,
    #[serde(with = "time::serde::rfc3339")]
    pub at: OffsetDateTime,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Connection {
    #[serde(with = "time::serde::rfc3339")]
    pub at: OffsetDateTime,
    pub count: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct PaceMark {
    pub day: i64,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PresenceByStatus {
    pub label: Value,
    pub present: i64,
    pub total: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct WebinarSessionStats {
    pub phase: String,
    pub provider: String,
    pub timezone: String,
    pub registrations: i64,
    pub capacity: Option<i32>,
    pub present: Option<i64>,
    pub walk_ins: Option<i64>,
    pub average_minutes: Option<f64>,
    pub duration_minutes: i32,
    pub peak: Option<Peak>,
    pub replay_views: Option<i64>,
    pub replay_absentee_views: Option<i64>,
    pub returning: i64,
    pub questions: i64,
    pub lead_vs_previous: Option<i64>,
    pub days_left: Option<i32>,
    pub connections: Option<Vec<Connection>>,
    pub duration_buckets: Option<Vec<WebinarStatSlice>>,
    pub pace: Vec<PacePoint>,
    pub pace_marks: Vec<PaceMark>,
    pub presence_by_status: Option<Vec<PresenceByStatus>>,
    pub profile: WebinarProfileStats,
    pub external_registration: bool,
}

// ---------------------------------------------------------------------------
// Lecture du jsonb
// ---------------------------------------------------------------------------

pub fn entier(v: &Value, cle: &str) -> i64 {
    v.get(cle).and_then(Value::as_i64).unwrap_or(0)
}

/// `numeric` arrive en nombre décimal ; `null` reste nul.
pub fn decimal(v: &Value, cle: &str) -> Option<f64> {
    v.get(cle).and_then(Value::as_f64)
}

/// Une valeur comptée par `analytics.webinar_profile` : `{value, registered, attended}`.
#[derive(Debug, Clone, PartialEq)]
pub struct Ligne {
    pub value: String,
    pub registered: i64,
    pub attended: i64,
}

pub fn lignes(v: Option<&Value>) -> Vec<Ligne> {
    v.and_then(Value::as_array)
        .map(|liste| {
            liste
                .iter()
                .map(|l| Ligne {
                    value: l
                        .get("value")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned(),
                    registered: entier(l, "registered"),
                    attended: entier(l, "attended"),
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Réponse absente, telle que le modèle la code.
pub const NON_RENSEIGNE: &str = "non_renseigne";

fn i18n(fr: &str, en: &str) -> Value {
    json!({ "fr": fr, "en": en })
}

fn libelle_brut(code: &str) -> Value {
    i18n(code, code)
}

pub fn libelle_non_renseigne() -> Value {
    i18n("Non renseigné", "Not specified")
}

pub fn libelle_autres(_n: usize) -> Value {
    i18n("Autres", "Others")
}

pub fn libelle_autres_pays(n: usize) -> Value {
    i18n(&format!("{n} autres pays"), &format!("{n} other countries"))
}

fn libelle_continent(code: &str) -> Value {
    match code {
        "africa" => i18n("Afrique", "Africa"),
        "europe" => i18n("Europe", "Europe"),
        "asia" => i18n("Asie", "Asia"),
        "oceania" => i18n("Océanie", "Oceania"),
        "north_america" => i18n("Amérique du Nord", "North America"),
        "south_america" => i18n("Amérique du Sud", "South America"),
        "antarctica" => i18n("Antarctique", "Antarctica"),
        autre => libelle_brut(autre),
    }
}

/// La valeur que le modèle donne à une réponse manquante, et ce qu'on en affiche.
pub struct Inconnu<'a> {
    pub valeur: &'a str,
    pub code: &'a str,
    pub label: Value,
}

impl Inconnu<'_> {
    pub fn non_renseigne() -> Inconnu<'static> {
        Inconnu {
            valeur: NON_RENSEIGNE,
            code: "unknown",
            label: libelle_non_renseigne(),
        }
    }
}

/// Parts d'une répartition : valeurs par effectif décroissant, au plus `max`,
/// le reste en une part « autres », puis « non renseigné » en dernier.
pub fn parts(
    lignes: impl IntoIterator<Item = (String, i64)>,
    libelle: impl Fn(&str) -> Value,
    inconnu: &Inconnu<'_>,
    max: Option<usize>,
    autres: impl Fn(usize) -> Value,
) -> Vec<WebinarStatSlice> {
    let mut valeurs: Vec<(String, i64)> = Vec::new();
    let mut manquants = 0;
    for (valeur, compte) in lignes {
        if compte <= 0 {
            continue;
        }
        if valeur == inconnu.valeur || valeur.is_empty() {
            manquants += compte;
        } else {
            valeurs.push((valeur, compte));
        }
    }
    valeurs.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    let garde = max.unwrap_or(usize::MAX).min(valeurs.len());
    let reste = valeurs.split_off(garde);
    let mut sortie: Vec<WebinarStatSlice> = valeurs
        .into_iter()
        .map(|(code, count)| WebinarStatSlice {
            label: libelle(&code),
            code,
            count,
            kind: SliceKind::Value,
        })
        .collect();

    if !reste.is_empty() {
        sortie.push(WebinarStatSlice {
            code: "others".to_owned(),
            label: autres(reste.len()),
            count: reste.iter().map(|(_, c)| c).sum(),
            kind: SliceKind::Others,
        });
    }
    if manquants > 0 {
        sortie.push(WebinarStatSlice {
            code: inconnu.code.to_owned(),
            label: inconnu.label.clone(),
            count: manquants,
            kind: SliceKind::Unknown,
        });
    }
    sortie
}

// ---------------------------------------------------------------------------
// Le profil
// ---------------------------------------------------------------------------

/// Ce qu'on sait d'un pays répondu.
pub struct PaysConnu {
    pub name: Value,
    pub continent: Option<String>,
    pub oif_member: bool,
}

/// Libellés résolus en base : termes par question de profil, pays par ISO 2.
#[derive(Default)]
pub struct Libelles {
    pub termes: HashMap<String, HashMap<String, Value>>,
    pub pays: HashMap<String, PaysConnu>,
}

/// Les pays d'abord, les douze premiers seulement : au-delà, la liste ne se lit plus.
pub const PAYS_AFFICHES: usize = 12;
pub const ORIGINES_AFFICHEES: usize = 8;

/// Pays répondus (non renseigné exclu).
pub fn pays_repondus(profil: &Value) -> Vec<String> {
    lignes(profil.get("countries"))
        .into_iter()
        .filter(|l| l.value != NON_RENSEIGNE && l.registered > 0)
        .map(|l| l.value)
        .collect()
}

pub fn membres_oif(profil: &Value, libelles: &Libelles) -> i64 {
    pays_repondus(profil)
        .iter()
        .filter(|iso| libelles.pays.get(*iso).is_some_and(|p| p.oif_member))
        .count() as i64
}

fn question(profil: &Value, champ: &str, libelles: &Libelles) -> Vec<WebinarStatSlice> {
    let termes = libelles.termes.get(champ);
    parts(
        lignes(profil.get("answers").and_then(|a| a.get(champ)))
            .into_iter()
            .map(|l| (l.value, l.registered)),
        |code| {
            termes
                .and_then(|t| t.get(code))
                .cloned()
                .unwrap_or_else(|| libelle_brut(code))
        },
        &Inconnu::non_renseigne(),
        None,
        libelle_autres,
    )
}

/// Arrivée sans lien suivi : comptée à part, comme une origine inconnue.
pub fn inconnu_origine() -> Inconnu<'static> {
    Inconnu {
        valeur: "direct",
        code: "direct",
        label: i18n("Lien direct ou inconnu", "Direct link or unknown"),
    }
}

pub fn profil(
    brut: &Value,
    libelles: &Libelles,
    avec_origines: bool,
    organizations: Vec<WebinarOrganizationStat>,
) -> WebinarProfileStats {
    let pays = lignes(brut.get("countries"));
    let countries = parts(
        pays.iter().map(|l| (l.value.clone(), l.registered)),
        |iso| {
            libelles
                .pays
                .get(iso)
                .map(|p| p.name.clone())
                .unwrap_or_else(|| libelle_brut(iso))
        },
        &Inconnu::non_renseigne(),
        Some(PAYS_AFFICHES),
        libelle_autres_pays,
    );

    // Pas de sous-région : `reference.countries.region_code` n'est pas semé.
    let mut par_continent: HashMap<String, i64> = HashMap::new();
    for l in &pays {
        let cle = libelles
            .pays
            .get(&l.value)
            .and_then(|p| p.continent.clone())
            .unwrap_or_else(|| NON_RENSEIGNE.to_owned());
        *par_continent.entry(cle).or_default() += l.registered;
    }
    let regions = parts(
        par_continent,
        libelle_continent,
        &Inconnu::non_renseigne(),
        None,
        libelle_autres,
    );

    let origins = avec_origines.then(|| {
        parts(
            lignes(brut.get("origins").and_then(|o| o.get("via")))
                .into_iter()
                .map(|l| (l.value, l.registered)),
            libelle_brut,
            &inconnu_origine(),
            Some(ORIGINES_AFFICHEES),
            libelle_autres,
        )
    });

    WebinarProfileStats {
        respondents: entier(brut, "registrants"),
        gender: question(brut, "gender", libelles),
        age_range: question(brut, "age_range", libelles),
        professional_status: question(brut, "professional_status", libelles),
        country_count: pays_repondus(brut).len() as i64,
        countries,
        regions,
        origins,
        organizations,
    }
}

pub fn presence_par_statut(brut: &Value, libelles: &Libelles) -> Vec<PresenceByStatus> {
    let termes = libelles.termes.get("professional_status");
    lignes(
        brut.get("answers")
            .and_then(|a| a.get("professional_status")),
    )
    .into_iter()
    .map(|l| PresenceByStatus {
        label: if l.value == NON_RENSEIGNE {
            libelle_non_renseigne()
        } else {
            termes
                .and_then(|t| t.get(&l.value))
                .cloned()
                .unwrap_or_else(|| libelle_brut(&l.value))
        },
        present: l.attended,
        total: l.registered,
    })
    .collect()
}

// ---------------------------------------------------------------------------
// Rythme, connexions, durées
// ---------------------------------------------------------------------------

/// `registration_pace` en jours relatifs (J-n devient -n). Pour une séance à
/// venir, la courbe s'arrête à aujourd'hui : au-delà, elle répéterait le total.
pub fn rythme(seance: &Value, jours_restants: Option<i32>) -> Vec<PacePoint> {
    let limite = jours_restants.map(|j| -i64::from(j));
    seance
        .get("registration_pace")
        .and_then(Value::as_array)
        .map(|serie| {
            serie
                .iter()
                .map(|p| PacePoint {
                    day: -entier(p, "days_before"),
                    cumulative: entier(p, "cumulative"),
                })
                .filter(|p| limite.is_none_or(|l| p.day <= l))
                .collect()
        })
        .unwrap_or_default()
}

/// Courbe minute par minute (Zoom seulement) ; nulle sans source.
pub fn connexions(seance: &Value, debut: OffsetDateTime) -> Option<Vec<Connection>> {
    let c = seance.get("connections")?;
    c.get("source").and_then(Value::as_str)?;
    let minutes = c.get("per_minute").and_then(Value::as_array)?;
    Some(
        minutes
            .iter()
            .map(|m| Connection {
                at: debut + Duration::minutes(entier(m, "minute")),
                count: entier(m, "connected"),
            })
            .collect(),
    )
}

/// Le premier instant où la courbe atteint son maximum.
pub fn pic(courbe: &[Connection]) -> Option<Peak> {
    let max = courbe.iter().map(|c| c.count).max()?;
    if max <= 0 {
        return None;
    }
    courbe.iter().find(|c| c.count == max).map(|c| Peak {
        count: c.count,
        at: c.at,
    })
}

pub fn tranches_de_duree(seance: &Value) -> Option<Vec<WebinarStatSlice>> {
    let tranches = seance
        .get("durations")
        .and_then(|d| d.get("buckets"))
        .and_then(Value::as_array)?;
    Some(
        tranches
            .iter()
            .map(|t| {
                let de = entier(t, "from_minutes");
                let a = t.get("to_minutes").and_then(Value::as_i64);
                let (code, label) = match a {
                    None => (
                        format!("{de}_plus"),
                        i18n(&format!("{de} min et plus"), &format!("{de} min and over")),
                    ),
                    Some(a) if de == 0 => (
                        format!("0_{a}"),
                        i18n(&format!("Moins de {a} min"), &format!("Under {a} min")),
                    ),
                    Some(a) => (
                        format!("{de}_{a}"),
                        i18n(&format!("{de} à {a} min"), &format!("{de} to {a} min")),
                    ),
                };
                WebinarStatSlice {
                    code,
                    label,
                    count: entier(t, "count"),
                    kind: SliceKind::Value,
                }
            })
            .collect(),
    )
}

pub fn duree_moyenne(seance: &Value) -> Option<f64> {
    seance
        .get("durations")
        .and_then(|d| decimal(d, "average_minutes"))
}

/// Inscrits déjà inscrits à une séance antérieure du cycle, présents ou non.
pub fn revenants(seance: &Value) -> i64 {
    seance
        .get("loyalty")
        .map(|f| entier(f, "returning") + entier(f, "regular"))
        .unwrap_or(0)
}

/// Le bilan de chaque séance du cycle, par identifiant.
pub fn seances_du_cycle(cycle: &Value) -> HashMap<Uuid, &Value> {
    cycle
        .get("sessions")
        .and_then(Value::as_array)
        .map(|liste| {
            liste
                .iter()
                .filter_map(|s| {
                    let id = s.get("session_id")?.as_str()?.parse().ok()?;
                    Some((id, s))
                })
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::datetime;

    fn libelles() -> Libelles {
        let mut termes = HashMap::new();
        termes.insert(
            "gender".to_owned(),
            HashMap::from([
                ("female".to_owned(), i18n("Femme", "Woman")),
                ("male".to_owned(), i18n("Homme", "Man")),
            ]),
        );
        let pays = HashMap::from([
            (
                "SN".to_owned(),
                PaysConnu {
                    name: i18n("Sénégal", "Senegal"),
                    continent: Some("africa".to_owned()),
                    oif_member: true,
                },
            ),
            (
                "FR".to_owned(),
                PaysConnu {
                    name: i18n("France", "France"),
                    continent: Some("europe".to_owned()),
                    oif_member: true,
                },
            ),
            (
                "BR".to_owned(),
                PaysConnu {
                    name: i18n("Brésil", "Brazil"),
                    continent: Some("south_america".to_owned()),
                    oif_member: false,
                },
            ),
        ]);
        Libelles { termes, pays }
    }

    fn brut() -> Value {
        json!({
            "registrants": 10,
            "attendees": 6,
            "answers": {
                "gender": [
                    {"value": "male", "registered": 4, "attended": 2},
                    {"value": "female", "registered": 5, "attended": 4},
                    {"value": "non_renseigne", "registered": 1, "attended": 0}
                ],
                "professional_status": [
                    {"value": "student", "registered": 3, "attended": 1},
                    {"value": "non_renseigne", "registered": 7, "attended": 5}
                ]
            },
            "countries": [
                {"value": "SN", "registered": 6, "attended": 4},
                {"value": "FR", "registered": 2, "attended": 1},
                {"value": "BR", "registered": 1, "attended": 1},
                {"value": "non_renseigne", "registered": 1, "attended": 0}
            ],
            "origins": {
                "via": [
                    {"value": "linkedin", "registered": 7, "attended": 4},
                    {"value": "direct", "registered": 5, "attended": 3}
                ],
                "referral_source": []
            }
        })
    }

    #[test]
    fn les_parts_mettent_le_non_renseigne_en_dernier_avec_son_libelle() {
        let p = profil(&brut(), &libelles(), true, vec![]);
        let codes: Vec<_> = p.gender.iter().map(|s| s.code.as_str()).collect();
        assert_eq!(codes, ["female", "male", "unknown"]);
        assert_eq!(p.gender[0].label, i18n("Femme", "Woman"));
        assert_eq!(p.gender[2].kind, SliceKind::Unknown);
        assert_eq!(p.gender[2].label, libelle_non_renseigne());
        assert_eq!(p.respondents, 10);
    }

    #[test]
    fn un_code_sans_terme_garde_son_code_pour_libelle() {
        let p = profil(&brut(), &libelles(), true, vec![]);
        assert_eq!(p.professional_status[0].label, libelle_brut("student"));
        assert!(p.age_range.is_empty(), "question absente : aucune part");
    }

    #[test]
    fn au_dela_du_maximum_le_reste_tombe_dans_autres() {
        let lignes = (0..15).map(|i| (format!("P{i:02}"), 20 - i as i64));
        let s = parts(
            lignes,
            libelle_brut,
            &Inconnu::non_renseigne(),
            Some(PAYS_AFFICHES),
            libelle_autres_pays,
        );
        assert_eq!(s.len(), PAYS_AFFICHES + 1);
        let autres = s.last().unwrap();
        assert_eq!(autres.kind, SliceKind::Others);
        assert_eq!(autres.count, 8 + 7 + 6);
        assert_eq!(autres.label, i18n("3 autres pays", "3 other countries"));
    }

    #[test]
    fn pays_regions_et_membres_de_l_oif() {
        let l = libelles();
        let p = profil(&brut(), &l, true, vec![]);
        assert_eq!(p.country_count, 3);
        assert_eq!(membres_oif(&brut(), &l), 2);
        assert_eq!(p.countries[0].label, i18n("Sénégal", "Senegal"));
        let regions: Vec<_> = p
            .regions
            .iter()
            .map(|s| (s.code.as_str(), s.count))
            .collect();
        assert_eq!(
            regions,
            [
                ("africa", 6),
                ("europe", 2),
                ("south_america", 1),
                ("unknown", 1)
            ]
        );
    }

    #[test]
    fn l_arrivee_directe_est_une_origine_inconnue() {
        let p = profil(&brut(), &libelles(), true, vec![]);
        let o = p.origins.unwrap();
        assert_eq!(o[0].code, "linkedin");
        assert_eq!(o[1].code, "direct");
        assert_eq!(o[1].kind, SliceKind::Unknown);
        assert!(profil(&brut(), &libelles(), false, vec![])
            .origins
            .is_none());
    }

    #[test]
    fn la_presence_par_statut_donne_present_et_total() {
        let p = presence_par_statut(&brut(), &libelles());
        assert_eq!(p[0].present, 1);
        assert_eq!(p[0].total, 3);
        assert_eq!(p[1].label, libelle_non_renseigne());
    }

    #[test]
    fn le_rythme_s_arrete_a_aujourd_hui_pour_une_seance_a_venir() {
        let s = json!({"registration_pace": [
            {"days_before": 3, "cumulative": 1},
            {"days_before": 2, "cumulative": 4},
            {"days_before": 1, "cumulative": 4},
            {"days_before": 0, "cumulative": 4}
        ]});
        let tout = rythme(&s, None);
        assert_eq!(
            tout.first(),
            Some(&PacePoint {
                day: -3,
                cumulative: 1
            })
        );
        assert_eq!(tout.len(), 4);
        let a_ce_jour = rythme(&s, Some(2));
        assert_eq!(
            a_ce_jour.last(),
            Some(&PacePoint {
                day: -2,
                cumulative: 4
            })
        );
        assert_eq!(a_ce_jour.len(), 2);
    }

    #[test]
    fn la_courbe_et_son_pic() {
        let debut = datetime!(2026-11-26 09:00 UTC);
        let s = json!({"connections": {"source": "zoom_segments", "per_minute": [
            {"minute": -1, "connected": 2},
            {"minute": 0, "connected": 5},
            {"minute": 1, "connected": 5},
            {"minute": 2, "connected": 3}
        ]}});
        let courbe = connexions(&s, debut).unwrap();
        assert_eq!(courbe[0].at, datetime!(2026-11-26 08:59 UTC));
        let p = pic(&courbe).unwrap();
        assert_eq!(p.count, 5);
        assert_eq!(p.at, debut);

        let teams = json!({"connections": {"source": null, "per_minute": null}});
        assert!(connexions(&teams, debut).is_none());
    }

    #[test]
    fn les_tranches_de_duree_ont_un_code_et_un_libelle() {
        let s = json!({"durations": {"buckets": [
            {"from_minutes": 0, "to_minutes": 15, "count": 2},
            {"from_minutes": 15, "to_minutes": 30, "count": 1},
            {"from_minutes": 90, "to_minutes": null, "count": 4}
        ], "average_minutes": 41.5}});
        let t = tranches_de_duree(&s).unwrap();
        let codes: Vec<_> = t.iter().map(|s| s.code.as_str()).collect();
        assert_eq!(codes, ["0_15", "15_30", "90_plus"]);
        assert_eq!(t[0].label, i18n("Moins de 15 min", "Under 15 min"));
        assert_eq!(duree_moyenne(&s), Some(41.5));
        assert!(tranches_de_duree(&json!({"durations": {"buckets": null}})).is_none());
    }

    #[test]
    fn revenants_et_assidus_comptent_ensemble() {
        let s = json!({"loyalty": {"new": 3, "returning": 2, "regular": 1}});
        assert_eq!(revenants(&s), 3);
    }
}
