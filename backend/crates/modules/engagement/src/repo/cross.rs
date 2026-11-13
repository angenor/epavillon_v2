//! **Le seul fichier du module qui lise hors de son schéma.**
//!
//! # La règle de frontière, posée par B2 et resserrée ici
//!
//! *Un module lit hors de son schéma quand la question porte sur ses propres
//! entités, il n'y écrit jamais, et il n'appelle jamais un autre module.*
//!
//! Les rappels de ce module servent des séances et des inscriptions : la
//! question « quand cette séance commence-t-elle » et « qui y est inscrit »
//! portent bien sur ses propres entités. **Il n'écrit nulle part hors de
//! `engagement`**, et le contrôle mécanique du quickstart porte aussi sur
//! `reference` et `content`.
//!
//! # La liste exhaustive de ce qui est lu, et la question posée
//!
//! | Lecture | Question |
//! |---|---|
//! | `programme.sessions` | quel créneau, quelle édition, quel état |
//! | `programme.registrations` | quels destinataires, et dans quel état |
//! | `event.events` | quelle édition porte la règle, et son périmètre |
//! | `org.memberships` | l'organisation qui anime a-t-elle le droit de lire son calendrier |
//! | `identity.people` | la langue préférée et l'adresse du destinataire ; nom et adresse des personnes proposées en saisissant un destinataire |
//! | `platform.modules` | à quel module appartient un type de notification |
//! | `media.attached_image()` | la bannière et le logo de l'édition d'un courriel (29/10) |
//! | `programme.proposals`, `programme.sessions`, `event.rooms` | le dossier d'un courriel écrit depuis sa fiche : titre, déposant et contact, séance retenue et sa salle (01/11) |
//! | `programme.control_room_actions`, `programme.sessions` | l'annulation décidée en régie tient-elle encore au moment d'écrire aux inscrits (02/11) ; lue sous verrou partagé, jamais écrite |
//! | `programme.proposals`, `programme.proposal_transitions`, `programme.sessions`, `org.organizations`, `identity.people` | l'activité qu'une organisation vient d'annuler : titre, créneau, salle, qui, quand et pourquoi, pour écrire à l'équipe (04/11) |
//! | `event.webinar_settings`, `programme.sessions`, `programme.v_public_schedule`, `programme.registrations`, `event.events` | cette séance est-elle d'un webinaire, son replay est-il en ligne, le cycle veut-il l'envoyer, et à quels absents (12/11) |
//!
//! Rien d'autre.

use kernel::error::Result;
use sqlx::PgPool;
use time::OffsetDateTime;
use uuid::Uuid;

/// Une séance, réduite à ce dont les rappels ont besoin.
#[derive(Debug, Clone)]
pub struct SeanceVisee {
    pub event_id: Uuid,
    pub starts_at: OffsetDateTime,
    pub timezone: String,
    /// Valeur de `programme.session_status`, en texte.
    pub status: String,
    pub title: serde_json::Value,
    /// L'organisation qui anime, via le dossier d'origine. Nulle quand l'IFDD
    /// programme directement.
    pub organization_id: Option<Uuid>,
}

pub async fn seance(pool: &PgPool, session_id: Uuid) -> Result<Option<SeanceVisee>> {
    let ligne = sqlx::query!(
        r#"SELECT s.event_id,
                  s.starts_at,
                  s.timezone,
                  s.status::text AS "status!",
                  s.title,
                  (SELECT p.organization_id
                     FROM programme.proposals p
                    WHERE p.id = s.proposal_id) AS organization_id
             FROM programme.sessions s
            WHERE s.id = $1"#,
        session_id
    )
    .fetch_optional(pool)
    .await?;

    Ok(ligne.map(|l| SeanceVisee {
        event_id: l.event_id,
        starts_at: l.starts_at,
        timezone: l.timezone,
        status: l.status,
        title: l.title,
        organization_id: l.organization_id,
    }))
}

/// Ce qu'un rappel dit de sa séance, **déjà résolu dans la langue du
/// destinataire**.
///
/// L'instant est rendu **formaté et dans le fuseau de la séance** : le convertir
/// côté Rust demanderait une base de fuseaux horaires que ce dépôt n'embarque
/// pas, et une heure de Belém affichée en UTC dans un rappel de trente minutes
/// ferait manquer la séance. Le nom du fuseau voyage avec — une heure sans son
/// fuseau n'est pas une heure.
#[derive(Debug, Clone)]
pub struct SeancePourRappel {
    pub event_id: Uuid,
    pub titre: String,
    pub slug: String,
    pub event_slug: String,
    pub timezone: String,
    /// « 20/11/2027 à 14h30 » en français, « 2027-11-20 at 14:30 » en anglais.
    /// Un format numérique dans les deux langues : `FMMonth` dépend de
    /// `lc_time`, réglage du serveur qu'aucun test ne contrôle.
    pub debut_local: String,
    pub status: String,
    /// Séance d'un webinaire : sa page est `/webinaires/…`, pas `/programmations/…`.
    pub webinaire: bool,
}

impl SeancePourRappel {
    /// **Un chemin RELATIF, jamais une adresse absolue** (FR-091) : la base
    /// vérifie `link_path ~ '^/'`.
    pub fn chemin(&self) -> String {
        if self.webinaire {
            format!("/webinaires/{}/{}", self.event_slug, self.slug)
        } else {
            format!("/programmations/{}/{}", self.event_slug, self.slug)
        }
    }
}

pub async fn seance_pour_rappel(
    pool: &PgPool,
    session_id: Uuid,
    locale: &str,
) -> Result<Option<SeancePourRappel>> {
    let ligne = sqlx::query!(
        r#"SELECT s.event_id,
                  platform.t(s.title, $2) AS "titre!",
                  s.slug::text AS "slug!",
                  e.slug::text AS "event_slug!",
                  s.timezone::text AS "timezone!",
                  to_char(s.starts_at AT TIME ZONE s.timezone,
                          CASE WHEN $2 LIKE 'en%' THEN 'YYYY-MM-DD "at" HH24:MI'
                               ELSE 'DD/MM/YYYY "à" HH24"h"MI' END) AS "debut_local!",
                  s.status::text AS "status!",
                  event.is_webinar(e.id) AS "webinaire!"
             FROM programme.sessions s
             JOIN event.events e ON e.id = s.event_id
            WHERE s.id = $1"#,
        session_id,
        locale
    )
    .fetch_optional(pool)
    .await?;

    Ok(ligne.map(|l| SeancePourRappel {
        event_id: l.event_id,
        titre: l.titre,
        slug: l.slug,
        event_slug: l.event_slug,
        timezone: l.timezone,
        debut_local: l.debut_local,
        status: l.status,
        webinaire: l.webinaire,
    }))
}

/// Un destinataire de rappel.
#[derive(Debug, Clone)]
pub struct Destinataire {
    pub person_id: Uuid,
    pub registration_id: Uuid,
    /// Valeur de `programme.registration_status`, en texte. **C'est sur elle que
    /// le consommateur branche**, jamais sur le type d'événement (écart n° 126).
    pub status: String,
}

/// Les inscrits d'une séance qui ont droit à un rappel — ni annulés, ni en
/// liste d'attente. La comparaison est **textuelle**, comme dans la fonction du
/// modèle : le module `programme` peut faire évoluer son énuméré sans casser
/// ceci.
pub async fn inscrits_a_rappeler(pool: &PgPool, session_id: Uuid) -> Result<Vec<Destinataire>> {
    let lignes = sqlx::query!(
        r#"SELECT r.person_id, r.id AS registration_id, r.status::text AS "status!"
             FROM programme.registrations r
            WHERE r.session_id = $1
              AND r.status::text NOT IN ('cancelled', 'waitlisted')
            ORDER BY r.person_id"#,
        session_id
    )
    .fetch_all(pool)
    .await?;

    Ok(lignes
        .into_iter()
        .map(|l| Destinataire {
            person_id: l.person_id,
            registration_id: l.registration_id,
            status: l.status,
        })
        .collect())
}

/// **Les inscrits à prévenir d'un changement de séance** — la liste d'attente
/// comprise.
///
/// Elle diffère de [`inscrits_a_rappeler`], et la différence est voulue : une
/// personne en attente n'a pas de place, donc pas de rappel — mais une séance
/// annulée la concerne, et lui laisser croire qu'elle pourrait encore être
/// promue serait faux.
pub async fn inscrits_a_prevenir(pool: &PgPool, session_id: Uuid) -> Result<Vec<Uuid>> {
    let ids = sqlx::query_scalar!(
        "SELECT r.person_id FROM programme.registrations r
          WHERE r.session_id = $1 AND r.status::text <> 'cancelled'
          ORDER BY r.person_id",
        session_id
    )
    .fetch_all(pool)
    .await?;
    Ok(ids)
}

/// Une inscription précise : sa séance, sa personne, son état.
#[derive(Debug, Clone)]
pub struct InscriptionVisee {
    pub session_id: Uuid,
    pub person_id: Uuid,
    pub status: String,
    pub locale: String,
}

pub async fn inscription(pool: &PgPool, registration_id: Uuid) -> Result<Option<InscriptionVisee>> {
    let ligne = sqlx::query!(
        r#"SELECT r.session_id, r.person_id, r.status::text AS "status!", r.locale
             FROM programme.registrations r
            WHERE r.id = $1"#,
        registration_id
    )
    .fetch_optional(pool)
    .await?;

    Ok(ligne.map(|l| InscriptionVisee {
        session_id: l.session_id,
        person_id: l.person_id,
        status: l.status,
        locale: l.locale,
    }))
}

/// L'édition existe-t-elle ? Un identifiant inconnu se refuse comme un
/// identifiant hors périmètre — principe IX.
pub async fn edition_existe(pool: &PgPool, event_id: Uuid) -> Result<bool> {
    let existe = sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM event.events e WHERE e.id = $1) AS "existe!""#,
        event_id
    )
    .fetch_one(pool)
    .await?;
    Ok(existe)
}

/// L'adhésion est-elle **active** ?
///
/// Une organisation n'administre rien : son accès au calendrier des rappels de
/// sa séance passe par l'adhésion, pas par un périmètre. C'est la règle posée
/// par B4, réemployée telle quelle.
pub async fn adhesion_active(
    pool: &PgPool,
    person_id: Uuid,
    organization_id: Uuid,
) -> Result<bool> {
    let active = sqlx::query_scalar!(
        r#"SELECT EXISTS (
               SELECT 1 FROM org.memberships m
                WHERE m.person_id = $1 AND m.organization_id = $2 AND m.status = 'active'
           ) AS "active!""#,
        person_id,
        organization_id
    )
    .fetch_one(pool)
    .await?;
    Ok(active)
}

/// Ce qu'il faut d'une personne pour lui écrire.
#[derive(Debug, Clone)]
pub struct DestinataireCourriel {
    pub email: String,
    pub locale: String,
    pub first_name: String,
}

pub async fn personne_pour_courriel(
    pool: &PgPool,
    person_id: Uuid,
) -> Result<Option<DestinataireCourriel>> {
    let ligne = sqlx::query!(
        r#"SELECT p.primary_email::text AS "email!", p.preferred_locale, p.first_name
             FROM identity.people p
            WHERE p.id = $1"#,
        person_id
    )
    .fetch_optional(pool)
    .await?;

    Ok(ligne.map(|l| DestinataireCourriel {
        email: l.email,
        locale: l.preferred_locale,
        first_name: l.first_name,
    }))
}

/// Le module d'un type de notification est-il déployé ?
///
/// Un avis dont le module est éteint ne part pas : l'écran vers lequel il
/// renvoie n'existe pas.
pub async fn module_deploye(pool: &PgPool, module_code: &str) -> Result<bool> {
    let deploye = sqlx::query_scalar!(
        r#"SELECT EXISTS (
               SELECT 1 FROM platform.modules m
                WHERE m.code = $1 AND m.deployment <> 'disabled'
           ) AS "deploye!""#,
        module_code
    )
    .fetch_one(pool)
    .await?;
    Ok(deploye)
}

/// Un destinataire d'annonce : de quoi lui écrire et lui poser un avis.
#[derive(Debug, Clone)]
pub struct DestinataireDannonce {
    pub person_id: Uuid,
    pub email: String,
    pub locale: String,
}

/// **Les comptes actifs de la plateforme.**
///
/// Actifs et à l'adresse vérifiée : écrire à une adresse jamais confirmée est le
/// meilleur moyen de rebondir, et un rebond dur coûte à **tous** les envois du
/// domaine, confirmations d'inscription comprises.
pub async fn comptes_actifs(pool: &PgPool) -> Result<Vec<DestinataireDannonce>> {
    let lignes = sqlx::query!(
        r#"SELECT p.id, p.primary_email::text AS "email!", p.preferred_locale
             FROM identity.people p
            WHERE p.status = 'active' AND p.email_verified_at IS NOT NULL
            ORDER BY p.id"#
    )
    .fetch_all(pool)
    .await?;

    Ok(lignes
        .into_iter()
        .map(|l| DestinataireDannonce {
            person_id: l.id,
            email: l.email,
            locale: l.preferred_locale,
        })
        .collect())
}

/// Les inscrits des séances d'une édition, **une fois chacun**.
pub async fn inscrits_de_ledition(
    pool: &PgPool,
    event_id: Uuid,
) -> Result<Vec<DestinataireDannonce>> {
    let lignes = sqlx::query!(
        r#"SELECT DISTINCT p.id, p.primary_email::text AS "email!", p.preferred_locale
             FROM programme.registrations r
             JOIN programme.sessions s ON s.id = r.session_id
             JOIN identity.people p ON p.id = r.person_id
            WHERE s.event_id = $1
              AND r.status::text NOT IN ('cancelled')
              AND p.status = 'active'
            ORDER BY p.id"#,
        event_id
    )
    .fetch_all(pool)
    .await?;

    Ok(lignes
        .into_iter()
        .map(|l| DestinataireDannonce {
            person_id: l.id,
            email: l.email,
            locale: l.preferred_locale,
        })
        .collect())
}

/// Le motif d'annulation d'une séance, résolu dans la langue du destinataire.
/// Il ne voyage **pas** dans la charge utile de l'annonce : le déclencheur
/// n'émet que le créneau et le titre.
pub async fn motif_dannulation(
    pool: &PgPool,
    session_id: Uuid,
    locale: &str,
) -> Result<Option<String>> {
    let motif = sqlx::query_scalar!(
        "SELECT platform.t(s.cancelled_reason, $2)
           FROM programme.sessions s WHERE s.id = $1",
        session_id,
        locale
    )
    .fetch_optional(pool)
    .await?;

    Ok(motif.flatten())
}

/// Les personnes actives dont le prénom, le nom ou l'adresse contiennent
/// chacun des mots cherchés, sans égard aux accents ni à la casse. Celles dont
/// un champ COMMENCE par le premier mot passent devant. Nom et adresse
/// seulement : la route sert à compléter un champ « À », rien de plus.
///
/// `mots` : non vide, jokers `%` `_` `\` déjà échappés.
pub async fn personnes_a_proposer(
    pool: &PgPool,
    mots: &[String],
    limite: i64,
) -> Result<Vec<(String, String)>> {
    let lignes = sqlx::query!(
        r#"WITH m AS (
               SELECT array_agg(platform.immutable_unaccent(lower(w)) ORDER BY n) AS mots
                 FROM unnest($1::text[]) WITH ORDINALITY AS t(w, n)
           ),
           p AS (
               SELECT p.display_name, p.primary_email::text AS email,
                      platform.immutable_unaccent(lower(p.first_name)) AS prenom,
                      platform.immutable_unaccent(lower(p.last_name)) AS nom,
                      platform.immutable_unaccent(lower(p.primary_email::text)) AS adresse
                 FROM identity.people p
                WHERE p.status = 'active'
           )
           SELECT p.display_name AS "name!", p.email AS "email!"
             FROM p, m
            WHERE NOT EXISTS (
                      SELECT 1 FROM unnest(m.mots) w
                       WHERE p.prenom || ' ' || p.nom || ' ' || p.adresse
                             NOT LIKE '%' || w || '%')
            ORDER BY (p.prenom LIKE m.mots[1] || '%' OR p.nom LIKE m.mots[1] || '%'
                      OR p.adresse LIKE m.mots[1] || '%') DESC,
                     p.nom, p.prenom
            LIMIT $2"#,
        mots,
        limite
    )
    .fetch_all(pool)
    .await?;

    Ok(lignes.into_iter().map(|l| (l.name, l.email)).collect())
}

/// Les séances d'une édition — de quoi rassembler les règles qui la
/// concernent, celle de l'édition et celles de ses séances.
pub async fn seances_de_ledition(pool: &PgPool, event_id: Uuid) -> Result<Vec<Uuid>> {
    let ids = sqlx::query_scalar!(
        "SELECT s.id FROM programme.sessions s WHERE s.event_id = $1 ORDER BY s.starts_at",
        event_id
    )
    .fetch_all(pool)
    .await?;

    Ok(ids)
}

/// L'édition d'un courriel du back-office, pour ses deux gabarits (29/10) : nom,
/// période **dans le fuseau de l'édition** (la base porte les fuseaux, pas ce
/// dépôt), adresse publique, et ses images telles que `media.attached_image()`
/// les rend. La fonction du module media est appelée, sa jointure n'est pas
/// recopiée.
pub struct VisuelsEdition {
    pub nom: String,
    pub ville: Option<String>,
    pub slug: String,
    pub debut: time::Date,
    pub fin: time::Date,
    pub banniere: Option<serde_json::Value>,
    pub logo: Option<serde_json::Value>,
}

/// Le dossier d'un courriel écrit depuis sa fiche (01/11).
pub struct DossierPourCourriel {
    pub id: Uuid,
    pub event_id: Uuid,
    pub reference_code: String,
    pub titre: String,
    /// L'adresse du déposant, et celle de la personne à contacter (nulle si
    /// c'est la même personne, ou s'il n'y en a pas).
    pub deposant: String,
    pub contact: Option<String>,
    pub seance: Option<crate::domain::dossier::SeanceRetenue>,
}

/// Un dossier non supprimé, et sa séance retenue : la première de ses séances
/// qui n'est ni annulée ni reportée (un dossier en compte une, rarement
/// plusieurs), heures lues dans son fuseau. Le texte du dossier est lu en
/// français : un courriel du back-office part dans une langue.
pub async fn dossier_pour_courriel(
    pool: &PgPool,
    proposal_id: Uuid,
) -> Result<Option<DossierPourCourriel>> {
    let ligne = sqlx::query!(
        r#"SELECT p.id, p.event_id, p.reference_code,
                  platform.t(p.title, 'fr') AS "titre!",
                  dep.primary_email::text AS "deposant!",
                  CASE WHEN p.contact_person_id IS DISTINCT FROM p.submitted_by
                       THEN con.primary_email::text END AS contact,
                  e.city,
                  s.debut AS "debut?", s.fin AS "fin?", s.timezone AS "timezone?", s.salle
             FROM programme.proposals p
             JOIN event.events e ON e.id = p.event_id
             JOIN identity.people dep ON dep.id = p.submitted_by
             LEFT JOIN identity.people con ON con.id = p.contact_person_id
             LEFT JOIN LATERAL (
                 SELECT (x.starts_at AT TIME ZONE x.timezone) AS debut,
                        (x.ends_at AT TIME ZONE x.timezone) AS fin,
                        x.timezone::text AS timezone,
                        (SELECT platform.t(r.name, 'fr') FROM event.rooms r WHERE r.id = x.room_id) AS salle
                   FROM programme.sessions x
                  WHERE x.proposal_id = p.id AND x.status NOT IN ('cancelled', 'postponed')
                  ORDER BY x.sequence_number, x.starts_at
                  LIMIT 1
             ) s ON true
            WHERE p.id = $1 AND p.deleted_at IS NULL"#,
        proposal_id
    )
    .fetch_optional(pool)
    .await?;

    Ok(ligne.map(|l| {
        let seance = match (l.debut, l.fin, l.timezone) {
            (Some(debut), Some(fin), Some(timezone)) => {
                Some(crate::domain::dossier::SeanceRetenue {
                    debut,
                    fin,
                    timezone,
                    ville: l.city.clone(),
                    salle: l.salle,
                })
            }
            _ => None,
        };
        DossierPourCourriel {
            id: l.id,
            event_id: l.event_id,
            reference_code: l.reference_code,
            titre: l.titre,
            deposant: l.deposant,
            contact: l.contact,
            seance,
        }
    }))
}

/// L'activité qu'une organisation vient d'annuler, lue sur la ligne de journal
/// de l'annulation (auteur, motif, instant). Le créneau est celui de sa première
/// séance, annulée ou non (les créneaux pressentis non publiés sont supprimés
/// par l'annulation), à défaut le créneau souhaité du dossier.
pub async fn annulation_par_lorganisation(
    pool: &PgPool,
    proposal_id: Uuid,
    transition_id: Uuid,
) -> Result<Option<crate::domain::annulation::AnnulationParLorganisation>> {
    let ligne = sqlx::query!(
        r#"SELECT p.id, p.event_id, p.reference_code,
                  platform.t(p.title, 'fr') AS "titre!",
                  o.legal_name, o.acronym, e.city,
                  e.timezone::text AS "edition_timezone!",
                  t.reason,
                  to_char(t.occurred_at AT TIME ZONE e.timezone, 'DD/MM/YYYY "à" HH24:MI') AS "annulee_le!",
                  per.display_name AS auteur, per.primary_email::text AS auteur_email,
                  s.debut AS "debut?", s.fin AS "fin?", s.timezone AS "timezone?", s.salle,
                  (p.preferred_start_at AT TIME ZONE e.timezone) AS souhaite_debut,
                  (p.preferred_end_at AT TIME ZONE e.timezone) AS souhaite_fin
             FROM programme.proposals p
             JOIN programme.proposal_transitions t ON t.id = $2 AND t.proposal_id = p.id
             JOIN event.events e ON e.id = p.event_id
             JOIN org.organizations o ON o.id = p.organization_id
             LEFT JOIN identity.people per ON per.id = t.actor_id
             LEFT JOIN LATERAL (
                 SELECT (x.starts_at AT TIME ZONE x.timezone) AS debut,
                        (x.ends_at AT TIME ZONE x.timezone) AS fin,
                        x.timezone::text AS timezone,
                        (SELECT platform.t(r.name, 'fr') FROM event.rooms r WHERE r.id = x.room_id) AS salle
                   FROM programme.sessions x
                  WHERE x.proposal_id = p.id
                  ORDER BY x.sequence_number, x.starts_at
                  LIMIT 1
             ) s ON true
            WHERE p.id = $1"#,
        proposal_id,
        transition_id
    )
    .fetch_optional(pool)
    .await?;

    Ok(ligne.map(|l| {
        use crate::domain::annulation::{AnnulationParLorganisation, Creneau};
        use crate::domain::dossier::SeanceRetenue;

        let creneau = match (l.debut, l.fin, l.timezone) {
            (Some(debut), Some(fin), Some(timezone)) => Creneau::Seance(SeanceRetenue {
                debut,
                fin,
                timezone,
                ville: l.city.clone(),
                salle: l.salle,
            }),
            _ => match (l.souhaite_debut, l.souhaite_fin) {
                (Some(debut), Some(fin)) => Creneau::Souhaite(SeanceRetenue {
                    debut,
                    fin,
                    timezone: l.edition_timezone.clone(),
                    ville: l.city.clone(),
                    salle: None,
                }),
                _ => Creneau::Aucun,
            },
        };
        AnnulationParLorganisation {
            proposal_id: l.id,
            event_id: l.event_id,
            reference_code: l.reference_code,
            titre: l.titre,
            organisation: match l.acronym.filter(|a| !a.trim().is_empty()) {
                Some(sigle) => format!("{} ({sigle})", l.legal_name),
                None => l.legal_name,
            },
            auteur: l.auteur,
            auteur_email: l.auteur_email,
            annulee_le: l.annulee_le,
            fuseau: crate::domain::dossier::nom_du_fuseau(l.city.as_deref(), &l.edition_timezone),
            motif: l.reason,
            creneau,
        }
    }))
}

/// Le fuseau d'une édition et la ville qui le nomme.
pub async fn fuseau_edition(pool: &PgPool, event_id: Uuid) -> Result<(String, Option<String>)> {
    let ligne = sqlx::query!(
        r#"SELECT e.timezone::text AS "timezone!", e.city FROM event.events e WHERE e.id = $1"#,
        event_id
    )
    .fetch_optional(pool)
    .await?;
    Ok(ligne.map_or_else(|| ("UTC".to_owned(), None), |l| (l.timezone, l.city)))
}

pub async fn visuels_edition(pool: &PgPool, event_id: Uuid) -> Result<Option<VisuelsEdition>> {
    let ligne = sqlx::query!(
        r#"SELECT platform.t(e.title, 'fr') AS "nom!",
                  e.city,
                  e.slug,
                  (e.starts_at AT TIME ZONE e.timezone)::date AS "debut!",
                  (e.ends_at AT TIME ZONE e.timezone)::date AS "fin!",
                  media.attached_image('event', 'events', e.id, 'banner') AS banniere,
                  media.attached_image('event', 'events', e.id, 'logo') AS logo
             FROM event.events e
            WHERE e.id = $1"#,
        event_id
    )
    .fetch_optional(pool)
    .await?;

    Ok(ligne.map(|l| VisuelsEdition {
        nom: l.nom,
        ville: l.city,
        slug: l.slug,
        debut: l.debut,
        fin: l.fin,
        banniere: l.banniere,
        logo: l.logo,
    }))
}

/// L'annulation de régie tient-elle encore ? Le verrou partagé sur le geste
/// fait attendre un « Défaire » concurrent jusqu'à ce que les courriels soient
/// posés : le correctif qui suit les retrouve tous.
pub async fn annulation_de_regie_tient(
    conn: &mut sqlx::postgres::PgConnection,
    action_id: Uuid,
) -> Result<bool> {
    let tient = sqlx::query_scalar!(
        r#"SELECT (a.undone_at IS NULL AND s.status = 'cancelled') AS "tient!"
             FROM programme.control_room_actions a
             JOIN programme.sessions s ON s.id = a.session_id
            WHERE a.id = $1
              FOR SHARE OF a"#,
        action_id
    )
    .fetch_optional(&mut *conn)
    .await?;
    Ok(tient.unwrap_or(false))
}

/// Ceux à qui la régie a écrit l'annulation : les courriels posés sous le
/// préfixe du geste (lecture de la file de ce module).
pub async fn prevenus_par_la_regie(
    conn: &mut sqlx::postgres::PgConnection,
    tache: &str,
    prefixe: &str,
) -> Result<Vec<Uuid>> {
    let ids = sqlx::query_scalar!(
        r#"SELECT DISTINCT (payload ->> 'person_id')::uuid AS "person_id!"
             FROM platform.jobs
            WHERE task = $1 AND idempotency_key LIKE $2 || '%' AND status <> 'cancelled'
            ORDER BY 1"#,
        tache,
        prefixe
    )
    .fetch_all(&mut *conn)
    .await?;
    Ok(ids)
}

// ---------------------------------------------------------------------------
// Webinaires (12/11) : rappels par défaut, replay envoyé aux absents.
// ---------------------------------------------------------------------------

/// L'édition est-elle un webinaire ?
pub async fn est_un_webinaire(conn: &mut sqlx::PgConnection, event_id: Uuid) -> Result<bool> {
    let oui = sqlx::query_scalar!(r#"SELECT event.is_webinar($1) AS "oui!""#, event_id)
        .fetch_one(conn)
        .await?;
    Ok(oui)
}

/// Une séance de webinaire vue de l'envoi du replay.
#[derive(Debug, Clone)]
pub struct SeanceDeWebinaire {
    pub event_id: Uuid,
    pub ends_at: OffsetDateTime,
    pub status: String,
    /// Le cycle publie et envoie le replay de lui-même.
    pub auto_publish_replay: bool,
    /// Un replay est en ligne : `v_public_schedule.replay_url` posé.
    pub replay_en_ligne: bool,
    pub event_slug: String,
    pub slug: String,
    pub titre_fr: String,
    pub titre_en: String,
    pub date_fr: String,
    pub date_en: String,
    pub timezone: String,
}

/// `None` : séance inconnue, ou d'une édition qui n'est pas un webinaire.
pub async fn seance_de_webinaire(
    pool: &PgPool,
    session_id: Uuid,
) -> Result<Option<SeanceDeWebinaire>> {
    let ligne = sqlx::query_as!(
        SeanceDeWebinaire,
        r#"SELECT s.event_id, s.ends_at, s.status::text AS "status!",
                  w.auto_publish_replay,
                  EXISTS (SELECT 1 FROM programme.v_public_schedule v
                           WHERE v.id = s.id AND v.replay_url IS NOT NULL) AS "replay_en_ligne!",
                  e.slug::text AS "event_slug!", s.slug::text AS "slug!",
                  platform.t(s.title, 'fr') AS "titre_fr!",
                  platform.t(s.title, 'en') AS "titre_en!",
                  to_char(s.starts_at AT TIME ZONE s.timezone, 'DD/MM/YYYY "à" HH24"h"MI')
                      AS "date_fr!",
                  to_char(s.starts_at AT TIME ZONE s.timezone, 'YYYY-MM-DD "at" HH24:MI')
                      AS "date_en!",
                  s.timezone::text AS "timezone!"
             FROM programme.sessions s
             JOIN event.events e ON e.id = s.event_id
             JOIN event.webinar_settings w ON w.event_id = s.event_id
            WHERE s.id = $1"#,
        session_id
    )
    .fetch_optional(pool)
    .await?;
    Ok(ligne)
}

/// Les absents d'une séance terminée : une place tenue, aucune entrée
/// constatée. Même règle que le critère `absentees` de `mailing_audience()`.
pub async fn absents(pool: &PgPool, session_id: Uuid) -> Result<Vec<Uuid>> {
    let ids = sqlx::query_scalar!(
        r#"SELECT DISTINCT r.person_id
             FROM programme.registrations r
             JOIN programme.sessions s ON s.id = r.session_id
            WHERE r.session_id = $1 AND s.ends_at < now() AND s.status <> 'cancelled'
              AND r.status IN ('registered', 'no_show') AND r.joined_at IS NULL"#,
        session_id
    )
    .fetch_all(pool)
    .await?;
    Ok(ids)
}
