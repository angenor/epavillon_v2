-- =============================================================================
-- ePavillon v2 — 110_engagement.sql
-- Module Engagement : notifications in-app, emails transactionnels et leur
-- délivrabilité, rappels programmés, commentaires et réactions, messagerie
-- directe, mise en relation, infolettres.
--
-- Dépend de : 000_bootstrap.sql, 010_platform.sql, 020_reference.sql,
--             030_identity.sql, 040_organizations.sql, event, programme, media.
--
-- RÈGLE CARDINALE — CE MODULE N'ENVOIE RIEN.
-- Il enregistre des INTENTIONS (« cette personne doit recevoir ceci, à cette
-- heure, sur ce canal ») et des TRACES (« voici ce qui est parti, et ce que le
-- fournisseur en a dit »). L'exécution réelle — appel SMTP/API, rendu du
-- modèle, gestion du backoff — appartient au worker, qui consomme
-- `platform.jobs` et `platform.outbox_events`. Aucune fonction de ce fichier ne
-- doit ouvrir de connexion sortante : c'est ce qui permet de rejouer, d'auditer
-- et, le jour venu, d'extraire l'expédition dans un service dédié sans toucher
-- au schéma.
-- =============================================================================

-- -----------------------------------------------------------------------------
-- 1. Catalogue des types de notification
--
-- DÉFAUT V1 CORRIGÉ — `notification_type` était un ENUM fermé de 8 valeurs
-- ('activity_validation', 'connection_request', ...). Chaque fonctionnalité
-- nouvelle imposait un `ALTER TYPE ... ADD VALUE`, donc une migration, un
-- déploiement, et un ENUM qui ne pouvait plus être réduit (PostgreSQL ne sait
-- pas retirer une valeur d'ENUM). En v2, le type de notification est une CLÉ
-- TEXTE déclarée en table : ajouter une notification devient un INSERT, la
-- désactiver un UPDATE, et le catalogue porte lui-même son modèle d'email, ses
-- canaux par défaut et sa criticité.
--
-- Le CANAL, lui, reste un ENUM : il énumère des capacités techniques de la
-- plateforme (trois implémentations d'expédition), pas des cas d'usage métier.
-- Il ne bouge qu'avec le code du worker.
-- -----------------------------------------------------------------------------
CREATE TYPE engagement.notification_channel AS ENUM ('in_app', 'email', 'push');

CREATE TYPE engagement.notification_criticality AS ENUM (
    'critical',   -- sécurité, RGPD, annulation de session : NON désactivable par l'utilisateur
    'important',  -- décision sur une proposition, confirmation d'inscription
    'normal',     -- rappels, réponses à un commentaire
    'low'         -- suggestions, animation éditoriale
);

CREATE TABLE engagement.notification_types (
    code               text PRIMARY KEY
                       CHECK (code ~ '^[a-z_]+\.[a-z_]+\.[a-z_]+$'),   -- même grammaire que outbox_events.event_type
    module_code        text        NOT NULL REFERENCES platform.modules(code) ON DELETE CASCADE,
    label              platform.i18n_text NOT NULL,
    description        platform.i18n_text,
    default_channels   engagement.notification_channel[] NOT NULL DEFAULT '{in_app}',
    criticality        engagement.notification_criticality NOT NULL DEFAULT 'normal',
    -- Modèle d'email associé (FK ajoutée après la création de message_templates).
    default_template_id uuid,
    -- Variables que l'émetteur s'engage à fournir : contrat vérifiable en test.
    expected_variables text[]      NOT NULL DEFAULT '{}',
    is_active          boolean     NOT NULL DEFAULT true,
    created_at         timestamptz NOT NULL DEFAULT now(),
    updated_at         timestamptz NOT NULL DEFAULT now(),
    CONSTRAINT ck_notification_types_channels CHECK (array_length(default_channels, 1) >= 1)
);

CREATE TRIGGER tg_notification_types_updated_at
    BEFORE UPDATE ON engagement.notification_types
    FOR EACH ROW EXECUTE FUNCTION platform.tg_set_updated_at();

COMMENT ON TABLE engagement.notification_types IS
    'Catalogue ouvert des types de notification. Remplace l''ENUM fermé de la v1 : une notification nouvelle est un INSERT, pas une migration.';
COMMENT ON COLUMN engagement.notification_types.criticality IS
    'Une notification « critical » ignore les préférences utilisateur : sécurité du compte, annulation de session, obligations légales.';

-- -----------------------------------------------------------------------------
-- 2. Notifications in-app
-- -----------------------------------------------------------------------------
CREATE TABLE engagement.notifications (
    id             uuid        PRIMARY KEY DEFAULT platform.uuid_v7(),
    person_id      uuid        NOT NULL CONSTRAINT xmod_fk_notifications_person
                               REFERENCES identity.people(id) ON DELETE CASCADE,
    type_code      text        NOT NULL REFERENCES engagement.notification_types(code) ON DELETE RESTRICT,

    -- Deux modes d'alimentation : texte figé au moment de l'événement (i18n), ou
    -- variables rendues à l'affichage via le modèle du type. Le second garde les
    -- notifications traduisibles a posteriori et allège fortement le stockage.
    title          platform.i18n_text,
    body           platform.i18n_text,
    variables      jsonb       NOT NULL DEFAULT '{}'::jsonb,

    -- Lien de rebond : chemin relatif Nuxt, jamais une URL absolue (les domaines
    -- de préproduction et de production ne doivent pas fuiter dans les données).
    link_path      text        CHECK (link_path IS NULL OR link_path ~ '^/'),

    -- Sujet visé, en lecture seule : permet « tout marquer comme lu sur cette
    -- session » sans connaître le module émetteur.
    subject_schema text,
    subject_table  text,
    subject_id     uuid,

    -- Regroupement d'affichage : « 3 nouveaux commentaires sur votre activité »
    -- au lieu de trois lignes. Le worker incrémente `group_count` sur la
    -- notification non lue portant la même clé plutôt que d'en créer une autre.
    group_key      text,
    group_count    integer     NOT NULL DEFAULT 1 CHECK (group_count >= 1),

    read_at        timestamptz,
    archived_at    timestamptz,
    created_at     timestamptz NOT NULL DEFAULT now(),

    CONSTRAINT ck_notifications_content
        CHECK (title IS NOT NULL OR variables <> '{}'::jsonb),
    CONSTRAINT ck_notifications_subject
        CHECK (num_nonnulls(subject_schema, subject_table, subject_id) IN (0, 3))
);

-- Index partiel : la requête la plus fréquente de l'application (badge « non
-- lues ») ne parcourt que la fraction vivante de la table.
CREATE INDEX ix_notifications_unread
    ON engagement.notifications (person_id, created_at DESC)
    WHERE read_at IS NULL AND archived_at IS NULL;

CREATE INDEX ix_notifications_person   ON engagement.notifications (person_id, created_at DESC);
CREATE INDEX ix_notifications_subject  ON engagement.notifications (subject_schema, subject_table, subject_id)
    WHERE subject_id IS NOT NULL;
CREATE UNIQUE INDEX ux_notifications_group
    ON engagement.notifications (person_id, group_key)
    WHERE group_key IS NOT NULL AND read_at IS NULL;

COMMENT ON TABLE engagement.notifications IS
    'Notifications in-app. Écrites dans la transaction métier ; l''éventuel doublage par email passe par platform.jobs.';

-- -----------------------------------------------------------------------------
-- 3. Préférences fines par type ET par canal
--
-- DÉFAUT V1 CORRIGÉ — la v1 stockait `users.notification_preferences jsonb` en
-- vrac : structure non contrainte, non requêtable (« qui accepte les rappels
-- email ? » imposait un scan complet avec extraction JSON), et impossible à
-- faire évoluer sans risque de clés orphelines. Ici, une ligne = un arbitrage
-- explicite, indexable et joignable.
-- Absence de ligne = on retombe sur `default_channels` du type : l'utilisateur
-- n'a rien à configurer pour que la plateforme se comporte correctement.
-- -----------------------------------------------------------------------------
CREATE TABLE engagement.notification_preferences (
    person_id  uuid NOT NULL CONSTRAINT xmod_fk_notification_preferences_person
               REFERENCES identity.people(id) ON DELETE CASCADE,
    type_code  text NOT NULL REFERENCES engagement.notification_types(code) ON DELETE CASCADE,
    channel    engagement.notification_channel NOT NULL,
    is_enabled boolean     NOT NULL DEFAULT true,
    updated_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (person_id, type_code, channel)
);

CREATE TRIGGER tg_notification_preferences_updated_at
    BEFORE UPDATE ON engagement.notification_preferences
    FOR EACH ROW EXECUTE FUNCTION platform.tg_set_updated_at();

COMMENT ON TABLE engagement.notification_preferences IS
    'Arbitrage utilisateur par type de notification et par canal. Remplace le jsonb informe de la v1.';

-- Décision unique consultée par le worker avant toute expédition.
-- Fonction TOTALE : elle répond toujours vrai ou faux, jamais NULL — un type
-- inconnu (faute de frappe, module désinstallé) vaut refus, sans quoi un
-- `WHERE NOT is_channel_enabled(...)` laisserait passer la ligne silencieusement.
CREATE OR REPLACE FUNCTION engagement.is_channel_enabled(
    p_person_id uuid,
    p_type_code text,
    p_channel   engagement.notification_channel
)
RETURNS boolean
LANGUAGE sql
STABLE
AS $$
    SELECT COALESCE(
        (
            SELECT CASE
                WHEN nt.criticality = 'critical' THEN true    -- non désactivable
                WHEN NOT nt.is_active            THEN false
                ELSE COALESCE(np.is_enabled, p_channel = ANY (nt.default_channels))
            END
            FROM engagement.notification_types nt
            LEFT JOIN engagement.notification_preferences np
                   ON np.type_code = nt.code
                  AND np.person_id = p_person_id
                  AND np.channel   = p_channel
            WHERE nt.code = p_type_code
        ),
        false   -- type inconnu : on n'invente pas d'envoi
    );
$$;

COMMENT ON FUNCTION engagement.is_channel_enabled IS
    'Autorise ou non un canal pour une personne et un type. Repli sur les canaux par défaut du type ; les types critiques passent toujours.';

-- -----------------------------------------------------------------------------
-- 4. Modèles de messages versionnés et multilingues
--
-- DÉFAUT V1 CORRIGÉ — les gabarits HTML vivaient en dur dans les edge functions
-- (send-email, registration-email, send-activity-notification...) : corriger une
-- faute d'orthographe exigeait un redéploiement Deno, la version anglaise
-- n'existait pas, et deux fonctions divergeaient sur le même courriel.
-- En v2 le contenu vit en base, en `i18n_text`, versionné : on publie une
-- révision sans redéployer et on peut revenir à la précédente.
-- -----------------------------------------------------------------------------
CREATE TABLE engagement.message_templates (
    id                  uuid        PRIMARY KEY DEFAULT platform.uuid_v7(),
    key                 platform.slug NOT NULL UNIQUE,     -- 'registration-confirmed', 'session-reminder'
    label               platform.i18n_text NOT NULL,
    -- Type de notification servi par ce modèle (facultatif : les campagnes
    -- d'infolettre n'en dépendent pas).
    type_code           text        REFERENCES engagement.notification_types(code) ON DELETE SET NULL,
    -- Version actuellement servie ; NULL tant qu'aucune révision n'est publiée.
    current_version     smallint,
    is_active           boolean     NOT NULL DEFAULT true,
    created_at          timestamptz NOT NULL DEFAULT now(),
    updated_at          timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE engagement.template_versions (
    id             uuid        PRIMARY KEY DEFAULT platform.uuid_v7(),
    template_id    uuid        NOT NULL REFERENCES engagement.message_templates(id) ON DELETE CASCADE,
    version        smallint    NOT NULL CHECK (version >= 1),
    subject        platform.i18n_text NOT NULL,
    body_html      platform.i18n_text NOT NULL,
    body_text      platform.i18n_text,          -- repli texte brut, exigé par les bons clients mail
    -- Variables attendues par le gabarit ({{prenom}}, {{titre_session}}...).
    -- Le worker refuse le rendu si une variable manque : mieux vaut un job en
    -- échec visible qu'un email « Bonjour  , » envoyé à 2 000 personnes.
    variables      text[]      NOT NULL DEFAULT '{}',
    published_at   timestamptz,
    created_by     uuid        CONSTRAINT xmod_fk_template_versions_author
                               REFERENCES identity.people(id) ON DELETE SET NULL,
    created_at     timestamptz NOT NULL DEFAULT now(),
    CONSTRAINT ux_template_versions UNIQUE (template_id, version)
);

CREATE INDEX ix_template_versions_published
    ON engagement.template_versions (template_id, version DESC)
    WHERE published_at IS NOT NULL;

ALTER TABLE engagement.notification_types
    ADD CONSTRAINT fk_notification_types_template
    FOREIGN KEY (default_template_id) REFERENCES engagement.message_templates(id) ON DELETE SET NULL;

CREATE TRIGGER tg_message_templates_updated_at
    BEFORE UPDATE ON engagement.message_templates
    FOR EACH ROW EXECUTE FUNCTION platform.tg_set_updated_at();

CREATE TRIGGER tg_message_templates_audit
    AFTER INSERT OR UPDATE OR DELETE ON engagement.message_templates
    FOR EACH ROW EXECUTE FUNCTION platform.tg_audit();

COMMENT ON TABLE engagement.message_templates IS
    'Modèles d''emails et de notifications, sortis du code des edge functions v1. Une entrée = un courriel fonctionnel.';
COMMENT ON TABLE engagement.template_versions IS
    'Révisions successives d''un modèle. La publication est un UPDATE de message_templates.current_version, réversible.';

-- -----------------------------------------------------------------------------
-- 5. Emails : journal d'expédition et délivrabilité
--
-- DÉFAUT V1 CORRIGÉ — `email_history` se contentait de trois états
-- ('sent', 'failed', 'pending') posés par l'appelant. Personne ne savait si un
-- message avait été REMIS, s'il avait rebondi, ni si le destinataire s'était
-- plaint. Résultat classique : on continue d'écrire à des adresses mortes, le
-- taux de rebond grimpe, et le domaine expéditeur finit en dossier indésirable
-- pour tout le monde — y compris pour les confirmations d'inscription.
--
-- Partitionnée par mois comme platform.audit_log : volumétrie de log, purge par
-- DROP PARTITION, et aucune FK (la trace doit survivre à la suppression d'une
-- personne, d'un modèle ou d'une session).
-- -----------------------------------------------------------------------------
CREATE TYPE engagement.email_status AS ENUM (
    'queued',      -- intention enregistrée, job créé
    'sent',        -- accepté par le fournisseur
    'delivered',   -- remise confirmée par webhook
    'bounced',     -- rebond (dur ou souple, cf. bounce_kind)
    'complained',  -- signalé comme indésirable par le destinataire
    'failed'       -- échec technique après épuisement des tentatives
);

CREATE TABLE engagement.email_messages (
    id                  uuid        NOT NULL DEFAULT platform.uuid_v7(),
    created_at          timestamptz NOT NULL DEFAULT now(),

    to_email            platform.email NOT NULL,
    to_person_id        uuid,                    -- sans FK : trace conservée après anonymisation
    locale              text        NOT NULL DEFAULT 'fr',

    type_code           text,                    -- engagement.notification_types.code, sans FK
    template_id         uuid,
    template_version    smallint,
    subject             text        NOT NULL,    -- sujet réellement rendu, figé
    variables           jsonb       NOT NULL DEFAULT '{}'::jsonb,

    -- Rattachements sans FK, pour l'exploitation et le support.
    reminder_id         uuid,
    campaign_id         uuid,
    job_id              uuid,

    status              engagement.email_status NOT NULL DEFAULT 'queued',
    provider            text,                    -- 'laravel_relay', 'smtp', 'ses'...
    provider_message_id text,                    -- corrélation des webhooks de délivrabilité
    bounce_kind         text        CHECK (bounce_kind IN ('hard', 'soft', 'block')),
    attempts            smallint    NOT NULL DEFAULT 0,
    max_attempts        smallint    NOT NULL DEFAULT 5,
    last_error          text,

    sent_at             timestamptz,
    delivered_at        timestamptz,
    failed_at           timestamptz,
    updated_at          timestamptz NOT NULL DEFAULT now(),

    PRIMARY KEY (created_at, id)
) PARTITION BY RANGE (created_at);

CREATE TABLE engagement.email_messages_default PARTITION OF engagement.email_messages DEFAULT;

-- File de réémission : minuscule en permanence, même avec des millions de lignes
-- historisées. C'est l'index que consulte le worker à chaque cycle.
CREATE INDEX ix_email_messages_retryable
    ON engagement.email_messages (created_at, id)
    WHERE status IN ('queued', 'failed');

CREATE INDEX ix_email_messages_recipient ON engagement.email_messages (to_email, created_at DESC);
CREATE INDEX ix_email_messages_person    ON engagement.email_messages (to_person_id, created_at DESC)
    WHERE to_person_id IS NOT NULL;
CREATE UNIQUE INDEX ux_email_messages_provider
    ON engagement.email_messages (created_at, provider, provider_message_id)
    WHERE provider_message_id IS NOT NULL;

CREATE TRIGGER tg_email_messages_updated_at
    BEFORE UPDATE ON engagement.email_messages
    FOR EACH ROW EXECUTE FUNCTION platform.tg_set_updated_at();

COMMENT ON TABLE engagement.email_messages IS
    'Journal d''expédition partitionné par mois, avec suivi de délivrabilité alimenté par les webhooks du fournisseur.';

-- Amorce des partitions du trimestre courant ; le worker de maintenance
-- appellera ensuite platform.ensure_month_partition() mois par mois.
DO $$
DECLARE
    v_month date;
BEGIN
    FOR v_month IN
        SELECT generate_series(date_trunc('month', now()),
                               date_trunc('month', now()) + interval '2 months',
                               interval '1 month')::date
    LOOP
        PERFORM platform.ensure_month_partition('engagement', 'email_messages', v_month);
    END LOOP;
END
$$;

-- Liste de suppression : la garde-fou de la réputation d'envoi. Une adresse qui
-- rebondit durement ou qui s'est désabonnée n'est PLUS JAMAIS sollicitée, quel
-- que soit le module émetteur. Cette table se consulte avant toute mise en file.
CREATE TYPE engagement.suppression_reason AS ENUM (
    'hard_bounce', 'complaint', 'unsubscribe', 'invalid_address', 'manual'
);

CREATE TABLE engagement.email_suppressions (
    email        platform.email PRIMARY KEY,
    reason       engagement.suppression_reason NOT NULL,
    detail       text,
    -- NULL = suppression définitive. Une valeur permet de lever une suppression
    -- temporaire (boîte pleine) sans intervention manuelle.
    expires_at   timestamptz,
    suppressed_at timestamptz NOT NULL DEFAULT now(),
    suppressed_by uuid        CONSTRAINT xmod_fk_email_suppressions_actor
                              REFERENCES identity.people(id) ON DELETE SET NULL
);

CREATE INDEX ix_email_suppressions_expiry ON engagement.email_suppressions (expires_at)
    WHERE expires_at IS NOT NULL;

COMMENT ON TABLE engagement.email_suppressions IS
    'Adresses interdites d''envoi (rebond dur, plainte, désabonnement). À interroger AVANT toute mise en file : protège la délivrabilité du domaine.';

CREATE OR REPLACE FUNCTION engagement.is_email_suppressed(p_email platform.email)
RETURNS boolean
LANGUAGE sql
STABLE
AS $$
    SELECT EXISTS (
        SELECT 1 FROM engagement.email_suppressions s
        WHERE s.email = p_email
          AND (s.expires_at IS NULL OR s.expires_at > now())
    );
$$;

-- -----------------------------------------------------------------------------
-- 6. Rappels programmés
--
-- EXIGENCE MÉTIER — « après inscription à une activité, selon ce qu'a programmé
-- l'admin pour l'événement, on peut recevoir des emails de rappel (2 jours,
-- 1 jour, 1 heure, 30 minutes, cumulés) avant l'activité. »
--
-- DÉFAUT V1 CORRIGÉ — les rappels étaient déclenchés par du code applicatif
-- dispersé (edge functions + appels côté client), sans état persistant : un
-- worker relancé, un webhook rejoué ou deux onglets ouverts pouvaient produire
-- deux fois le même email, et personne ne pouvait répondre à « ce participant
-- a-t-il reçu son rappel de 1 h ? ».
--
-- En v2, deux tables :
--   reminder_rules      = la POLITIQUE, paramétrée par l'admin (offsets cumulés)
--   scheduled_reminders = la MATÉRIALISATION, une ligne par destinataire × offset
-- La clé unique (session, personne, canal, offset) rend le double envoi
-- structurellement impossible : ce n'est pas une convention de code, c'est une
-- contrainte de base.
-- -----------------------------------------------------------------------------
CREATE OR REPLACE FUNCTION engagement.are_offsets_valid(p_offsets interval[])
RETURNS boolean
LANGUAGE sql
IMMUTABLE
AS $$
    SELECT p_offsets IS NOT NULL
       AND array_length(p_offsets, 1) BETWEEN 1 AND 8
       AND NOT EXISTS (SELECT 1 FROM unnest(p_offsets) AS o WHERE o <= interval '0');
$$;

CREATE TABLE engagement.reminder_rules (
    id          uuid        PRIMARY KEY DEFAULT platform.uuid_v7(),
    -- Portée : soit tout un événement (COP entière), soit une session précise.
    -- Une règle de session prend le pas sur les règles de son événement.
    event_id    uuid        CONSTRAINT xmod_fk_reminder_rules_event
                            REFERENCES event.events(id) ON DELETE CASCADE,
    session_id  uuid        CONSTRAINT xmod_fk_reminder_rules_session
                            REFERENCES programme.sessions(id) ON DELETE CASCADE,

    -- Décalages CUMULÉS avant le début : '{2 days, 1 day, 1 hour, 30 minutes}'.
    offsets     interval[]  NOT NULL DEFAULT '{2 days, 1 day, 1 hour, 30 minutes}',
    channels    engagement.notification_channel[] NOT NULL DEFAULT '{email}',
    type_code   text        NOT NULL DEFAULT 'programme.session.reminder'
                            REFERENCES engagement.notification_types(code) ON DELETE RESTRICT,
    template_id uuid        REFERENCES engagement.message_templates(id) ON DELETE SET NULL,
    is_active   boolean     NOT NULL DEFAULT true,
    created_by  uuid        CONSTRAINT xmod_fk_reminder_rules_author
                            REFERENCES identity.people(id) ON DELETE SET NULL,
    created_at  timestamptz NOT NULL DEFAULT now(),
    updated_at  timestamptz NOT NULL DEFAULT now(),

    CONSTRAINT ck_reminder_rules_scope
        CHECK (num_nonnulls(event_id, session_id) = 1),
    CONSTRAINT ck_reminder_rules_offsets
        CHECK (engagement.are_offsets_valid(offsets)),
    CONSTRAINT ck_reminder_rules_channels
        CHECK (array_length(channels, 1) >= 1)
);

CREATE UNIQUE INDEX ux_reminder_rules_event   ON engagement.reminder_rules (event_id)   WHERE event_id IS NOT NULL;
CREATE UNIQUE INDEX ux_reminder_rules_session ON engagement.reminder_rules (session_id) WHERE session_id IS NOT NULL;

CREATE TRIGGER tg_reminder_rules_updated_at
    BEFORE UPDATE ON engagement.reminder_rules
    FOR EACH ROW EXECUTE FUNCTION platform.tg_set_updated_at();

COMMENT ON TABLE engagement.reminder_rules IS
    'Politique de rappel paramétrée par l''administrateur : décalages cumulés avant le début, canaux, modèle. Une règle de session écrase celle de son événement.';

CREATE TYPE engagement.reminder_status AS ENUM ('pending', 'queued', 'sent', 'skipped', 'cancelled');

CREATE TABLE engagement.scheduled_reminders (
    id            uuid        PRIMARY KEY DEFAULT platform.uuid_v7(),
    rule_id       uuid        REFERENCES engagement.reminder_rules(id) ON DELETE SET NULL,
    session_id    uuid        NOT NULL CONSTRAINT xmod_fk_scheduled_reminders_session
                              REFERENCES programme.sessions(id) ON DELETE CASCADE,
    person_id     uuid        NOT NULL CONSTRAINT xmod_fk_scheduled_reminders_person
                              REFERENCES identity.people(id) ON DELETE CASCADE,
    registration_id uuid      CONSTRAINT xmod_fk_scheduled_reminders_registration
                              REFERENCES programme.registrations(id) ON DELETE CASCADE,

    channel       engagement.notification_channel NOT NULL DEFAULT 'email',
    offset_before interval    NOT NULL CHECK (offset_before > interval '0'),
    scheduled_for timestamptz NOT NULL,

    status        engagement.reminder_status NOT NULL DEFAULT 'pending',
    job_id        uuid        REFERENCES platform.jobs(id) ON DELETE SET NULL,
    sent_at       timestamptz,
    skip_reason   text,       -- 'suppressed', 'channel_disabled', 'session_cancelled'
    created_at    timestamptz NOT NULL DEFAULT now(),

    -- LA contrainte anti-doublon : un destinataire ne peut recevoir qu'une seule
    -- fois le rappel « J-1 » d'une session donnée, sur un canal donné, quel que
    -- soit le nombre de règles, de rejeux ou de reprogrammations.
    CONSTRAINT ux_scheduled_reminders_once
        UNIQUE (session_id, person_id, channel, offset_before)
);

-- Échéancier du worker : seules les lignes encore à traiter sont indexées.
CREATE INDEX ix_scheduled_reminders_due
    ON engagement.scheduled_reminders (scheduled_for)
    WHERE status = 'pending';

CREATE INDEX ix_scheduled_reminders_person  ON engagement.scheduled_reminders (person_id, scheduled_for);
CREATE INDEX ix_scheduled_reminders_session ON engagement.scheduled_reminders (session_id, status);

COMMENT ON TABLE engagement.scheduled_reminders IS
    'Matérialisation des rappels : une ligne par destinataire et par décalage. La clé unique interdit structurellement le double envoi.';

-- Matérialisation idempotente des rappels d'une session.
--
-- Appelée par l'abonné outbox sur 'programme.registration.confirmed' et sur
-- 'programme.session.scheduled' / '.rescheduled'. Peut être rejouée sans
-- précaution : ON CONFLICT DO NOTHING sur la clé unique.
--
-- Contrat attendu du module programme (aligné sur 060_programme.sql) :
--   programme.sessions(id, event_id, starts_at)
--   programme.registrations(id, session_id, person_id, status, track_registration_id)
--
-- ACTIVITÉ GARDÉE D'UNE JOURNÉE (arbitré le 02/11, 075 § 4 bis) : seuls les
-- décalages de moins d'un jour partent pour elle (1 h, 30 min avec la règle par
-- défaut). Les rappels de plus d'un jour sont ceux de la JOURNÉE, un par
-- inscription à la journée, mis en file par le module Engagement
-- (`engagement.send_day_reminder`) : huit activités gardées ne font pas huit
-- rappels « J-2 ».
CREATE OR REPLACE FUNCTION engagement.schedule_session_reminders(p_session_id uuid)
RETURNS integer
LANGUAGE plpgsql
AS $$
DECLARE
    v_starts_at timestamptz;
    v_event_id  uuid;
    v_rule      engagement.reminder_rules%ROWTYPE;
    v_created   integer := 0;
BEGIN
    SELECT s.starts_at, s.event_id INTO v_starts_at, v_event_id
    FROM programme.sessions s WHERE s.id = p_session_id;

    IF v_starts_at IS NULL THEN
        RETURN 0;   -- session inconnue ou pas encore datée : rien à programmer
    END IF;

    -- Règle applicable : celle de la session si elle existe, sinon celle de
    -- l'événement. Pas de cumul, pour que l'admin sache ce qui va partir.
    SELECT * INTO v_rule FROM engagement.reminder_rules r
    WHERE r.is_active AND (r.session_id = p_session_id OR r.event_id = v_event_id)
    ORDER BY (r.session_id IS NOT NULL) DESC
    LIMIT 1;

    IF v_rule.id IS NULL THEN
        RETURN 0;
    END IF;

    WITH recipients AS (
        SELECT reg.id AS registration_id, reg.person_id,
               (reg.track_registration_id IS NOT NULL) AS kept
        FROM programme.registrations reg
        WHERE reg.session_id = p_session_id
          -- Comparaison textuelle volontaire : le module programme peut faire
          -- évoluer son ENUM de statut sans casser cette fonction.
          AND reg.status::text NOT IN ('cancelled', 'declined', 'waitlisted')
    ),
    planned AS (
        SELECT r.registration_id,
               r.person_id,
               c.channel,
               o.offset_before,
               v_starts_at - o.offset_before AS scheduled_for
        FROM recipients r
        CROSS JOIN unnest(v_rule.offsets)  AS o(offset_before)
        CROSS JOIN unnest(v_rule.channels) AS c(channel)
        -- Un rappel dont l'heure est déjà passée n'a plus de sens : on ne
        -- réveille personne à 3 h du matin parce qu'un import a pris du retard.
        WHERE v_starts_at - o.offset_before > now()
          AND (NOT r.kept OR o.offset_before < interval '1 day')
    )
    INSERT INTO engagement.scheduled_reminders (
        rule_id, session_id, person_id, registration_id, channel, offset_before, scheduled_for
    )
    SELECT v_rule.id, p_session_id, p.person_id, p.registration_id,
           p.channel, p.offset_before, p.scheduled_for
    FROM planned p
    ON CONFLICT ON CONSTRAINT ux_scheduled_reminders_once DO NOTHING;

    GET DIAGNOSTICS v_created = ROW_COUNT;

    -- Mise en file : le job porte l'identifiant du rappel comme clé
    -- d'idempotence, seconde barrière contre le double envoi (cf. ux_jobs_idempotency).
    WITH enqueued AS (
        INSERT INTO platform.jobs (queue, task, payload, idempotency_key, run_at)
        SELECT 'email',
               'engagement.send_reminder',
               jsonb_build_object('reminder_id', sr.id, 'session_id', sr.session_id,
                                  'person_id', sr.person_id, 'channel', sr.channel),
               sr.id::text,
               sr.scheduled_for
        FROM engagement.scheduled_reminders sr
        WHERE sr.session_id = p_session_id
          AND sr.status = 'pending'
          AND sr.job_id IS NULL
        ON CONFLICT DO NOTHING
        RETURNING id AS job_id, (payload ->> 'reminder_id')::uuid AS reminder_id
    )
    UPDATE engagement.scheduled_reminders sr
    SET job_id = e.job_id, status = 'queued'
    FROM enqueued e
    WHERE sr.id = e.reminder_id;

    PERFORM platform.emit_event(
        'engagement', 'session_reminders', p_session_id, 'engagement.reminders.scheduled',
        jsonb_build_object('rule_id', v_rule.id, 'created', v_created)
    );

    RETURN v_created;
END;
$$;

COMMENT ON FUNCTION engagement.schedule_session_reminders(uuid) IS
    'Matérialise les rappels d''une session d''après la règle applicable. Idempotente : rejouable après un incident sans risque de doublon.';

-- Calendrier des rappels d'une session, AGRÉGÉ PAR (décalage, canal).
--
-- POURQUOI UNE FONCTION ET NON DEUX REQUÊTES. Cet agrégat a DEUX lecteurs : la
-- lecture par séance du module Engagement, et la composition de l'espace
-- organisation servie par le module Programmation. Écrites séparément, les deux
-- agrégations divergeraient au premier ajustement de la règle de consolidation
-- — et la divergence serait SILENCIEUSE : un nombre de destinataires faux
-- ressemble à un nombre juste. C'est le raisonnement exact de
-- media.attached_image(), que trois modules appellent déjà.
--
-- CE QU'ELLE NE REND JAMAIS : ni identifiant de personne, ni nom, ni adresse.
-- L'organisation qui anime une séance a droit au NOMBRE de destinataires, pas à
-- leur identité — et cette garantie est portée par la SIGNATURE de la fonction,
-- pas par la discipline de ses appelants.
--
-- L'ÉTAT CONSOLIDÉ EST CELUI DE LA LIGNE LA MOINS AVANCÉE, dans cet ordre :
-- une seule ligne encore à traiter suffit à dire « en attente », puis « en
-- file », puis « parti ». « Parti » ne doit pas se dire tant qu'une personne
-- attend encore son courriel. Un groupe entièrement écarté ou annulé prend
-- l'état majoritaire des deux, et porte alors son motif dominant — seul cas où
-- le motif sort, sans quoi une ligne écartée dans un groupe encore vivant
-- ferait croire à un incident.
--
-- Le décalage sort EN MINUTES : `'1 day'` et `'24 hours'` sont le même
-- intervalle pour la base et deux chaînes différentes pour l'écran qui les
-- regrouperait par leur texte.
CREATE OR REPLACE FUNCTION engagement.session_reminder_schedule(p_session_id uuid)
RETURNS TABLE (
    offset_minutes  integer,
    channel         text,
    scheduled_for   timestamptz,
    status          text,
    recipient_count bigint,
    skip_reason     text,
    sent_at         timestamptz
)
LANGUAGE sql
STABLE
AS $$
    WITH groupes AS (
        SELECT sr.offset_before,
               sr.channel                                          AS canal,
               min(sr.scheduled_for)                               AS scheduled_for,
               count(*)                                            AS recipient_count,
               max(sr.sent_at)                                     AS sent_at,
               count(*) FILTER (WHERE sr.status = 'pending')       AS n_pending,
               count(*) FILTER (WHERE sr.status = 'queued')        AS n_queued,
               count(*) FILTER (WHERE sr.status = 'sent')          AS n_sent,
               count(*) FILTER (WHERE sr.status = 'skipped')       AS n_skipped,
               count(*) FILTER (WHERE sr.status = 'cancelled')     AS n_cancelled
        FROM engagement.scheduled_reminders sr
        WHERE sr.session_id = p_session_id
        GROUP BY sr.offset_before, sr.channel
    ),
    consolides AS (
        SELECT g.*,
               CASE
                   WHEN g.n_pending > 0            THEN 'pending'
                   WHEN g.n_queued  > 0            THEN 'queued'
                   WHEN g.n_sent    > 0            THEN 'sent'
                   WHEN g.n_skipped >= g.n_cancelled THEN 'skipped'
                   ELSE 'cancelled'
               END AS etat
        FROM groupes g
    )
    SELECT (extract(epoch FROM c.offset_before) / 60)::integer,
           c.canal::text,
           c.scheduled_for,
           c.etat,
           c.recipient_count,
           CASE WHEN c.etat IN ('skipped', 'cancelled') THEN (
               SELECT m.skip_reason
               FROM engagement.scheduled_reminders m
               WHERE m.session_id    = p_session_id
                 AND m.offset_before = c.offset_before
                 AND m.channel       = c.canal
                 AND m.skip_reason IS NOT NULL
               GROUP BY m.skip_reason
               ORDER BY count(*) DESC, m.skip_reason
               LIMIT 1
           ) END,
           c.sent_at
    FROM consolides c
    ORDER BY c.offset_before DESC, c.canal;
$$;

COMMENT ON FUNCTION engagement.session_reminder_schedule(uuid) IS
    'Calendrier des rappels d''une session, agrégé par (décalage, canal) : instant d''envoi, état consolidé, NOMBRE de destinataires. Ne rend jamais d''identité. Écrite une fois pour ses deux lecteurs — engagement et programme.';

-- -----------------------------------------------------------------------------
-- 7. Commentaires et réactions
--
-- DÉFAUT V1 CORRIGÉ — `comments(context_type comment_context_type, context_id)`
-- pointait n'importe où sans la moindre intégrité : un commentaire pouvait
-- survivre à la suppression de sa cible, viser un identifiant inexistant, ou
-- désigner un type de contexte que l'application ne savait plus afficher.
--
-- Le lien polymorphe est CONSERVÉ — commenter doit rester transversal (article,
-- session, événement) sans créer une table par cible — mais il est encadré :
--   1. le couple (subject_schema, subject_table) référence une TABLE BLANCHE ;
--   2. un trigger vérifie l'existence réelle de la ligne visée ;
--   3. les réponses en fil sont garanties par une FK composite : une réponse ne
--      peut pas changer de sujet en cours de route.
-- -----------------------------------------------------------------------------
CREATE TABLE engagement.commentable_subjects (
    subject_schema      text    NOT NULL,
    subject_table       text    NOT NULL,
    label               platform.i18n_text NOT NULL,
    allows_comments     boolean NOT NULL DEFAULT true,
    allows_reactions    boolean NOT NULL DEFAULT true,
    requires_moderation boolean NOT NULL DEFAULT false,   -- a priori (true) ou a posteriori (false)
    PRIMARY KEY (subject_schema, subject_table)
);

COMMENT ON TABLE engagement.commentable_subjects IS
    'Table blanche des cibles ouvertes au commentaire et à la réaction. Rend le polymorphisme déclaratif au lieu d''implicite.';

-- Refuse d'inscrire une cible qui n'existe pas : une faute de frappe dans la
-- table blanche ne doit pas se découvrir en production.
CREATE OR REPLACE FUNCTION engagement.tg_check_subject_table_exists()
RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    IF to_regclass(format('%I.%I', NEW.subject_schema, NEW.subject_table)) IS NULL THEN
        RAISE EXCEPTION 'Table cible inexistante : %.%', NEW.subject_schema, NEW.subject_table
            USING ERRCODE = 'undefined_table';
    END IF;
    RETURN NEW;
END;
$$;

CREATE TRIGGER tg_commentable_subjects_exists
    BEFORE INSERT OR UPDATE ON engagement.commentable_subjects
    FOR EACH ROW EXECUTE FUNCTION engagement.tg_check_subject_table_exists();

-- Vérifie l'existence de la LIGNE visée. Partagé par comments et reactions.
CREATE OR REPLACE FUNCTION engagement.tg_validate_subject_row()
RETURNS trigger
LANGUAGE plpgsql
AS $$
DECLARE
    v_exists boolean;
BEGIN
    EXECUTE format('SELECT EXISTS (SELECT 1 FROM %I.%I WHERE id = $1)',
                   NEW.subject_schema, NEW.subject_table)
    INTO v_exists USING NEW.subject_id;

    IF NOT v_exists THEN
        RAISE EXCEPTION 'Sujet introuvable : %.% (id=%)',
            NEW.subject_schema, NEW.subject_table, NEW.subject_id
            USING ERRCODE = 'foreign_key_violation';
    END IF;
    RETURN NEW;
END;
$$;

CREATE TYPE engagement.comment_status AS ENUM ('published', 'pending_review', 'rejected', 'hidden');

CREATE TABLE engagement.comments (
    id             uuid        PRIMARY KEY DEFAULT platform.uuid_v7(),
    subject_schema text        NOT NULL,
    subject_table  text        NOT NULL,
    subject_id     uuid        NOT NULL,
    author_id      uuid        NOT NULL CONSTRAINT xmod_fk_comments_author
                               REFERENCES identity.people(id) ON DELETE CASCADE,
    parent_id      uuid,
    depth          smallint    NOT NULL DEFAULT 0,
    body           text        NOT NULL CHECK (length(btrim(body)) BETWEEN 1 AND 5000),

    status         engagement.comment_status NOT NULL DEFAULT 'published',
    moderated_by   uuid        CONSTRAINT xmod_fk_comments_moderator
                               REFERENCES identity.people(id) ON DELETE SET NULL,
    moderated_at   timestamptz,
    moderation_note text,
    reply_count    integer     NOT NULL DEFAULT 0 CHECK (reply_count >= 0),

    -- Suppression douce : le fil reste lisible, l'auteur peut se rétracter.
    deleted_at     timestamptz,
    created_at     timestamptz NOT NULL DEFAULT now(),
    updated_at     timestamptz NOT NULL DEFAULT now(),

    CONSTRAINT fk_comments_subject
        FOREIGN KEY (subject_schema, subject_table)
        REFERENCES engagement.commentable_subjects (subject_schema, subject_table) ON DELETE RESTRICT,
    -- Un fil à un seul niveau de réponse : suffisant pour un débat de session,
    -- et cela évite les arbres profonds impossibles à afficher sur mobile.
    CONSTRAINT ck_comments_depth
        CHECK ((parent_id IS NULL AND depth = 0) OR (parent_id IS NOT NULL AND depth = 1)),
    CONSTRAINT ux_comments_thread_key UNIQUE (id, subject_schema, subject_table, subject_id)
);

-- FK composite : la réponse hérite obligatoirement du sujet de son parent.
ALTER TABLE engagement.comments
    ADD CONSTRAINT fk_comments_parent
    FOREIGN KEY (parent_id, subject_schema, subject_table, subject_id)
    REFERENCES engagement.comments (id, subject_schema, subject_table, subject_id) ON DELETE CASCADE;

CREATE INDEX ix_comments_subject
    ON engagement.comments (subject_schema, subject_table, subject_id, created_at DESC)
    WHERE deleted_at IS NULL AND status = 'published';
CREATE INDEX ix_comments_author  ON engagement.comments (author_id, created_at DESC);
CREATE INDEX ix_comments_parent  ON engagement.comments (parent_id) WHERE parent_id IS NOT NULL;
CREATE INDEX ix_comments_pending ON engagement.comments (created_at) WHERE status = 'pending_review';

CREATE TRIGGER tg_comments_validate_subject
    BEFORE INSERT OR UPDATE OF subject_schema, subject_table, subject_id ON engagement.comments
    FOR EACH ROW EXECUTE FUNCTION engagement.tg_validate_subject_row();

CREATE TRIGGER tg_comments_updated_at
    BEFORE UPDATE ON engagement.comments
    FOR EACH ROW EXECUTE FUNCTION platform.tg_set_updated_at();

COMMENT ON TABLE engagement.comments IS
    'Commentaires publics polymorphes, encadrés par une table blanche, un trigger d''existence et une FK composite de fil.';

-- Réaction générique et légère : une personne, une cible, un type de réaction.
-- Le type reste une chaîne libre contrainte (et non un ENUM) pour ajouter un
-- émoji sans migration — même raisonnement que pour les types de notification.
CREATE TABLE engagement.reactions (
    id             uuid        PRIMARY KEY DEFAULT platform.uuid_v7(),
    subject_schema text        NOT NULL,
    subject_table  text        NOT NULL,
    subject_id     uuid        NOT NULL,
    person_id      uuid        NOT NULL CONSTRAINT xmod_fk_reactions_person
                               REFERENCES identity.people(id) ON DELETE CASCADE,
    kind           text        NOT NULL DEFAULT 'like'
                               CHECK (kind ~ '^[a-z_]{2,24}$'),
    created_at     timestamptz NOT NULL DEFAULT now(),

    CONSTRAINT fk_reactions_subject
        FOREIGN KEY (subject_schema, subject_table)
        REFERENCES engagement.commentable_subjects (subject_schema, subject_table) ON DELETE RESTRICT,
    CONSTRAINT ux_reactions_once
        UNIQUE (subject_schema, subject_table, subject_id, person_id, kind)
);

CREATE INDEX ix_reactions_subject ON engagement.reactions (subject_schema, subject_table, subject_id, kind);

CREATE TRIGGER tg_reactions_validate_subject
    BEFORE INSERT OR UPDATE ON engagement.reactions
    FOR EACH ROW EXECUTE FUNCTION engagement.tg_validate_subject_row();

-- -----------------------------------------------------------------------------
-- 8. Messagerie directe
--
-- La v1 juxtaposait `messages` (1-1) et `group_messages` + `message_groups`
-- (groupe) : deux modèles, deux requêtes, deux composants d'interface, et aucun
-- moyen de savoir jusqu'où un participant avait lu. En v2, un seul modèle
-- conversationnel ; le 1-1 n'est qu'une conversation à deux participants.
-- -----------------------------------------------------------------------------
CREATE TYPE engagement.conversation_kind AS ENUM ('direct', 'group');

CREATE TABLE engagement.conversations (
    id         uuid        PRIMARY KEY DEFAULT platform.uuid_v7(),
    kind       engagement.conversation_kind NOT NULL DEFAULT 'direct',
    title      text,
    -- Clé canonique du 1-1 : 'uuid_le_plus_petit:uuid_le_plus_grand'. Empêche la
    -- création de deux conversations parallèles entre les deux mêmes personnes.
    direct_key text,
    created_by uuid        CONSTRAINT xmod_fk_conversations_creator
                           REFERENCES identity.people(id) ON DELETE SET NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    last_message_at timestamptz,

    CONSTRAINT ck_conversations_shape
        CHECK ((kind = 'direct' AND direct_key IS NOT NULL AND title IS NULL)
            OR (kind = 'group'  AND direct_key IS NULL AND title IS NOT NULL))
);

CREATE UNIQUE INDEX ux_conversations_direct ON engagement.conversations (direct_key)
    WHERE direct_key IS NOT NULL;

CREATE TABLE engagement.conversation_participants (
    conversation_id uuid NOT NULL REFERENCES engagement.conversations(id) ON DELETE CASCADE,
    person_id       uuid NOT NULL CONSTRAINT xmod_fk_conversation_participants_person
                    REFERENCES identity.people(id) ON DELETE CASCADE,
    is_admin        boolean     NOT NULL DEFAULT false,
    is_muted        boolean     NOT NULL DEFAULT false,
    -- Curseur de lecture : un seul horodatage par participant remplace un
    -- booléen `is_read` par message (la v1 en écrivait un par ligne).
    last_read_at    timestamptz,
    joined_at       timestamptz NOT NULL DEFAULT now(),
    left_at         timestamptz,
    PRIMARY KEY (conversation_id, person_id)
);

CREATE INDEX ix_conversation_participants_person
    ON engagement.conversation_participants (person_id) WHERE left_at IS NULL;

CREATE TABLE engagement.direct_messages (
    id              uuid        PRIMARY KEY DEFAULT platform.uuid_v7(),
    conversation_id uuid        NOT NULL REFERENCES engagement.conversations(id) ON DELETE CASCADE,
    sender_id       uuid        NOT NULL CONSTRAINT xmod_fk_direct_messages_sender
                                REFERENCES identity.people(id) ON DELETE CASCADE,
    body            text        NOT NULL CHECK (length(btrim(body)) BETWEEN 1 AND 10000),
    attachment_id   uuid        CONSTRAINT xmod_fk_direct_messages_attachment
                                REFERENCES media.assets(id) ON DELETE SET NULL,
    edited_at       timestamptz,
    deleted_at      timestamptz,
    created_at      timestamptz NOT NULL DEFAULT now()
);

-- Pagination inversée d'un fil : l'index sert aussi au calcul des non-lus par
-- comparaison avec `last_read_at`.
CREATE INDEX ix_direct_messages_conversation
    ON engagement.direct_messages (conversation_id, created_at DESC)
    WHERE deleted_at IS NULL;

COMMENT ON TABLE engagement.conversations IS
    'Conversation 1-1 ou de groupe. Modèle unique : la v1 dupliquait messages et group_messages.';
COMMENT ON COLUMN engagement.conversation_participants.last_read_at IS
    'Curseur de lecture du participant : le nombre de non-lus se déduit sans écrire une ligne par message lu.';

-- -----------------------------------------------------------------------------
-- 9. Mise en relation et blocages
-- -----------------------------------------------------------------------------
CREATE TYPE engagement.connection_status AS ENUM ('pending', 'accepted', 'declined', 'cancelled', 'expired');

CREATE TABLE engagement.connection_requests (
    id           uuid        PRIMARY KEY DEFAULT platform.uuid_v7(),
    requester_id uuid        NOT NULL CONSTRAINT xmod_fk_connection_requests_requester
                             REFERENCES identity.people(id) ON DELETE CASCADE,
    recipient_id uuid        NOT NULL CONSTRAINT xmod_fk_connection_requests_recipient
                             REFERENCES identity.people(id) ON DELETE CASCADE,
    message      text        CHECK (message IS NULL OR length(message) <= 1000),
    status       engagement.connection_status NOT NULL DEFAULT 'pending',
    responded_at timestamptz,
    expires_at   timestamptz,
    created_at   timestamptz NOT NULL DEFAULT now(),
    updated_at   timestamptz NOT NULL DEFAULT now(),

    CONSTRAINT ck_connection_requests_distinct CHECK (requester_id <> recipient_id),
    CONSTRAINT ck_connection_requests_response
        CHECK (status = 'pending' OR responded_at IS NOT NULL)
);

-- Une seule demande en attente dans un sens donné...
CREATE UNIQUE INDEX ux_connection_requests_pending
    ON engagement.connection_requests (requester_id, recipient_id)
    WHERE status = 'pending';

-- ...et une seule relation acceptée par PAIRE, quel que soit l'initiateur :
-- la v1 autorisait deux lignes 'accepted' croisées pour la même relation.
CREATE UNIQUE INDEX ux_connection_requests_accepted
    ON engagement.connection_requests (
        least(requester_id, recipient_id), greatest(requester_id, recipient_id)
    )
    WHERE status = 'accepted';

CREATE INDEX ix_connection_requests_recipient
    ON engagement.connection_requests (recipient_id, created_at DESC) WHERE status = 'pending';

CREATE TRIGGER tg_connection_requests_updated_at
    BEFORE UPDATE ON engagement.connection_requests
    FOR EACH ROW EXECUTE FUNCTION platform.tg_set_updated_at();

CREATE TABLE engagement.blocks (
    blocker_id uuid        NOT NULL CONSTRAINT xmod_fk_blocks_blocker
                           REFERENCES identity.people(id) ON DELETE CASCADE,
    blocked_id uuid        NOT NULL CONSTRAINT xmod_fk_blocks_blocked
                           REFERENCES identity.people(id) ON DELETE CASCADE,
    reason     text,
    created_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (blocker_id, blocked_id),
    CONSTRAINT ck_blocks_distinct CHECK (blocker_id <> blocked_id)
);

CREATE INDEX ix_blocks_blocked ON engagement.blocks (blocked_id);

COMMENT ON TABLE engagement.blocks IS
    'Blocages entre membres. À consulter avant toute mise en relation, tout message direct et toute notification sociale.';

-- -----------------------------------------------------------------------------
-- 10. Infolettres — HORS PÉRIMÈTRE PHASE 1
--
-- Structure posée dès maintenant pour que les consentements RGPD
-- (identity.consents, purpose = 'newsletter') et la liste de suppression aient
-- une destination cohérente le jour du démarrage. Aucun code applicatif de la
-- phase 1 ne lit ni n'écrit ces tables ; l'envoi de masse passera par le même
-- couple platform.jobs / engagement.email_messages que le transactionnel.
-- -----------------------------------------------------------------------------
CREATE TABLE engagement.newsletter_lists (
    id          uuid        PRIMARY KEY DEFAULT platform.uuid_v7(),
    key         platform.slug NOT NULL UNIQUE,
    label       platform.i18n_text NOT NULL,
    description platform.i18n_text,
    is_active   boolean     NOT NULL DEFAULT true,
    created_at  timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE engagement.newsletter_subscriptions (
    id             uuid        PRIMARY KEY DEFAULT platform.uuid_v7(),
    list_id        uuid        NOT NULL REFERENCES engagement.newsletter_lists(id) ON DELETE CASCADE,
    -- Un abonné peut être une personne connue OU une simple adresse collectée.
    person_id      uuid        CONSTRAINT xmod_fk_newsletter_subscriptions_person
                               REFERENCES identity.people(id) ON DELETE CASCADE,
    email          platform.email NOT NULL,
    locale         text        NOT NULL DEFAULT 'fr' REFERENCES reference.locales(code),
    -- Jeton de désabonnement en un clic (exigence RGPD et bonne pratique d'envoi).
    unsubscribe_token bytea    NOT NULL DEFAULT gen_random_bytes(16),
    subscribed_at  timestamptz NOT NULL DEFAULT now(),
    unsubscribed_at timestamptz,
    CONSTRAINT ux_newsletter_subscriptions UNIQUE (list_id, email)
);

CREATE INDEX ix_newsletter_subscriptions_active
    ON engagement.newsletter_subscriptions (list_id) WHERE unsubscribed_at IS NULL;

CREATE TYPE engagement.campaign_status AS ENUM ('draft', 'scheduled', 'sending', 'sent', 'cancelled');

CREATE TABLE engagement.newsletter_campaigns (
    id           uuid        PRIMARY KEY DEFAULT platform.uuid_v7(),
    list_id      uuid        REFERENCES engagement.newsletter_lists(id) ON DELETE SET NULL,
    template_id  uuid        REFERENCES engagement.message_templates(id) ON DELETE SET NULL,
    title        text        NOT NULL,
    subject      platform.i18n_text NOT NULL,
    body_html    platform.i18n_text NOT NULL,
    -- Ciblage déclaratif (pays, organisation, événement...) évalué au lancement,
    -- au lieu du couple target_type/target_id sans intégrité de la v1.
    audience_filter jsonb    NOT NULL DEFAULT '{}'::jsonb,
    status       engagement.campaign_status NOT NULL DEFAULT 'draft',
    scheduled_at timestamptz,
    sent_at      timestamptz,
    recipient_count integer,
    created_by   uuid        CONSTRAINT xmod_fk_newsletter_campaigns_author
                             REFERENCES identity.people(id) ON DELETE SET NULL,
    created_at   timestamptz NOT NULL DEFAULT now(),
    updated_at   timestamptz NOT NULL DEFAULT now()
);

CREATE TRIGGER tg_newsletter_campaigns_updated_at
    BEFORE UPDATE ON engagement.newsletter_campaigns
    FOR EACH ROW EXECUTE FUNCTION platform.tg_set_updated_at();

COMMENT ON TABLE engagement.newsletter_campaigns IS
    'Campagnes d''infolettre. HORS PÉRIMÈTRE PHASE 1 : structure posée, aucun traitement applicatif associé.';

-- -----------------------------------------------------------------------------
-- 11. Amorçage
-- -----------------------------------------------------------------------------
INSERT INTO engagement.notification_types (code, module_code, label, default_channels, criticality, expected_variables) VALUES
    ('identity.account.security',       'identity',    '{"fr":"Alerte de sécurité du compte","en":"Account security alert"}',   '{in_app,email}', 'critical',  '{prenom}'),
    ('org.membership.requested',        'org',         '{"fr":"Demande d''adhésion","en":"Membership request"}',                '{in_app,email}', 'important', '{organisation,demandeur}'),
    ('org.membership.approved',         'org',         '{"fr":"Adhésion validée","en":"Membership approved"}',                  '{in_app,email}', 'important', '{organisation}'),
    ('programme.proposal.submitted',    'programme',   '{"fr":"Proposition reçue","en":"Proposal received"}',                   '{in_app,email}', 'important', '{titre_activite}'),
    ('programme.proposal.decided',      'programme',   '{"fr":"Décision sur votre proposition","en":"Proposal decision"}',      '{in_app,email}', 'important', '{titre_activite,decision}'),
    ('programme.revision.requested',    'programme',   '{"fr":"Révision demandée","en":"Revision requested"}',                  '{in_app,email}', 'important', '{titre_activite,commentaire}'),
    -- Message du comité adressé à des personnes nommées, ou réponse dans leur fil (27/10).
    ('programme.comment.addressed',     'programme',   '{"fr":"Message du comité qui vous est adressé","en":"Committee message addressed to you"}', '{in_app,email}', 'normal', '{titre_activite,auteur}'),
    ('programme.registration.confirmed','programme',   '{"fr":"Inscription confirmée","en":"Registration confirmed"}',         '{in_app,email}', 'important', '{prenom,titre_session,date_session,lien_participation}'),
    -- Inscription à une journée (02/11, 075 § 4 bis) : un avis pour la journée,
    -- aucun par activité gardée. `lien_gestion` (changer ses activités, se
    -- désinscrire) n'existe que sans compte ; le courriel qui le porte est mis en
    -- file par l'API, le jeton en clair n'entrant jamais dans l'outbox.
    ('programme.track_registration.confirmed','programme', '{"fr":"Inscription à la journée confirmée","en":"Day registration confirmed"}', '{in_app,email}', 'important', '{prenom,titre_journee,date_journee,activites_gardees,lien_direct,lien_gestion}'),
    ('programme.session.reminder',      'programme',   '{"fr":"Rappel de session","en":"Session reminder"}',                    '{email}',        'normal',    '{prenom,titre_session,date_session,delai,lien_participation}'),
    ('programme.session.cancelled',     'programme',   '{"fr":"Session annulée","en":"Session cancelled"}',                     '{in_app,email}', 'critical',  '{titre_session,motif}'),
    ('programme.session.rescheduled',   'programme',   '{"fr":"Session reprogrammée","en":"Session rescheduled"}',              '{in_app,email}', 'critical',  '{titre_session,nouvelle_date}'),
    -- Régie du jour (02/11) : l'annulation est défaite après le courriel, on écrit « finalement maintenue ».
    ('programme.session.restored',      'programme',   '{"fr":"Session finalement maintenue","en":"Session going ahead after all"}', '{email}',   'critical',  '{titre_session}'),
    -- Webinaires (12/11/2026) : le replay publié est envoyé aux inscrits, en
    -- premier lieu aux absents (critère `absentees` de mailing_audience).
    ('programme.session.replay_published', 'programme', '{"fr":"Le replay est disponible","en":"The replay is available"}', '{email}', 'normal',    '{prenom,titre_session,date_session,lien_replay}'),
    ('live.session.started',            'live',        '{"fr":"La session commence","en":"Session starting"}',                  '{in_app,push}',  'normal',    '{titre_session,lien_participation}'),
    ('publication.article.moderated',   'publication', '{"fr":"Article modéré","en":"Article moderated"}',                      '{in_app,email}', 'important', '{titre_article,decision}'),
    ('negotiation.document.published',  'negotiation', '{"fr":"Nouveau document de négociation","en":"New negotiation document"}', '{in_app}',    'normal',    '{titre_document}'),
    ('negotiation.meeting.changed',     'negotiation', '{"fr":"Session de négociation modifiée","en":"Negotiation session changed"}', '{in_app}',   'normal',    '{}'),
    ('negotiation.report.published',    'negotiation', '{"fr":"Changement signalé par le réseau","en":"Change reported by the network"}', '{in_app}', 'normal',  '{}'),
    ('negotiation.network_meeting.published', 'negotiation', '{"fr":"Réunion non annoncée","en":"Unannounced meeting"}',    '{in_app}',    'normal',    '{}'),
    ('negotiation.report.decided',      'negotiation', '{"fr":"Décision sur votre signalement","en":"Decision on your report"}', '{in_app}',     'normal',    '{}'),
    ('negotiation.francophone_meeting.changed', 'negotiation', '{"fr":"Réunion de la Francophonie modifiée","en":"Francophonie meeting changed"}', '{in_app}', 'normal', '{}'),
    ('negotiation.meeting_registration.promoted', 'negotiation', '{"fr":"Place obtenue à une réunion","en":"Place secured at a meeting"}', '{in_app}', 'normal', '{}'),
    ('engagement.connection.requested', 'engagement',  '{"fr":"Demande de mise en relation","en":"Connection request"}',        '{in_app}',       'normal',    '{demandeur}'),
    ('engagement.connection.accepted',  'engagement',  '{"fr":"Mise en relation acceptée","en":"Connection accepted"}',         '{in_app}',       'normal',    '{destinataire}'),
    ('engagement.message.received',     'engagement',  '{"fr":"Nouveau message","en":"New message"}',                           '{in_app}',       'normal',    '{expediteur}'),
    ('engagement.comment.replied',      'engagement',  '{"fr":"Réponse à votre commentaire","en":"Reply to your comment"}',     '{in_app}',       'low',       '{auteur}'),
    ('engagement.announcement.general', 'engagement',  '{"fr":"Annonce de la plateforme","en":"Platform announcement"}',        '{in_app,email}', 'low',       '{}')
ON CONFLICT (code) DO NOTHING;

-- Table blanche des cibles commentables. Filtrée par to_regclass afin que ce
-- fichier reste exécutable quel que soit l'ordre d'arrivée des modules.
INSERT INTO engagement.commentable_subjects (subject_schema, subject_table, label, requires_moderation)
SELECT s.subject_schema, s.subject_table, s.label::platform.i18n_text, s.requires_moderation
FROM (VALUES
    ('event',       'events',   '{"fr":"Événement","en":"Event"}',   false),
    ('programme',   'sessions', '{"fr":"Session","en":"Session"}',    false),
    ('publication', 'articles', '{"fr":"Article","en":"Article"}',    true)
) AS s(subject_schema, subject_table, label, requires_moderation)
WHERE to_regclass(format('%I.%I', s.subject_schema, s.subject_table)) IS NOT NULL
ON CONFLICT DO NOTHING;

-- Permissions propres au module (rattachées automatiquement à super_admin par
-- le trigger d'identity ; on les ouvre explicitement à l'administrateur).
INSERT INTO identity.permissions (code, label, module_code) VALUES
    ('engagement.comment.moderate',   '{"fr":"Modérer les commentaires","en":"Moderate comments"}', 'engagement'),
    ('engagement.reminder.manage',    '{"fr":"Paramétrer les rappels","en":"Manage reminder rules"}', 'engagement'),
    ('engagement.template.manage',    '{"fr":"Gérer les modèles de messages","en":"Manage message templates"}', 'engagement'),
    ('engagement.notification.broadcast', '{"fr":"Diffuser une annonce","en":"Broadcast an announcement"}', 'engagement')
ON CONFLICT (code) DO NOTHING;

INSERT INTO identity.role_permissions (role_code, permission_code) VALUES
    ('admin',      'engagement.comment.moderate'),
    ('admin',      'engagement.reminder.manage'),
    ('admin',      'engagement.template.manage'),
    ('admin',      'engagement.notification.broadcast'),
    ('programmer', 'engagement.reminder.manage'),
    ('editor',     'engagement.comment.moderate')
ON CONFLICT DO NOTHING;

-- -----------------------------------------------------------------------------
-- 12. Envois de courriels du back-office (28/10/2026)
--
-- DEMANDE DU COMMANDITAIRE : l'équipe écrit elle-même aux participants d'une
-- édition (déposants, intervenants, inscrits, comité) et à des adresses libres,
-- avec copie, copie cachée et adresse de réponse.
--
-- DÉFAUTS V1 CORRIGÉS
--   - Aucune trace. L'onglet « Historique » n'a jamais existé, et la boîte
--     d'envoi `epavillonclimatique@francophonie.org` ne se consulte pas : on ne
--     savait pas ce qui était parti. Ici un envoi est une ligne, chaque
--     destinataire aussi, avec son état ; l'historique remplace la boîte.
--   - Envoi synchrone depuis le navigateur : un appel par destinataire, tous en
--     parallèle, un délai dépassé compté comme un succès. Ici un travail différé
--     (file « email »), par lots, sans limite d'envoi (décision du
--     commanditaire, 28/10) ; un destinataire marqué « en cours » avant
--     l'expédition n'est jamais envoyé deux fois.
--   - Liste construite côté client, sans liste de suppression. Ici
--     `mailing_audience()` la résout dans la base : bornée à l'édition,
--     dédoublonnée sur l'adresse, adresses supprimées signalées.
--
-- POURQUOI PAS `newsletter_campaigns` : une campagne vise une liste d'abonnés
-- consentants, en plusieurs langues, avec désabonnement. Un envoi du back-office
-- vise les participants d'UNE édition, dans une langue, avec copie et adresse de
-- réponse. Fusionner les deux aurait laissé la moitié des colonnes de chacun
-- sans objet.
--
-- La trace d'expédition reste `email_messages`, écrite par la garde d'envoi
-- comme pour tout courriel. `mailing_recipients` porte l'état métier, lisible
-- par envoi, ce qu'une table partitionnée par mois sans clé étrangère ne sait
-- pas faire.
-- -----------------------------------------------------------------------------
--
-- ENVOI EN ÉCHEC (31/10). Un serveur de courriel injoignable une minute
-- épuisait les cinq essais du travail (`platform.fail_job()`, 2 à 32 s), qui
-- mourait ; l'envoi restait `queued`, « en cours » pour toujours, sans que rien
-- ne le dise : seule `mailing_recipients.last_error` existait, par
-- destinataire. Une VALEUR de la machine à états plutôt que des colonnes
-- seules : un envoi qui n'avance plus n'est pas « en cours », et la liste doit
-- les distinguer d'un coup d'œil. Les colonnes `failed_at` et `failure_reason`
-- portent la date et le motif lisible ; le nombre de destinataires partis et
-- en échec se compte sur `mailing_recipients`, à jour à chaque destinataire,
-- donc jamais recopié ici. Un envoi en échec se RELANCE (retour à `queued`,
-- seuls les destinataires encore en file partent), s'arrête ou se supprime.
CREATE TYPE engagement.mailing_status AS ENUM (
    'draft',      -- brouillon : tout se modifie, rien n'est parti
    'queued',     -- destinataires figés, l'envoi progresse par lots
    'sent',       -- chaque destinataire est traité (parti, écarté ou en échec)
    'cancelled',  -- arrêté en cours de route : les destinataires restants ne reçoivent rien
    'failed'      -- n'avance plus (serveur injoignable, travail mort) : à relancer, arrêter ou supprimer
);

-- GABARITS PERSONNALISÉS (29/10, demande du commanditaire). Une mise en page
-- de base (les modèles par défaut, qui ne se modifient pas) habillée de textes
-- et d'images choisis : titre et sous-titre (à défaut, nom et dates de
-- l'édition de l'envoi), dégradé sous le texte, et deux images rattachées par
-- le module media (rôles `background`, 6:1, et `logo`). Rattaché à une édition
-- ou commun à toutes ; rattaché, il peut être présélectionné quand un envoi de
-- cette édition écrit à ses déposants (`mailing_suggested_template()`).
CREATE TABLE engagement.mail_templates (
    id              uuid        PRIMARY KEY DEFAULT platform.uuid_v7(),
    name            text        NOT NULL,
    layout          text        NOT NULL,
    title           text,
    subtitle        text,
    -- Le voile sombre du bas vers le haut sous le texte posé sur l'image.
    gradient        boolean     NOT NULL DEFAULT true,
    -- Nul : commun à toutes les éditions (permission globale pour l'écrire).
    event_id        uuid        CONSTRAINT xmod_fk_mail_templates_event
                                REFERENCES event.events(id) ON DELETE RESTRICT,
    preselect_for_submitters boolean NOT NULL DEFAULT false,
    created_by      uuid        CONSTRAINT xmod_fk_mail_templates_author
                                REFERENCES identity.people(id) ON DELETE SET NULL,
    created_at      timestamptz NOT NULL DEFAULT now(),
    updated_at      timestamptz NOT NULL DEFAULT now(),

    CONSTRAINT ck_mail_templates_name CHECK (length(btrim(name)) BETWEEN 1 AND 120),
    CONSTRAINT ck_mail_templates_layout CHECK (layout IN ('sobre', 'institutionnel', 'annonce',
                                                          'banniere', 'texte_sur_image',
                                                          'institutionnel_logo', 'edition')),
    CONSTRAINT ck_mail_templates_texts CHECK (coalesce(length(title), 0) <= 200
                                              AND coalesce(length(subtitle), 0) <= 200),
    -- Présélectionner « pour les déposants de cet événement » suppose un événement.
    CONSTRAINT ck_mail_templates_preselect CHECK (NOT preselect_for_submitters OR event_id IS NOT NULL)
);

-- Un seul gabarit présélectionné par édition : deux se disputeraient l'envoi.
CREATE UNIQUE INDEX ux_mail_templates_preselect
    ON engagement.mail_templates (event_id) WHERE preselect_for_submitters;
CREATE INDEX ix_mail_templates_event ON engagement.mail_templates (event_id);

CREATE TRIGGER tg_mail_templates_updated_at
    BEFORE UPDATE ON engagement.mail_templates
    FOR EACH ROW EXECUTE FUNCTION platform.tg_set_updated_at();

CREATE TRIGGER tg_mail_templates_audit
    AFTER INSERT OR UPDATE OR DELETE ON engagement.mail_templates
    FOR EACH ROW EXECUTE FUNCTION platform.tg_audit();

COMMENT ON TABLE engagement.mail_templates IS
    'Gabarits de courriel personnalisés du back-office : mise en page de base, textes, images (media, rôles background et logo), édition de rattachement.';

-- TEXTES TYPES (01/11/2026, demande du commanditaire). Un objet et un corps
-- prêts à l'emploi (« Confirmation de sélection », « Liste d'attente »…), qu'on
-- choisit dans la fenêtre de rédaction : il remplace l'objet et le corps du
-- brouillon. Notion distincte du gabarit, qui règle l'APPARENCE (mise en page,
-- images) et jamais le texte : un même texte part sous n'importe quel gabarit.
--
-- DÉFAUT V1 CORRIGÉ : les neuf textes de la v1 vivaient dans le code du site
-- (`activityEmailTemplates.js`), dates limites et adresses en copie écrites en
-- dur ; changer une virgule demandait un déploiement. Ici ce sont des lignes,
-- modifiables au back-office, et leurs valeurs viennent des variables.
--
-- Donnée modifiable par un administrateur, donc ni i18n ni traduction : un
-- courriel du back-office part dans une langue (comme `mailings`). Le corps est
-- assaini à l'écriture, avec la même liste blanche que les envois. Il cite les
-- variables du destinataire ({{prenom}}, {{edition}}…) et, pour un courriel
-- écrit depuis un dossier, celles du dossier ({{activite}}, {{date}},
-- {{heures}}, {{salle}}) : dans un envoi groupé, celles-ci n'ont pas de valeur
-- et l'envoi le refuse en les nommant. Une date limite ne s'écrit pas en dur :
-- le texte porte un passage à compléter entre crochets (« [date limite] »), que
-- la fenêtre de rédaction signale tant qu'il reste.
CREATE TABLE engagement.mail_texts (
    id              uuid        PRIMARY KEY DEFAULT platform.uuid_v7(),
    name            text        NOT NULL,
    -- Regroupement libre dans la fenêtre de rédaction (« Journées spéciales ») :
    -- un mot de l'équipe, pas un vocabulaire du modèle.
    category        text,
    subject         text        NOT NULL DEFAULT '',
    body_html       text        NOT NULL DEFAULT '',
    -- Ordre d'affichage dans la catégorie, puis le nom.
    sort_order      smallint    NOT NULL DEFAULT 0,
    -- Nul : commun à toutes les éditions (permission globale pour l'écrire),
    -- comme un gabarit.
    event_id        uuid        CONSTRAINT xmod_fk_mail_texts_event
                                REFERENCES event.events(id) ON DELETE RESTRICT,
    created_by      uuid        CONSTRAINT xmod_fk_mail_texts_author
                                REFERENCES identity.people(id) ON DELETE SET NULL,
    created_at      timestamptz NOT NULL DEFAULT now(),
    updated_at      timestamptz NOT NULL DEFAULT now(),

    CONSTRAINT ck_mail_texts_name CHECK (length(btrim(name)) BETWEEN 1 AND 120),
    CONSTRAINT ck_mail_texts_category CHECK (category IS NULL OR length(btrim(category)) BETWEEN 1 AND 60),
    -- La borne de l'objet d'un envoi : un texte type doit pouvoir y entrer.
    CONSTRAINT ck_mail_texts_subject CHECK (length(subject) <= 250)
);

CREATE INDEX ix_mail_texts_event ON engagement.mail_texts (event_id);

CREATE TRIGGER tg_mail_texts_updated_at
    BEFORE UPDATE ON engagement.mail_texts
    FOR EACH ROW EXECUTE FUNCTION platform.tg_set_updated_at();

CREATE TRIGGER tg_mail_texts_audit
    AFTER INSERT OR UPDATE OR DELETE ON engagement.mail_texts
    FOR EACH ROW EXECUTE FUNCTION platform.tg_audit();

COMMENT ON TABLE engagement.mail_texts IS
    'Textes types des courriels du back-office : objet et corps prêts à l''emploi, choisis dans la fenêtre de rédaction ; variables du destinataire et, depuis un dossier, du dossier.';

-- COURRIELS PROGRAMMÉS (04/11/2026, demande du commanditaire, maquette
-- `docs/maquettes/courriels-a-venir/`). Les rappels déjà en file (travaux
-- `engagement.send_reminder` et `engagement.send_day_reminder` à venir) se
-- relisent et se réécrivent depuis l'onglet « Programmés » de Courriels, à deux
-- niveaux :
--   · le TEXTE DU TYPE, pour toute l'édition : rappel de journée (2 jours et
--     1 jour, un seul type : `offset_minutes` nul), ou rappel d'activité à un
--     décalage donné (un type par décalage) ; `session_id` et `track_id` nuls ;
--   · le TEXTE D'UN ENVOI : tous les destinataires d'un même rappel pour une
--     même cible à la même heure. Clé (séance, décalage) pour une activité,
--     (journée, décalage, début visé) pour une journée : une journée déplacée
--     donne de nouveaux travaux, et l'ancien texte ne les suit pas.
-- À l'envoi, le travail lit le texte de l'envoi, puis celui du type, puis le
-- texte par défaut écrit dans le code. Rien n'est recopié dans les travaux : un
-- texte enregistré vaut pour tout ce qui n'est pas encore parti, sans rien
-- déplacer.
--
-- POURQUOI PAS `message_templates`. Ces modèles sont communs à toute la
-- plateforme (aucune édition), gardés par une permission globale, publiés en
-- deux temps, et un seul type `programme.session.reminder` sert les quatre
-- décalages : un administrateur d'une seule édition (règle n° 8) ne pourrait
-- pas y écrire sans toucher aux autres, ni distinguer « 1 heure avant » de
-- « 2 jours avant ». Un modèle publié reste servi, après ces textes et avant le
-- texte par défaut, pour les rappels d'activité.
--
-- Texte brut, une ligne vide sépare deux paragraphes ; le bouton « Voir
-- l'activité » ou « Voir la journée » et le lien en clair s'ajoutent seuls
-- (gabarit des confirmations d'inscription). Variables : {{prenom}},
-- {{titre_activite}} ou {{titre_journee}}, {{date}}, {{delai}}, {{edition}} ;
-- une autre est refusée à l'écriture. Une ligne par langue (fr, en) : le
-- destinataire reçoit la sienne.
CREATE TABLE engagement.scheduled_email_texts (
    id               uuid        PRIMARY KEY DEFAULT platform.uuid_v7(),
    event_id         uuid        NOT NULL CONSTRAINT xmod_fk_scheduled_email_texts_event
                                 REFERENCES event.events(id) ON DELETE CASCADE,
    -- 'activity' : rappel d'une activité ; 'day' : rappel d'une journée.
    -- Codes fixés par le worker, pas un vocabulaire administrable.
    kind             text        NOT NULL,
    -- En minutes, pas en intervalle : « 1 day » et « 24 hours » sont le même
    -- intervalle et deux clés différentes pour qui les compare en texte.
    offset_minutes   integer,
    session_id       uuid        CONSTRAINT xmod_fk_scheduled_email_texts_session
                                 REFERENCES programme.sessions(id) ON DELETE CASCADE,
    track_id         uuid        CONSTRAINT xmod_fk_scheduled_email_texts_track
                                 REFERENCES event.programme_tracks(id) ON DELETE CASCADE,
    -- Début de la journée visé par les travaux de l'envoi (leur charge le porte).
    target_starts_at timestamptz,
    locale           text        NOT NULL,
    subject          text        NOT NULL,
    body             text        NOT NULL,
    updated_by       uuid        CONSTRAINT xmod_fk_scheduled_email_texts_author
                                 REFERENCES identity.people(id) ON DELETE SET NULL,
    created_at       timestamptz NOT NULL DEFAULT now(),
    updated_at       timestamptz NOT NULL DEFAULT now(),

    CONSTRAINT ck_scheduled_email_texts_kind CHECK (kind IN ('activity', 'day')),
    CONSTRAINT ck_scheduled_email_texts_locale CHECK (locale IN ('fr', 'en')),
    CONSTRAINT ck_scheduled_email_texts_offset CHECK (offset_minutes IS NULL OR offset_minutes > 0),
    -- Activité : un décalage, jamais de journée. Journée : le type n'a ni
    -- décalage ni cible ; un envoi a les trois (journée, décalage, début).
    CONSTRAINT ck_scheduled_email_texts_target CHECK (
        (kind = 'activity' AND offset_minutes IS NOT NULL
             AND track_id IS NULL AND target_starts_at IS NULL)
        OR (kind = 'day' AND session_id IS NULL
             AND ((track_id IS NULL AND offset_minutes IS NULL AND target_starts_at IS NULL)
               OR (track_id IS NOT NULL AND offset_minutes IS NOT NULL AND target_starts_at IS NOT NULL)))),
    -- La borne de l'objet d'un envoi du back-office.
    CONSTRAINT ck_scheduled_email_texts_subject CHECK (length(btrim(subject)) BETWEEN 1 AND 250),
    CONSTRAINT ck_scheduled_email_texts_body CHECK (length(btrim(body)) BETWEEN 1 AND 10000),
    -- Un texte par langue et par clé ; les nuls se comparent (texte du type).
    CONSTRAINT ux_scheduled_email_texts UNIQUE NULLS NOT DISTINCT
        (event_id, kind, offset_minutes, session_id, track_id, target_starts_at, locale)
);

CREATE INDEX ix_scheduled_email_texts_session ON engagement.scheduled_email_texts (session_id)
    WHERE session_id IS NOT NULL;
CREATE INDEX ix_scheduled_email_texts_track ON engagement.scheduled_email_texts (track_id)
    WHERE track_id IS NOT NULL;

CREATE TRIGGER tg_scheduled_email_texts_updated_at
    BEFORE UPDATE ON engagement.scheduled_email_texts
    FOR EACH ROW EXECUTE FUNCTION platform.tg_set_updated_at();

CREATE TRIGGER tg_scheduled_email_texts_audit
    AFTER INSERT OR UPDATE OR DELETE ON engagement.scheduled_email_texts
    FOR EACH ROW EXECUTE FUNCTION platform.tg_audit();

COMMENT ON TABLE engagement.scheduled_email_texts IS
    'Textes des courriels programmés (rappels d''activité et de journée) : texte d''un type pour l''édition, ou d''un envoi (cible, décalage, début visé), par langue. Lus à l''envoi, avant le texte par défaut du code.';
COMMENT ON COLUMN engagement.scheduled_email_texts.offset_minutes IS
    'Décalage avant le début, en minutes. Nul pour le texte du type « rappel de journée », qui couvre tous ses décalages.';
COMMENT ON COLUMN engagement.scheduled_email_texts.body IS
    'Texte brut ; une ligne vide sépare deux paragraphes. Les valeurs des variables sont échappées dans le HTML à l''envoi.';

CREATE TABLE engagement.mailings (
    id              uuid        PRIMARY KEY DEFAULT platform.uuid_v7(),
    -- RÈGLE MÉTIER N° 8 : un envoi appartient à une édition, et un
    -- administrateur de cette seule édition n'écrit qu'à ses participants.
    event_id        uuid        NOT NULL CONSTRAINT xmod_fk_mailings_event
                                REFERENCES event.events(id) ON DELETE RESTRICT,
    status          engagement.mailing_status NOT NULL DEFAULT 'draft',

    subject         text        NOT NULL DEFAULT '',
    -- HTML assaini à l'écriture (même liste blanche que les modèles de
    -- messages). Variables `{{prenom}}`, `{{nom}}`, `{{organisation}}`,
    -- `{{email}}`, `{{edition}}`, résolues par destinataire au moment de l'envoi ;
    -- pour un envoi rattaché à un dossier (`proposal_id`), `{{activite}}`,
    -- `{{date}}`, `{{heures}}` et `{{salle}}` en plus.
    body_html       text        NOT NULL DEFAULT '',

    -- Critères nommés et combinables (union), évalués par mailing_audience() :
    -- [{"kind": "submitters" | "speakers" | "registrants" | "absentees" | "roles",
    --   "proposal_statuses": [...], "registration_statuses": [...],
    --   "role_codes": [...], "session_id": "..."}]
    audience        jsonb       NOT NULL DEFAULT '[]'::jsonb,
    -- Adresses saisies à la main, en plus des critères.
    extra_addresses platform.email[] NOT NULL DEFAULT '{}',

    -- COPIE : posée sur CHAQUE message, comme en v1. Le destinataire qui répond
    -- à tous écrit donc aussi à l'équipe, qui voit les réponses : c'était la
    -- stratégie de l'équipe faute de pouvoir lire la boîte d'envoi. Le prix est
    -- écrit à l'écran : 300 destinataires, 300 copies par adresse en copie.
    cc              platform.email[] NOT NULL DEFAULT '{}',
    bcc             platform.email[] NOT NULL DEFAULT '{}',
    reply_to        platform.email,

    -- FENÊTRE UNIQUE (28/10, après usage en production). Le gabarit de mise en
    -- page, rendu par le worker en HTML de messagerie (tableaux, styles en
    -- ligne, 600 px) : 'sobre' (texte et signature de l'IFDD),
    -- 'institutionnel' (bandeau, logo, pied de page IFDD et OIF), 'annonce'
    -- (bandeau, grand titre, bouton d'action). Depuis le 29/10, trois mises en
    -- page aux visuels de l'édition de l'envoi : 'banniere' (sa bannière 6:1,
    -- puis son logo, son nom et ses dates), 'texte_sur_image' (nom et dates en
    -- blanc sur la bannière), 'institutionnel_logo' (bandeau institutionnel,
    -- son logo à droite sur une tuile blanche) et 'edition' (la bande logo,
    -- nom et dates de 'banniere', sans l'image). Sans l'image ou l'édition
    -- qu'elles attendent, elles retombent sur 'institutionnel'.
    template        text        NOT NULL DEFAULT 'sobre',
    -- Valeur de secours de chaque variable, pour qui n'a pas de compte (on
    -- écrit volontiers à des personnes non inscrites) : {"prenom": "Madame,
    -- Monsieur"}. Une variable sans secours reste vide.
    variable_fallbacks jsonb    NOT NULL DEFAULT '{"prenom": "Madame, Monsieur"}'::jsonb,
    -- Bouton « Répondre » dans le courriel : un lien mailto: vers l'adresse de
    -- réponse (ou la première copie), les copies déjà en copie.
    reply_button    boolean     NOT NULL DEFAULT false,
    -- Le bouton d'action du gabarit « annonce ».
    cta_label       text,
    cta_url         platform.url,

    duplicated_from uuid        REFERENCES engagement.mailings(id) ON DELETE SET NULL,
    -- Gabarit personnalisé (29/10) : ses textes et ses images remplacent ceux
    -- de l'édition, sa mise en page est recopiée dans `template`. Nul : un des
    -- modèles par défaut. Un gabarit supprimé rend l'envoi à sa mise en page.
    mail_template_id uuid       REFERENCES engagement.mail_templates(id) ON DELETE SET NULL,
    -- Texte type choisi dans la fenêtre de rédaction (01/11) : la trace de ce
    -- qui a servi, lue par l'historique d'un dossier. Objet et corps sont
    -- RECOPIÉS dans l'envoi et s'y modifient : réécrire ou supprimer le texte
    -- ne touche aucun envoi.
    mail_text_id    uuid        REFERENCES engagement.mail_texts(id) ON DELETE SET NULL,
    -- DOSSIER (01/11, « Écrire au déposant » depuis la fiche d'un dossier). Il
    -- ouvre les variables du dossier ({{activite}}, {{date}}, {{heures}},
    -- {{salle}}), lues sur le dossier et sa séance retenue au moment de l'envoi
    -- puis figées par destinataire, et range le courriel dans l'historique du
    -- dossier. Même édition que l'envoi : l'API pose le rattachement à la
    -- création et refuse ensuite de changer d'édition. Nul : un envoi groupé.
    proposal_id     uuid        CONSTRAINT xmod_fk_mailings_proposal
                                REFERENCES programme.proposals(id) ON DELETE SET NULL,
    created_by      uuid        CONSTRAINT xmod_fk_mailings_author
                                REFERENCES identity.people(id) ON DELETE SET NULL,
    queued_by       uuid        CONSTRAINT xmod_fk_mailings_sender
                                REFERENCES identity.people(id) ON DELETE SET NULL,
    queued_at       timestamptz,
    completed_at    timestamptz,
    cancelled_at    timestamptz,
    -- DERNIER ÉCHEC (31/10) : posés par `fail_mailing()`, gardés après une
    -- relance ou un arrêt (on voit qu'il y a eu un problème, et lequel).
    failed_at       timestamptz,
    -- En français, lu tel quel par l'équipe : la cause, pas une trace technique.
    failure_reason  text,
    -- Relances d'un envoi en échec ; nomme aussi le travail de chaque relance
    -- (`mailing:<id>:relance:<n>`), qu'une clé déjà prise ne bloquerait pas.
    relaunch_count  smallint    NOT NULL DEFAULT 0,
    relaunched_at   timestamptz,
    created_at      timestamptz NOT NULL DEFAULT now(),
    updated_at      timestamptz NOT NULL DEFAULT now(),

    CONSTRAINT ck_mailings_audience_shape CHECK (jsonb_typeof(audience) = 'array'),
    CONSTRAINT ck_mailings_queued CHECK ((status = 'draft') = (queued_at IS NULL)),
    -- Un échec a toujours sa date et son motif ; l'inverse non (voir ci-dessus).
    CONSTRAINT ck_mailings_failed CHECK (
        status <> 'failed' OR (failed_at IS NOT NULL AND length(btrim(failure_reason)) > 0)),
    CONSTRAINT ck_mailings_relaunch CHECK ((relaunch_count = 0) = (relaunched_at IS NULL)),
    -- Un envoi parti a un objet et un corps : la base le garantit, pas l'écran.
    CONSTRAINT ck_mailings_ready CHECK (
        status = 'draft'
        OR (length(btrim(subject)) > 0 AND length(btrim(body_html)) > 0)),
    -- Au-delà, la copie n'est plus une copie mais une liste de diffusion cachée,
    -- et chaque adresse multiplie le nombre de messages comptés par le serveur.
    CONSTRAINT ck_mailings_copies CHECK (cardinality(cc) <= 10 AND cardinality(bcc) <= 10),
    CONSTRAINT ck_mailings_extra CHECK (cardinality(extra_addresses) <= 500),
    CONSTRAINT ck_mailings_template CHECK (template IN ('sobre', 'institutionnel', 'annonce',
                                                         'banniere', 'texte_sur_image',
                                                         'institutionnel_logo', 'edition')),
    CONSTRAINT ck_mailings_fallbacks CHECK (jsonb_typeof(variable_fallbacks) = 'object'),
    CONSTRAINT ck_mailings_cta CHECK ((cta_label IS NULL) = (cta_url IS NULL))
);

CREATE INDEX ix_mailings_event ON engagement.mailings (event_id, created_at DESC);
-- L'historique des courriels d'un dossier, sur sa fiche.
CREATE INDEX ix_mailings_proposal ON engagement.mailings (proposal_id, created_at DESC)
    WHERE proposal_id IS NOT NULL;

CREATE TRIGGER tg_mailings_updated_at
    BEFORE UPDATE ON engagement.mailings
    FOR EACH ROW EXECUTE FUNCTION platform.tg_set_updated_at();

CREATE TRIGGER tg_mailings_audit
    AFTER INSERT OR UPDATE OR DELETE ON engagement.mailings
    FOR EACH ROW EXECUTE FUNCTION platform.tg_audit();

-- SUPPRESSION (29/10, demande du commanditaire) : un brouillon, un envoi
-- terminé ou arrêté se suppriment, destinataires compris (ON DELETE CASCADE),
-- pièces jointes détachées (ci-dessous) ; la ligne d'audit garde la trace de
-- la suppression, `email_messages` celle de ce qui est parti. Un envoi
-- 'queued' ne se supprime pas tant que le travail d'envoi le sert : on
-- l'arrête d'abord (refus de l'API, ENGAGEMENT_MAILING_IN_PROGRESS). Un envoi
-- 'failed' (31/10) n'est servi par rien : il se supprime.
CREATE TRIGGER tg_mailings_drop_attachments
    AFTER DELETE ON engagement.mailings
    FOR EACH ROW EXECUTE FUNCTION media.tg_drop_owner_attachments();

COMMENT ON TABLE engagement.mailings IS
    'Courriels écrits depuis le back-office à des participants d''une édition. Brouillon, puis envoi figé et historisé.';
COMMENT ON COLUMN engagement.mailings.audience IS
    'Critères de destinataires combinés par union ; évalués par engagement.mailing_audience(), figés dans mailing_recipients à l''envoi.';

CREATE TYPE engagement.mailing_recipient_status AS ENUM (
    'queued',      -- en file, pas encore pris par le travail d'envoi
    'sending',     -- pris : marqué AVANT l'expédition, pour qu'une reprise ne double pas l'envoi
    'sent',        -- accepté par le serveur d'envoi
    'failed',      -- refusé par le serveur, ou rendu impossible
    'suppressed',  -- adresse sur la liste de suppression : jamais sollicitée
    'cancelled'    -- envoi arrêté avant son tour
);

CREATE TABLE engagement.mailing_recipients (
    id          uuid        PRIMARY KEY DEFAULT platform.uuid_v7(),
    mailing_id  uuid        NOT NULL REFERENCES engagement.mailings(id) ON DELETE CASCADE,
    email       platform.email NOT NULL,
    person_id   uuid        CONSTRAINT xmod_fk_mailing_recipients_person
                            REFERENCES identity.people(id) ON DELETE SET NULL,
    -- Valeurs des variables, figées à l'envoi : l'historique montre ce qui est
    -- parti, même si la personne change de nom ensuite.
    variables   jsonb       NOT NULL DEFAULT '{}'::jsonb,
    -- Les critères qui ont produit cette adresse ('submitters', 'addresses'…).
    sources     text[]      NOT NULL DEFAULT '{}',
    status      engagement.mailing_recipient_status NOT NULL DEFAULT 'queued',
    last_error  text,
    sent_at     timestamptz,
    updated_at  timestamptz NOT NULL DEFAULT now(),
    -- citext : la même adresse en deux casses reste un seul destinataire.
    CONSTRAINT ux_mailing_recipients UNIQUE (mailing_id, email)
);

CREATE INDEX ix_mailing_recipients_queued
    ON engagement.mailing_recipients (mailing_id, id) WHERE status = 'queued';

CREATE TRIGGER tg_mailing_recipients_updated_at
    BEFORE UPDATE ON engagement.mailing_recipients
    FOR EACH ROW EXECUTE FUNCTION platform.tg_set_updated_at();

COMMENT ON TABLE engagement.mailing_recipients IS
    'Destinataires figés d''un envoi du back-office, un par adresse, avec leur état. Remplace la boîte d''envoi illisible.';

-- Passe un envoi en cours à l'échec, avec son motif. Un destinataire resté
-- `sending` vient d'un travail mort entre le marquage et la réponse du
-- serveur : rien ne dit s'il est parti, il passe en échec plutôt que de
-- risquer un doublon à la relance. Les destinataires en file y restent : ce
-- sont eux que la relance servira. Rend faux si l'envoi n'était pas en cours.
CREATE OR REPLACE FUNCTION engagement.fail_mailing(p_mailing_id uuid, p_reason text)
RETURNS boolean
LANGUAGE plpgsql
AS $$
BEGIN
    UPDATE engagement.mailings
       SET status = 'failed', failed_at = now(), failure_reason = p_reason
     WHERE id = p_mailing_id AND status = 'queued';
    IF NOT FOUND THEN
        RETURN false;
    END IF;
    UPDATE engagement.mailing_recipients
       SET status = 'failed', last_error = 'envoi interrompu : départ non confirmé'
     WHERE mailing_id = p_mailing_id AND status = 'sending';
    RETURN true;
END;
$$;

COMMENT ON FUNCTION engagement.fail_mailing IS
    'Passe un envoi en cours à l''échec avec son motif ; les destinataires en file attendent une relance.';

-- La vérification au relevé : un envoi `queued` sans travail d'envoi vivant
-- (en file ou en cours) n'avancera plus. Cas du travail mort avant que le
-- worker sache poser l'échec lui-même (envois bloqués en production avant le
-- 31/10), d'un worker tué au mauvais moment, ou d'une chaîne de lots rompue.
-- Le worker est la voie normale ; ceci est le filet, appelé par l'API avant de
-- montrer la liste ou un envoi.
--
-- Les travaux d'un envoi se reconnaissent à leur clé (`mailing:<id>:…`) : la
-- charge utile d'un travail réussi est vidée, la clé reste. Un envoi dont il ne
-- reste personne à servir est clos comme le fait le travail.
--
-- Lit `platform.jobs` sans l'écrire : la file appartient au noyau.
CREATE OR REPLACE FUNCTION engagement.fail_stalled_mailings(p_event_id uuid DEFAULT NULL)
RETURNS SETOF uuid
LANGUAGE plpgsql
AS $$
DECLARE
    r record;
BEGIN
    FOR r IN
        SELECT m.id,
               (SELECT j.last_error FROM platform.jobs j
                 WHERE j.task = 'engagement.send_mailing'
                   AND j.idempotency_key LIKE 'mailing:' || m.id || ':%'
                   AND j.status = 'dead'
                 ORDER BY j.created_at DESC
                 LIMIT 1) AS derniere_erreur
          FROM engagement.mailings m
         WHERE m.status = 'queued'
           AND (p_event_id IS NULL OR m.event_id = p_event_id)
           AND NOT EXISTS (SELECT 1 FROM platform.jobs j
                            WHERE j.task = 'engagement.send_mailing'
                              AND j.idempotency_key LIKE 'mailing:' || m.id || ':%'
                              AND j.status IN ('queued', 'running'))
           FOR UPDATE OF m SKIP LOCKED
    LOOP
        IF EXISTS (SELECT 1 FROM engagement.mailing_recipients q
                    WHERE q.mailing_id = r.id AND q.status IN ('queued', 'sending')) THEN
            PERFORM engagement.fail_mailing(r.id, CASE
                WHEN r.derniere_erreur ILIKE '%injoignable%' THEN
                    'Le serveur de courriel est resté injoignable : l''envoi s''est arrêté après plusieurs tentatives.'
                WHEN r.derniere_erreur IS NOT NULL THEN
                    'L''envoi s''est interrompu et ne reprenait plus. Dernière erreur : '
                    || left(r.derniere_erreur, 300)
                ELSE 'L''envoi s''est interrompu et ne reprenait plus.' END);
        ELSE
            UPDATE engagement.mailings SET status = 'sent', completed_at = now()
             WHERE id = r.id AND status = 'queued';
        END IF;
        RETURN NEXT r.id;
    END LOOP;
END;
$$;

COMMENT ON FUNCTION engagement.fail_stalled_mailings IS
    'Filet : passe à l''échec (ou clôt) les envois en cours qu''aucun travail vivant ne sert plus. Rend les envois touchés.';

-- La liste des destinataires d'un envoi, telle qu'elle partirait maintenant.
--
-- Lit hors de son schéma (programme, identity, org) parce que la question porte
-- sur les participants d'une édition, comme schedule_session_reminders(). Ne
-- regarde QUE l'édition passée : un critère qui citerait la séance d'une autre
-- édition ne rend rien (règle métier n° 8, y compris sur requête forgée).
--
-- Une ligne par adresse (citext, donc sans égard à la casse), avec les critères
-- qui l'ont produite. Les comptes non actifs (suspendus, bloqués, anonymisés)
-- sont écartés ; une adresse libre est gardée telle quelle, rattachée à sa
-- personne si elle en est l'adresse principale.
CREATE OR REPLACE FUNCTION engagement.mailing_audience(
    p_event_id        uuid,
    p_criteria        jsonb,
    p_extra_addresses platform.email[] DEFAULT '{}'
)
RETURNS TABLE (
    email         text,
    person_id     uuid,
    first_name    text,
    last_name     text,
    organization  text,
    sources       text[],
    is_suppressed boolean
)
LANGUAGE sql
STABLE
AS $$
    WITH crit AS (
        SELECT c,
               c ->> 'kind' AS kind,
               NULLIF(c ->> 'session_id', '')::uuid AS session_id,
               ARRAY(SELECT jsonb_array_elements_text(COALESCE(c -> 'proposal_statuses', '[]'))) AS proposal_statuses,
               ARRAY(SELECT jsonb_array_elements_text(COALESCE(c -> 'registration_statuses', '[]'))) AS registration_statuses,
               ARRAY(SELECT jsonb_array_elements_text(COALESCE(c -> 'role_codes', '[]'))) AS role_codes
        FROM jsonb_array_elements(
                 CASE WHEN jsonb_typeof(p_criteria) = 'array' THEN p_criteria ELSE '[]'::jsonb END) AS t(c)
    ),
    -- Les dossiers visés : de l'édition, non supprimés, au statut demandé (tous
    -- sauf les brouillons si aucun n'est précisé), réduits au dossier d'une
    -- séance quand le critère en nomme une.
    dossiers AS (
        SELECT crit.kind, crit.session_id, p.id AS proposal_id, p.submitted_by,
               p.contact_person_id, p.organization_id
        FROM crit
        JOIN programme.proposals p
          ON p.event_id = p_event_id AND p.deleted_at IS NULL
        WHERE crit.kind IN ('submitters', 'speakers')
          AND (CASE WHEN cardinality(crit.proposal_statuses) = 0 THEN p.status <> 'draft'
                    ELSE p.status::text = ANY (crit.proposal_statuses) END)
          AND (crit.session_id IS NULL OR EXISTS (
                   SELECT 1 FROM programme.sessions s
                   WHERE s.id = crit.session_id AND s.event_id = p_event_id
                     AND s.proposal_id = p.id))
    ),
    candidats AS (
        -- Déposant et personne à contacter de chaque dossier.
        SELECT x.pid AS person_id, d.organization_id, 'submitters' AS source
        FROM dossiers d
        CROSS JOIN LATERAL unnest(ARRAY[d.submitted_by, d.contact_person_id]) AS x(pid)
        WHERE d.kind = 'submitters' AND x.pid IS NOT NULL

        UNION ALL
        -- Intervenants des dossiers. Un intervenant sans adresse (sans
        -- personne) n'est joignable par aucun courriel.
        SELECT ps.person_id, COALESCE(ps.organization_id, d.organization_id), 'speakers'
        FROM dossiers d
        JOIN programme.proposal_speakers ps ON ps.proposal_id = d.proposal_id
        WHERE d.kind = 'speakers' AND ps.person_id IS NOT NULL

        UNION ALL
        -- Intervenants d'une séance programmée sans dossier (l'IFDD la porte).
        SELECT ss.person_id, NULL::uuid, 'speakers'
        FROM crit
        JOIN programme.sessions s
          ON s.id = crit.session_id AND s.event_id = p_event_id AND s.proposal_id IS NULL
        JOIN programme.session_speakers ss ON ss.session_id = s.id
        WHERE crit.kind = 'speakers' AND ss.person_id IS NOT NULL

        UNION ALL
        -- Inscrits : par défaut ceux qui ont une place ou l'attendent, ou y
        -- sont venus. Un désinscrit n'est écrit que si on le demande.
        SELECT r.person_id, r.organization_id, 'registrants'
        FROM crit
        JOIN programme.sessions s
          ON s.event_id = p_event_id
         AND (crit.session_id IS NULL OR s.id = crit.session_id)
        JOIN programme.registrations r ON r.session_id = s.id
        WHERE crit.kind = 'registrants'
          AND (CASE WHEN cardinality(crit.registration_statuses) = 0
                    THEN r.status IN ('registered', 'waitlisted', 'attended')
                    ELSE r.status::text = ANY (crit.registration_statuses) END)

        UNION ALL
        -- Inscrits absents (12/11/2026, webinaires : envoi du replay) : une
        -- place tenue, aucune entrée constatée (`joined_at`, que la présence
        -- importée pose aussi), à une séance terminée. Hors liste d'attente :
        -- qui n'avait pas de place n'a pas manqué la séance.
        SELECT r.person_id, r.organization_id, 'absentees'
        FROM crit
        JOIN programme.sessions s
          ON s.event_id = p_event_id
         AND (crit.session_id IS NULL OR s.id = crit.session_id)
         AND s.ends_at < now()
         AND s.status <> 'cancelled'
        JOIN programme.registrations r ON r.session_id = s.id
        WHERE crit.kind = 'absentees'
          AND r.status IN ('registered', 'no_show')
          AND r.joined_at IS NULL

        UNION ALL
        -- L'équipe de l'édition : rôles attribués sur cette édition, en cours.
        SELECT ra.person_id, NULL::uuid, 'roles'
        FROM crit
        -- Un webinaire compte aussi les responsables des webinaires (portée
        -- `webinars`, sans cible).
        JOIN identity.role_assignments ra
          ON ((ra.scope_type = 'event' AND ra.scope_id = p_event_id)
              OR (ra.scope_type = 'webinars' AND event.is_webinar(p_event_id)))
         AND ra.revoked_at IS NULL
         AND ra.valid_from <= now()
         AND (ra.valid_until IS NULL OR ra.valid_until > now())
        WHERE crit.kind = 'roles'
          AND (cardinality(crit.role_codes) = 0 OR ra.role_code = ANY (crit.role_codes))
    ),
    adresses AS (
        SELECT pe.primary_email::text AS email, pe.id AS person_id, pe.first_name,
               pe.last_name, COALESCE(c.organization_id, pe.primary_organization_id) AS organization_id,
               c.source
        FROM candidats c
        JOIN identity.people pe ON pe.id = c.person_id AND pe.status = 'active'

        UNION ALL
        SELECT a::text, pe.id, pe.first_name, pe.last_name, pe.primary_organization_id, 'addresses'
        FROM unnest(COALESCE(p_extra_addresses, '{}')) AS a
        LEFT JOIN identity.people pe ON pe.primary_email = a AND pe.status = 'active'
    )
    SELECT lower(a.email),
           (array_agg(a.person_id ORDER BY a.person_id) FILTER (WHERE a.person_id IS NOT NULL))[1],
           (array_agg(a.first_name) FILTER (WHERE a.first_name IS NOT NULL))[1],
           (array_agg(a.last_name) FILTER (WHERE a.last_name IS NOT NULL))[1],
           (array_agg(COALESCE(o.acronym, o.legal_name)) FILTER (WHERE o.id IS NOT NULL))[1],
           array_agg(DISTINCT a.source ORDER BY a.source),
           engagement.is_email_suppressed(lower(a.email)::platform.email)
    FROM adresses a
    LEFT JOIN org.organizations o ON o.id = a.organization_id
    GROUP BY lower(a.email)
    ORDER BY 4 NULLS LAST, 3 NULLS LAST, 1;
$$;

COMMENT ON FUNCTION engagement.mailing_audience IS
    'Destinataires d''un envoi du back-office : critères d''une édition (union) et adresses libres, dédoublonnés, liste de suppression signalée.';

-- Le gabarit à présélectionner pour un envoi (29/10) : celui de son édition
-- marqué « pour les déposants », quand l'envoi leur écrit (le groupe des
-- déposants, ou l'adresse d'un déposant ou contact d'un dossier non brouillon
-- de l'édition). L'écran le propose ; l'auteur reste libre de le retirer.
CREATE OR REPLACE FUNCTION engagement.mailing_suggested_template(p_mailing_id uuid)
RETURNS uuid
LANGUAGE sql
STABLE
AS $$
    SELECT t.id
    FROM engagement.mailings m
    JOIN engagement.mail_templates t
      ON t.event_id = m.event_id AND t.preselect_for_submitters
    WHERE m.id = p_mailing_id
      AND (EXISTS (SELECT 1 FROM jsonb_array_elements(
                       CASE WHEN jsonb_typeof(m.audience) = 'array' THEN m.audience ELSE '[]' END) c
                   WHERE c ->> 'kind' = 'submitters')
           OR EXISTS (SELECT 1
                      FROM unnest(m.extra_addresses) a
                      JOIN identity.people pe ON pe.primary_email = a
                      JOIN programme.proposals p
                        ON p.event_id = m.event_id AND p.deleted_at IS NULL AND p.status <> 'draft'
                       AND pe.id IN (p.submitted_by, p.contact_person_id)))
    LIMIT 1;
$$;

COMMENT ON FUNCTION engagement.mailing_suggested_template IS
    'Gabarit personnalisé à présélectionner pour un envoi qui écrit aux déposants de son édition ; NULL sinon.';

-- Copie de l'équipe proposée par défaut, réglable sans redéploiement. Aucune
-- limite d'envoi : décision du commanditaire le 28/10.
INSERT INTO platform.settings (key, value, description) VALUES
    ('engagement.mailing.team_cc', '[]',
     'Adresses de l''équipe proposées en copie de chaque nouvel envoi, en plus de celle de la personne qui écrit.'),
    -- 02/11/2026 : la boîte d'expédition ne se lit pas encore ; l'équipe garde
    -- trace de ce qui part en copie visible (une réponse à tous lui revient).
    ('engagement.mail.automatic_cc', '[]',
     'Adresses en copie visible de chaque courriel automatique, sauf ceux qui portent un lien personnel ou d''inscription (création de compte, mot de passe, invitation, confirmations d''inscription) ; un rappel n''est copié qu''une fois par activité et par délai. Lu par GardedMailer.'),
    -- 08/11/2026, intervenants en ligne (075 § 2 bis) : le commanditaire veut
    -- chaque lien Zoom d'intervenant et chaque lien d'inscription en copie.
    -- 11/11 : Issa retiré de toutes les copies, à la demande du commanditaire.
    ('engagement.speaker_links.cc', '["angenor99@gmail.com"]',
     'Adresses en copie de chaque courriel d''intervenant en ligne : lien Zoom personnel, lien d''inscription envoyé au porteur.')
ON CONFLICT (key) DO NOTHING;

INSERT INTO identity.permissions (code, label, module_code) VALUES
    ('engagement.mailing.send', '{"fr":"Écrire aux participants d''une édition","en":"Email the participants of an edition"}', 'engagement')
ON CONFLICT (code) DO NOTHING;

INSERT INTO identity.role_permissions (role_code, permission_code) VALUES
    ('admin', 'engagement.mailing.send')
ON CONFLICT DO NOTHING;

-- LES NEUF TEXTES TYPES DE LA V1 (01/11), communs à toutes les éditions. Repris
-- de `activityEmailTemplates.js` : l'édition en dur (« CdP31 ») devient
-- {{edition}}, le créneau confirmé {{activite}}, {{date}} et {{heures}} (fuseau
-- compris : « heure d'Antalya » n'est plus écrit) ; les dates limites et le
-- lien du formulaire d'engagement, propres à chaque édition, deviennent des
-- passages à compléter. Les deux adresses personnelles que la v1 mettait en
-- copie ne sont pas reprises : la copie de l'équipe est un réglage
-- (`engagement.mailing.team_cc`). Semés dans une table vide seulement : rejouer
-- ne recrée pas un texte que l'équipe a supprimé ou renommé.
INSERT INTO engagement.mail_texts (name, category, sort_order, subject, body_html)
SELECT v.name, v.category, v.sort_order, v.subject, v.body_html
FROM (VALUES
    ('Confirmation de sélection', 'Sélection et créneaux', 10,
     $t$Confirmation de votre activité au Pavillon de la Francophonie ({{edition}}) - {{activite}}$t$,
     $t$<p>Madame, Monsieur,</p><p>Nous avons le plaisir de vous confirmer que votre proposition d'activité a été retenue par notre comité de sélection pour être organisée au Pavillon de la Francophonie lors de la {{edition}}.</p><p>En raison du nombre important de propositions reçues, le programme a fait l'objet de plusieurs ajustements, et certains créneaux ont pu être modifiés par rapport aux demandes initiales. Nous vous invitons donc à vérifier attentivement le créneau retenu pour votre activité :</p><p>Titre : {{activite}}<br>Date : {{date}}<br>Horaire : {{heures}}</p><p>Nous vous remercions de bien vouloir nous confirmer ce créneau par retour de courriel au plus tard le [date limite], afin que votre activité puisse figurer au programme définitif.</p><p>Pour confirmer votre acceptation de notre proposition, nous vous invitons à télécharger le formulaire d'engagement, puis à le remplir, le signer et le joindre à votre courriel.</p><p>Lien pour télécharger le formulaire : [lien du formulaire d'engagement]</p><p>Advenant que vous soumettiez des modifications, la prise en compte de cette demande pourrait occasionner des délais.</p><p>Merci de répondre en conservant en copie l'ensemble des destinataires de ce courriel.</p>$t$),
    ('Réajustement du créneau', 'Sélection et créneaux', 20,
     $t$Réajustement du créneau de votre activité au Pavillon de la Francophonie ({{edition}}) - {{activite}}$t$,
     $t$<p>Madame, Monsieur,</p><p>N'ayant pas reçu de réponse de votre part dans le délai indiqué dans notre précédent courriel, et compte tenu des contraintes de calendrier de certaines organisations, nous nous sommes permis de réajuster le créneau initialement proposé pour votre activité. Vous trouverez ci-dessous le nouveau créneau :</p><p>Titre : {{activite}}<br>Date : {{date}}<br>Horaire : {{heures}}</p><p>Nous vous remercions de bien vouloir nous faire part de votre retour au plus tard le [date limite], afin que votre activité puisse figurer au programme définitif.</p><p>Pour confirmer votre acceptation de ce créneau, nous vous invitons à télécharger le formulaire d'engagement, puis à le remplir, le signer et le joindre à votre courriel.</p><p>Lien pour télécharger le formulaire : [lien du formulaire d'engagement]</p><p>Merci de répondre en conservant en copie l'ensemble des destinataires de ce courriel.</p>$t$),
    ('Nouvelle proposition de créneau', 'Sélection et créneaux', 30,
     $t$Proposition d'un nouveau créneau pour votre activité au Pavillon de la Francophonie ({{edition}}) - {{activite}}$t$,
     $t$<p>Madame, Monsieur,</p><p>Compte tenu des contraintes de calendrier de votre organisation et des propositions que vous nous avez transmises, nous vous soumettons le nouveau créneau suivant :</p><p>Titre : {{activite}}<br>Date : {{date}}<br>Horaire : {{heures}}</p><p>Nous vous remercions de bien vouloir nous faire part de votre retour au plus tard le [date limite], afin que votre activité puisse figurer au programme définitif.</p><p>Pour confirmer votre acceptation de ce créneau, nous vous invitons à télécharger le formulaire d'engagement, puis à le remplir, le signer et le joindre à votre courriel.</p><p>Lien pour télécharger le formulaire : [lien du formulaire d'engagement]</p><p>Merci de répondre en conservant en copie l'ensemble des destinataires de ce courriel.</p>$t$),
    ('Modification d''un créneau validé', 'Sélection et créneaux', 40,
     $t$Modification du créneau de votre activité au Pavillon de la Francophonie ({{edition}}) - {{activite}}$t$,
     $t$<p>Madame, Monsieur,</p><p>Nous vous remercions d'avoir confirmé votre participation au programme du Pavillon de la Francophonie lors de la {{edition}}.</p><p>En raison de contraintes d'organisation, nous avons dû déplacer le créneau de votre activité, qui avait pourtant été validé. Nous vous prions de bien vouloir nous excuser pour ce changement. Votre activité est désormais programmée comme suit :</p><p>Titre : {{activite}}<br>Date : {{date}}<br>Horaire : {{heures}}</p><p>Nous vous remercions de bien vouloir nous confirmer, dans les meilleurs délais, que ce nouveau créneau vous convient.</p><p>Merci de répondre en conservant en copie l'ensemble des destinataires de ce courriel.</p>$t$),
    ('Rectification du créneau', 'Sélection et créneaux', 50,
     $t$Rectification du créneau de votre activité au Pavillon de la Francophonie ({{edition}}) - {{activite}}$t$,
     $t$<p>Madame, Monsieur,</p><p>Nous revenons vers vous au sujet de votre activité au Pavillon de la Francophonie lors de la {{edition}}.</p><p>Une erreur s'est glissée dans le créneau qui vous a été communiqué dans notre précédent courriel, et nous vous prions de bien vouloir nous en excuser. Le créneau correct est le suivant :</p><p>Titre : {{activite}}<br>Date : {{date}}<br>Horaire : {{heures}}</p><p>Ce créneau remplace celui qui vous avait été indiqué précédemment. Nous vous remercions de bien vouloir nous confirmer ce créneau dans les meilleurs délais, afin que votre activité puisse figurer au programme définitif.</p><p>Pour confirmer votre acceptation de ce créneau, nous vous invitons à télécharger le formulaire d'engagement, puis à le remplir, le signer et le joindre à votre courriel.</p><p>Lien pour télécharger le formulaire : [lien du formulaire d'engagement]</p><p>Merci de répondre en conservant en copie l'ensemble des destinataires de ce courriel.</p>$t$),
    ('Liste d''attente', 'Liste d''attente et annulation', 60,
     $t$Programmation de votre activité au Pavillon de la Francophonie ({{edition}}) - {{activite}}$t$,
     $t$<p>Madame, Monsieur,</p><p>Nous vous remercions sincèrement pour l'intérêt que vous portez au Pavillon de la Francophonie et pour votre proposition d'activité.</p><p>Cette année, le Pavillon a reçu un très grand nombre de propositions, pour un nombre de créneaux limité. Malgré tous nos efforts, nous ne sommes pas encore parvenus à trouver un créneau qui s'accorde avec vos contraintes de calendrier.</p><p>Activité concernée :<br>Titre : {{activite}}</p><p>Nous avons donc inscrit votre activité sur notre liste d'attente, afin de pouvoir revenir vers vous dès qu'un créneau adapté se libérera.</p><p>Nous vous remercions de votre compréhension et espérons avoir le plaisir de vous accueillir au Pavillon.</p><p>Merci de répondre en conservant en copie l'ensemble des destinataires de ce courriel.</p>$t$),
    ('Annulation sans réponse', 'Liste d''attente et annulation', 70,
     $t$Programmation de votre activité au Pavillon de la Francophonie ({{edition}}) - {{activite}}$t$,
     $t$<p>Madame, Monsieur,</p><p>Nous vous remercions pour l'intérêt que vous portez au Pavillon de la Francophonie.</p><p>Nous vous avions adressé un courriel vous invitant à confirmer le créneau retenu pour votre activité lors de la {{edition}}. Sauf erreur de notre part, nous n'avons pas reçu de retour dans le délai indiqué. Afin de pouvoir finaliser le programme, nous avons dû, à regret, libérer ce créneau, et votre activité ne figure donc plus au programme.</p><p>Activité concernée :<br>Titre : {{activite}}</p><p>Nous espérons avoir le plaisir de collaborer avec vous, lors de cette conférence ou d'une prochaine édition.</p><p>Merci de répondre en conservant en copie l'ensemble des destinataires de ce courriel.</p>$t$),
    ('Journée Jeunesse et climat', 'Journées spéciales', 80,
     $t$Précision sur votre activité au Pavillon de la Francophonie ({{edition}}) - Journée spéciale Jeunesse et climat - {{activite}}$t$,
     $t$<p>Madame, Monsieur,</p><p>Nous tenons à vous préciser que votre activité a été intégrée à la Journée spéciale Jeunesse et climat, en raison de son lien avec les enjeux de la jeunesse.</p><p>Le créneau qui vous a été communiqué correspond à une plage horaire. En raison du nombre important d'activités programmées ce jour-là, la durée effective de votre intervention pourrait s'avérer plus courte que prévu.</p><p>Activité concernée :<br>Titre : {{activite}}<br>Date : {{date}}<br>Plage horaire : {{heures}}</p><p>L'horaire précis et la durée de votre intervention vous seront communiqués prochainement. Nous vous invitons d'ores et déjà à prévoir un format concis et adaptable.</p><p>Merci de répondre en conservant en copie l'ensemble des destinataires de ce courriel.</p>$t$),
    ('Journée Finance climat', 'Journées spéciales', 90,
     $t$Précision sur votre activité au Pavillon de la Francophonie ({{edition}}) - Journée spéciale Finance climat - {{activite}}$t$,
     $t$<p>Madame, Monsieur,</p><p>Nous tenons à vous préciser que votre activité a été intégrée à la Journée spéciale Finance climat, en raison de son lien avec les enjeux du financement de l'action climatique.</p><p>Le créneau qui vous a été communiqué correspond à une plage horaire. En raison du nombre important d'activités programmées ce jour-là, la durée effective de votre intervention pourrait s'avérer plus courte que prévu.</p><p>Activité concernée :<br>Titre : {{activite}}<br>Date : {{date}}<br>Plage horaire : {{heures}}</p><p>L'horaire précis et la durée de votre intervention vous seront communiqués prochainement. Nous vous invitons d'ores et déjà à prévoir un format concis et adaptable.</p><p>Merci de répondre en conservant en copie l'ensemble des destinataires de ce courriel.</p>$t$)
) AS v(name, category, sort_order, subject, body_html)
WHERE NOT EXISTS (SELECT 1 FROM engagement.mail_texts);

-- PIÈCES JOINTES d'un envoi (28/10, demande du commanditaire) : plusieurs
-- fichiers, PDF, documents bureautiques, texte et images, toujours privés (la
-- garde du module media l'impose : un fichier joint n'est jamais servi au
-- public). 10 Mo au total par envoi : le serveur d'envoi de l'ancien
-- hébergement borne la taille d'un message, de valeur inconnue. Réglable :
-- UPDATE media.attachable_roles SET max_total_byte_size = … .
INSERT INTO media.attachable_roles
    (owner_schema, owner_table, role, label, is_multiple, allowed_mime_prefixes,
     max_byte_size, max_total_byte_size) VALUES
    ('engagement', 'mailings', 'attachment', '{"fr":"Pièce jointe","en":"Attachment"}', true,
     '{application/pdf,application/msword,application/vnd.*,application/rtf,text/plain,text/csv,image/*}',
     10485760, 10485760)
ON CONFLICT DO NOTHING;

-- IMAGES D'UN GABARIT PERSONNALISÉ (29/10) : le fond, 6:1 (affiché 600 x 100,
-- déposé en 1200 x 200 au plus, JPEG compressé par l'outil de dépôt), et le
-- logo. JPEG ou PNG seulement : Outlook ne lit pas le WebP. Servies par leur
-- adresse publique dans le courriel.
INSERT INTO media.attachable_roles
    (owner_schema, owner_table, role, label, is_multiple, allowed_mime_prefixes,
     max_byte_size, expected_aspect_ratio) VALUES
    ('engagement', 'mail_templates', 'background', '{"fr":"Image de fond","en":"Background image"}', false,
     '{image/jpeg,image/png}', 2097152, 6.0000),
    ('engagement', 'mail_templates', 'logo', '{"fr":"Logo","en":"Logo"}', false,
     '{image/jpeg,image/png}', 2097152, NULL)
ON CONFLICT DO NOTHING;
