//! Lecture du schéma `programme` — **en lecture seule**.
//!
//! Quatre des cinq familles d'alerte, et les deux répartitions.

use kernel::error::Result;
use sqlx::postgres::PgConnection;
use time::OffsetDateTime;
use uuid::Uuid;

/// Un dossier déposé que personne n'a encore évalué.
///
/// **L'échéance applicable n'est PAS celle de l'appel** quand le dossier est
/// confié : c'est `min(review_assignments.due_at)` sur ses affectations non
/// déportées — ce que `v_proposal_dashboard.next_review_due_at` calcule déjà, et
/// qu'on n'a donc pas à recomposer. Un dossier **sans aucune affectation** n'a,
/// lui, que l'échéance de l'appel.
pub struct DossierSansEvaluation {
    pub proposal_id: Uuid,
    pub reference_code: String,
    pub title_text: Option<String>,
    pub echeance_applicable: Option<OffsetDateTime>,
    pub sans_revisionniste: bool,
}

/// Les dossiers `submitted` ou `under_review` **sans aucune revue**, dont
/// l'échéance applicable tombe dans moins de `jours` — **ou** qui n'ont aucun
/// révisionniste affecté, déports exclus.
///
/// Les deux conditions ne disent pas la même chose : la première est une
/// urgence de calendrier, la seconde un oubli d'affectation qui n'a pas d'heure.
/// Un dossier déposé la veille d'un appel qui ferme dans trois mois n'est
/// **pas** une alerte — c'est le fonctionnement normal.
pub async fn dossiers_sans_evaluation(
    conn: &mut PgConnection,
    event_id: Uuid,
    jours: i32,
) -> Result<Vec<DossierSansEvaluation>> {
    let lignes = sqlx::query!(
        r#"SELECT d.id                 AS "proposal_id!",
                  d.reference_code     AS "reference_code!",
                  d.title_text,
                  COALESCE(d.next_review_due_at, event.effective_deadline(d.call_id))
                                       AS "echeance_applicable?",
                  (d.assigned_reviewers = 0) AS "sans_revisionniste!"
             FROM programme.v_proposal_dashboard d
            WHERE d.event_id = $1
              AND d.status IN ('submitted', 'under_review')
              AND d.review_count = 0
              AND (
                    d.assigned_reviewers = 0
                 OR COALESCE(d.next_review_due_at, event.effective_deadline(d.call_id))
                      <= now() + make_interval(days => $2)
                  )
            ORDER BY COALESCE(d.next_review_due_at, event.effective_deadline(d.call_id))
                     NULLS LAST,
                     d.submitted_at"#,
        event_id,
        jours
    )
    .fetch_all(conn)
    .await?;

    Ok(lignes
        .into_iter()
        .map(|l| DossierSansEvaluation {
            proposal_id: l.proposal_id,
            reference_code: l.reference_code,
            title_text: l.title_text,
            echeance_applicable: l.echeance_applicable,
            sans_revisionniste: l.sans_revisionniste,
        })
        .collect())
}

/// L'échéance la plus proche encore due sur l'édition, toutes affectations
/// confondues, déports exclus.
pub async fn prochaine_echeance_de_revue(
    conn: &mut PgConnection,
    event_id: Uuid,
) -> Result<Option<OffsetDateTime>> {
    let instant = sqlx::query_scalar!(
        r#"SELECT min(ra.due_at) AS "echeance?"
             FROM programme.review_assignments ra
             JOIN programme.proposals p ON p.id = ra.proposal_id AND p.deleted_at IS NULL
            WHERE p.event_id = $1 AND ra.recused_at IS NULL"#,
        event_id
    )
    .fetch_one(conn)
    .await?;

    Ok(instant)
}

/// Un chevauchement détecté. **Jamais bloquant** : la règle métier n° 2 dit
/// qu'on détecte et qu'on affiche, sans jamais refuser. La gravité vient de la
/// fonction du modèle, pas d'un jugement du code.
pub struct Chevauchement {
    pub severity: String,
    pub conflict_kind: String,
    pub subject_label: Option<String>,
    pub session_a_title: Option<String>,
    pub session_b_title: Option<String>,
}

pub async fn conflits(conn: &mut PgConnection, event_id: Uuid) -> Result<Vec<Chevauchement>> {
    let lignes = sqlx::query_as!(
        Chevauchement,
        r#"SELECT c.severity        AS "severity!",
                  c.conflict_kind   AS "conflict_kind!",
                  c.subject_label,
                  c.session_a_title,
                  c.session_b_title
             FROM programme.detect_conflicts($1) c"#,
        event_id
    )
    .fetch_all(conn)
    .await?;

    Ok(lignes)
}

/// Une part de répartition, avant résolution du libellé.
pub struct Part {
    pub cle: String,
    pub compte: i64,
}

/// Les organisations porteuses, **par pays**. Une organisation sans pays n'entre
/// dans aucune part : l'inventer sous « autres » ferait passer une donnée
/// manquante pour une donnée rare.
pub async fn par_pays(conn: &mut PgConnection, event_id: Uuid) -> Result<Vec<Part>> {
    let lignes = sqlx::query!(
        r#"SELECT co.iso2 AS "cle!", count(DISTINCT p.organization_id) AS "compte!"
             FROM programme.proposals p
             JOIN org.organizations o    ON o.id = p.organization_id
             JOIN reference.countries co ON co.id = o.country_id
            WHERE p.event_id = $1 AND p.deleted_at IS NULL
            GROUP BY co.iso2
            ORDER BY count(DISTINCT p.organization_id) DESC, co.iso2"#,
        event_id
    )
    .fetch_all(conn)
    .await?;

    Ok(lignes
        .into_iter()
        .map(|l| Part {
            cle: l.cle,
            compte: l.compte,
        })
        .collect())
}

/// Les dossiers **par thématique**. Un dossier en porte plusieurs : la somme
/// dépasse légitimement le total, et l'écran le dit.
pub async fn par_thematique(conn: &mut PgConnection, event_id: Uuid) -> Result<Vec<Part>> {
    let lignes = sqlx::query!(
        r#"SELECT t.code AS "cle!", count(*) AS "compte!"
             FROM programme.proposals p
             JOIN reference.entity_terms et
               ON et.entity_schema = 'programme'
              AND et.entity_table  = 'proposals'
              AND et.entity_id     = p.id
             JOIN reference.taxonomy_terms t
               ON t.id = et.term_id AND t.taxonomy_code = 'activity_theme'
            WHERE p.event_id = $1 AND p.deleted_at IS NULL
            GROUP BY t.code
            ORDER BY count(*) DESC, t.code"#,
        event_id
    )
    .fetch_all(conn)
    .await?;

    Ok(lignes
        .into_iter()
        .map(|l| Part {
            cle: l.cle,
            compte: l.compte,
        })
        .collect())
}

// ---------------------------------------------------------------------------
// Webinaires : les séances d'une édition et ce que le bilan SQL ne donne pas
// ---------------------------------------------------------------------------

pub async fn edition_de_seance(conn: &mut PgConnection, session_id: Uuid) -> Result<Option<Uuid>> {
    let edition = sqlx::query_scalar!(
        r#"SELECT event_id FROM programme.sessions WHERE id = $1"#,
        session_id
    )
    .fetch_optional(conn)
    .await?;

    Ok(edition)
}

/// Une séance de webinaire telle que l'écran la situe.
pub struct SeanceWebinaire {
    pub id: Uuid,
    pub starts_at: OffsetDateTime,
    pub cancelled: bool,
    pub held: bool,
    pub phase: String,
    /// Rang parmi les séances non annulées ; nul pour une annulée.
    pub rank: Option<i64>,
    pub registrations_open: bool,
    /// Jours locaux avant la séance ; nul une fois tenue ou annulée.
    pub days_left: Option<i32>,
    pub duration_minutes: i32,
    pub capacity: Option<i32>,
}

/// Les séances d'une édition (ou la seule `seule`), par date.
///
/// La phase suit la définition commune du lot : une séance produite par la
/// règle porte pour `slug` sa date d'origine, ce qui la relie à son exception.
pub async fn seances_webinaire(
    conn: &mut PgConnection,
    event_id: Uuid,
    seule: Option<Uuid>,
) -> Result<Vec<SeanceWebinaire>> {
    let lignes = sqlx::query_as!(
        SeanceWebinaire,
        r#"SELECT x.id AS "id!", x.starts_at AS "starts_at!", x.annulee AS "cancelled!",
                  x.tenue AS "held!", x.phase AS "phase!", x.rang AS "rank?",
                  x.ouverte AS "registrations_open!", x.jours AS "days_left?",
                  x.duree AS "duration_minutes!", x.capacity
             FROM (
               SELECT s.id, s.starts_at, s.capacity,
                      s.status = 'cancelled' AS annulee,
                      (s.status <> 'cancelled' AND s.ends_at < now()) AS tenue,
                      CASE
                        WHEN s.status = 'cancelled' THEN
                             CASE WHEN EXISTS (SELECT 1 FROM event.webinar_date_exceptions x
                                                WHERE x.event_id = s.event_id AND x.new_date IS NULL
                                                  AND to_char(x.original_date, 'YYYY-MM-DD') = s.slug::text)
                                  THEN 'removed' ELSE 'cancelled' END
                        WHEN s.ends_at < now() THEN 'held'
                        WHEN s.id = (SELECT n.id FROM programme.sessions n
                                      WHERE n.event_id = s.event_id AND n.status <> 'cancelled'
                                        AND n.ends_at >= now()
                                      ORDER BY n.starts_at LIMIT 1) THEN 'next'
                        WHEN s.status = 'postponed' OR EXISTS (SELECT 1 FROM event.webinar_date_exceptions x
                                                WHERE x.event_id = s.event_id AND x.new_date IS NOT NULL
                                                  AND to_char(x.original_date, 'YYYY-MM-DD') = s.slug::text)
                             THEN 'postponed'
                        WHEN s.published_at IS NULL THEN 'draft'
                        ELSE 'upcoming'
                      END AS phase,
                      CASE WHEN s.status <> 'cancelled'
                           THEN row_number() OVER (PARTITION BY s.status = 'cancelled'
                                                   ORDER BY s.starts_at, s.id)
                      END AS rang,
                      (s.published_at IS NOT NULL
                       AND (s.registration_opens_at IS NULL OR s.registration_opens_at <= now())) AS ouverte,
                      CASE WHEN s.status <> 'cancelled' AND s.ends_at >= now()
                           THEN GREATEST(0, (s.starts_at AT TIME ZONE s.timezone)::date
                                          - (now() AT TIME ZONE s.timezone)::date)
                      END AS jours,
                      (extract(epoch FROM s.ends_at - s.starts_at) / 60)::int AS duree
                 FROM programme.sessions s
                WHERE s.event_id = $1
             ) x
            WHERE $2::uuid IS NULL OR x.id = $2
            ORDER BY x.starts_at, x.id"#,
        event_id,
        seule
    )
    .fetch_all(conn)
    .await?;

    Ok(lignes)
}

/// Inscrits de la séance moins ceux de la précédente au même nombre de jours
/// locaux avant J. Nul si la séance est tenue ou annulée, ou sans précédente.
pub async fn avance_sur_precedente(
    conn: &mut PgConnection,
    session_id: Uuid,
) -> Result<Option<i64>> {
    let avance = sqlx::query_scalar!(
        r#"WITH cur AS (
               SELECT s.id, s.event_id, s.starts_at,
                      GREATEST(0, (s.starts_at AT TIME ZONE s.timezone)::date
                                - (now() AT TIME ZONE s.timezone)::date) AS d
                 FROM programme.sessions s
                WHERE s.id = $1 AND s.status <> 'cancelled' AND s.ends_at >= now()
           ),
           prev AS (
               SELECT p.id, p.timezone, (p.starts_at AT TIME ZONE p.timezone)::date AS jour
                 FROM programme.sessions p, cur
                WHERE p.event_id = cur.event_id AND p.status <> 'cancelled'
                  AND p.starts_at < cur.starts_at
                ORDER BY p.starts_at DESC
                LIMIT 1
           )
           SELECT (SELECT count(*) FROM programme.registrations r
                    WHERE r.session_id = cur.id AND r.status <> 'cancelled')
                - (SELECT count(*) FROM programme.registrations r
                    WHERE r.session_id = prev.id AND r.status <> 'cancelled'
                      AND prev.jour - (r.created_at AT TIME ZONE prev.timezone)::date >= cur.d)
                  AS "avance!"
             FROM cur, prev"#,
        session_id
    )
    .fetch_optional(conn)
    .await?;

    Ok(avance)
}

/// Personnes du cycle selon le nombre de séances où elles se sont inscrites.
pub struct Fidelite {
    pub one: i64,
    pub two: i64,
    pub three_plus: i64,
}

pub async fn fidelite_du_cycle(conn: &mut PgConnection, event_id: Uuid) -> Result<Fidelite> {
    let ligne = sqlx::query_as!(
        Fidelite,
        r#"SELECT count(*) FILTER (WHERE n = 1)  AS "one!",
                  count(*) FILTER (WHERE n = 2)  AS "two!",
                  count(*) FILTER (WHERE n >= 3) AS "three_plus!"
             FROM (SELECT r.person_id, count(*) AS n
                     FROM programme.registrations r
                     JOIN programme.sessions s ON s.id = r.session_id
                    WHERE s.event_id = $1 AND s.status <> 'cancelled' AND r.status <> 'cancelled'
                    GROUP BY r.person_id) x"#,
        event_id
    )
    .fetch_one(conn)
    .await?;

    Ok(ligne)
}

/// Une organisation déclarée, réponse libre regroupée par
/// `platform.normalize_label` ; le nom affiché est la graphie la plus fréquente.
pub struct OrganisationDeclaree {
    pub name: String,
    pub persons: i64,
    pub registrations: i64,
    pub present: i64,
}

pub async fn organisations(
    conn: &mut PgConnection,
    session_ids: &[Uuid],
    limite: i64,
) -> Result<Vec<OrganisationDeclaree>> {
    let lignes = sqlx::query_as!(
        OrganisationDeclaree,
        r#"WITH n AS (
               SELECT r.person_id,
                      btrim(regexp_replace(r.answers ->> 'organization', '\s+', ' ', 'g')) AS nom,
                      (r.joined_at IS NOT NULL OR r.status = 'attended') AS present
                 FROM programme.registrations r
                WHERE r.session_id = ANY($1) AND r.status <> 'cancelled'
                  AND NULLIF(btrim(r.answers ->> 'organization'), '') IS NOT NULL
           ),
           c AS (SELECT n.*, platform.normalize_label(n.nom) AS cle FROM n)
           SELECT (SELECT c2.nom FROM c c2 WHERE c2.cle = c.cle
                    GROUP BY c2.nom ORDER BY count(*) DESC, c2.nom LIMIT 1) AS "name!",
                  count(DISTINCT c.person_id)          AS "persons!",
                  count(*)                             AS "registrations!",
                  count(*) FILTER (WHERE c.present)    AS "present!"
             FROM c
            GROUP BY c.cle
            ORDER BY count(DISTINCT c.person_id) DESC, count(*) DESC, c.cle
            LIMIT $2"#,
        session_ids,
        limite
    )
    .fetch_all(conn)
    .await?;

    Ok(lignes)
}

/// Questions du public visibles, posées pour la séance.
pub async fn questions(conn: &mut PgConnection, session_id: Uuid) -> Result<i64> {
    let total = sqlx::query_scalar!(
        r#"SELECT count(*) AS "total!" FROM programme.session_questions
            WHERE session_id = $1 AND is_visible"#,
        session_id
    )
    .fetch_one(conn)
    .await?;

    Ok(total)
}

/// Taxonomie de chaque question de profil (`options ->> 'taxonomy'`), sur les
/// formulaires des séances : même choix de formulaire que
/// `analytics.webinar_profile`.
pub async fn taxonomies_des_champs(
    conn: &mut PgConnection,
    session_ids: &[Uuid],
) -> Result<Vec<(String, String)>> {
    let lignes = sqlx::query!(
        r#"SELECT DISTINCT ON (f.code) f.code AS "champ!", f.options ->> 'taxonomy' AS "taxonomie!"
             FROM programme.sessions s
             JOIN programme.registration_form_fields f
               ON f.form_id = COALESCE(s.registration_form_id,
                                       (SELECT d.id FROM programme.registration_forms d
                                         WHERE d.is_default AND d.event_id IS NULL))
            WHERE s.id = ANY($1) AND f.options ? 'taxonomy'
            ORDER BY f.code, f.sort_order"#,
        session_ids
    )
    .fetch_all(conn)
    .await?;

    Ok(lignes.into_iter().map(|l| (l.champ, l.taxonomie)).collect())
}

/// L'édition d'une activité **publiée** ; `None` pour une inconnue ou une non
/// publiée, indiscernables comme sur la page publique.
pub async fn edition_dune_activite_publiee(
    conn: &mut PgConnection,
    session_id: Uuid,
) -> Result<Option<Uuid>> {
    let event_id = sqlx::query_scalar!(
        r#"SELECT event_id FROM programme.sessions WHERE id = $1 AND published_at IS NOT NULL"#,
        session_id
    )
    .fetch_optional(conn)
    .await?;
    Ok(event_id)
}

/// Une activité du programme public, pour l'écran d'audience.
pub struct ActivitePublique {
    pub id: Uuid,
    pub slug: String,
    pub title: serde_json::Value,
    pub organization_name: Option<String>,
    pub starts_at: OffsetDateTime,
    pub timezone: String,
    pub status: String,
}

/// Toutes les activités publiées d'une édition : seules elles ont une page.
pub async fn activites_publiques(
    conn: &mut PgConnection,
    event_id: Uuid,
) -> Result<Vec<ActivitePublique>> {
    let lignes = sqlx::query!(
        r#"SELECT v.id AS "id!", v.slug::text AS "slug!", v.title AS "title!",
                  v.organization_name, v.starts_at AS "starts_at!",
                  v.timezone::text AS "timezone!", v.status::text AS "status!"
             FROM programme.v_public_schedule v
            WHERE v.event_id = $1
            ORDER BY v.starts_at, v.id"#,
        event_id
    )
    .fetch_all(conn)
    .await?;
    Ok(lignes
        .into_iter()
        .map(|l| ActivitePublique {
            id: l.id,
            slug: l.slug,
            title: l.title,
            organization_name: l.organization_name,
            starts_at: l.starts_at,
            timezone: l.timezone,
            status: l.status,
        })
        .collect())
}

/// Une journée spéciale (ou un fil) de l'édition et les activités que l'équipe
/// y a rattachées. Jamais déduit des dates (règle métier n° 7).
pub struct JourneeSpeciale {
    pub id: Uuid,
    pub title: serde_json::Value,
    pub color_hex: Option<String>,
    pub session_ids: Vec<Uuid>,
}

pub async fn journees_speciales(
    conn: &mut PgConnection,
    event_id: Uuid,
) -> Result<Vec<JourneeSpeciale>> {
    let lignes = sqlx::query!(
        r#"SELECT t.id, t.title AS "title!: serde_json::Value", t.color_hex,
                  coalesce(array_agg(st.session_id) FILTER (WHERE st.session_id IS NOT NULL), '{}') AS "session_ids!"
             FROM event.programme_tracks t
             LEFT JOIN programme.session_tracks st ON st.track_id = t.id
            WHERE t.event_id = $1
            GROUP BY t.id
            ORDER BY t.sort_order, t.starts_on NULLS LAST, t.id"#,
        event_id
    )
    .fetch_all(conn)
    .await?;
    Ok(lignes
        .into_iter()
        .map(|l| JourneeSpeciale {
            id: l.id,
            title: l.title,
            color_hex: l.color_hex,
            session_ids: l.session_ids,
        })
        .collect())
}
