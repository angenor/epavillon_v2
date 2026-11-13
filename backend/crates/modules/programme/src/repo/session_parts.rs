//! Ce qui accompagne une séance — intervenants, organisations, journées
//! spéciales.
//!
//! # La ligne du porteur n'est JAMAIS écrite ici
//!
//! `tg_sessions_sync_lead_organization()` la pose et la déplace, exactement
//! comme sur les propositions. Ce fichier ne recopie que les **co-organisations**
//! — co-organisateurs, partenaires, soutiens : écrire la ligne du porteur à son
//! tour ne produirait rien de plus, et ferait croire à la relecture que le
//! service en décide.

use kernel::error::Result;
use sqlx::postgres::PgConnection;
use sqlx::PgExecutor;
use uuid::Uuid;

use crate::domain::ids::SessionId;

/// Recopier les intervenants du dossier sur la séance.
///
/// **Recopiés, puis modifiables** : les intervenants annoncés dans le dossier ne
/// sont pas toujours ceux du jour, et c'est ce que le modèle prévoit. La
/// modification appartient à un écran qui n'existe pas encore ; la recopie, elle,
/// est ce qui donne au planificateur son décompte d'intervenants.
///
/// Un intervenant sans personne (D16) échappe au `ON CONFLICT` : deux `NULL` ne
/// se heurtent pas. Le `NOT EXISTS` le tient à une ligne par nom et rôle, faute
/// de quoi une seconde recopie le doublerait. Dans une séance commune, la ligne
/// est rangée sous son dossier.
pub async fn recopier_les_intervenants(
    conn: &mut PgConnection,
    proposal_id: Uuid,
    session_id: Uuid,
) -> Result<u64> {
    let poses = sqlx::query!(
        "INSERT INTO programme.session_speakers
             (session_id, person_id, role, job_title_snapshot,
              organization_snapshot, bio, confirmed_at, sort_order,
              civility, first_name, last_name, proposal_id)
         SELECT $2, s.person_id, s.role, s.job_title_snapshot,
                s.organization_snapshot, s.bio, s.confirmed_at, s.sort_order,
                s.civility, s.first_name, s.last_name,
                CASE WHEN EXISTS (SELECT 1 FROM programme.session_proposals sp
                                   WHERE sp.session_id = $2 AND sp.proposal_id = $1)
                     THEN $1::uuid END
           FROM programme.proposal_speakers s
          WHERE s.proposal_id = $1
            AND (s.person_id IS NOT NULL OR NOT EXISTS (
                SELECT 1 FROM programme.session_speakers d
                 WHERE d.session_id = $2 AND d.person_id IS NULL AND d.role = s.role
                   AND d.first_name = s.first_name AND d.last_name = s.last_name))
         ON CONFLICT (session_id, person_id, role) DO NOTHING",
        proposal_id,
        session_id
    )
    .execute(conn)
    .await?
    .rows_affected();

    Ok(poses)
}

/// Tenir les intervenants des séances d'un dossier à jour sur le dossier (31/10).
///
/// Arbitrage du commanditaire : ce que l'organisation corrige dans son dossier
/// ou depuis l'éditeur de l'image passe aussitôt sur la page de l'activité. Un
/// intervenant se reconnaît par personne et rôle, ou par nom et rôle sans
/// personne (D16) : reconnu, il garde sa ligne et sa présence notée ; retiré du
/// dossier, il quitte la séance ; nouveau, il y entre. Une séance annulée garde
/// ce qu'elle avait. Une séance commune suit chacun de ses dossiers, ligne par
/// ligne rangée sous lui. Un intervenant posé pendant l'événement (régie, lien
/// d'inscription, 08/11) n'est pas du dossier : la resynchronisation ne le
/// retire pas.
pub async fn resynchroniser_les_intervenants(
    conn: &mut PgConnection,
    proposal_id: Uuid,
) -> Result<()> {
    sqlx::query!(
        "DELETE FROM programme.session_speakers d
          USING programme.sessions s
          WHERE d.session_id = s.id AND (s.proposal_id = $1 OR d.proposal_id = $1)
            AND s.status <> 'cancelled'
            AND d.source = 'dossier'
            AND NOT EXISTS (
                SELECT 1 FROM programme.proposal_speakers p
                 WHERE p.proposal_id = $1 AND p.role = d.role
                   AND (p.person_id = d.person_id
                        OR (p.person_id IS NULL AND d.person_id IS NULL
                            AND p.first_name = d.first_name AND p.last_name = d.last_name)))",
        proposal_id
    )
    .execute(&mut *conn)
    .await?;

    sqlx::query!(
        "UPDATE programme.session_speakers d
            SET job_title_snapshot = p.job_title_snapshot,
                organization_snapshot = p.organization_snapshot,
                bio = p.bio,
                confirmed_at = p.confirmed_at,
                sort_order = p.sort_order,
                civility = p.civility
           FROM programme.proposal_speakers p, programme.sessions s
          WHERE d.session_id = s.id AND (s.proposal_id = $1 OR d.proposal_id = $1)
            AND s.status <> 'cancelled'
            AND p.proposal_id = $1 AND p.role = d.role
            AND (p.person_id = d.person_id
                 OR (p.person_id IS NULL AND d.person_id IS NULL
                     AND p.first_name = d.first_name AND p.last_name = d.last_name))",
        proposal_id
    )
    .execute(&mut *conn)
    .await?;

    let seances = sqlx::query_scalar!(
        "SELECT s.id FROM programme.sessions s
          WHERE s.status <> 'cancelled'
            AND (s.proposal_id = $1 OR EXISTS (
                SELECT 1 FROM programme.session_proposals sp
                 WHERE sp.session_id = s.id AND sp.proposal_id = $1))",
        proposal_id
    )
    .fetch_all(&mut *conn)
    .await?;
    for seance in seances {
        recopier_les_intervenants(conn, proposal_id, seance).await?;
    }
    Ok(())
}

/// Recopier les co-organisations — **tout sauf le porteur**.
pub async fn recopier_les_coorganisations(
    conn: &mut PgConnection,
    proposal_id: Uuid,
    session_id: Uuid,
) -> Result<u64> {
    let poses = sqlx::query!(
        "INSERT INTO programme.session_organizations
             (session_id, organization_id, role, sort_order, proposal_id)
         SELECT $2, o.organization_id, o.role, o.sort_order,
                CASE WHEN EXISTS (SELECT 1 FROM programme.session_proposals sp
                                   WHERE sp.session_id = $2 AND sp.proposal_id = $1)
                     THEN $1::uuid END
           FROM programme.proposal_organizations o
          WHERE o.proposal_id = $1 AND o.role <> 'lead'
         ON CONFLICT (session_id, organization_id) DO NOTHING",
        proposal_id,
        session_id
    )
    .execute(conn)
    .await?
    .rows_affected();

    Ok(poses)
}

// -----------------------------------------------------------------------------
// Les lectures de la fiche d'une séance
// -----------------------------------------------------------------------------

/// Les intervenants d'une séance — `SessionSpeaker[]`.
pub async fn intervenants<'e>(
    executor: impl PgExecutor<'e>,
    session_id: SessionId,
) -> Result<Vec<serde_json::Value>> {
    let lignes = sqlx::query_scalar!(
        r#"SELECT to_jsonb(s) AS "ligne!"
             FROM programme.session_speakers s
            WHERE s.session_id = $1
            ORDER BY s.sort_order, s.created_at"#,
        session_id.as_uuid()
    )
    .fetch_all(executor)
    .await?;

    Ok(lignes)
}

/// Les organisations d'une séance — `SessionOrganization[]`, porteur compris.
pub async fn organisations<'e>(
    executor: impl PgExecutor<'e>,
    session_id: SessionId,
) -> Result<Vec<serde_json::Value>> {
    let lignes = sqlx::query_scalar!(
        r#"SELECT to_jsonb(o) AS "ligne!"
             FROM programme.session_organizations o
            WHERE o.session_id = $1
            ORDER BY o.role = 'lead' DESC, o.sort_order"#,
        session_id.as_uuid()
    )
    .fetch_all(executor)
    .await?;

    Ok(lignes)
}

/// Les intervenants d'une séance **publiée**, pour le public —
/// `PublicSessionSpeaker[]`.
///
/// Composé champ par champ, jamais `to_jsonb` : une colonne ajoutée à la table
/// ou à `identity.people` deviendrait publique sans que personne l'ait décidé.
/// Ni `person_id`, ni `confirmed_at`, ni `attended` (décision du 26/09). La
/// photo, `avatar`, est celle que l'organisation a posée sur la ligne du
/// dossier, à défaut l'image de profil de la personne ; un intervenant sans
/// personne (D16) prend son nom de la ligne.
pub async fn intervenants_publics<'e>(
    executor: impl PgExecutor<'e>,
    session_id: SessionId,
) -> Result<Vec<serde_json::Value>> {
    intervenants_publics_de(executor, &[session_id.as_uuid()]).await
}

/// Les mêmes, pour plusieurs séances d'un coup (le déroulé d'un fil), groupés
/// par séance.
pub async fn intervenants_publics_de<'e>(
    executor: impl PgExecutor<'e>,
    seances: &[Uuid],
) -> Result<Vec<serde_json::Value>> {
    let lignes = sqlx::query_scalar!(
        r#"SELECT jsonb_build_object(
                      'id', s.id,
                      'session_id', s.session_id,
                      'proposal_id', s.proposal_id,
                      'role', s.role,
                      'job_title_snapshot', s.job_title_snapshot,
                      'organization_snapshot', s.organization_snapshot,
                      'bio', s.bio,
                      'sort_order', s.sort_order,
                      'created_at', s.created_at,
                      'display_name', COALESCE(p.display_name,
                                               btrim(s.first_name || ' ' || s.last_name)),
                      'avatar', COALESCE(
                                    media.attached_image('programme', 'session_speakers', s.id, 'avatar'),
                                    (SELECT media.attached_image('programme', 'proposal_speakers', d.id, 'avatar')
                                       FROM programme.sessions se
                                       JOIN programme.proposal_speakers d
                                         ON d.proposal_id = COALESCE(s.proposal_id, se.proposal_id)
                                      WHERE se.id = s.session_id AND d.role = s.role
                                        AND (d.person_id = s.person_id
                                             OR (d.person_id IS NULL AND s.person_id IS NULL
                                                 AND d.first_name = s.first_name
                                                 AND d.last_name = s.last_name))
                                      LIMIT 1),
                                    media.attached_image('identity', 'people', p.id, 'avatar'))) AS "ligne!"
             FROM programme.session_speakers s
             LEFT JOIN identity.people p ON p.id = s.person_id
            WHERE s.session_id = ANY($1) AND s.is_listed
            ORDER BY s.session_id, s.sort_order, s.created_at"#,
        seances
    )
    .fetch_all(executor)
    .await?;

    Ok(lignes)
}

/// Les organisations d'une séance **publiée**, pour le public, avec nom, sigle,
/// pays et logo : ce que `v_public_schedule` montre déjà du porteur.
pub async fn organisations_publiques<'e>(
    executor: impl PgExecutor<'e>,
    session_id: SessionId,
) -> Result<Vec<serde_json::Value>> {
    organisations_publiques_de(executor, &[session_id.as_uuid()]).await
}

/// Les mêmes, pour plusieurs séances d'un coup, groupées par séance.
pub async fn organisations_publiques_de<'e>(
    executor: impl PgExecutor<'e>,
    seances: &[Uuid],
) -> Result<Vec<serde_json::Value>> {
    let lignes = sqlx::query_scalar!(
        r#"SELECT jsonb_build_object(
                      'session_id', so.session_id,
                      'organization_id', so.organization_id,
                      'proposal_id', so.proposal_id,
                      'role', so.role,
                      'sort_order', so.sort_order,
                      'added_at', so.added_at,
                      'name', o.legal_name,
                      'acronym', o.acronym,
                      'acronym_well_known', o.acronym_well_known,
                      'country_code', c.iso2,
                      'country', c.name,
                      'logo', media.attached_image('org', 'organizations', o.id, 'logo')) AS "ligne!"
             FROM programme.session_organizations so
             JOIN org.organizations o ON o.id = so.organization_id
             LEFT JOIN reference.countries c ON c.id = o.country_id
            WHERE so.session_id = ANY($1)
            ORDER BY so.session_id, so.role = 'lead' DESC, so.sort_order"#,
        seances
    )
    .fetch_all(executor)
    .await?;

    Ok(lignes)
}

/// La galerie d'une séance **publiée**, pour le public (D7) : `AttachedImage[]`
/// dans l'ordre réglé par l'équipe. `media.attached_images()` ne rend que les
/// photos prêtes et publiques ; tableau vide sans photo.
pub async fn galerie_publique<'e>(
    executor: impl PgExecutor<'e>,
    session_id: SessionId,
) -> Result<Vec<serde_json::Value>> {
    let galerie = sqlx::query_scalar!(
        r#"SELECT media.attached_images('programme', 'sessions', $1, 'gallery') AS "galerie!""#,
        session_id.as_uuid()
    )
    .fetch_one(executor)
    .await?;

    Ok(match galerie {
        serde_json::Value::Array(photos) => photos,
        _ => Vec::new(),
    })
}

/// Les rattachements d'une séance — `SessionTrack[]`.
pub async fn fils<'e>(
    executor: impl PgExecutor<'e>,
    session_id: SessionId,
) -> Result<Vec<serde_json::Value>> {
    let lignes = sqlx::query_scalar!(
        r#"SELECT to_jsonb(t) AS "ligne!"
             FROM programme.session_tracks t
            WHERE t.session_id = $1
            ORDER BY t.sort_order, t.added_at"#,
        session_id.as_uuid()
    )
    .fetch_all(executor)
    .await?;

    Ok(lignes)
}

/// **Remplacer** la liste des rattachements d'une séance.
///
/// Le geste est un remplacement et non un ajout : l'écran envoie la liste
/// entière, et un fil retiré doit disparaître. L'acteur vient de la session
/// appelante — le contrat du front envoie encore un identifiant de personne, et
/// il est ignoré comme partout ailleurs.
///
/// Le refus d'un fil d'une autre édition appartient au déclencheur
/// `tg_check_session_track_event()` : le service le **traduit**, il ne le rejoue
/// pas.
pub async fn remplacer_les_fils(
    conn: &mut PgConnection,
    session_id: SessionId,
    fils: &[Uuid],
    acteur: Option<Uuid>,
) -> std::result::Result<(), sqlx::Error> {
    sqlx::query!(
        "DELETE FROM programme.session_tracks
          WHERE session_id = $1 AND NOT (track_id = ANY($2))",
        session_id.as_uuid(),
        fils
    )
    .execute(&mut *conn)
    .await?;

    if fils.is_empty() {
        return Ok(());
    }

    sqlx::query!(
        // `sort_order` est le rang de l'activité DANS LA PAGE DU FIL, pas celui du
        // fil dans la liste de la séance : un rattachement conservé garde son
        // rang et sa partie, un nouveau prend la fin de la liste du fil.
        "INSERT INTO programme.session_tracks (session_id, track_id, sort_order, added_by)
         SELECT $1, f.track_id,
                COALESCE((SELECT max(st.sort_order) FROM programme.session_tracks st
                           WHERE st.track_id = f.track_id), 0) + 1,
                $3
           FROM unnest($2::uuid[]) AS f(track_id)
         ON CONFLICT (session_id, track_id) DO NOTHING",
        session_id.as_uuid(),
        fils,
        acteur
    )
    .execute(conn)
    .await?;

    Ok(())
}

/// Les identifiants des fils d'une séance — ce que `PlannerSession.track_ids`
/// porte.
pub async fn identifiants_de_fils<'e>(
    executor: impl PgExecutor<'e>,
    session_id: SessionId,
) -> Result<Vec<Uuid>> {
    let ids = sqlx::query_scalar!(
        "SELECT track_id FROM programme.session_tracks
          WHERE session_id = $1 ORDER BY sort_order",
        session_id.as_uuid()
    )
    .fetch_all(executor)
    .await?;

    Ok(ids)
}
