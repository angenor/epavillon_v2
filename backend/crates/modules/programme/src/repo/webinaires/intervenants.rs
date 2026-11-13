//! Les panélistes d'une séance de webinaire (`programme.session_speakers`,
//! origine `regie`). La fonction est une colonne texte (`job_title_snapshot`) :
//! elle voyage en `{fr}` et s'écrit depuis son français.

use kernel::error::Result;
use serde_json::Value;
use sqlx::postgres::PgConnection;
use sqlx::PgExecutor;
use uuid::Uuid;

/// `WebinarSpeaker[]` des séances données, dans l'ordre réglé.
pub async fn des_seances<'e>(
    executor: impl PgExecutor<'e>,
    seances: &[Uuid],
) -> Result<Vec<Value>> {
    let lignes = sqlx::query_scalar!(
        r#"SELECT jsonb_build_object(
               'session_id', sp.session_id,
               'speaker_id', sp.id,
               'person_id', sp.person_id,
               'display_name', COALESCE(p.display_name, btrim(sp.first_name || ' ' || sp.last_name)),
               'position', CASE WHEN sp.job_title_snapshot IS NOT NULL
                                THEN jsonb_build_object('fr', sp.job_title_snapshot) END,
               'organization_name', sp.organization_snapshot,
               'country_name', c.name,
               'biography', sp.bio,
               'photo', COALESCE(media.attached_image('programme', 'session_speakers', sp.id, 'avatar'),
                                 media.attached_image('identity', 'people', sp.person_id, 'avatar')),
               'role', sp.role,
               'sort_order', sp.sort_order,
               'link_state', CASE
                   WHEN w.provider <> 'zoom' THEN 'not_applicable'
                   WHEN EXISTS (SELECT 1 FROM live.meeting_participants mp
                                  JOIN live.meetings m ON m.id = mp.meeting_id
                                 WHERE m.session_id = sp.session_id AND mp.person_id = sp.person_id
                                   AND mp.role = 'panelist' AND mp.personal_join_url IS NOT NULL)
                        THEN 'sent'
                   ELSE 'pending' END,
               'other_sessions', COALESCE((SELECT jsonb_agg(jsonb_build_object(
                                     'session_id', o.id, 'starts_at', o.starts_at, 'webinar_title', oe.title)
                                     ORDER BY o.starts_at)
                                   FROM programme.session_speakers osp
                                   JOIN programme.sessions o ON o.id = osp.session_id
                                   JOIN event.events oe ON oe.id = o.event_id
                                  WHERE osp.id <> sp.id AND o.status <> 'cancelled'
                                    AND event.is_webinar(o.event_id)
                                    AND (osp.person_id = sp.person_id
                                         OR (sp.person_id IS NULL AND osp.person_id IS NULL
                                             AND lower(osp.first_name) = lower(sp.first_name)
                                             AND lower(osp.last_name) = lower(sp.last_name)))),
                                 '[]'::jsonb)) AS "ligne!"
             FROM programme.session_speakers sp
             JOIN programme.sessions s ON s.id = sp.session_id
             JOIN event.webinar_settings w ON w.event_id = s.event_id
             LEFT JOIN identity.people p ON p.id = sp.person_id
             LEFT JOIN reference.countries c ON c.id = sp.country_id
            WHERE sp.session_id = ANY ($1)
            ORDER BY sp.session_id, sp.sort_order, sp.created_at"#,
        seances
    )
    .fetch_all(executor)
    .await?;
    Ok(lignes)
}

/// `WebinarSpeakerGroup[]` : les séances non annulées d'un webinaire, sans leurs panélistes.
pub async fn groupes<'e>(executor: impl PgExecutor<'e>, event_id: Uuid) -> Result<Vec<Value>> {
    let lignes = sqlx::query_scalar!(
        r#"SELECT jsonb_build_object(
               'session_id', s.id, 'starts_at', s.starts_at,
               'title', CASE WHEN s.published_at IS NULL AND s.title::jsonb = e.title::jsonb
                             THEN NULL ELSE s.title END,
               'provider', w.provider) AS "ligne!"
             FROM programme.sessions s
             JOIN event.events e ON e.id = s.event_id
             JOIN event.webinar_settings w ON w.event_id = s.event_id
            WHERE s.event_id = $1 AND s.status <> 'cancelled'
            ORDER BY s.starts_at"#,
        event_id
    )
    .fetch_all(executor)
    .await?;
    Ok(lignes)
}

/// Les personnes déjà invitées dans un webinaire, la plus récente apparition
/// de chacune ; `candidate_id` est cette ligne, recopiée à l'ajout.
pub async fn candidats<'e>(executor: impl PgExecutor<'e>, q: &str) -> Result<Vec<Value>> {
    let lignes = sqlx::query_scalar!(
        r#"WITH vues AS (
               SELECT DISTINCT ON (COALESCE(sp.person_id::text,
                                            lower(sp.first_name || ' ' || sp.last_name)))
                      sp.*, s.starts_at, e.title AS webinaire,
                      COALESCE(p.display_name, btrim(sp.first_name || ' ' || sp.last_name)) AS nom
                 FROM programme.session_speakers sp
                 JOIN programme.sessions s ON s.id = sp.session_id
                 JOIN event.events e ON e.id = s.event_id
                 LEFT JOIN identity.people p ON p.id = sp.person_id
                WHERE event.is_webinar(s.event_id)
                ORDER BY COALESCE(sp.person_id::text, lower(sp.first_name || ' ' || sp.last_name)),
                         s.starts_at DESC
           )
           SELECT jsonb_build_object(
                      'candidate_id', v.id,
                      'display_name', v.nom,
                      'position', CASE WHEN v.job_title_snapshot IS NOT NULL
                                       THEN jsonb_build_object('fr', v.job_title_snapshot) END,
                      'organization_name', v.organization_snapshot,
                      'country_name', c.name,
                      'photo', COALESCE(media.attached_image('programme', 'session_speakers', v.id, 'avatar'),
                                        media.attached_image('identity', 'people', v.person_id, 'avatar')),
                      'last_seen', jsonb_build_object('webinar_title', v.webinaire, 'starts_at', v.starts_at)
                  ) AS "ligne!"
             FROM vues v
             LEFT JOIN reference.countries c ON c.id = v.country_id
            WHERE $1 = '' OR platform.immutable_unaccent(lower(v.nom || ' ' || COALESCE(v.organization_snapshot, '')))
                             LIKE '%' || platform.immutable_unaccent(lower($1)) || '%'
            ORDER BY v.starts_at DESC
            LIMIT 20"#,
        q
    )
    .fetch_all(executor)
    .await?;
    Ok(lignes)
}

pub struct Nouveau<'a> {
    pub prenom: &'a str,
    pub nom: &'a str,
    pub fonction: Option<&'a str>,
    pub organisation: Option<&'a str>,
    pub pays: Option<&'a str>,
    pub bio: Option<&'a Value>,
    pub role: &'a str,
}

pub async fn ajouter_nouveau(
    conn: &mut PgConnection,
    session_id: Uuid,
    n: &Nouveau<'_>,
) -> Result<Uuid> {
    let id = sqlx::query_scalar!(
        r#"INSERT INTO programme.session_speakers
               (session_id, first_name, last_name, job_title_snapshot, organization_snapshot,
                country_id, bio, role, sort_order, source, confirmed_at)
           VALUES ($1, btrim($2), btrim($3), $4, $5,
                   (SELECT c.id FROM reference.countries c WHERE c.iso2 = upper($6)),
                   $7::jsonb, $8::text::programme.speaker_role,
                   COALESCE((SELECT max(sort_order) + 1 FROM programme.session_speakers
                              WHERE session_id = $1), 0),
                   'regie', now())
           RETURNING id"#,
        session_id,
        n.prenom,
        n.nom,
        n.fonction,
        n.organisation,
        n.pays,
        n.bio,
        n.role
    )
    .fetch_one(conn)
    .await?;
    Ok(id)
}

/// Recopie une ligne d'une autre séance. `None` : candidat inconnu.
pub async fn ajouter_existant(
    conn: &mut PgConnection,
    session_id: Uuid,
    candidat: Uuid,
    role: &str,
) -> Result<Option<Uuid>> {
    let id = sqlx::query_scalar!(
        r#"INSERT INTO programme.session_speakers
               (session_id, person_id, civility, first_name, last_name, job_title_snapshot,
                organization_snapshot, country_id, bio, role, sort_order, source, confirmed_at)
           SELECT $1, c.person_id, c.civility, c.first_name, c.last_name, c.job_title_snapshot,
                  c.organization_snapshot, c.country_id, c.bio, $3::text::programme.speaker_role,
                  COALESCE((SELECT max(sort_order) + 1 FROM programme.session_speakers
                             WHERE session_id = $1), 0),
                  'regie', now()
             FROM programme.session_speakers c
            WHERE c.id = $2
           RETURNING id"#,
        session_id,
        candidat,
        role
    )
    .fetch_optional(conn)
    .await?;
    Ok(id)
}

pub struct Modification<'a> {
    pub role: Option<&'a str>,
    pub poser_fonction: bool,
    pub fonction: Option<&'a str>,
    pub poser_organisation: bool,
    pub organisation: Option<&'a str>,
    pub poser_bio: bool,
    pub bio: Option<&'a Value>,
}

/// Faux : panéliste inconnu dans cette séance.
pub async fn modifier(
    conn: &mut PgConnection,
    session_id: Uuid,
    speaker_id: Uuid,
    m: &Modification<'_>,
) -> Result<bool> {
    let n = sqlx::query!(
        r#"UPDATE programme.session_speakers
              SET role = COALESCE($3::text::programme.speaker_role, role),
                  job_title_snapshot = CASE WHEN $4 THEN $5 ELSE job_title_snapshot END,
                  organization_snapshot = CASE WHEN $6 THEN $7 ELSE organization_snapshot END,
                  bio = CASE WHEN $8 THEN $9::jsonb ELSE bio::jsonb END
            WHERE id = $2 AND session_id = $1"#,
        session_id,
        speaker_id,
        m.role,
        m.poser_fonction,
        m.fonction,
        m.poser_organisation,
        m.organisation,
        m.poser_bio,
        m.bio
    )
    .execute(conn)
    .await?
    .rows_affected();
    Ok(n > 0)
}

pub async fn retirer(conn: &mut PgConnection, session_id: Uuid, speaker_id: Uuid) -> Result<bool> {
    let n = sqlx::query!(
        "DELETE FROM programme.session_speakers WHERE id = $2 AND session_id = $1",
        session_id,
        speaker_id
    )
    .execute(conn)
    .await?
    .rows_affected();
    Ok(n > 0)
}

/// L'ordre reçu ; les lignes absentes de la liste passent après, dans leur ordre.
pub async fn ordonner(conn: &mut PgConnection, session_id: Uuid, ids: &[Uuid]) -> Result<()> {
    sqlx::query!(
        r#"UPDATE programme.session_speakers sp
              SET sort_order = o.rang
             FROM (SELECT x.id, (row_number() OVER (
                          ORDER BY COALESCE(array_position($2::uuid[], x.id), 32000), x.sort_order, x.created_at) - 1
                      )::smallint AS rang
                     FROM programme.session_speakers x WHERE x.session_id = $1) o
            WHERE sp.id = o.id"#,
        session_id,
        ids
    )
    .execute(conn)
    .await?;
    Ok(())
}
