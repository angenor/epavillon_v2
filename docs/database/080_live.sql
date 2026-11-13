-- =============================================================================
-- ePavillon v2 — 080_live.sql
-- Module Direct : réunions de visioconférence, diffusions en direct (YouTube),
-- synchronisation des participants chez le fournisseur, journal des webhooks,
-- messages d'incident affichés aux téléspectateurs.
--
-- Dépend de : 000, 010, 020, 030 (identity), 040 (org), 050 (media), 060 (event),
--             070 et la seconde partie du module Programmation, qui fournit
--             programme.sessions et programme.registrations.
--
-- CE QUE LA V1 FAISAIT ET QUI EST CORRIGÉ ICI
--
--   D1. MONO-FOURNISSEUR. `public.zoom_meetings` portait Zoom dans son nom, dans
--       ses colonnes (`meeting_id`, `start_url`, `password`, `host_email`) et
--       dans la FK `activities.zoom_meeting_id`. Teams était déjà utilisé en
--       parallèle, hors base, via un lien collé à la main. Ici, une réunion est
--       décrite indépendamment du fournisseur : `provider` + `external_id` +
--       `provider_payload` (réponse brute de l'API). Ajouter Teams, Jitsi ou un
--       fournisseur interne ne demande aucune migration de schéma.
--
--   D2. ÉCHECS DE SYNCHRONISATION SILENCIEUX. L'inscription d'un participant
--       chez Zoom se faisait dans la même requête que l'inscription en base :
--       une panne réseau, un quota d'API ou un blocage WAF perdait l'inscrit.
--       La v1 avait dû greffer en urgence `fallback_payload` / `fallback_error`
--       / `recovered_at` sur `activity_registrations` (feature 005), c'est-à-dire
--       un état de synchronisation technique au milieu d'une table métier.
--       Ici, l'inscription plateforme n'échoue JAMAIS pour une raison externe :
--       elle crée une ligne `live.meeting_participants` en `pending`, un travail
--       est déposé dans `platform.jobs`, et le statut, le nombre de tentatives,
--       la dernière erreur et le rattrapage sont des colonnes de premier ordre.
--
--   D3. SECRETS EN CLAIR. `password` et `start_url` (qui vaut authentification
--       hôte : quiconque possède l'URL démarre la réunion en tant qu'animateur)
--       étaient stockés en clair et remontaient dans les réponses de l'API via
--       `SELECT *`. Ici, la frontière est explicite : les secrets sont chiffrés
--       côté application (bytea), les champs diffusables sont séparés, et la vue
--       `live.meetings_public` est le seul contrat exposable au front.
--
--   D4. WEBHOOKS NON JOURNALISÉS. Aucune trace des notifications Zoom reçues :
--       un webhook manqué pendant un redéploiement était définitivement perdu,
--       et un webhook rejoué par Zoom était appliqué deux fois. Ici, tout
--       webhook entrant est écrit avant traitement, dédoublonné sur
--       l'identifiant d'événement du fournisseur, et rejouable à la demande.
--
--   D5. INCIDENTS À PORTÉE FIGÉE. `incident_messages` exigeait un `event_id`,
--       acceptait éventuellement une `organization_id` et une `day_date` (une
--       date libre, non reliée aux journées de l'événement), dupliquait le texte
--       en `message_fr` / `message_en`, et n'avait qu'un booléen `is_active`
--       basculé à la main — donc oublié allumé après l'incident. Ici : portée
--       générique (global, événement, journée, session, organisation), message
--       en `platform.i18n_text`, fenêtre d'affichage bornée dans le temps, et
--       publication/dépublication horodatées et attribuées.
--
-- LE DIRECT D'UNE SÉANCE SUIT SA RÉUNION ZOOM (décidé le 31/10/2026, § 2 bis)
--
--   Le site lit « en direct » dans `programme.sessions.status = 'live'`, que
--   rien n'écrivait : le webhook `meeting.started` ne touchait que
--   `live.meetings`. Deux voies : faire lire au site l'état de la réunion, ou
--   reporter cet état sur la séance. La seconde est retenue : le statut de la
--   séance est déjà lu par le programme public, l'accueil, la page d'une
--   journée et l'outbox (`programme.session.live`), et un second « en direct »
--   calculé à côté finirait par contredire le premier.
--
--   `live` n'écrit pas dans `programme` : la base émet `live.meeting.started`
--   et `live.meeting.ended` (déclencheur de `live.meetings`), et le module
--   Programmation les consomme. Ses règles, tenues par le consommateur :
--   - démarrage : `scheduled` ou `completed` (réunion relancée) → `live` ;
--   - fin : `live` → `completed`, rien d'autre ;
--   - une séance annulée, reportée ou non programmée ne bouge jamais ;
--   - une séance sans réunion garde son statut : le site affiche alors son
--     état temporel (« en cours »), jamais « en direct ».
--   Une RÉPÉTITION n'allume rien : une réunion démarrée plus d'un quart d'heure
--   avant le début prévu n'est annoncée qu'à début − 15 min, si elle tourne
--   encore (travail `live.announce_meeting_start`). Seule borne horaire du
--   direct, et elle ne ferme rien : la salle reste joignable à toute heure.
--
-- LE DIRECT D'UNE JOURNÉE (décidé le 02/11/2026)
--
--   Une journée spéciale, et l'atelier préparatoire, se suivent avec une seule
--   réunion pour toute la journée, moments compris (075 § 4 bis). La réunion se
--   rattache alors au fil (`track_id`) et non à une séance : une réunion porte
--   l'une ou l'autre, jamais les deux. Les activités de la journée
--   (`programme.day_track_of()`) n'ont plus de réunion propre : leur
--   « Rejoindre » et le lien d'animateur de la régie mènent à celle de la
--   journée, et l'inscrit a une seule place Zoom, celle de son inscription à
--   la journée (`meeting_participants.track_registration_id`).
--
--   Le démarrage de la réunion d'une journée n'allume AUCUNE activité : son
--   annonce porte `session_id` nul, que la Programmation ignore. L'état « en
--   direct » reste par activité, posé par la régie, et la règle n° 4 (un seul
--   direct à la fois) s'y applique toujours.
-- =============================================================================

-- -----------------------------------------------------------------------------
-- 1. Vocabulaires
--
-- Les ENUM ci-dessous décrivent des ensembles fermés : chaque valeur de
-- `provider` correspond à un adaptateur écrit dans l'API (client OAuth, format
-- de webhook, appel d'inscription) — en ajouter une sans coder l'adaptateur n'a
-- aucun sens. Les statuts sont des machines à états. En revanche la NATURE d'un
-- incident (panne, retard, annulation…) est un vocabulaire ouvert : il vit dans
-- reference.taxonomy_terms, amorcé en fin de fichier.
-- -----------------------------------------------------------------------------
CREATE TYPE live.meeting_provider AS ENUM ('zoom', 'teams', 'jitsi', 'webex', 'custom');

CREATE TYPE live.meeting_status AS ENUM (
    'draft',        -- créée en base, pas encore poussée chez le fournisseur
    'scheduled',    -- existe chez le fournisseur, à venir
    'started',      -- en cours (webhook meeting.started)
    'ended',        -- terminée (webhook meeting.ended)
    'cancelled',    -- annulée volontairement
    'failed'        -- création impossible chez le fournisseur après tous les essais
);

-- Machine à états de la synchronisation avec l'API du fournisseur. Partagée par
-- la réunion elle-même et par chacun de ses participants.
CREATE TYPE live.sync_status AS ENUM (
    'not_required', -- réunion saisie à la main (lien Teams collé) : rien à appeler
    'pending',      -- en file d'attente
    'in_progress',  -- un worker a pris le travail
    'synced',       -- accepté par le fournisseur
    'failed',       -- en échec, sera réessayé (voir next_retry_at)
    'abandoned'     -- au-delà du nombre d'essais : à traiter manuellement
);

CREATE TYPE live.participant_role AS ENUM ('host', 'co_host', 'panelist', 'attendee', 'interpreter');

CREATE TYPE live.stream_provider AS ENUM ('youtube', 'vimeo', 'facebook', 'linkedin', 'dailymotion', 'custom');

CREATE TYPE live.stream_kind AS ENUM ('live', 'replay');

CREATE TYPE live.stream_status AS ENUM ('scheduled', 'live', 'ended', 'cancelled');

CREATE TYPE live.webhook_status AS ENUM ('received', 'processing', 'processed', 'ignored', 'failed');

-- Ordre volontaire : croissant en gravité. `ORDER BY severity DESC` remonte donc
-- le message le plus grave en tête du bandeau.
CREATE TYPE live.incident_severity AS ENUM ('info', 'warning', 'error', 'critical');

CREATE TYPE live.incident_scope AS ENUM ('global', 'event', 'event_day', 'session', 'organization');

-- -----------------------------------------------------------------------------
-- 2. D1 — Réunions de visioconférence, indépendantes du fournisseur
--
-- Deux cas d'usage cohabitent, comme en v1 (create-zoom-meeting et
-- create-standalone-zoom-meeting) :
--   - la réunion adossée à une session programmée, créée automatiquement à la
--     validation de l'activité (session_id renseignée) ;
--   - la réunion autonome de l'IFDD (coordination, répétition technique,
--     réunion francophone), qui porte alors son propre intitulé.
-- -----------------------------------------------------------------------------
CREATE TABLE live.meetings (
    id                  uuid        PRIMARY KEY DEFAULT platform.uuid_v7(),

    -- Rattachement métier. Les deux peuvent être nuls : réunion purement interne.
    session_id          uuid        CONSTRAINT xmod_fk_meetings_session
                                    REFERENCES programme.sessions(id) ON DELETE CASCADE,
    event_id            uuid        CONSTRAINT xmod_fk_meetings_event
                                    REFERENCES event.events(id) ON DELETE SET NULL,

    provider            live.meeting_provider NOT NULL DEFAULT 'zoom',
    -- Identifiant de la réunion chez le fournisseur (numérique chez Zoom,
    -- GUID chez Teams). Toujours du texte : aucun fournisseur ne garantit un
    -- entier, et la v1 avait déjà dû stocker `meeting_id` en TEXT.
    external_id         text,
    -- Identifiant d'occurrence (Zoom `uuid`) : change à chaque démarrage et sert
    -- à rapprocher les webhooks d'une instance précise d'une réunion récurrente.
    external_uuid       text,
    -- Compte hôte utilisé côté fournisseur (Zoom user id / UPN Teams) : la
    -- plateforme exploite plusieurs licences en parallèle pendant une COP.
    provider_account    text,
    -- Réponse brute de l'API, conservée telle quelle. Tout champ propre au
    -- fournisseur (settings, tracking_fields, occurrences) y reste accessible
    -- sans nouvelle colonne.
    provider_payload    jsonb       NOT NULL DEFAULT '{}'::jsonb,

    topic               text,
    agenda              text,
    scheduled_start_at  timestamptz,
    duration_minutes    integer     CHECK (duration_minutes IS NULL OR duration_minutes BETWEEN 1 AND 1440),
    timezone            platform.timezone_name NOT NULL DEFAULT 'UTC',
    actual_start_at     timestamptz,
    actual_end_at       timestamptz,

    -- --- Données diffusables ---------------------------------------------
    join_url            platform.url,
    registration_url    platform.url,

    -- --- Secrets (D3) -----------------------------------------------------
    -- Chiffrés par l'API (AES-GCM, clé au coffre) AVANT écriture. Aucune
    -- fonction SQL ne déchiffre : la base ne détient pas la clé.
    passcode_encrypted  bytea,
    start_url_encrypted bytea,
    host_key_encrypted  bytea,
    host_email          platform.email,

    requires_registration boolean   NOT NULL DEFAULT true,
    max_participants    integer     CHECK (max_participants IS NULL OR max_participants > 0),

    status              live.meeting_status NOT NULL DEFAULT 'draft',
    sync_status         live.sync_status    NOT NULL DEFAULT 'pending',
    sync_attempts       smallint    NOT NULL DEFAULT 0,
    last_sync_error     text,
    last_synced_at      timestamptz,

    created_by          uuid        CONSTRAINT xmod_fk_meetings_creator
                                    REFERENCES identity.people(id) ON DELETE SET NULL,
    created_at          timestamptz NOT NULL DEFAULT now(),
    updated_at          timestamptz NOT NULL DEFAULT now(),
    -- Heure à laquelle la synchronisation part chez Zoom (31/10) ; NULL : tout
    -- de suite. Voir le COMMENT ON COLUMN.
    sync_due_at         timestamptz,
    -- Réunion d'une journée (02/11, voir l'en-tête) : un seul direct pour le
    -- fil, ses activités n'en ont pas. Exclusive de `session_id`.
    track_id            uuid        CONSTRAINT xmod_fk_meetings_track
                                    REFERENCES event.programme_tracks(id) ON DELETE CASCADE,

    -- Une réunion autonome doit au moins porter un intitulé lisible.
    CONSTRAINT ck_meetings_context
        CHECK (session_id IS NOT NULL OR topic IS NOT NULL),
    -- Une réunion présente chez le fournisseur possède forcément son identifiant,
    -- sauf une réunion saisie à la main (`not_required`, 12/11/2026) : le lien
    -- Teams d'un webinaire est collé, aucune API ne lui donne d'identifiant.
    CONSTRAINT ck_meetings_external_shape
        CHECK (status IN ('draft', 'failed', 'cancelled') OR external_id IS NOT NULL
               OR sync_status = 'not_required'),
    CONSTRAINT ck_meetings_period
        CHECK (actual_end_at IS NULL OR actual_start_at IS NULL OR actual_end_at >= actual_start_at),
    -- Une réunion sert une séance OU une journée : les deux à la fois enverraient
    -- les inscrits d'une activité gardée dans deux salles.
    CONSTRAINT ck_meetings_target
        CHECK (session_id IS NULL OR track_id IS NULL)
);

-- Un identifiant de réunion est unique par fournisseur : deux lignes ne peuvent
-- pas piloter la même réunion Zoom (double appel de l'edge function en v1).
CREATE UNIQUE INDEX ux_meetings_provider_external
    ON live.meetings (provider, external_id)
    WHERE external_id IS NOT NULL;

-- Une session n'a qu'une réunion vivante : la seconde serait invisible côté
-- public et enverrait les inscrits sur un lien mort.
CREATE UNIQUE INDEX ux_meetings_active_per_session
    ON live.meetings (session_id)
    WHERE session_id IS NOT NULL AND status NOT IN ('cancelled', 'failed');

-- Une journée n'a qu'une réunion vivante, pour la même raison.
CREATE UNIQUE INDEX ux_meetings_active_per_track
    ON live.meetings (track_id)
    WHERE track_id IS NOT NULL AND status NOT IN ('cancelled', 'failed');

CREATE INDEX ix_meetings_schedule ON live.meetings (scheduled_start_at DESC) WHERE status IN ('scheduled', 'started');
CREATE INDEX ix_meetings_event    ON live.meetings (event_id) WHERE event_id IS NOT NULL;
-- File « à pousser chez le fournisseur » : reste minuscule.
CREATE INDEX ix_meetings_to_sync  ON live.meetings (sync_status, created_at) WHERE sync_status IN ('pending', 'failed');

CREATE TRIGGER tg_meetings_updated_at
    BEFORE UPDATE ON live.meetings
    FOR EACH ROW EXECUTE FUNCTION platform.tg_set_updated_at();

CREATE TRIGGER tg_meetings_audit
    AFTER INSERT OR UPDATE OR DELETE ON live.meetings
    FOR EACH ROW EXECUTE FUNCTION platform.tg_audit();

-- Création chez le fournisseur, mise en file par la base (17/10, Zoom). Une
-- réunion passée en `pending` (création, rattachement d'une réunion existante,
-- relance depuis le back-office, déplacement de la séance) dépose un travail
-- `live.sync_meeting` dans la même transaction : aucun chemin d'écriture ne peut
-- l'oublier.
--
-- Sans heure prévue, la clé d'idempotence est HORODATÉE, comme dans
-- requeue_failed_participants() : platform.jobs garde la clé des travaux
-- réussis, et une clé égale à l'identifiant de la réunion interdirait toute
-- relance après une première création. Deux passages en `pending` dans la même
-- microseconde n'en font qu'un. Le travail se protège lui-même du doublon : il
-- réserve la ligne (`pending`/`failed` vers `in_progress`) avant d'appeler le
-- fournisseur.
--
-- Avec une heure prévue dans le futur (`sync_due_at`, 31/10), le travail part à
-- cette heure et sa clé est cette heure : une série de déplacements dans la
-- fenêtre de cinq minutes, qui garde la même heure, ne dépose qu'un travail.
-- `failed` ne dépose rien, sauf avec une heure prévue : c'est l'attente d'un
-- refus de quota (Retry-After), qui ne consomme pas les essais du travail ;
-- un `failed` ordinaire est déjà réessayé par platform.fail_job().
--
-- Le déclencheur porte sur `sync_status` : il se déclenche dès que la colonne
-- est dans le SET, même à valeur égale. Les écritures qui veulent garder une
-- attente en cours y remettent donc la même valeur, et la clé fait le reste.
--
-- Dix essais et non cinq : le délai croissant de platform.fail_job() couvre
-- ainsi une demi-heure de panne du fournisseur, cinq essais n'en couvraient
-- qu'une minute.
CREATE OR REPLACE FUNCTION live.tg_enqueue_meeting_sync()
RETURNS trigger
LANGUAGE plpgsql
AS $$
DECLARE
    v_prevue boolean := COALESCE(NEW.sync_due_at > now(), false);
BEGIN
    IF NEW.sync_status = 'failed' AND NOT v_prevue THEN
        RETURN NULL;
    END IF;

    INSERT INTO platform.jobs (queue, task, payload, idempotency_key, run_at, max_attempts)
    VALUES (
        'live',
        'live.sync_meeting',
        jsonb_build_object('meeting_id', NEW.id),
        CASE WHEN v_prevue
             THEN NEW.id::text || ':prevue:'
                  || to_char(NEW.sync_due_at AT TIME ZONE 'UTC', 'YYYYMMDDHH24MISSUS')
             ELSE NEW.id::text || ':' || to_char(clock_timestamp(), 'YYYYMMDDHH24MISSUS')
        END,
        CASE WHEN v_prevue THEN NEW.sync_due_at ELSE now() END,
        10
    )
    ON CONFLICT DO NOTHING;

    RETURN NULL;
END;
$$;

CREATE TRIGGER tg_meetings_enqueue_sync
    AFTER INSERT OR UPDATE OF sync_status ON live.meetings
    FOR EACH ROW
    WHEN (NEW.sync_status IN ('pending', 'failed'))
    EXECUTE FUNCTION live.tg_enqueue_meeting_sync();

COMMENT ON TABLE live.meetings IS
    'Réunion de visioconférence, décrite indépendamment du fournisseur (D1). Adossée à une session ou autonome.';
COMMENT ON COLUMN live.meetings.provider_payload IS
    'Réponse brute de l''API du fournisseur. Évite d''ajouter une colonne pour chaque champ propriétaire.';
COMMENT ON COLUMN live.meetings.start_url_encrypted IS
    'URL de démarrage hôte, CHIFFRÉE (D3). Elle vaut authentification animateur : ne jamais l''exposer, ni la journaliser.';
COMMENT ON COLUMN live.meetings.passcode_encrypted IS
    'Code d''accès, CHIFFRÉ (D3). Le code n''est transmis qu''aux inscrits, avec leur lien personnel.';
COMMENT ON COLUMN live.meetings.join_url IS
    'Lien de participation générique : donnée publique, diffusable. À distinguer strictement des colonnes chiffrées.';
COMMENT ON COLUMN live.meetings.track_id IS
    'Journée (fil special_day ou side_programme) dont c''est l''unique réunion ; ses activités n''en ont pas. Exclusive de session_id (ck_meetings_target).';
COMMENT ON COLUMN live.meetings.sync_due_at IS
    'Heure à laquelle la synchronisation part chez Zoom ; NULL : tout de suite. Zoom limite à 100 créations ou modifications de réunion par jour et par hôte (remise à zéro à 00:00 UTC). Un déplacement d''une réunion déjà créée la pose à cinq minutes, sans la repousser si elle est déjà dans le futur : déplacer plusieurs fois de suite ne compte qu''une modification. Un refus de quota avec Retry-After la pose à l''heure dite (ligne en failed), sans consommer d''essai. Remise à NULL par une synchronisation réussie, un échec ordinaire, la relance et le bouton « Envoyer à Zoom maintenant » du back-office.';

-- Contrat d'exposition : ce que l'API a le droit de renvoyer au navigateur.
-- Le lien d'une réunion Teams n'en fait pas partie (12/11/2026) : un webinaire
-- Teams en passerelle le cache derrière un lien personnel du site, qui
-- enregistre l'entrée puis redirige. L'API le lit dans la table, au moment de
-- rediriger un inscrit reconnu.
CREATE VIEW live.meetings_public AS
SELECT m.id, m.session_id, m.event_id, m.provider, m.topic,
       m.scheduled_start_at, m.duration_minutes, m.timezone,
       m.actual_start_at, m.actual_end_at,
       CASE WHEN m.provider = 'teams' THEN NULL::platform.url ELSE m.join_url END AS join_url,
       m.registration_url, m.requires_registration, m.status,
       m.track_id
FROM live.meetings m;

COMMENT ON VIEW live.meetings_public IS
    'Projection sans secret de live.meetings. Interdire tout SELECT * sur la table depuis les couches exposées. join_url est NULL pour Teams (passerelle des webinaires).';

-- -----------------------------------------------------------------------------
-- 2 bis. La séance suit sa réunion (31/10/2026, voir l'en-tête)
--
-- `live.announce_meeting_start()` décide si un démarrage vaut direct, et sinon
-- se reprogramme : appelée par le déclencheur au démarrage, puis par le travail
-- `live.announce_meeting_start` à début − 15 min. Elle relit la réunion :
-- arrêtée entre-temps, ou relancée (autre occurrence Zoom), elle ne dit rien.
-- Une séance déplacée entre-temps donne une nouvelle échéance, d'où une clé
-- d'idempotence qui la porte.
-- -----------------------------------------------------------------------------
CREATE OR REPLACE FUNCTION live.announce_meeting_start(
    p_meeting_id uuid,
    p_occurrence text DEFAULT NULL
)
RETURNS boolean
LANGUAGE plpgsql
AS $$
DECLARE
    v_meeting live.meetings%ROWTYPE;
    v_opens   timestamptz;
BEGIN
    SELECT * INTO v_meeting FROM live.meetings WHERE id = p_meeting_id;
    IF NOT FOUND OR v_meeting.status <> 'started'
       OR (p_occurrence IS NOT NULL AND v_meeting.external_uuid IS DISTINCT FROM p_occurrence) THEN
        RETURN false;
    END IF;

    SELECT s.starts_at - interval '15 minutes' INTO v_opens
      FROM programme.sessions s WHERE s.id = v_meeting.session_id;

    IF v_opens IS NOT NULL AND now() < v_opens THEN
        INSERT INTO platform.jobs (queue, task, payload, idempotency_key, run_at)
        VALUES ('live', 'live.announce_meeting_start',
                jsonb_build_object('meeting_id', v_meeting.id, 'occurrence', v_meeting.external_uuid),
                v_meeting.id::text || ':' || COALESCE(v_meeting.external_uuid, '')
                    || ':' || extract(epoch FROM v_opens)::bigint,
                v_opens)
        ON CONFLICT DO NOTHING;
        RETURN false;
    END IF;

    -- `track_id` (02/11) : la réunion d'une journée, dont `session_id` est nul.
    PERFORM platform.emit_event(
        'live', 'meeting', v_meeting.id, 'live.meeting.started',
        jsonb_build_object(
            'session_id', v_meeting.session_id,
            'event_id',   v_meeting.event_id,
            'occurrence', v_meeting.external_uuid,
            'started_at', v_meeting.actual_start_at,
            'track_id',   v_meeting.track_id
        )
    );
    RETURN true;
END;
$$;

COMMENT ON FUNCTION live.announce_meeting_start(uuid, text) IS
    'Émet live.meeting.started si la réunion tourne et que sa séance commence dans moins d''un quart d''heure ; sinon (répétition) se reprogramme à début − 15 min. Faux si rien n''est émis.';

-- Un démarrage, une relance (nouvelle occurrence Zoom sans fin reçue entre les
-- deux) ou une fin. `meeting.ended` ne dépend d'aucune heure : une séance qui
-- n'était pas en direct ne bouge pas, le consommateur s'en charge.
CREATE OR REPLACE FUNCTION live.tg_meetings_follow_status()
RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    IF NEW.status = 'started'
       AND (OLD.status IS DISTINCT FROM 'started' OR NEW.external_uuid IS DISTINCT FROM OLD.external_uuid) THEN
        PERFORM live.announce_meeting_start(NEW.id);
    ELSIF NEW.status = 'ended' AND OLD.status IS DISTINCT FROM 'ended' THEN
        PERFORM platform.emit_event(
            'live', 'meeting', NEW.id, 'live.meeting.ended',
            jsonb_build_object(
                'session_id', NEW.session_id,
                'event_id',   NEW.event_id,
                'occurrence', NEW.external_uuid,
                'ended_at',   NEW.actual_end_at,
                'track_id',   NEW.track_id
            )
        );
    END IF;
    RETURN NULL;
END;
$$;

CREATE TRIGGER tg_meetings_follow_status
    AFTER UPDATE OF status, external_uuid ON live.meetings
    FOR EACH ROW EXECUTE FUNCTION live.tg_meetings_follow_status();

-- -----------------------------------------------------------------------------
-- 3. D2 — Participants et synchronisation fournisseur
--
-- Une ligne = « cette inscription doit exister chez le fournisseur ». Elle est
-- créée dans la transaction d'inscription, donc l'inscrit est acquis même si
-- Zoom est injoignable ; le lien personnel arrive ensuite, par email.
-- -----------------------------------------------------------------------------
CREATE TABLE live.meeting_participants (
    id                  uuid        PRIMARY KEY DEFAULT platform.uuid_v7(),
    meeting_id          uuid        NOT NULL REFERENCES live.meetings(id) ON DELETE CASCADE,

    -- Inscription plateforme à l'origine de l'enregistrement. Nulle pour un
    -- panéliste ou un interprète, qui n'a pas d'inscription publique.
    registration_id     uuid        CONSTRAINT xmod_fk_meeting_participants_registration
                                    REFERENCES programme.registrations(id) ON DELETE CASCADE,
    person_id           uuid        CONSTRAINT xmod_fk_meeting_participants_person
                                    REFERENCES identity.people(id) ON DELETE SET NULL,

    role                live.participant_role NOT NULL DEFAULT 'attendee',
    display_name        text        NOT NULL,
    email               platform.email NOT NULL,

    -- --- Retour du fournisseur -------------------------------------------
    external_registrant_id text,
    personal_join_url   platform.url,

    -- --- État de la synchronisation (remplace fallback_payload de la v1) ---
    sync_status         live.sync_status NOT NULL DEFAULT 'pending',
    sync_attempts       smallint    NOT NULL DEFAULT 0,
    -- Dix et non cinq (17/10) : trois cents inscriptions poussées d'un coup
    -- rencontrent le quota de Zoom (429), et l'essai suivant attend ce qu'il dit.
    max_sync_attempts   smallint    NOT NULL DEFAULT 10,
    -- Charge utile exacte qui sera envoyée à l'API : rejouable à l'identique
    -- après une panne, sans reconstituer les données depuis plusieurs tables.
    request_payload     jsonb       NOT NULL DEFAULT '{}'::jsonb,
    last_error          text,
    last_attempt_at     timestamptz,
    next_retry_at       timestamptz,
    synced_at           timestamptz,
    -- Rattrapage manuel par un administrateur (bouton « relancer l'inscription »).
    recovered_at        timestamptz,
    recovered_by        uuid        CONSTRAINT xmod_fk_meeting_participants_recoverer
                                    REFERENCES identity.people(id) ON DELETE SET NULL,
    -- Inscription plateforme annulée : l'enregistrement chez le fournisseur est
    -- à annuler (travail `live.cancel_meeting_participant`). La ligne reste,
    -- car l'adresse est unique par réunion : une réinscription la reprend,
    -- remet cette colonne à NULL et la repasse en `pending`.
    cancelled_at        timestamptz,

    -- --- Présence effective ----------------------------------------------
    -- Premier clic sur « Rejoindre » (first-click-wins, cf. feature 007 v1),
    -- ou premier webhook de connexion : la valeur n'est jamais écrasée.
    joined_at           timestamptz,
    left_at             timestamptz,
    attendance_seconds  integer     CHECK (attendance_seconds IS NULL OR attendance_seconds >= 0),

    created_at          timestamptz NOT NULL DEFAULT now(),
    updated_at          timestamptz NOT NULL DEFAULT now(),
    -- Inscription à une journée à l'origine de l'enregistrement (02/11) : une
    -- place pour toute la journée, ses activités gardées n'en ont pas.
    -- Exclusive de `registration_id`.
    track_registration_id uuid      CONSTRAINT xmod_fk_meeting_participants_track_registration
                                    REFERENCES programme.track_registrations(id) ON DELETE CASCADE,

    CONSTRAINT ck_meeting_participants_synced_shape
        CHECK (sync_status <> 'synced' OR external_registrant_id IS NOT NULL),
    CONSTRAINT ck_meeting_participants_origin
        CHECK (registration_id IS NULL OR track_registration_id IS NULL)
);

-- Une inscription ne produit qu'un enregistrement fournisseur.
CREATE UNIQUE INDEX ux_meeting_participants_registration
    ON live.meeting_participants (registration_id)
    WHERE registration_id IS NOT NULL;
CREATE UNIQUE INDEX ux_meeting_participants_track_registration
    ON live.meeting_participants (track_registration_id)
    WHERE track_registration_id IS NOT NULL;
-- Un email ne peut être enregistré deux fois sur la même réunion : le
-- fournisseur le refuserait, autant l'empêcher en amont.
CREATE UNIQUE INDEX ux_meeting_participants_email
    ON live.meeting_participants (meeting_id, email);
CREATE UNIQUE INDEX ux_meeting_participants_registrant
    ON live.meeting_participants (meeting_id, external_registrant_id)
    WHERE external_registrant_id IS NOT NULL;

-- Intervenants en ligne (08/11/2026, 075 § 2 bis) : la place d'un intervenant
-- est une ligne `panelist` sans inscription, reconnue par son adresse (un
-- intervenant déjà inscrit comme public garde sa ligne, son lien est le même).
-- `link_requested_at` dit qu'un courriel portant le lien Zoom lui est dû :
-- le travail de synchronisation le pose dès que le lien existe, sous la clé
-- `<place>:<instant de la demande>`, qui empêche tout double envoi.
-- `speaker_session_id` nomme l'activité où il intervient : la réunion d'une
-- journée en diffuse plusieurs, et le courriel dit laquelle.
ALTER TABLE live.meeting_participants
    ADD COLUMN link_requested_at timestamptz,
    ADD COLUMN speaker_session_id uuid CONSTRAINT xmod_fk_meeting_participants_speaker_session
        REFERENCES programme.sessions(id) ON DELETE SET NULL;

COMMENT ON COLUMN live.meeting_participants.link_requested_at IS
    'Dernière demande d''envoi du lien Zoom personnel à un intervenant (veille de l''activité, inscription, renvoi par la régie). Nulle : aucun courriel de lien dû.';
COMMENT ON COLUMN live.meeting_participants.speaker_session_id IS
    'Activité où la personne intervient, celle que nomme le courriel de son lien Zoom.';

-- Les envois d'office (porteur à J-2, intervenants à J-1) attendent la
-- validation des courriels : éteints tant que le commanditaire n'a pas dit oui.
INSERT INTO platform.settings (key, value, description) VALUES
    ('live.speaker_links.auto', 'false',
     'Envoie d''office le lien d''inscription des intervenants au porteur 2 jours avant chaque activité diffusée, et son lien Zoom à chaque intervenant la veille. Les gestes de la régie partent dans tous les cas.')
ON CONFLICT (key) DO NOTHING;

-- File de rattrapage : le back-office « inscriptions à resynchroniser » lit cet
-- index, jamais un balayage complet de la table.
CREATE INDEX ix_meeting_participants_to_sync
    ON live.meeting_participants ((COALESCE(next_retry_at, created_at)), id)
    WHERE sync_status IN ('pending', 'failed');
CREATE INDEX ix_meeting_participants_abandoned
    ON live.meeting_participants (meeting_id)
    WHERE sync_status = 'abandoned' AND recovered_at IS NULL;
CREATE INDEX ix_meeting_participants_meeting ON live.meeting_participants (meeting_id, role);

CREATE TRIGGER tg_meeting_participants_updated_at
    BEFORE UPDATE ON live.meeting_participants
    FOR EACH ROW EXECUTE FUNCTION platform.tg_set_updated_at();

COMMENT ON TABLE live.meeting_participants IS
    'Correspondance inscription plateforme <-> enregistrement chez le fournisseur, avec son état de synchronisation (D2).';
COMMENT ON COLUMN live.meeting_participants.request_payload IS
    'Charge utile destinée à l''API du fournisseur. Successeur de activity_registrations.fallback_payload : ici, c''est la norme, pas un correctif.';
COMMENT ON COLUMN live.meeting_participants.track_registration_id IS
    'Inscription à la journée qui a donné cette place, dans la réunion de la journée. Exclusive de registration_id (ck_meeting_participants_origin).';
COMMENT ON COLUMN live.meeting_participants.cancelled_at IS
    'Inscription annulée : l''enregistrement est annulé chez le fournisseur. Une réinscription remet la colonne à NULL et reprend la ligne (adresse unique par réunion).';
COMMENT ON COLUMN live.meeting_participants.joined_at IS
    'Premier accès effectif. Écrit une seule fois (first-click-wins) et protégé par trigger : sert au taux de participation réel.';

-- First-click-wins : ni un second clic, ni un webhook tardif ne réécrivent la
-- première connexion.
CREATE OR REPLACE FUNCTION live.tg_participant_first_join_wins()
RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    IF OLD.joined_at IS NOT NULL THEN
        NEW.joined_at := OLD.joined_at;
    END IF;
    RETURN NEW;
END;
$$;

CREATE TRIGGER tg_meeting_participants_first_join
    BEFORE UPDATE OF joined_at ON live.meeting_participants
    FOR EACH ROW EXECUTE FUNCTION live.tg_participant_first_join_wins();

-- Dépôt du travail de synchronisation dans la file générique. La clé
-- d'idempotence est l'identifiant du participant : un redémarrage du worker ou
-- une reprise de transaction ne créent jamais deux enregistrements chez Zoom.
CREATE OR REPLACE FUNCTION live.tg_enqueue_participant_sync()
RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    IF NEW.sync_status <> 'pending' THEN
        RETURN NULL;
    END IF;

    INSERT INTO platform.jobs (queue, task, payload, idempotency_key, run_at, max_attempts)
    VALUES (
        'live',
        'live.sync_meeting_participant',
        jsonb_build_object('participant_id', NEW.id, 'meeting_id', NEW.meeting_id),
        NEW.id::text,
        COALESCE(NEW.next_retry_at, now()),
        NEW.max_sync_attempts
    )
    ON CONFLICT DO NOTHING;

    RETURN NULL;
END;
$$;

CREATE TRIGGER tg_meeting_participants_enqueue
    AFTER INSERT ON live.meeting_participants
    FOR EACH ROW EXECUTE FUNCTION live.tg_enqueue_participant_sync();

-- Rattrapage en masse : remet en file les inscriptions abandonnées (quota d'API
-- épuisé, incident fournisseur) une fois la cause corrigée.
CREATE OR REPLACE FUNCTION live.requeue_failed_participants(
    p_meeting_id        uuid    DEFAULT NULL,
    p_limit             integer DEFAULT 500,
    -- Faux : filet de sécurité périodique (17/10). Seules les lignes `failed`
    -- dont l'échéance est passée repartent ; un refus définitif de Zoom
    -- (`abandoned`) n'est pas relancé toutes les quinze minutes.
    p_include_abandoned boolean DEFAULT true
)
RETURNS integer
LANGUAGE plpgsql
AS $$
DECLARE
    v_count integer;
    -- Marqueur de campagne de rattrapage. platform.jobs conserve la clé
    -- d'idempotence des travaux déjà terminés : réutiliser l'identifiant du
    -- participant empêcherait toute relance ultérieure. À la microseconde :
    -- deux relances dans la même seconde ne se marchent pas dessus.
    v_batch text := to_char(clock_timestamp(), 'YYYYMMDDHH24MISSUS');
BEGIN
    WITH target AS (
        SELECT id FROM live.meeting_participants
        WHERE cancelled_at IS NULL
          AND (p_meeting_id IS NULL OR meeting_id = p_meeting_id)
          AND (sync_status = 'failed' AND (p_include_abandoned OR next_retry_at IS NULL OR next_retry_at <= now())
               OR sync_status = 'abandoned' AND p_include_abandoned)
        ORDER BY created_at
        LIMIT p_limit
        FOR UPDATE SKIP LOCKED
    )
    UPDATE live.meeting_participants p
    SET sync_status   = 'pending',
        sync_attempts = 0,
        next_retry_at = now(),
        recovered_at  = now(),
        recovered_by  = platform.current_actor_id()
    FROM target
    WHERE p.id = target.id;

    GET DIAGNOSTICS v_count = ROW_COUNT;

    INSERT INTO platform.jobs (queue, task, payload, idempotency_key, run_at)
    SELECT 'live', 'live.sync_meeting_participant',
           jsonb_build_object('participant_id', p.id, 'meeting_id', p.meeting_id),
           p.id::text || ':' || v_batch, now()
    FROM live.meeting_participants p
    WHERE p.sync_status = 'pending'
      AND p.recovered_at >= now() - interval '1 second'
      AND (p_meeting_id IS NULL OR p.meeting_id = p_meeting_id)
    ON CONFLICT DO NOTHING;

    RETURN v_count;
END;
$$;

COMMENT ON FUNCTION live.requeue_failed_participants IS
    'Remet en file les enregistrements fournisseur en échec ou abandonnés, après correction de la cause (D2).';

-- -----------------------------------------------------------------------------
-- 3 bis. Présence dans la salle (31/10/2026)
--
-- Le poste de direct affiche combien de personnes sont dans la réunion. La
-- table précédente ne le dit pas : elle ne connaît que les inscrits, alors que
-- l'hôte, les intervenants et l'entrée libre passent aussi par la salle. Une
-- ligne par connexion vue par Zoom (`meeting.participant_joined` / `_left`),
-- dans une OCCURRENCE de la réunion (`live.meetings.external_uuid`) : une
-- réunion relancée repart de zéro.
--
-- Les notifications arrivent en désordre et parfois en double : on garde la
-- dernière entrée et la dernière sortie vues, et une personne est présente si
-- elle est entrée après sa dernière sortie. Ni nom ni adresse : un compte n'en
-- a pas besoin.
-- -----------------------------------------------------------------------------
CREATE TABLE live.meeting_presences (
    id               uuid        PRIMARY KEY DEFAULT platform.uuid_v7(),
    meeting_id       uuid        NOT NULL REFERENCES live.meetings(id) ON DELETE CASCADE,
    -- Zoom `payload.object.uuid` ; vide si la notification ne le porte pas.
    occurrence       text        NOT NULL DEFAULT '',
    -- Zoom `participant_uuid`, à défaut `user_id`, `id`, l'adresse.
    participant_key  text        NOT NULL,
    last_joined_at   timestamptz,
    last_left_at     timestamptz,
    updated_at       timestamptz NOT NULL DEFAULT now(),
    CONSTRAINT ux_meeting_presences_participant UNIQUE (meeting_id, occurrence, participant_key)
);

COMMENT ON TABLE live.meeting_presences IS
    'Connexions à une réunion vues par les notifications Zoom, par occurrence. Sert au compte des présents du poste de direct.';

CREATE VIEW live.meeting_room_counts AS
SELECT m.id AS meeting_id,
       count(p.id) FILTER (WHERE p.last_joined_at IS NOT NULL
                             AND (p.last_left_at IS NULL OR p.last_joined_at > p.last_left_at)) AS present_count,
       count(p.id) FILTER (WHERE p.last_joined_at IS NOT NULL) AS joined_count
FROM live.meetings m
LEFT JOIN live.meeting_presences p
       ON p.meeting_id = m.id AND p.occurrence = COALESCE(m.external_uuid, '')
GROUP BY m.id;

COMMENT ON VIEW live.meeting_room_counts IS
    'Par réunion, dans son occurrence en cours : personnes dans la salle (present_count) et passées par la salle (joined_count). Ne vaut que pour une réunion démarrée.';

-- Signal du poste de direct (temps réel, 31/10) : `edition:<id>:desk`, sujet
-- PRIVÉ (`live.meeting.manage` sur l'édition, `live::topic_authorizers()`).
-- Entrée ou sortie de la salle, réunion créée ou en échec chez Zoom, inscription
-- acceptée, refusée ou abandonnée : tout ce que montre `LiveDeskMeeting`. En
-- base : le webhook, les travaux de synchronisation et les relances manuelles
-- écrivent ces trois tables. L'édition de la réunion, à défaut celle de sa séance.
CREATE OR REPLACE FUNCTION live.signal_desk(p_event_id uuid, p_session_id uuid)
RETURNS void
LANGUAGE plpgsql
AS $$
DECLARE
    v_event uuid := p_event_id;
BEGIN
    IF v_event IS NULL AND p_session_id IS NOT NULL THEN
        SELECT event_id INTO v_event FROM programme.sessions WHERE id = p_session_id;
    END IF;
    IF v_event IS NOT NULL THEN
        PERFORM platform.signal('edition:' || v_event || ':desk');
    END IF;
END;
$$;

CREATE OR REPLACE FUNCTION live.tg_desk_signal()
RETURNS trigger
LANGUAGE plpgsql
AS $$
DECLARE
    v_meeting uuid;
    v_event   uuid;
    v_session uuid;
BEGIN
    IF TG_TABLE_NAME = 'meetings' THEN
        IF TG_OP = 'UPDATE'
           AND (OLD.status, OLD.sync_status, OLD.last_sync_error, OLD.actual_start_at,
                OLD.actual_end_at, OLD.external_uuid, OLD.session_id)
               IS NOT DISTINCT FROM
               (NEW.status, NEW.sync_status, NEW.last_sync_error, NEW.actual_start_at,
                NEW.actual_end_at, NEW.external_uuid, NEW.session_id) THEN
            RETURN NULL;
        END IF;
        IF TG_OP = 'DELETE' THEN
            PERFORM live.signal_desk(OLD.event_id, OLD.session_id);
        ELSE
            PERFORM live.signal_desk(NEW.event_id, NEW.session_id);
        END IF;
        RETURN NULL;
    END IF;

    -- IF imbriqués : `sync_status` n'existe que sur les inscriptions, et
    -- PL/pgSQL résout le champ dès qu'il évalue l'expression.
    IF TG_TABLE_NAME = 'meeting_participants' AND TG_OP = 'UPDATE' THEN
        IF OLD.sync_status = NEW.sync_status THEN
            RETURN NULL;
        END IF;
    END IF;
    v_meeting := CASE WHEN TG_OP = 'DELETE' THEN OLD.meeting_id ELSE NEW.meeting_id END;
    SELECT event_id, session_id INTO v_event, v_session FROM live.meetings WHERE id = v_meeting;
    IF FOUND THEN
        PERFORM live.signal_desk(v_event, v_session);
    END IF;
    RETURN NULL;
END;
$$;

CREATE TRIGGER tg_meetings_desk_signal
    AFTER INSERT OR UPDATE OR DELETE ON live.meetings
    FOR EACH ROW EXECUTE FUNCTION live.tg_desk_signal();

CREATE TRIGGER tg_meeting_participants_desk_signal
    AFTER INSERT OR UPDATE OR DELETE ON live.meeting_participants
    FOR EACH ROW EXECUTE FUNCTION live.tg_desk_signal();

CREATE TRIGGER tg_meeting_presences_desk_signal
    AFTER INSERT OR UPDATE ON live.meeting_presences
    FOR EACH ROW EXECUTE FUNCTION live.tg_desk_signal();

-- -----------------------------------------------------------------------------
-- 4. D4 — Journal des webhooks entrants
--
-- Écrire d'abord, traiter ensuite. Le point d'entrée HTTP ne fait qu'insérer ici
-- et répondre 200 : le fournisseur ne réémet pas, et rien n'est perdu si le
-- traitement échoue. L'idempotence repose sur l'identifiant d'événement du
-- fournisseur, avec repli sur une empreinte de la charge utile.
-- -----------------------------------------------------------------------------
CREATE TABLE live.provider_webhook_events (
    id                  uuid        PRIMARY KEY DEFAULT platform.uuid_v7(),
    provider            live.meeting_provider NOT NULL,
    -- Type d'événement tel qu'émis (ex. 'meeting.started', 'meeting.participant_joined').
    event_type          text        NOT NULL,
    -- Identifiant d'événement du fournisseur : clé d'idempotence naturelle.
    provider_event_id   text,
    -- Empreinte SHA-256 de la charge utile, calculée par l'API. Sert de clé
    -- d'idempotence de repli pour les fournisseurs qui n'émettent pas d'id.
    payload_hash        bytea,
    signature           text,
    signature_verified  boolean     NOT NULL DEFAULT false,

    -- Rattachement résolu au moment du traitement. `external_id` est conservé
    -- même si la réunion est inconnue : un webhook orphelin reste analysable
    -- par son type, son numéro de réunion, son heure, son statut et son
    -- empreinte, mais pas par son contenu (`payload`, voir son COMMENT).
    meeting_id          uuid        REFERENCES live.meetings(id) ON DELETE SET NULL,
    external_id         text,

    payload             jsonb       NOT NULL,
    headers             jsonb       NOT NULL DEFAULT '{}'::jsonb,

    status              live.webhook_status NOT NULL DEFAULT 'received',
    attempts            smallint    NOT NULL DEFAULT 0,
    last_error          text,
    processed_at        timestamptz,
    -- Rejeu : la nouvelle ligne pointe vers l'originale, l'historique est intact.
    replayed_from_id    uuid        REFERENCES live.provider_webhook_events(id) ON DELETE SET NULL,
    occurred_at         timestamptz,
    received_at         timestamptz NOT NULL DEFAULT now()
);

CREATE UNIQUE INDEX ux_webhook_events_provider_event
    ON live.provider_webhook_events (provider, provider_event_id)
    WHERE provider_event_id IS NOT NULL AND replayed_from_id IS NULL;
-- Une requête non signée ne prend pas la place d'une vraie notification : sans
-- `signature_verified` ici, quiconque connaît la charge utile la bloquerait.
CREATE UNIQUE INDEX ux_webhook_events_payload_hash
    ON live.provider_webhook_events (provider, event_type, payload_hash)
    WHERE provider_event_id IS NULL AND payload_hash IS NOT NULL AND replayed_from_id IS NULL
      AND signature_verified;

-- File de traitement : index partiel, donc quasi vide en régime permanent.
CREATE INDEX ix_webhook_events_pending
    ON live.provider_webhook_events (received_at, id)
    WHERE status IN ('received', 'failed');
CREATE INDEX ix_webhook_events_meeting
    ON live.provider_webhook_events (meeting_id, received_at DESC)
    WHERE meeting_id IS NOT NULL;

COMMENT ON TABLE live.provider_webhook_events IS
    'Journal idempotent et rejouable des webhooks de visioconférence (D4). Toute notification est écrite avant d''être traitée.';
COMMENT ON COLUMN live.provider_webhook_events.signature_verified IS
    'Résultat de la vérification de signature (en-tête x-zm-signature pour Zoom). Un webhook non vérifié est journalisé sans son contenu (type et horodatage seulement) et jamais appliqué.';
COMMENT ON COLUMN live.provider_webhook_events.payload IS
    'Charge utile reçue, telle quelle. Vidée (''{}'') quand la notification est close en ignored (31/10) : l''abonnement Zoom couvre tout le compte de l''IFDD, et une réunion étrangère à l''ePavillon n''a pas à laisser ici les noms et adresses de ses participants. Le type, external_id, l''heure de réception, le statut et payload_hash restent.';

-- Rejeu d'un webhook : duplique la ligne en état `received` et laisse le worker
-- la reprendre. L'originale conserve sa trace d'échec.
CREATE OR REPLACE FUNCTION live.replay_webhook_event(p_event_id uuid)
RETURNS uuid
LANGUAGE plpgsql
AS $$
DECLARE
    v_new_id uuid;
BEGIN
    INSERT INTO live.provider_webhook_events (
        provider, event_type, provider_event_id, payload_hash, signature,
        signature_verified, meeting_id, external_id, payload, headers,
        status, replayed_from_id, occurred_at
    )
    SELECT provider, event_type, NULL, NULL, signature,
           signature_verified, meeting_id, external_id, payload, headers,
           'received', id, occurred_at
    FROM live.provider_webhook_events
    WHERE id = p_event_id
    RETURNING id INTO v_new_id;

    IF v_new_id IS NULL THEN
        RAISE EXCEPTION 'Webhook % introuvable.', p_event_id USING ERRCODE = 'no_data_found';
    END IF;

    INSERT INTO platform.jobs (queue, task, payload, idempotency_key)
    VALUES ('live', 'live.process_webhook_event',
            jsonb_build_object('webhook_event_id', v_new_id), v_new_id::text)
    ON CONFLICT DO NOTHING;

    RETURN v_new_id;
END;
$$;

-- -----------------------------------------------------------------------------
-- 5. Diffusions en direct
--
-- L'affichage du lecteur YouTube embarqué sur la plateforme est une obligation
-- des COP climat. La v1 se contentait d'un `activities.youtube_link` en texte
-- libre, qui servait tantôt au direct, tantôt au replay, sans savoir lequel
-- était en cours ; l'identifiant de la vidéo était par ailleurs redécouvert par
-- scraping (get-youtube-live-id) sans jamais être mémorisé.
-- -----------------------------------------------------------------------------
CREATE TABLE live.streams (
    id                  uuid        PRIMARY KEY DEFAULT platform.uuid_v7(),
    session_id          uuid        CONSTRAINT xmod_fk_streams_session
                                    REFERENCES programme.sessions(id) ON DELETE CASCADE,
    -- Diffusion de plateau, non rattachée à une session précise (chaîne de
    -- l'événement diffusant la journée entière).
    event_id            uuid        CONSTRAINT xmod_fk_streams_event
                                    REFERENCES event.events(id) ON DELETE CASCADE,

    provider            live.stream_provider NOT NULL DEFAULT 'youtube',
    kind                live.stream_kind NOT NULL DEFAULT 'live',
    -- Identifiant de la vidéo chez le diffuseur (videoId YouTube). C'est lui,
    -- et non une URL, qui permet de construire l'iframe d'intégration.
    embed_id            text,
    -- Chaîne ou compte diffuseur (ex. '@ifddoif') : point de départ de la
    -- détection automatique du direct en cours.
    channel_ref         text,
    watch_url           platform.url,
    -- Langue du flux : une session peut être diffusée en original et en
    -- interprétation simultanée.
    locale              text        REFERENCES reference.locales(code),
    is_primary          boolean     NOT NULL DEFAULT true,

    status              live.stream_status NOT NULL DEFAULT 'scheduled',
    scheduled_start_at  timestamptz,
    started_at          timestamptz,
    ended_at            timestamptz,

    -- Détection automatique (successeur de l'edge function get-youtube-live-id) :
    -- on trace ce qui a été trouvé et quand, pour ne pas rescraper en boucle.
    is_autodetected     boolean     NOT NULL DEFAULT false,
    detected_at         timestamptz,

    -- Replay : soit ce flux devient lui-même consultable en différé, soit une
    -- ligne de type `replay` pointe vers le direct dont elle est issue.
    replay_of_id        uuid        REFERENCES live.streams(id) ON DELETE SET NULL,
    replay_url          platform.url,
    replay_available_at timestamptz,
    -- Enregistrement archivé dans la médiathèque (FK posée en fin de fichier).
    recording_asset_id  uuid,

    peak_viewer_count   integer     CHECK (peak_viewer_count IS NULL OR peak_viewer_count >= 0),
    provider_payload    jsonb       NOT NULL DEFAULT '{}'::jsonb,

    created_by          uuid        CONSTRAINT xmod_fk_streams_creator
                                    REFERENCES identity.people(id) ON DELETE SET NULL,
    created_at          timestamptz NOT NULL DEFAULT now(),
    updated_at          timestamptz NOT NULL DEFAULT now(),

    CONSTRAINT ck_streams_context
        CHECK (num_nonnulls(session_id, event_id) >= 1),
    -- Un flux diffusable porte de quoi être affiché.
    -- Un replay peut n'être qu'un fichier déposé (12/11/2026, webinaires).
    CONSTRAINT ck_streams_playable
        CHECK (status IN ('scheduled', 'cancelled') OR embed_id IS NOT NULL OR watch_url IS NOT NULL
               OR recording_asset_id IS NOT NULL),
    CONSTRAINT ck_streams_period
        CHECK (ended_at IS NULL OR started_at IS NULL OR ended_at >= started_at),
    CONSTRAINT ck_streams_replay_shape
        CHECK (kind = 'replay' OR replay_of_id IS NULL)
);

-- CONTRAINTE STRUCTURANTE : une session n'a jamais deux directs actifs. Sans
-- elle, le front devrait arbitrer entre plusieurs lecteurs — c'est exactement ce
-- qui produisait des pages affichant un ancien direct pendant le nouveau.
CREATE UNIQUE INDEX ux_streams_single_live_per_session
    ON live.streams (session_id)
    WHERE session_id IS NOT NULL AND kind = 'live' AND status = 'live' AND is_primary;

-- Un seul direct par langue : l'interprétation ne concurrence pas l'original.
CREATE UNIQUE INDEX ux_streams_single_live_per_locale
    ON live.streams (session_id, locale)
    WHERE session_id IS NOT NULL AND kind = 'live' AND status = 'live' AND locale IS NOT NULL;

-- RÈGLE MÉTIER : l'IFDD ne diffuse jamais deux activités en direct en même
-- temps. En amont, la planification ne fait que SIGNALER le problème :
-- `programme.detect_conflicts()` remonte les diffusions qui se chevauchent avec
-- la gravité « blocking », et `programme.publication_readiness()` refuse de
-- laisser publier le programme tant qu'elles subsistent — mais rien n'empêche
-- de les écrire, parce que l'équipe doit pouvoir réorganiser librement.
-- D'où ce verrou-ci, le seul qui soit dur : il couvre le moment du direct
-- lui-même — une session qui déborde, un flux lancé à la main pendant qu'un
-- autre tourne encore. Un canal ne porte qu'un direct à la fois.
ALTER TABLE live.streams
    ADD COLUMN broadcast_channel_id uuid CONSTRAINT xmod_fk_streams_broadcast_channel
        REFERENCES event.broadcast_channels(id) ON DELETE SET NULL;

CREATE UNIQUE INDEX ux_streams_single_live_per_channel
    ON live.streams (broadcast_channel_id)
    WHERE broadcast_channel_id IS NOT NULL AND kind = 'live' AND status = 'live' AND is_primary;

CREATE INDEX ix_streams_channel ON live.streams (broadcast_channel_id, status)
    WHERE broadcast_channel_id IS NOT NULL;

COMMENT ON COLUMN live.streams.broadcast_channel_id IS
    'Canal occupé par ce flux. Un seul direct principal actif par canal : c''est le verrou de la règle « pas deux directs simultanés ».';

CREATE UNIQUE INDEX ux_streams_provider_embed
    ON live.streams (provider, embed_id, kind)
    WHERE embed_id IS NOT NULL;

CREATE INDEX ix_streams_session ON live.streams (session_id, kind) WHERE session_id IS NOT NULL;
CREATE INDEX ix_streams_event   ON live.streams (event_id, status) WHERE event_id IS NOT NULL;
CREATE INDEX ix_streams_ongoing ON live.streams (started_at DESC) WHERE status = 'live';

CREATE TRIGGER tg_streams_updated_at
    BEFORE UPDATE ON live.streams
    FOR EACH ROW EXECUTE FUNCTION platform.tg_set_updated_at();

COMMENT ON TABLE live.streams IS
    'Diffusion d''une session : direct ou replay, chez YouTube ou un autre diffuseur. Remplace activities.youtube_link.';
COMMENT ON COLUMN live.streams.embed_id IS
    'Identifiant de la vidéo chez le diffuseur (videoId YouTube). Sert à construire l''iframe : voir live.build_embed_url().';
COMMENT ON COLUMN live.streams.is_primary IS
    'Flux à embarquer par défaut sur la page publique. Un seul actif par session (index unique partiel).';

-- Construction de l'URL d'intégration : la règle vit en base, les clients ne
-- réinventent pas le format de chaque diffuseur.
CREATE OR REPLACE FUNCTION live.build_embed_url(p_provider live.stream_provider, p_embed_id text)
RETURNS text
LANGUAGE sql
IMMUTABLE
AS $$
    SELECT CASE
        WHEN p_embed_id IS NULL THEN NULL
        WHEN p_provider = 'youtube'     THEN 'https://www.youtube.com/embed/' || p_embed_id
        WHEN p_provider = 'vimeo'       THEN 'https://player.vimeo.com/video/' || p_embed_id
        WHEN p_provider = 'dailymotion' THEN 'https://www.dailymotion.com/embed/video/' || p_embed_id
        WHEN p_provider = 'facebook'    THEN 'https://www.facebook.com/plugins/video.php?href=' || p_embed_id
        ELSE NULL
    END;
$$;

-- Ce qui doit s'afficher maintenant, tous diffuseurs confondus.
CREATE VIEW live.current_streams AS
SELECT s.id, s.session_id, s.event_id, s.provider, s.locale, s.embed_id,
       COALESCE(live.build_embed_url(s.provider, s.embed_id), s.watch_url) AS embed_url,
       s.watch_url, s.started_at, s.is_primary
FROM live.streams s
WHERE s.kind = 'live' AND s.status = 'live';

-- Le passage en direct et la fin de diffusion sont des faits métier : les
-- notifications (« la session que vous suivez a commencé ») s'y abonnent au lieu
-- de scruter la table.
CREATE OR REPLACE FUNCTION live.tg_streams_emit_status()
RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    IF NEW.status IS DISTINCT FROM OLD.status AND NEW.status IN ('live', 'ended') THEN
        PERFORM platform.emit_event(
            'live', 'stream', NEW.id,
            CASE WHEN NEW.status = 'live' THEN 'live.stream.started' ELSE 'live.stream.ended' END,
            jsonb_build_object(
                'session_id', NEW.session_id,
                'event_id',   NEW.event_id,
                'provider',   NEW.provider,
                'embed_id',   NEW.embed_id
            )
        );
    END IF;
    RETURN NULL;
END;
$$;

CREATE TRIGGER tg_streams_emit_status
    AFTER UPDATE OF status ON live.streams
    FOR EACH ROW EXECUTE FUNCTION live.tg_streams_emit_status();

-- -----------------------------------------------------------------------------
-- 6. D5 — Messages d'incident
--
-- Un incident s'affiche en bandeau devant les téléspectateurs. Sa portée est
-- désormais générique et sa durée de vie bornée : le bandeau disparaît seul.
-- -----------------------------------------------------------------------------
CREATE TABLE live.incidents (
    id                  uuid        PRIMARY KEY DEFAULT platform.uuid_v7(),

    scope               live.incident_scope NOT NULL,
    event_id            uuid        CONSTRAINT xmod_fk_incidents_event
                                    REFERENCES event.events(id) ON DELETE CASCADE,
    event_day_id        uuid        CONSTRAINT xmod_fk_incidents_event_day
                                    REFERENCES event.event_days(id) ON DELETE CASCADE,
    session_id          uuid        CONSTRAINT xmod_fk_incidents_session
                                    REFERENCES programme.sessions(id) ON DELETE CASCADE,
    organization_id     uuid        CONSTRAINT xmod_fk_incidents_organization
                                    REFERENCES org.organizations(id) ON DELETE CASCADE,

    -- Nature de l'incident : vocabulaire ouvert (taxonomie `incident_kind`),
    -- l'IFDD peut en ajouter sans migration.
    incident_kind_code  text        NOT NULL DEFAULT 'technical_issue',
    severity            live.incident_severity NOT NULL DEFAULT 'warning',
    title               platform.i18n_text,
    message             platform.i18n_text NOT NULL,
    action_url          platform.url,
    -- Bandeau refermable par le visiteur, ou permanent tant qu'il est publié.
    is_dismissible      boolean     NOT NULL DEFAULT true,

    -- --- Fenêtre d'affichage ---------------------------------------------
    display_from        timestamptz NOT NULL DEFAULT now(),
    display_until       timestamptz,

    -- --- Publication tracée ----------------------------------------------
    published_at        timestamptz,
    published_by        uuid        CONSTRAINT xmod_fk_incidents_publisher
                                    REFERENCES identity.people(id) ON DELETE SET NULL,
    unpublished_at      timestamptz,
    unpublished_by      uuid        CONSTRAINT xmod_fk_incidents_unpublisher
                                    REFERENCES identity.people(id) ON DELETE SET NULL,
    unpublish_reason    text,

    created_by          uuid        CONSTRAINT xmod_fk_incidents_creator
                                    REFERENCES identity.people(id) ON DELETE SET NULL,
    created_at          timestamptz NOT NULL DEFAULT now(),
    updated_at          timestamptz NOT NULL DEFAULT now(),

    -- La portée déclarée et la cible renseignée ne peuvent pas diverger.
    CONSTRAINT ck_incidents_scope_target CHECK (
        CASE scope
            WHEN 'global'       THEN num_nonnulls(event_id, event_day_id, session_id, organization_id) = 0
            WHEN 'event'        THEN event_id IS NOT NULL        AND num_nonnulls(event_day_id, session_id, organization_id) = 0
            WHEN 'event_day'    THEN event_day_id IS NOT NULL    AND num_nonnulls(session_id, organization_id) = 0
            WHEN 'session'      THEN session_id IS NOT NULL      AND num_nonnulls(event_day_id, organization_id) = 0
            WHEN 'organization' THEN organization_id IS NOT NULL AND num_nonnulls(event_day_id, session_id) = 0
        END
    ),
    CONSTRAINT ck_incidents_window
        CHECK (display_until IS NULL OR display_until > display_from),
    CONSTRAINT ck_incidents_unpublish_shape
        CHECK (unpublished_at IS NULL OR published_at IS NOT NULL)
);

-- Index de service : seuls les incidents publiés et non dépubliés sont lus par
-- le front, la borne temporelle étant appliquée à la requête (now() n'est pas
-- immuable, donc inutilisable dans un prédicat d'index).
CREATE INDEX ix_incidents_published
    ON live.incidents (scope, display_from DESC)
    WHERE published_at IS NOT NULL AND unpublished_at IS NULL;
CREATE INDEX ix_incidents_event   ON live.incidents (event_id) WHERE event_id IS NOT NULL;
CREATE INDEX ix_incidents_day     ON live.incidents (event_day_id) WHERE event_day_id IS NOT NULL;
CREATE INDEX ix_incidents_session ON live.incidents (session_id) WHERE session_id IS NOT NULL;
CREATE INDEX ix_incidents_org     ON live.incidents (organization_id) WHERE organization_id IS NOT NULL;

CREATE TRIGGER tg_incidents_updated_at
    BEFORE UPDATE ON live.incidents
    FOR EACH ROW EXECUTE FUNCTION platform.tg_set_updated_at();

CREATE TRIGGER tg_incidents_audit
    AFTER INSERT OR UPDATE OR DELETE ON live.incidents
    FOR EACH ROW EXECUTE FUNCTION platform.tg_audit();

COMMENT ON TABLE live.incidents IS
    'Message d''incident affiché aux téléspectateurs (D5) : portée générique, texte i18n, fenêtre d''affichage, publication tracée.';
COMMENT ON COLUMN live.incidents.scope IS
    'Cible du message. La contrainte ck_incidents_scope_target garantit la cohérence entre la portée et la colonne renseignée.';
COMMENT ON COLUMN live.incidents.display_until IS
    'Fin d''affichage. NULL = jusqu''à dépublication explicite. Renseignée, elle évite les bandeaux oubliés en ligne.';
COMMENT ON COLUMN live.incidents.incident_kind_code IS
    'reference.taxonomy_terms.code (taxonomie incident_kind) : panne technique, retard, annulation, changement de salle…';

CREATE OR REPLACE FUNCTION live.publish_incident(p_incident_id uuid)
RETURNS live.incidents
LANGUAGE plpgsql
AS $$
DECLARE
    v_row live.incidents;
BEGIN
    UPDATE live.incidents
    SET published_at     = COALESCE(published_at, now()),
        published_by     = COALESCE(published_by, platform.current_actor_id()),
        unpublished_at   = NULL,
        unpublished_by   = NULL,
        unpublish_reason = NULL
    WHERE id = p_incident_id
    RETURNING * INTO v_row;

    IF v_row.id IS NULL THEN
        RAISE EXCEPTION 'Incident % introuvable.', p_incident_id USING ERRCODE = 'no_data_found';
    END IF;

    PERFORM platform.emit_event('live', 'incident', v_row.id, 'live.incident.published',
        jsonb_build_object('scope', v_row.scope, 'severity', v_row.severity, 'message', v_row.message));
    RETURN v_row;
END;
$$;

CREATE OR REPLACE FUNCTION live.unpublish_incident(p_incident_id uuid, p_reason text DEFAULT NULL)
RETURNS live.incidents
LANGUAGE plpgsql
AS $$
DECLARE
    v_row live.incidents;
BEGIN
    UPDATE live.incidents
    SET unpublished_at   = now(),
        unpublished_by   = platform.current_actor_id(),
        unpublish_reason = p_reason
    WHERE id = p_incident_id AND published_at IS NOT NULL
    RETURNING * INTO v_row;

    IF v_row.id IS NULL THEN
        RAISE EXCEPTION 'Incident % introuvable ou jamais publié.', p_incident_id USING ERRCODE = 'no_data_found';
    END IF;

    PERFORM platform.emit_event('live', 'incident', v_row.id, 'live.incident.resolved',
        jsonb_build_object('reason', p_reason));
    RETURN v_row;
END;
$$;

-- Signal des messages d'incident (temps réel, 31/10) :
-- `edition:<id>:public:incidents`, sujet public relu par le pouls, pour chaque
-- édition où le bandeau s'affiche. La cible se résout comme dans
-- `active_incidents()` : édition, journée, séance, organisation porteuse d'une
-- séance publiée, et pour un message global toutes les éditions (quelques
-- dizaines). En base : publier, corriger, retirer passent par plusieurs
-- fonctions et services, aucun n'oublie.
--
-- LA FENÊTRE D'AFFICHAGE N'ÉCRIT RIEN : un message programmé pour 14 h, ou qui
-- expire à 15 h, apparaît ou disparaît sans écriture. Le déclencheur dépose donc
-- un travail `live.incident_window` à chaque borne future ; le worker ne fait
-- que rejouer le signal (`live.signal_incident()`). File `live_incidents`, à
-- part de la file « live » qui n'est servie qu'avec Zoom configuré.
CREATE OR REPLACE FUNCTION live.signal_incident_editions(
    p_scope           live.incident_scope,
    p_event_id        uuid,
    p_event_day_id    uuid,
    p_session_id      uuid,
    p_organization_id uuid
)
RETURNS void
LANGUAGE plpgsql
AS $$
DECLARE
    v_event uuid;
BEGIN
    FOR v_event IN
        SELECT p_event_id WHERE p_scope = 'event'
        UNION
        SELECT d.event_id FROM event.event_days d
         WHERE p_scope = 'event_day' AND d.id = p_event_day_id
        UNION
        SELECT s.event_id FROM programme.sessions s
         WHERE p_scope = 'session' AND s.id = p_session_id
        UNION
        SELECT s.event_id FROM programme.sessions s
         WHERE p_scope = 'organization' AND s.organization_id = p_organization_id
           AND s.published_at IS NOT NULL
        UNION
        SELECT e.id FROM event.events e WHERE p_scope = 'global'
    LOOP
        IF v_event IS NOT NULL THEN
            PERFORM platform.signal('edition:' || v_event || ':public:incidents');
        END IF;
    END LOOP;
END;
$$;

CREATE OR REPLACE FUNCTION live.signal_incident(p_incident_id uuid)
RETURNS void
LANGUAGE plpgsql
AS $$
DECLARE
    v_row live.incidents;
BEGIN
    SELECT * INTO v_row FROM live.incidents
     WHERE id = p_incident_id AND published_at IS NOT NULL;
    IF FOUND THEN
        PERFORM live.signal_incident_editions(v_row.scope, v_row.event_id,
            v_row.event_day_id, v_row.session_id, v_row.organization_id);
    END IF;
END;
$$;

COMMENT ON FUNCTION live.signal_incident(uuid) IS
    'Signale `edition:<id>:public:incidents` aux éditions où le message publié s''affiche. Rejouée par le travail live.incident_window aux bornes de la fenêtre d''affichage.';

CREATE OR REPLACE FUNCTION live.tg_incidents_signal()
RETURNS trigger
LANGUAGE plpgsql
AS $$
DECLARE
    v_borne timestamptz;
BEGIN
    IF TG_OP <> 'INSERT' AND OLD.published_at IS NOT NULL THEN
        PERFORM live.signal_incident_editions(OLD.scope, OLD.event_id,
            OLD.event_day_id, OLD.session_id, OLD.organization_id);
    END IF;
    IF TG_OP = 'DELETE' OR NEW.published_at IS NULL THEN
        RETURN NULL;
    END IF;

    PERFORM live.signal_incident_editions(NEW.scope, NEW.event_id,
        NEW.event_day_id, NEW.session_id, NEW.organization_id);
    IF NEW.unpublished_at IS NULL THEN
        FOREACH v_borne IN ARRAY ARRAY[NEW.display_from, NEW.display_until] LOOP
            IF v_borne IS NOT NULL AND v_borne > now() THEN
                INSERT INTO platform.jobs (queue, task, payload, idempotency_key, run_at)
                VALUES ('live_incidents', 'live.incident_window',
                        jsonb_build_object('incident_id', NEW.id),
                        NEW.id::text || ':' || extract(epoch FROM v_borne)::bigint,
                        v_borne)
                ON CONFLICT DO NOTHING;
            END IF;
        END LOOP;
    END IF;
    RETURN NULL;
END;
$$;

CREATE TRIGGER tg_incidents_signal
    AFTER INSERT OR UPDATE OR DELETE ON live.incidents
    FOR EACH ROW EXECUTE FUNCTION live.tg_incidents_signal();

-- Ce que le lecteur d'une session doit afficher à l'instant présent : les
-- incidents de la session, de sa journée, de son événement, de l'organisation
-- porteuse, et les messages globaux — en une seule requête.
--
-- Contrat d'interface avec le module Programmation : programme.sessions expose
-- (id, event_id, event_day_id, organization_id). Écrite en PL/pgSQL pour rester
-- créable indépendamment de l'ordre de chargement des fichiers.
CREATE OR REPLACE FUNCTION live.active_incidents(
    p_session_id uuid,
    p_at         timestamptz DEFAULT now()
)
RETURNS TABLE (
    incident_id    uuid,
    scope          live.incident_scope,
    severity       live.incident_severity,
    kind_code      text,
    title          platform.i18n_text,
    message        platform.i18n_text,
    action_url     platform.url,
    is_dismissible boolean,
    display_from   timestamptz,
    display_until  timestamptz
)
LANGUAGE plpgsql
STABLE
AS $$
DECLARE
    v_event_id uuid;
    v_day_id   uuid;
    v_org_id   uuid;
BEGIN
    SELECT s.event_id, s.event_day_id, s.organization_id
      INTO v_event_id, v_day_id, v_org_id
      FROM programme.sessions s
     WHERE s.id = p_session_id;

    RETURN QUERY
    SELECT i.id, i.scope, i.severity, i.incident_kind_code, i.title, i.message,
           i.action_url, i.is_dismissible, i.display_from, i.display_until
    FROM live.incidents i
    WHERE i.published_at IS NOT NULL
      AND i.unpublished_at IS NULL
      AND i.display_from <= p_at
      AND (i.display_until IS NULL OR i.display_until > p_at)
      AND (
             i.scope = 'global'
          OR (i.scope = 'session'      AND i.session_id      = p_session_id)
          OR (i.scope = 'event_day'    AND i.event_day_id    = v_day_id)
          OR (i.scope = 'event'        AND i.event_id        = v_event_id)
          OR (i.scope = 'organization' AND i.organization_id = v_org_id)
         )
    ORDER BY i.severity DESC, i.display_from DESC;
END;
$$;

COMMENT ON FUNCTION live.active_incidents(uuid, timestamptz) IS
    'Incidents à afficher maintenant pour une session, en remontant sa journée, son événement et son organisation porteuse.';

-- Ce que le BACK-OFFICE doit voir pour une édition : TOUS les incidents qui la
-- concernent, quel que soit leur état — publiés, programmés, rédigés, expirés,
-- dépubliés — avec leur cible résolue.
--
-- SYMÉTRIQUE DE active_incidents(session), ET DANS L'AUTRE SENS. Celle-là
-- REMONTE la hiérarchie depuis une séance ; celle-ci la DESCEND depuis une
-- édition : ses journées, ses séances, les organisations qui y portent une
-- séance, plus les messages globaux. Sans elle, le tableau de bord (écran A6) et
-- l'écran des messages d'incident (A13) recomposeraient chacun ce balayage, et
-- le premier incident de portée `organization` oublié par l'un des deux
-- passerait inaperçu là où il est publié.
--
-- L'INCIDENT GLOBAL EST RENVOYÉ POUR TOUTE ÉDITION : il s'affiche partout, et
-- une équipe qui pilote une COP doit savoir qu'un bandeau de maintenance couvre
-- son pavillon.
--
-- L'ÉTAT EST CALCULÉ ICI, ET NULLE PART AILLEURS (A13). Un incident ne se lit
-- pas à sa seule existence : il est publié ou non, sa fenêtre est ouverte,
-- à venir ou close, et il a pu être dépublié à la main. Ces quatre conditions
-- cumulées sont exactement celles que la v1 oubliait une par une — d'où ses
-- bandeaux restés en ligne des mois. Les laisser recomposer par chaque appelant
-- garantissait qu'un écran finirait par les compter autrement qu'un autre.
CREATE OR REPLACE FUNCTION live.event_incidents(
    p_event_id uuid,
    p_at       timestamptz DEFAULT now()
)
RETURNS TABLE (
    incident_id       uuid,
    scope             live.incident_scope,
    severity          live.incident_severity,
    kind_code         text,
    title             platform.i18n_text,
    message           platform.i18n_text,
    action_url        platform.url,
    is_dismissible    boolean,
    display_from      timestamptz,
    display_until     timestamptz,
    -- La cible, résolue : le back-office affiche « Salle Amazonie » ou
    -- « Atelier de négociation », pas un identifiant.
    target_id         uuid,
    target_label      text,
    -- 'active' | 'scheduled' | 'draft' | 'expired' | 'unpublished'
    state             text,
    published_at      timestamptz,
    published_by      uuid,
    published_by_name text,
    unpublished_at    timestamptz,
    unpublish_reason  text,
    created_at        timestamptz,
    updated_at        timestamptz
)
LANGUAGE plpgsql
STABLE
AS $$
BEGIN
    RETURN QUERY
    SELECT i.id, i.scope, i.severity, i.incident_kind_code, i.title, i.message,
           i.action_url, i.is_dismissible, i.display_from, i.display_until,
           COALESCE(i.session_id, i.event_day_id, i.organization_id, i.event_id) AS target_id,
           COALESCE(platform.t(s.title),
                    -- Une journée peut n'avoir aucun titre : sa date la désigne alors.
                    COALESCE(platform.t(d.title), to_char(d.day_date, 'DD/MM/YYYY')),
                    o.legal_name,
                    platform.t(e.title)) AS target_label,
           CASE
               WHEN i.unpublished_at IS NOT NULL                                  THEN 'unpublished'
               WHEN i.published_at IS NULL                                        THEN 'draft'
               WHEN i.display_until IS NOT NULL AND i.display_until <= p_at       THEN 'expired'
               WHEN i.display_from > p_at                                         THEN 'scheduled'
               ELSE 'active'
           END AS state,
           i.published_at, i.published_by, pub.display_name,
           i.unpublished_at, i.unpublish_reason,
           i.created_at, i.updated_at
    FROM live.incidents i
    LEFT JOIN programme.sessions s   ON s.id = i.session_id
    LEFT JOIN event.event_days   d   ON d.id = i.event_day_id
    LEFT JOIN org.organizations  o   ON o.id = i.organization_id
    LEFT JOIN event.events       e   ON e.id = i.event_id
    LEFT JOIN identity.people    pub ON pub.id = i.published_by
    WHERE (
             i.scope = 'global'
          OR (i.scope = 'event'     AND i.event_id = p_event_id)
          OR (i.scope = 'event_day' AND EXISTS (
                 SELECT 1 FROM event.event_days ed
                  WHERE ed.id = i.event_day_id AND ed.event_id = p_event_id))
          OR (i.scope = 'session'   AND EXISTS (
                 SELECT 1 FROM programme.sessions ss
                  WHERE ss.id = i.session_id AND ss.event_id = p_event_id))
          -- Portée `organization` : l'incident ne concerne cette édition que si
          -- l'organisation y anime effectivement une séance. Une ONG en panne de
          -- visioconférence sur une autre COP n'a rien à faire ici.
          OR (i.scope = 'organization' AND EXISTS (
                 SELECT 1 FROM programme.sessions ss
                  WHERE ss.organization_id = i.organization_id
                    AND ss.event_id = p_event_id))
         )
    -- LES ACTIFS D'ABORD, puis ce qui va parler, puis ce qui est en attente de
    -- décision, puis l'historique : l'ordre dans lequel l'équipe agit.
    ORDER BY CASE
                 WHEN i.unpublished_at IS NOT NULL                            THEN 4
                 WHEN i.published_at IS NULL                                  THEN 2
                 WHEN i.display_until IS NOT NULL AND i.display_until <= p_at THEN 4
                 WHEN i.display_from > p_at                                   THEN 1
                 ELSE 0
             END,
             i.severity DESC, i.display_from DESC;
END;
$$;

COMMENT ON FUNCTION live.event_incidents(uuid, timestamptz) IS
    'Tous les incidents d''une édition, toutes portées et tous états confondus, cible résolue et état calculé (actif, programmé, rédigé, expiré, dépublié). Écran A13.';

-- Ce que le tableau de bord et le bandeau public consomment : la seule part
-- ACTIVE de la fonction ci-dessus. Écrite au-dessus d'elle plutôt qu'à côté :
-- deux balayages de portée qui divergent, et le même incident s'affiche dans un
-- écran sans apparaître dans l'autre.
CREATE OR REPLACE FUNCTION live.active_incidents_for_event(
    p_event_id uuid,
    p_at       timestamptz DEFAULT now()
)
RETURNS TABLE (
    incident_id    uuid,
    scope          live.incident_scope,
    severity       live.incident_severity,
    kind_code      text,
    title          platform.i18n_text,
    message        platform.i18n_text,
    action_url     platform.url,
    is_dismissible boolean,
    display_from   timestamptz,
    display_until  timestamptz,
    target_id      uuid,
    target_label   text
)
LANGUAGE plpgsql
STABLE
AS $$
BEGIN
    RETURN QUERY
    SELECT x.incident_id, x.scope, x.severity, x.kind_code, x.title, x.message,
           x.action_url, x.is_dismissible, x.display_from, x.display_until,
           x.target_id, x.target_label
    FROM live.event_incidents(p_event_id, p_at) x
    WHERE x.state = 'active'
    ORDER BY x.severity DESC, x.display_from DESC;
END;
$$;

COMMENT ON FUNCTION live.active_incidents_for_event(uuid, timestamptz) IS
    'Incidents actifs d''une édition, toutes portées confondues (globale, édition, journée, séance, organisation qui y anime). Part active de live.event_incidents().';

-- La page d'une activité, sa salle, la page d'une journée spéciale (31/10) :
-- les messages actifs qui concernent CES activités. Le global et l'édition
-- toujours ; une journée, une séance, une organisation seulement si l'une des
-- activités s'y rattache. Écrite sur active_incidents_for_event() pour garder
-- la même cible résolue que la page de programmation. Les activités non
-- publiées ou d'une autre édition sont ignorées : rien n'en fuit.
CREATE OR REPLACE FUNCTION live.active_incidents_for_sessions(
    p_event_id    uuid,
    p_session_ids uuid[],
    p_at          timestamptz DEFAULT now()
)
RETURNS TABLE (
    incident_id    uuid,
    scope          live.incident_scope,
    severity       live.incident_severity,
    kind_code      text,
    title          platform.i18n_text,
    message        platform.i18n_text,
    action_url     platform.url,
    is_dismissible boolean,
    display_from   timestamptz,
    display_until  timestamptz,
    target_id      uuid,
    target_label   text
)
LANGUAGE sql
STABLE
AS $$
    WITH cibles AS (
        SELECT s.id, s.event_day_id, s.organization_id
          FROM programme.sessions s
         WHERE s.event_id = p_event_id
           AND s.id = ANY (p_session_ids)
           AND s.published_at IS NOT NULL
    )
    SELECT x.*
      FROM live.active_incidents_for_event(p_event_id, p_at) x
     WHERE x.scope IN ('global', 'event')
        OR (x.scope = 'session'      AND x.target_id IN (SELECT id FROM cibles))
        OR (x.scope = 'event_day'    AND x.target_id IN (SELECT event_day_id FROM cibles))
        OR (x.scope = 'organization' AND x.target_id IN (SELECT organization_id FROM cibles))
     ORDER BY x.severity DESC, x.display_from DESC;
$$;

COMMENT ON FUNCTION live.active_incidents_for_sessions(uuid, uuid[], timestamptz) IS
    'Incidents actifs concernant des activités publiées d''une édition : globaux, de l''édition, de leurs journées, d''elles-mêmes, de leurs organisations porteuses. Page d''une activité et d''une journée spéciale.';

-- -----------------------------------------------------------------------------
-- 7. Intégration inter-modules
-- -----------------------------------------------------------------------------

-- La fusion d'organisations (org.merge_organizations) doit réaffecter les
-- incidents ciblant l'organisation absorbée.
INSERT INTO org.organization_references (ref_schema, ref_table, ref_column, strategy) VALUES
    ('live', 'incidents', 'organization_id', 'reassign')
ON CONFLICT DO NOTHING;

-- Vocabulaire ouvert des natures d'incident (aucun ENUM : l'IFDD complète la
-- liste depuis le back-office).
INSERT INTO reference.taxonomies (code, label, description, is_multi_select, is_hierarchical, is_system) VALUES
    ('incident_kind', '{"fr":"Natures d''incident","en":"Incident kinds"}',
     '{"fr":"Cause d''un message affiché aux téléspectateurs","en":"Cause of a message shown to viewers"}',
     false, false, false)
ON CONFLICT (code) DO NOTHING;

INSERT INTO reference.taxonomy_terms (taxonomy_code, code, label, sort_order) VALUES
    ('incident_kind', 'technical_issue',   '{"fr":"Problème technique","en":"Technical issue"}', 10),
    ('incident_kind', 'connection_issue',  '{"fr":"Problème de connexion","en":"Connection issue"}', 20),
    ('incident_kind', 'delay',             '{"fr":"Retard","en":"Delay"}', 30),
    -- Ajouté en écrivant l'écran A13 : le cas le plus fréquent d'une COP, et
    -- celui que le commanditaire nomme en premier. Une activité qui déborde
    -- n'est ni un simple retard (elle en cause un, ailleurs) ni un changement
    -- d'horaire (rien n'a été décidé) : c'est un fait constaté en direct.
    ('incident_kind', 'overrun',           '{"fr":"Débordement sur le créneau suivant","en":"Overrun into the next slot"}', 35),
    ('incident_kind', 'schedule_change',   '{"fr":"Changement d''horaire","en":"Schedule change"}', 40),
    ('incident_kind', 'room_change',       '{"fr":"Changement de salle","en":"Room change"}', 50),
    ('incident_kind', 'cancellation',      '{"fr":"Annulation","en":"Cancellation"}', 60),
    ('incident_kind', 'speaker_absence',   '{"fr":"Absence d''un intervenant","en":"Speaker absence"}', 70),
    ('incident_kind', 'information',       '{"fr":"Information","en":"Information"}', 80)
ON CONFLICT (taxonomy_code, code) DO NOTHING;

-- Rattachement de l'enregistrement à la médiathèque. Posé conditionnellement :
-- le module Direct reste chargeable seul, sans le module média (extraction en
-- service autonome, base de test, jeu de reprise partiel).
DO $$
BEGIN
    IF to_regclass('media.assets') IS NOT NULL
       AND NOT EXISTS (SELECT 1 FROM pg_constraint WHERE conname = 'xmod_fk_streams_recording_asset') THEN
        ALTER TABLE live.streams
            ADD CONSTRAINT xmod_fk_streams_recording_asset
            FOREIGN KEY (recording_asset_id) REFERENCES media.assets(id) ON DELETE SET NULL;
    END IF;
END
$$;

COMMENT ON COLUMN live.streams.recording_asset_id IS
    'media.assets.id du replay archivé. FK xmod_fk_streams_recording_asset posée dès que le module média est présent.';

-- -----------------------------------------------------------------------------
-- Rediffusion dans la programmation publique (étape 5 de Guide Négo, spec 017)
--
-- programme.v_public_schedule naît dans 075, où live.streams n'existe pas
-- encore : elle se REDÉFINIT ICI EN ENTIER, colonnes de 075 identiques et dans
-- le même ordre (leurs commentaires y restent), avec deux colonnes en queue.
-- Toute modification de la vue se reporte dans les deux fichiers — sauf les
-- colonnes venues APRÈS la rediffusion (logo et type de l'organisation, 30/09 ;
-- dossiers d'une séance commune, 01/11 ; sigle bien connu, 02/11 ; organisation hôte, 03/11 ; fichier de replay, 12/11) : elles n'existent qu'ici, car les poser dans 075 les placerait avant
-- `replay_url` et l'ordre des colonnes différerait de celui de la production.
--
-- UNE SEULE REDIFFUSION PAR SÉANCE (LATERAL … LIMIT 1) : une ligne de la vue est
-- un bloc du calendrier, et deux rediffusions ne doivent jamais en faire deux.
-- La principale d'abord, puis la plus récente.
--
-- Disponible = une ligne `replay` non annulée, ou un direct devenu consultable
-- (`replay_url` posé) ; `replay_available_at` nul ou passé ; une adresse
-- effective. L'adresse : `replay_url`, à défaut `watch_url`, à défaut l'URL
-- d'intégration construite par live.build_embed_url(), à défaut (12/11/2026,
-- webinaires) l'adresse du fichier déposé (`recording_asset_id`), prêt et public.
-- Durée en secondes : celle de l'enregistrement archivé (media.assets), de la
-- ligne ou de son direct d'origine, à défaut la durée de diffusion constatée.
-- La rediffusion est publique, comme le direct sur le site (tranché le 26/09).
-- -----------------------------------------------------------------------------
CREATE OR REPLACE VIEW programme.v_public_schedule AS
SELECT
    s.id,
    s.event_id,
    s.event_day_id,
    s.proposal_id,
    s.slug,
    s.title,
    s.summary,
    s.starts_at,
    s.ends_at,
    s.timezone,
    s.format,
    s.status,
    s.room_id,
    r.name                AS room_name,
    s.organization_id,
    o.legal_name          AS organization_name,
    o.acronym             AS organization_acronym,
    c.iso2                AS organization_country_code,
    c.name                AS organization_country,
    s.is_streamed,
    s.broadcast_channel_id,
    s.capacity,
    COALESCE((
        SELECT jsonb_agg(jsonb_build_object(
                   'slug', t.slug, 'title', t.title, 'color', t.color_hex, 'kind', t.kind,
                   'is_highlight', st.is_highlight)
               ORDER BY st.sort_order, t.sort_order)
        FROM programme.session_tracks st
        JOIN event.programme_tracks t ON t.id = st.track_id
        WHERE st.session_id = s.id AND t.published_at IS NOT NULL
    ), '[]'::jsonb) AS tracks,
    COALESCE(
        media.attached_image('programme', 'sessions',  s.id,          'cover'),
        media.attached_image('programme', 'proposals', s.proposal_id, 'cover')
    ) AS cover,
    CASE
        WHEN s.status = 'cancelled'          THEN 'cancelled'
        WHEN s.status = 'postponed'          THEN 'postponed'
        WHEN now() < s.starts_at             THEN 'upcoming'
        WHEN now() BETWEEN s.starts_at AND s.ends_at THEN 'ongoing'
        ELSE 'past'
    END AS temporal_state,
    (SELECT count(*) FROM programme.registrations rg
      WHERE rg.session_id = s.id AND rg.status IN ('registered', 'attended')) AS registered_count,
    reference.terms_of('programme', 'sessions', s.id, 'activity_theme') AS theme_codes,
    reference.term_badges('programme', 'sessions', s.id, 'activity_theme') AS themes,
    s.waitlist_enabled,
    s.registration_required,
    s.registration_opens_at,
    s.registration_closes_at,
    (SELECT count(*) FROM programme.registrations rg
      WHERE rg.session_id = s.id AND rg.status = 'waitlisted') AS waitlisted_count,
    s.listing_changed_at,
    COALESCE(p.language_codes, (
        SELECT array_agg(DISTINCT l ORDER BY l)
        FROM programme.session_proposals sp
        JOIN programme.proposals pp ON pp.id = sp.proposal_id
        CROSS JOIN unnest(pp.language_codes) AS l
        WHERE sp.session_id = s.id
    )) AS language_codes,
    rp.url              AS replay_url,
    rp.duration_seconds AS replay_duration_seconds,
    media.attached_image('org', 'organizations', o.id, 'logo') AS organization_logo,
    o.organization_type_code,
    -- Séance commune (01/11) : les dossiers réunis dans l'ordre d'affichage,
    -- chacun avec son titre d'origine, sa couverture et son organisation
    -- porteuse ; [] pour une séance ordinaire. Les colonnes organization_*
    -- portent alors le premier dossier (organization_id de la séance).
    COALESCE((
        SELECT jsonb_agg(jsonb_build_object(
                   'proposal_id', sp.proposal_id,
                   'sort_order', sp.sort_order,
                   'title', sp.title,
                   'cover', media.attached_image('programme', 'proposals', sp.proposal_id, 'cover'),
                   'organization', jsonb_build_object(
                       'id', po.id,
                       'name', po.legal_name,
                       'acronym', po.acronym,
                       'acronym_well_known', po.acronym_well_known,
                       'country_code', pc.iso2,
                       'country', pc.name,
                       'type_code', po.organization_type_code,
                       'logo', media.attached_image('org', 'organizations', po.id, 'logo')))
               ORDER BY sp.sort_order, sp.added_at)
        FROM programme.session_proposals sp
        JOIN programme.proposals pp   ON pp.id = sp.proposal_id
        JOIN org.organizations po     ON po.id = pp.organization_id
        LEFT JOIN reference.countries pc ON pc.id = po.country_id
        WHERE sp.session_id = s.id
    ), '[]'::jsonb) AS proposals,
    COALESCE(o.acronym_well_known, false) AS organization_acronym_well_known,
    COALESCE(o.hosts_pavilion, false)     AS organization_hosts_pavilion,
    COALESCE(rp.is_file, false)           AS replay_is_file
FROM programme.sessions s
LEFT JOIN event.rooms r          ON r.id = s.room_id
LEFT JOIN org.organizations o    ON o.id = s.organization_id
LEFT JOIN reference.countries c  ON c.id = o.country_id
LEFT JOIN programme.proposals p  ON p.id = s.proposal_id
LEFT JOIN LATERAL (
    SELECT COALESCE(ls.replay_url::text, ls.watch_url::text,
                    live.build_embed_url(ls.provider, ls.embed_id), f.url) AS url,
           (COALESCE(ls.replay_url::text, ls.watch_url::text,
                     live.build_embed_url(ls.provider, ls.embed_id)) IS NULL) AS is_file,
           COALESCE(round(a.duration_seconds)::int,
                    round(oa.duration_seconds)::int,
                    round(extract(epoch FROM ls.ended_at - ls.started_at))::int,
                    round(extract(epoch FROM og.ended_at - og.started_at))::int) AS duration_seconds
      FROM live.streams ls
      LEFT JOIN media.assets a  ON a.id  = ls.recording_asset_id
      LEFT JOIN live.streams og ON og.id = ls.replay_of_id
      LEFT JOIN media.assets oa ON oa.id = og.recording_asset_id
      -- Le fichier déposé (webinaires, 12/11/2026) : servi seulement prêt,
      -- non supprimé et public, comme une image de la page.
      LEFT JOIN LATERAL (
          SELECT media.object_url(a.bucket, a.object_key) AS url
           WHERE a.status = 'ready' AND a.deleted_at IS NULL AND a.visibility = 'public'
      ) f ON true
     WHERE ls.session_id = s.id
       AND ls.status <> 'cancelled'
       AND (ls.kind = 'replay' OR ls.replay_url IS NOT NULL)
       AND (ls.replay_available_at IS NULL OR ls.replay_available_at <= now())
       AND COALESCE(ls.replay_url::text, ls.watch_url::text,
                    live.build_embed_url(ls.provider, ls.embed_id), f.url) IS NOT NULL
     ORDER BY ls.is_primary DESC, ls.replay_available_at DESC NULLS LAST, ls.id DESC
     LIMIT 1
) rp ON true
WHERE s.published_at IS NOT NULL;

COMMENT ON COLUMN programme.v_public_schedule.replay_url IS
    'Adresse de LA rediffusion disponible de la séance (une au plus), nulle sinon.';
COMMENT ON COLUMN programme.v_public_schedule.replay_duration_seconds IS
    'Durée de la rediffusion en secondes entières : enregistrement archivé, à défaut durée de diffusion constatée.';
COMMENT ON COLUMN programme.v_public_schedule.organization_logo IS
    'Logo de l''organisation porteuse, rendu par media.attached_image() comme la couverture ; nul sans organisation ou sans logo servable.';
COMMENT ON COLUMN programme.v_public_schedule.organization_type_code IS
    'Type de l''organisation porteuse (code de la taxonomie organization_type) : public_national_institution fait afficher le drapeau de son pays. Nul sans organisation.';
COMMENT ON COLUMN programme.v_public_schedule.proposals IS
    'Séance commune : dossiers réunis (titre d''origine, couverture, organisation porteuse avec logo, pays et sigle bien connu), dans l''ordre d''affichage ; [] pour une séance ordinaire.';
COMMENT ON COLUMN programme.v_public_schedule.organization_acronym_well_known IS
    'Le sigle de l''organisation porteuse est bien connu du public : là où la place manque, le site n''affiche que lui. Faux sans organisation.';
COMMENT ON COLUMN programme.v_public_schedule.replay_is_file IS
    'La rediffusion est un fichier déposé (vidéo de la médiathèque, lue par un lecteur vidéo), et non une vidéo hébergée (YouTube…). Faux sans rediffusion.';
COMMENT ON COLUMN programme.v_public_schedule.organization_hosts_pavilion IS
    'L''organisation porteuse est l''hôte du pavillon (l''IFDD) : le site signale l''activité par le cercle de l''OIF. Faux sans organisation.';

-- -----------------------------------------------------------------------------
-- 8. WEBINAIRES : présence par segments de connexion (12/11/2026)
--
-- Le bilan d'un webinaire veut la courbe des connexions minute par minute et
-- la durée de présence de chacun. Ce qui existait ne le donne pas :
-- live.meeting_participants ne garde que la première entrée et la dernière
-- sortie d'un inscrit, live.meeting_presences la dernière entrée et la
-- dernière sortie d'une connexion. Ici, UNE LIGNE PAR PASSAGE dans la salle,
-- quelle que soit la source :
--   zoom_webhook  `meeting.participant_joined` / `_left`, au fil de l'eau ;
--   zoom_report   rapport de participants Zoom relu après la séance ;
--   teams_report  rapport de présence Teams importé à la main. Il ne donne
--                 que première entrée, dernière sortie et durée : une ligne par
--                 personne, sans courbe (analytics ne trace la courbe qu'avec
--                 les sources Zoom).
-- L'import est rejouable : un passage se reconnaît à (réunion, source,
-- participant, entrée). Chaque écriture recalcule la présence de l'inscription
-- rapprochée (programme.record_attendance).
-- -----------------------------------------------------------------------------
CREATE TABLE live.attendance_segments (
    id               uuid        PRIMARY KEY DEFAULT platform.uuid_v7(),
    meeting_id       uuid        NOT NULL REFERENCES live.meetings(id) ON DELETE CASCADE,
    -- Inscription rapprochée (lien personnel Zoom, ou adresse du rapport Teams) ;
    -- NULL : hôte, panéliste ou entrée non reconnue, comptés dans la courbe.
    registration_id  uuid        CONSTRAINT xmod_fk_attendance_segments_registration
                                 REFERENCES programme.registrations(id) ON DELETE SET NULL,
    -- Zoom `participant_uuid` (à défaut `user_id`, l'adresse) ; Teams : l'adresse,
    -- à défaut le nom affiché.
    participant_key  text        NOT NULL CHECK (length(participant_key) BETWEEN 1 AND 320),
    -- Nom et adresse tels que le fournisseur les donne : seuls moyens de
    -- rapprocher un rapport Teams d'une inscription.
    display_name     text,
    email            platform.email,
    source           text        NOT NULL CHECK (source IN ('zoom_webhook', 'zoom_report', 'teams_report')),
    joined_at        timestamptz NOT NULL,
    -- NULL : encore dans la salle (notification de sortie pas encore reçue).
    left_at          timestamptz,
    imported_at      timestamptz NOT NULL DEFAULT now(),
    CONSTRAINT ck_attendance_segments_period CHECK (left_at IS NULL OR left_at >= joined_at),
    CONSTRAINT ux_attendance_segments UNIQUE (meeting_id, source, participant_key, joined_at)
);

CREATE INDEX ix_attendance_segments_registration ON live.attendance_segments (registration_id)
    WHERE registration_id IS NOT NULL;

COMMENT ON TABLE live.attendance_segments IS
    'Passages dans la salle d''une réunion (entrée, sortie) : notifications ou rapport Zoom, rapport Teams importé. Source des durées et de la courbe des connexions des webinaires.';
COMMENT ON COLUMN live.attendance_segments.email IS
    'Adresse donnée par le fournisseur, donnée personnelle : sert au rapprochement et à rien d''autre ; jamais exportée.';

-- La présence de l'inscription suit ses segments : première entrée, durée
-- totale des passages fusionnés (deux onglets ouverts ne comptent pas double).
-- Un passage sans sortie ne compte rien tant qu'elle n'est pas connue.
CREATE OR REPLACE FUNCTION live.tg_attendance_segments_record()
RETURNS trigger
LANGUAGE plpgsql
AS $$
DECLARE
    v_reg     uuid;
    v_first   timestamptz;
    v_minutes integer;
BEGIN
    FOR v_reg IN
        SELECT DISTINCT x FROM unnest(ARRAY[
            CASE WHEN TG_OP <> 'DELETE' THEN NEW.registration_id END,
            CASE WHEN TG_OP <> 'INSERT' THEN OLD.registration_id END]) AS x
        WHERE x IS NOT NULL
    LOOP
        SELECT min(sg.joined_at),
               COALESCE(round(extract(epoch FROM (
                   SELECT sum(upper(r) - lower(r))
                     FROM unnest(range_agg(tstzrange(sg.joined_at, COALESCE(sg.left_at, sg.joined_at), '[]'))) AS r
               )) / 60), 0)::int
          INTO v_first, v_minutes
          FROM live.attendance_segments sg
         WHERE sg.registration_id = v_reg;

        PERFORM programme.record_attendance(v_reg, v_first, v_minutes);
    END LOOP;
    RETURN NULL;
END;
$$;

CREATE TRIGGER tg_attendance_segments_record
    AFTER INSERT OR UPDATE OR DELETE ON live.attendance_segments
    FOR EACH ROW EXECUTE FUNCTION live.tg_attendance_segments_record();

-- Un hôte Zoom à part pour les webinaires sépare leur quota (100 créations ou
-- modifications de réunion par jour et par hôte) et leurs réunions simultanées
-- de ceux des COP. Sans valeur, ils partagent l'hôte des activités.
INSERT INTO platform.settings (key, value, description) VALUES
    ('live.zoom.webinar_host_user', 'null',
     'Compte hôte Zoom des séances de webinaires (identifiant ou adresse). null : l''hôte des activités des COP.'),
    -- Éteint : la portée « report:read » de l'application Zoom n'est pas
    -- vérifiée. Sans elle, la présence ne vient que des webhooks.
    ('live.zoom.attendance_report', 'false',
     'Vrai : après une séance de webinaire Zoom, la présence est relue dans le rapport des participants (portée report:read requise).')
ON CONFLICT (key) DO NOTHING;
