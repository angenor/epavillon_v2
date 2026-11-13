-- Webinaires, lot 0 (12/11/2026) : cycles périodiques et réunions ponctuelles.
-- Rejouable. À jouer avant l'API des webinaires. Modèle : docs/database/
-- 020 § 5 quater, 030 (portée `webinars`, rôle `webinar_manager`), 050 (rôles
-- de rattachement), 060 § 10 et § 10 bis, 075 § 10, 080 (contraintes, vues,
-- § 8), 110 (notification, critère `absentees`), 130 § 13, 900 (série,
-- drapeau). Détail : docs/progression/modele.md, 12/11/2026.
--
-- La valeur d'énuméré s'ajoute HORS transaction : une valeur ajoutée dans une
-- transaction ne peut pas servir avant sa validation, et la contrainte
-- ck_role_assignment_scope plus bas la nomme.
\set ON_ERROR_STOP on
ALTER TYPE identity.scope_type ADD VALUE IF NOT EXISTS 'webinars';

BEGIN;

-- 020 ---------------------------------------------------------------------
-- -----------------------------------------------------------------------------
-- 5 quater. Webinaires : le profil des inscrits (12/11/2026)
--
-- Les trois questions de profil communes aux webinaires (formulaire
-- `webinar_default`, 075) : genre, tranche d'âge, statut professionnel. Elles
-- servent au bilan d'un cycle remis aux partenaires, compté, jamais nominatif.
-- Vocabulaires ouverts et non ENUM : l'équipe renomme ou ajoute une tranche
-- depuis le back-office ; les statistiques lisent le code, jamais le libellé
-- (analytics.webinar_cycle_stats, 130). La v1 (PACO) écrivait ces listes en
-- dur dans le formulaire et les recopiait dans l'export.
-- -----------------------------------------------------------------------------
INSERT INTO reference.taxonomies (code, label, description, is_multi_select, is_hierarchical, is_system) VALUES
    ('respondent_gender',   '{"fr":"Genre déclaré","en":"Declared gender"}', '{"fr":"Réponse à la question de profil d''un webinaire, comptée dans le bilan","en":"Answer to a webinar profile question, counted in the report"}', false, false, false),
    ('age_range',           '{"fr":"Tranches d''âge","en":"Age ranges"}', '{"fr":"Tranche d''âge déclarée à l''inscription à un webinaire","en":"Age range declared when registering for a webinar"}', false, false, false),
    ('professional_status', '{"fr":"Statuts professionnels","en":"Professional statuses"}', '{"fr":"Situation professionnelle déclarée à l''inscription à un webinaire","en":"Professional situation declared when registering for a webinar"}', false, false, false)
ON CONFLICT (code) DO NOTHING;

INSERT INTO reference.taxonomy_terms (taxonomy_code, code, label, sort_order) VALUES
    ('respondent_gender',   'female',                     '{"fr":"Femme","en":"Woman"}', 10),
    ('respondent_gender',   'male',                       '{"fr":"Homme","en":"Man"}', 20),
    ('respondent_gender',   'undisclosed',                '{"fr":"Je préfère ne pas répondre","en":"I prefer not to say"}', 90),
    ('age_range',           'under_25',                   '{"fr":"Moins de 25 ans","en":"Under 25"}', 10),
    ('age_range',           'from_25_to_34',              '{"fr":"25 à 34 ans","en":"25 to 34"}', 20),
    ('age_range',           'from_35_to_49',              '{"fr":"35 à 49 ans","en":"35 to 49"}', 30),
    ('age_range',           'from_50',                    '{"fr":"50 ans et plus","en":"50 and over"}', 40),
    ('professional_status', 'public_administration',      '{"fr":"Administration publique","en":"Public administration"}', 10),
    ('professional_status', 'local_government',           '{"fr":"Collectivité territoriale","en":"Local government"}', 20),
    ('professional_status', 'international_organization', '{"fr":"Organisation internationale","en":"International organisation"}', 30),
    ('professional_status', 'civil_society',              '{"fr":"Société civile, ONG","en":"Civil society, NGO"}', 40),
    ('professional_status', 'research_education',         '{"fr":"Recherche, enseignement","en":"Research, education"}', 50),
    ('professional_status', 'student',                    '{"fr":"Étudiante ou étudiant","en":"Student"}', 60),
    ('professional_status', 'private_sector',             '{"fr":"Secteur privé","en":"Private sector"}', 70),
    ('professional_status', 'media',                      '{"fr":"Média","en":"Media"}', 80),
    ('professional_status', 'unemployed',                 '{"fr":"Sans emploi","en":"Unemployed"}', 85),
    ('professional_status', 'other',                      '{"fr":"Autre","en":"Other"}', 90)
ON CONFLICT (taxonomy_code, code) DO NOTHING;

-- 030 ---------------------------------------------------------------------
ALTER TABLE identity.role_assignments DROP CONSTRAINT IF EXISTS ck_role_assignment_scope;
ALTER TABLE identity.role_assignments ADD CONSTRAINT ck_role_assignment_scope
    CHECK ((scope_type IN ('global', 'webinars') AND scope_id IS NULL)
        OR (scope_type NOT IN ('global', 'webinars') AND scope_id IS NOT NULL));

INSERT INTO identity.roles (code, label, description, allowed_scopes, is_system) VALUES
    ('webinar_manager', '{"fr":"Responsable des webinaires","en":"Webinar manager"}', '{"fr":"Crée et gère les cycles de webinaires et les réunions ponctuelles, et eux seuls","en":"Creates and manages webinar cycles and one-off meetings, and nothing else"}', '{webinars}', false)
ON CONFLICT (code) DO NOTHING;

-- super_admin la reçoit par tg_permissions_grant_super_admin.
INSERT INTO identity.permissions (code, label, module_code) VALUES
    ('event.webinar.manage', '{"fr":"Créer et gérer les webinaires","en":"Create and manage webinars"}', 'event')
ON CONFLICT (code) DO NOTHING;

INSERT INTO identity.role_permissions (role_code, permission_code) VALUES
    ('admin', 'event.webinar.manage'),
    ('webinar_manager', 'event.webinar.manage'), ('webinar_manager', 'event.event.manage'),
    ('webinar_manager', 'programme.session.schedule'), ('webinar_manager', 'programme.registration.manage'),
    ('webinar_manager', 'live.meeting.manage'), ('webinar_manager', 'engagement.campaign.send'),
    ('webinar_manager', 'analytics.dashboard.read')
ON CONFLICT DO NOTHING;

-- 050 ---------------------------------------------------------------------
INSERT INTO media.attachable_roles
    (owner_schema, owner_table, role, label, is_multiple, allowed_mime_prefixes, max_byte_size, expected_aspect_ratio) VALUES
    ('programme', 'session_speakers', 'avatar', '{"fr":"Photo du panéliste","en":"Panellist picture"}', false, '{image/*}', 5242880, NULL),
    ('programme', 'sessions', 'video', '{"fr":"Vidéo de la séance","en":"Session video"}', false, '{video/*}', 2147483648, NULL)
ON CONFLICT DO NOTHING;

-- 900 (avant 060 : rien n'en dépend, mais la série existe dès la première édition)
INSERT INTO event.event_series (code, kind, name, description, slug, track_code) VALUES
    ('webinaires_ponctuels', 'standalone',
     '{"fr":"Réunions ponctuelles","en":"One-off meetings"}',
     '{"fr":"Webinaires et réunions en ligne de l''IFDD tenus une seule fois.","en":"IFDD webinars and online meetings held once."}',
     'reunions-ponctuelles', NULL)
ON CONFLICT (code) DO NOTHING;

INSERT INTO platform.feature_flags (key, description, is_enabled, rollout_percent) VALUES
    ('webinars.enabled', 'Espace Webinaires : cycles périodiques et réunions ponctuelles de l''IFDD.', false, 0)
ON CONFLICT (key) DO NOTHING;

-- 060 ---------------------------------------------------------------------
-- -----------------------------------------------------------------------------
-- 10. WEBINAIRES : cycles périodiques et réunions ponctuelles (12/11/2026)
--
-- L'équivalent propre des « webinaires PACO » de la v1, servis à part par
-- Apache, avec une page d'administration codée en dur pour que leur responsable
-- n'accède pas au reste de la plateforme.
--
-- REPRÉSENTATION : aucune table « webinaire » parallèle aux éditions.
--   - un CYCLE est une série (`event_series.kind = 'webinar_series'`) portant UNE
--     SEULE édition, celle du cycle (`participation_mode = 'online'`, sans
--     pavillon, sans appel) ; ses bornes sont celles de ses séances ;
--   - une RÉUNION PONCTUELLE est une édition de la série partagée
--     `webinaires_ponctuels` (`kind = 'standalone'`, 900_seed.sql), avec une
--     seule séance ;
--   - une SÉANCE est une ligne de programme.sessions, sans dossier, dans la
--     salle « en-ligne » créée par tg_create_default_venue().
-- Ce qui distingue un webinaire d'une autre édition est la présence de sa
-- ligne de réglages (event.webinar_settings) : event.is_webinar() ne lit
-- qu'elle. Le reste (inscriptions sans compte, intervenants, co-organisation,
-- replay, rappels, envois, statistiques de présence) est celui des COP.
--
-- LA RÉCURRENCE EST CALCULÉE EN SQL (event.webinar_occurrences) et non dans le
-- navigateur ni dans le service : l'aperçu du back-office, le consommateur de
-- `event.webinar.scheduled` (module programme, qui crée et recale les séances
-- futures) et les tests lisent la même fonction. L'heure locale est convertie
-- par AT TIME ZONE à la date de chaque séance : un cycle « dernier jeudi du
-- mois à 10:00, heure de Paris » reste à 10:00 de part et d'autre du passage à
-- l'heure d'hiver, ce qu'un décalage UTC figé à la création ne fait pas.
--
-- `event.webinar.scheduled` (charge : contracts::event::WebinarScheduled) est
-- émis par le service à la création et à chaque changement de règle, comme
-- tous les événements de ce module : aucun déclencheur de ce fichier n'émet.
-- -----------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS event.webinar_settings (
    event_id          uuid        PRIMARY KEY REFERENCES event.events(id) ON DELETE CASCADE,

    -- RÈGLE DE RÉCURRENCE. Un vocabulaire fermé lu par le générateur, d'où un
    -- CHECK et non une taxonomie : ajouter une forme demande du code.
    --   weekly                chaque <weekday>, toutes les <week_interval> semaines
    --   monthly_last_weekday  le dernier <weekday> du mois
    --   monthly_nth_weekday   le <month_rank>e <weekday> du mois (1 à 4)
    --   dates                 les dates de `dates`, telles quelles (et le ponctuel)
    recurrence_kind   text        NOT NULL
                                  CHECK (recurrence_kind IN ('weekly', 'monthly_last_weekday',
                                                             'monthly_nth_weekday', 'dates')),
    -- Jour ISO : 1 lundi … 7 dimanche (extract(isodow)).
    weekday           smallint    CHECK (weekday BETWEEN 1 AND 7),
    week_interval     smallint    NOT NULL DEFAULT 1 CHECK (week_interval BETWEEN 1 AND 8),
    month_rank        smallint    CHECK (month_rank BETWEEN 1 AND 4),
    -- Bornes de la règle, dates LOCALES du fuseau de l'édition. La fin se donne
    -- par une date ou par un nombre de séances (« 4 séances à partir du »).
    first_date        date,
    last_date         date,
    occurrence_count  smallint    CHECK (occurrence_count BETWEEN 1 AND 200),
    dates             date[]      NOT NULL DEFAULT '{}',
    -- Heure LOCALE de début, dans event.events.timezone ; jamais un instant UTC.
    local_start_time  time        NOT NULL,
    duration_minutes  smallint    NOT NULL CHECK (duration_minutes BETWEEN 15 AND 480),

    -- CONNEXION. `zoom` : la plateforme crée une réunion par séance (module
    -- live). `teams` : le lien est collé à la main ; `gateway` le garde caché
    -- derrière un lien personnel du site qui enregistre l'entrée, `external`
    -- renvoie l'inscription vers un formulaire Microsoft et le site ne connaît
    -- pas les inscrits.
    provider          text        NOT NULL DEFAULT 'zoom' CHECK (provider IN ('zoom', 'teams')),
    zoom_format       text        NOT NULL DEFAULT 'meeting' CHECK (zoom_format IN ('meeting', 'webinar')),
    teams_mode        text        CHECK (teams_mode IN ('gateway', 'external')),
    -- Lien Teams par défaut des séances. JAMAIS rendu par une route publique en
    -- mode `gateway` : c'est tout l'objet de la passerelle.
    teams_join_url    platform.url,
    teams_registration_url platform.url,
    records_to_cloud  boolean     NOT NULL DEFAULT true,
    auto_publish_replay boolean   NOT NULL DEFAULT true,

    -- INSCRIPTION, recopiée sur chaque séance créée (jauge, liste d'attente,
    -- clôture), modifiable ensuite séance par séance.
    capacity          integer     CHECK (capacity IS NULL OR capacity > 0),
    waitlist_enabled  boolean     NOT NULL DEFAULT true,
    -- Clôture des inscriptions, en minutes avant le début ; NULL : jusqu'au début.
    registration_closes_before_minutes integer CHECK (registration_closes_before_minutes BETWEEN 0 AND 43200),
    -- Questions de profil communes (formulaire `webinar_default`, 075) ;
    -- faux : nom, adresse et pays seulement.
    asks_profile      boolean     NOT NULL DEFAULT true,

    -- PAGE PUBLIQUE du cycle. Le titre et le contexte sont ceux de l'édition.
    subtitle          platform.i18n_text,
    -- Même forme que programme.proposals.target_audiences ; chaque séance les
    -- reprend, et peut les remplacer (programme.webinar_session_pages).
    target_audiences  platform.i18n_text[] NOT NULL DEFAULT '{}',
    -- Faux : la page n'est accessible que par son adresse (réunion de points
    -- focaux) ; absente des listes et de la recherche.
    is_listed         boolean     NOT NULL DEFAULT true,

    created_at        timestamptz NOT NULL DEFAULT now(),
    updated_at        timestamptz NOT NULL DEFAULT now(),

    CONSTRAINT ck_webinar_settings_rule CHECK (
        (recurrence_kind = 'dates' AND cardinality(dates) BETWEEN 1 AND 200)
        OR (recurrence_kind IN ('weekly', 'monthly_last_weekday')
            AND weekday IS NOT NULL AND first_date IS NOT NULL
            AND (last_date IS NOT NULL OR occurrence_count IS NOT NULL))
        OR (recurrence_kind = 'monthly_nth_weekday'
            AND weekday IS NOT NULL AND month_rank IS NOT NULL AND first_date IS NOT NULL
            AND (last_date IS NOT NULL OR occurrence_count IS NOT NULL))),
    CONSTRAINT ck_webinar_settings_period
        CHECK (last_date IS NULL OR first_date IS NULL OR last_date >= first_date),
    -- Ni réglage Teams sur un cycle Zoom, ni mode manquant sur un cycle Teams ;
    -- le mode externe exige son formulaire.
    CONSTRAINT ck_webinar_settings_teams CHECK (
        (provider = 'zoom' AND teams_mode IS NULL AND teams_join_url IS NULL AND teams_registration_url IS NULL)
        OR (provider = 'teams' AND teams_mode IS NOT NULL
            AND (teams_mode = 'gateway' OR teams_registration_url IS NOT NULL)))
);

DROP TRIGGER IF EXISTS tg_webinar_settings_updated_at ON event.webinar_settings;
CREATE TRIGGER tg_webinar_settings_updated_at
    BEFORE UPDATE ON event.webinar_settings
    FOR EACH ROW EXECUTE FUNCTION platform.tg_set_updated_at();

DROP TRIGGER IF EXISTS tg_webinar_settings_audit ON event.webinar_settings;
CREATE TRIGGER tg_webinar_settings_audit
    AFTER INSERT OR UPDATE OR DELETE ON event.webinar_settings
    FOR EACH ROW EXECUTE FUNCTION platform.tg_audit();

COMMENT ON TABLE event.webinar_settings IS
    'Réglages d''un webinaire (cycle ou réunion ponctuelle) : règle de récurrence en heure locale, durée, connexion Zoom ou Teams, inscription, page publique. Sa présence fait d''une édition un webinaire (event.is_webinar).';
COMMENT ON COLUMN event.webinar_settings.local_start_time IS
    'Heure locale de début dans event.events.timezone. Convertie à la date de chaque séance (heure d''été comprise) par event.webinar_occurrences().';
COMMENT ON COLUMN event.webinar_settings.teams_join_url IS
    'Lien Teams par défaut des séances. En mode gateway, jamais rendu au public : chaque inscrit reçoit un lien personnel du site.';
COMMENT ON COLUMN event.webinar_settings.is_listed IS
    'Faux : page accessible par son adresse seulement, absente des listes et de la recherche.';

-- UNE DATE DÉPLACÉE OU RETIRÉE sans toucher à la règle : la séance du 31/12,
-- veille du jour de l'an, passe au 17/12 ; celle d'un jour férié disparaît.
-- Clé : la date que la règle produit. `new_date` NULL : retirée.
CREATE TABLE IF NOT EXISTS event.webinar_date_exceptions (
    event_id        uuid        NOT NULL REFERENCES event.webinar_settings(event_id) ON DELETE CASCADE,
    original_date   date        NOT NULL,
    new_date        date,
    -- Heure locale propre à la séance déplacée ; NULL : celle du cycle.
    new_start_time  time,
    note            platform.i18n_text,
    created_at      timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (event_id, original_date),
    CONSTRAINT ck_webinar_date_exceptions_time
        CHECK (new_start_time IS NULL OR new_date IS NOT NULL)
);

COMMENT ON TABLE event.webinar_date_exceptions IS
    'Exception à la règle d''un cycle : date produite par la règle, déplacée (new_date) ou retirée (new_date NULL). Une exception dont la date ne sort plus de la règle est ignorée.';

-- Partenaires PAR DÉFAUT du cycle, pris dans l'annuaire des organisations ;
-- chaque séance les reçoit dans programme.session_organizations (rôle partner)
-- et peut en changer. Même vocabulaire de rôles qu'un fil (track_partner_role).
CREATE TABLE IF NOT EXISTS event.webinar_partners (
    event_id        uuid        NOT NULL REFERENCES event.webinar_settings(event_id) ON DELETE CASCADE,
    organization_id uuid        NOT NULL CONSTRAINT xmod_fk_webinar_partners_org
                                REFERENCES org.organizations(id) ON DELETE RESTRICT,
    role_term_id    uuid        NOT NULL REFERENCES reference.taxonomy_terms(id) ON DELETE RESTRICT,
    sort_order      smallint    NOT NULL DEFAULT 0,
    added_at        timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (event_id, organization_id)
);

CREATE INDEX IF NOT EXISTS ix_webinar_partners_org ON event.webinar_partners (organization_id);

COMMENT ON TABLE event.webinar_partners IS
    'Partenaires par défaut d''un cycle de webinaires (« Avec »), recopiés sur chaque séance créée. Une organisation au plus une fois par cycle.';

-- Garde de rôle partagée avec les partenaires d'un fil : même colonne, même vocabulaire.
DROP TRIGGER IF EXISTS tg_webinar_partners_check_role ON event.webinar_partners;
CREATE TRIGGER tg_webinar_partners_check_role
    BEFORE INSERT OR UPDATE OF role_term_id ON event.webinar_partners
    FOR EACH ROW EXECUTE FUNCTION event.tg_check_track_partner_role();

INSERT INTO org.organization_references (ref_schema, ref_table, ref_column, strategy, dedupe_on) VALUES
    ('event', 'webinar_partners', 'organization_id', 'reassign', '{event_id}')
ON CONFLICT DO NOTHING;

CREATE OR REPLACE FUNCTION event.is_webinar(p_event_id uuid)
RETURNS boolean
LANGUAGE sql
STABLE
AS $$
    SELECT EXISTS (SELECT 1 FROM event.webinar_settings w WHERE w.event_id = p_event_id);
$$;

COMMENT ON FUNCTION event.is_webinar(uuid) IS
    'Vrai si l''édition est un webinaire (elle a ses réglages). Lue par identity.has_permission pour la portée webinars : faux pour NULL et pour toute COP.';

-- UN WEBINAIRE RESTE UN WEBINAIRE. La portée `webinars` ouvre toute édition qui
-- a ses réglages : sans cette garde, poser des réglages sur une COP, ou faire
-- passer l'édition d'un cycle dans la série d'une COP, donnerait la COP au
-- responsable des webinaires. Vérifié à la pose des réglages et à toute
-- modification de l'édition qui touche ce qui la définit.
CREATE OR REPLACE FUNCTION event.check_webinar_event(p_event_id uuid)
RETURNS void
LANGUAGE plpgsql
AS $$
DECLARE
    v_kind   event.series_kind;
    v_series uuid;
    v_mode   event.participation_mode;
    v_pav    boolean;
BEGIN
    SELECT s.kind, e.series_id, e.participation_mode, e.has_pavilion
      INTO v_kind, v_series, v_mode, v_pav
      FROM event.events e
      LEFT JOIN event.event_series s ON s.id = e.series_id
     WHERE e.id = p_event_id;

    IF v_kind IS NULL OR v_kind NOT IN ('webinar_series', 'standalone') THEN
        RAISE EXCEPTION 'Un webinaire appartient à une série de webinaires ou à la série des réunions ponctuelles.'
            USING ERRCODE = 'check_violation';
    END IF;
    IF v_mode <> 'online' OR v_pav THEN
        RAISE EXCEPTION 'Un webinaire se tient en ligne, sans pavillon.'
            USING ERRCODE = 'check_violation';
    END IF;
    -- Un cycle = une série = une édition : la page /webinaires/<slug> ne
    -- choisit pas entre deux éditions. Les ponctuels partagent leur série.
    IF v_kind = 'webinar_series' AND EXISTS (
        SELECT 1 FROM event.events e
          JOIN event.webinar_settings w ON w.event_id = e.id
         WHERE e.series_id = v_series AND e.id <> p_event_id) THEN
        RAISE EXCEPTION 'Cette série porte déjà son cycle de webinaires.'
            USING ERRCODE = 'unique_violation';
    END IF;
END;
$$;

CREATE OR REPLACE FUNCTION event.tg_webinar_settings_check_event()
RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    PERFORM event.check_webinar_event(NEW.event_id);
    RETURN NEW;
END;
$$;

DROP TRIGGER IF EXISTS tg_webinar_settings_check_event ON event.webinar_settings;
CREATE TRIGGER tg_webinar_settings_check_event
    BEFORE INSERT OR UPDATE OF event_id ON event.webinar_settings
    FOR EACH ROW EXECUTE FUNCTION event.tg_webinar_settings_check_event();

CREATE OR REPLACE FUNCTION event.tg_events_keep_webinar()
RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    IF event.is_webinar(NEW.id) THEN
        PERFORM event.check_webinar_event(NEW.id);
    END IF;
    RETURN NULL;
END;
$$;

DROP TRIGGER IF EXISTS tg_events_keep_webinar ON event.events;
CREATE TRIGGER tg_events_keep_webinar
    AFTER UPDATE OF series_id, participation_mode, has_pavilion ON event.events
    FOR EACH ROW EXECUTE FUNCTION event.tg_events_keep_webinar();

-- LE GÉNÉRATEUR, sans table : une règle en paramètres, ses séances en lignes.
-- Sert aussi l'aperçu d'un cycle pas encore créé. Dates locales, instants
-- calculés dans `p_timezone` à la date de chaque séance. Au plus 200 lignes,
-- comme `occurrence_count` : une règle sans fin ne déroule pas un siècle.
CREATE OR REPLACE FUNCTION event.webinar_rule_occurrences(
    p_kind             text,
    p_weekday          integer,
    p_week_interval    integer,
    p_month_rank       integer,
    p_first_date       date,
    p_last_date        date,
    p_count            integer,
    p_dates            date[],
    p_start_time       time,
    p_duration_minutes integer,
    p_timezone         text
)
RETURNS TABLE (local_date date, starts_at timestamptz, ends_at timestamptz)
LANGUAGE sql
STABLE
AS $$
    WITH bornes AS (
        SELECT LEAST(COALESCE(p_count, 200), 200)::int AS n_max,
               -- Fin de balayage : la date donnée, sinon assez loin pour le
               -- nombre demandé (une semaine ou un mois par séance, plus un).
               COALESCE(p_last_date,
                        CASE p_kind
                            WHEN 'weekly' THEN p_first_date
                                 + (COALESCE(p_count, 200) * COALESCE(p_week_interval, 1) * 7)
                            ELSE (p_first_date + make_interval(months => COALESCE(p_count, 200) + 1))::date
                        END) AS fin
    ),
    candidats AS (
        -- Chaque <weekday>, à partir du premier qui suit `first_date`.
        SELECT g::date AS d
          FROM bornes b,
               generate_series(
                   (p_first_date + ((p_weekday - extract(isodow FROM p_first_date)::int + 7) % 7))::timestamp,
                   b.fin::timestamp,
                   make_interval(days => 7 * COALESCE(p_week_interval, 1))) AS g
         WHERE p_kind = 'weekly'
        UNION ALL
        -- Le dernier <weekday> de chaque mois.
        SELECT (fm.dernier - ((extract(isodow FROM fm.dernier)::int - p_weekday + 7) % 7))::date
          FROM bornes b,
               generate_series(date_trunc('month', p_first_date::timestamp), b.fin::timestamp, interval '1 month') AS m,
               LATERAL (SELECT (m + interval '1 month' - interval '1 day')::date AS dernier) fm
         WHERE p_kind = 'monthly_last_weekday'
        UNION ALL
        -- Le <month_rank>e <weekday> de chaque mois : au plus le 28, toujours dans le mois.
        SELECT (m::date + ((p_weekday - extract(isodow FROM m)::int + 7) % 7) + (p_month_rank - 1) * 7)::date
          FROM bornes b,
               generate_series(date_trunc('month', p_first_date::timestamp), b.fin::timestamp, interval '1 month') AS m
         WHERE p_kind = 'monthly_nth_weekday'
        UNION ALL
        SELECT DISTINCT unnest(p_dates) WHERE p_kind = 'dates'
    ),
    retenus AS (
        SELECT c.d
          FROM candidats c, bornes b
         WHERE p_kind = 'dates'
            OR (c.d >= p_first_date AND c.d <= b.fin)
         ORDER BY c.d
         LIMIT (SELECT CASE WHEN p_kind = 'dates' THEN 200 ELSE n_max END FROM bornes)
    )
    SELECT r.d,
           (r.d + p_start_time) AT TIME ZONE p_timezone,
           ((r.d + p_start_time) AT TIME ZONE p_timezone) + make_interval(mins => p_duration_minutes)
      FROM retenus r
     ORDER BY r.d;
$$;

COMMENT ON FUNCTION event.webinar_rule_occurrences IS
    'Séances d''une règle de récurrence (weekly, monthly_last_weekday, monthly_nth_weekday, dates) : date locale, début et fin en timestamptz, heure locale tenue dans le fuseau à chaque date (heure d''été comprise). Au plus 200 lignes. Sert l''aperçu avant création.';

-- Les séances d'un webinaire enregistré : sa règle, son fuseau, ses exceptions.
-- Une date retirée reste dans le résultat (`is_removed`, sans instants ni
-- rang) pour que l'aperçu la montre barrée ; le consommateur qui crée les
-- séances ne garde que `NOT is_removed`. `sequence_number` numérote les
-- séances tenues dans l'ordre chronologique (programme.sessions.sequence_number).
CREATE OR REPLACE FUNCTION event.webinar_occurrences(p_event_id uuid)
RETURNS TABLE (
    sequence_number integer,
    original_date   date,
    local_date      date,
    starts_at       timestamptz,
    ends_at         timestamptz,
    is_moved        boolean,
    is_removed      boolean
)
LANGUAGE sql
STABLE
AS $$
    WITH regle AS (
        SELECT w.*, e.timezone::text AS tz
          FROM event.webinar_settings w
          JOIN event.events e ON e.id = w.event_id
         WHERE w.event_id = p_event_id
    ),
    brutes AS (
        SELECT o.local_date AS original_date, x.new_date, x.new_start_time,
               (x.original_date IS NOT NULL) AS a_exception,
               r.local_start_time, r.duration_minutes, r.tz
          FROM regle r
          CROSS JOIN LATERAL event.webinar_rule_occurrences(
              r.recurrence_kind, r.weekday, r.week_interval, r.month_rank,
              r.first_date, r.last_date, r.occurrence_count, r.dates,
              r.local_start_time, r.duration_minutes, r.tz) o
          LEFT JOIN event.webinar_date_exceptions x
                 ON x.event_id = r.event_id AND x.original_date = o.local_date
    ),
    placees AS (
        SELECT b.original_date,
               CASE WHEN b.a_exception THEN b.new_date ELSE b.original_date END AS local_date,
               b.a_exception AND b.new_date IS NULL AS is_removed,
               b.a_exception AND b.new_date IS NOT NULL AS is_moved,
               COALESCE(b.new_start_time, b.local_start_time) AS heure,
               b.duration_minutes, b.tz
          FROM brutes b
    ),
    instants AS (
        SELECT p.original_date, p.local_date, p.is_moved, p.is_removed,
               CASE WHEN NOT p.is_removed THEN (p.local_date + p.heure) AT TIME ZONE p.tz END AS starts_at,
               p.duration_minutes
          FROM placees p
    )
    SELECT CASE WHEN NOT i.is_removed
                THEN (row_number() OVER (PARTITION BY i.is_removed ORDER BY i.starts_at, i.original_date))::int
           END,
           i.original_date,
           i.local_date,
           i.starts_at,
           i.starts_at + make_interval(mins => i.duration_minutes),
           i.is_moved,
           i.is_removed
      FROM instants i
     ORDER BY COALESCE(i.local_date, i.original_date), i.original_date;
$$;

COMMENT ON FUNCTION event.webinar_occurrences(uuid) IS
    'Séances d''un webinaire : règle de event.webinar_settings dans le fuseau de l''édition, exceptions appliquées. Une date retirée reste (is_removed, sans instants ni rang). Lue par l''aperçu du back-office et par le consommateur de event.webinar.scheduled.';

-- -----------------------------------------------------------------------------
-- 10 bis. La portée `webinars` dans l'autorisation (030_identity.sql, § 3)
--
-- Les deux fonctions d'autorisation sont REDÉFINIES ICI, en entier, parce que
-- leur nouvelle branche lit event.is_webinar(), qui n'existe pas quand 030 se
-- charge. Toute modification de l'une se reporte ici, dernière définition.
--
-- has_permission : une attribution `webinars` vaut pour la portée `webinars`
-- elle-même (créer un cycle) et pour toute portée `event` dont la cible est un
-- webinaire (le gérer). Jamais pour une COP, jamais pour la portée globale.
-- -----------------------------------------------------------------------------
CREATE OR REPLACE FUNCTION identity.has_permission(
    p_person_id  uuid,
    p_permission text,
    p_scope_type identity.scope_type DEFAULT 'global',
    p_scope_id   uuid DEFAULT NULL
)
RETURNS boolean
LANGUAGE sql
STABLE
AS $$
    SELECT EXISTS (
        SELECT 1
        FROM identity.role_assignments ra
        JOIN identity.role_permissions rp ON rp.role_code = ra.role_code
        WHERE ra.person_id = p_person_id
          AND rp.permission_code = p_permission
          AND ra.revoked_at IS NULL
          AND ra.valid_from <= now()
          AND (ra.valid_until IS NULL OR ra.valid_until > now())
          AND (
                ra.scope_type = 'global'
             OR (ra.scope_type = p_scope_type AND ra.scope_id IS NOT DISTINCT FROM p_scope_id)
             OR (ra.scope_type = 'webinars' AND p_scope_type = 'event'
                 AND event.is_webinar(p_scope_id))
          )
    );
$$;

COMMENT ON FUNCTION identity.has_permission IS
    'Test d''autorisation unique de la plateforme. Le code applicatif teste une permission, jamais un rôle. Portée webinars : vaut pour elle-même et pour tout événement webinaire (event.is_webinar), jamais pour une COP. Dernière définition : 060_events.sql.';

-- administered_events : le responsable des webinaires administre tous les
-- webinaires, présents et à venir ; la liste est relue à chaque appel. Sa
-- branche suit `event.webinar.manage`, que le rôle détient au lieu de
-- `programme.proposal.read_all` (un webinaire n'a pas de dossier).
CREATE OR REPLACE FUNCTION identity.administered_events(p_person_id uuid)
RETURNS TABLE (is_global boolean, event_ids uuid[])
LANGUAGE sql
STABLE
AS $$
    WITH droits AS (
        SELECT ra.scope_type, ra.scope_id, rp.permission_code
        FROM identity.role_assignments ra
        JOIN identity.role_permissions rp ON rp.role_code = ra.role_code
        WHERE ra.person_id = p_person_id
          AND rp.permission_code IN ('programme.proposal.read_all', 'event.webinar.manage')
          AND ra.revoked_at IS NULL
          AND ra.valid_from <= now()
          AND (ra.valid_until IS NULL OR ra.valid_until > now())
    )
    SELECT
        COALESCE((SELECT bool_or(d.scope_type = 'global') FROM droits d
                   WHERE d.permission_code = 'programme.proposal.read_all'), false),
        -- DISTINCT : cumuler `admin` et `programmer` sur la même édition ne doit
        -- pas la faire compter deux fois dans le périmètre.
        COALESCE((SELECT array_agg(DISTINCT x.event_id) FROM (
                      SELECT d.scope_id AS event_id FROM droits d
                       WHERE d.scope_type = 'event' AND d.permission_code = 'programme.proposal.read_all'
                      UNION
                      SELECT w.event_id FROM event.webinar_settings w
                       WHERE EXISTS (SELECT 1 FROM droits d
                                      WHERE d.scope_type = 'webinars'
                                        AND d.permission_code = 'event.webinar.manage')
                  ) x), '{}'::uuid[]);
$$;

COMMENT ON FUNCTION identity.administered_events IS
    'Périmètre d''administration : global, ou liste des événements confiés (la portée webinars y ajoute tous les webinaires). Renvoie toujours une ligne, jamais de NULL : aucun droit s''écrit (false, {}). Filtre obligatoire de toutes les listes du back-office. Dernière définition : 060_events.sql.';

-- 075 ---------------------------------------------------------------------
-- -----------------------------------------------------------------------------
-- 10. WEBINAIRES : la page d'une séance, l'origine d'une inscription, la
-- présence importée (12/11/2026)
--
-- Une séance de webinaire est une ligne ordinaire de programme.sessions (voir
-- 060 § 10) : sans dossier, salle « en-ligne », `format = 'online'`,
-- `is_streamed = false` (hors règle « un seul direct », qui vaut pour le flux
-- de l'équipe technique), `summary` = sous-titre, `description` = contexte,
-- `registration_form_id` = formulaire du cycle. Ce qui suit porte les blocs
-- de la page publique que le dossier d'une COP porterait (objectifs, public
-- cible, langues), absents ici faute de dossier.
-- -----------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS programme.webinar_session_pages (
    session_id          uuid        PRIMARY KEY REFERENCES programme.sessions(id) ON DELETE CASCADE,
    -- Libellé d'édition posé au-dessus du titre (« Finance climat »).
    edition_label       platform.i18n_text,
    -- Titre court de la frise du cycle ; le titre entier ne tient pas sur une ligne.
    short_title         platform.i18n_text,
    -- Numéro dans la numérotation propre au programme (« webinaire PACO n° 12 »),
    -- qui court d'un cycle à l'autre ; distinct de sessions.sequence_number,
    -- rang dans le cycle.
    series_number       smallint    CHECK (series_number > 0),
    general_objective   platform.i18n_text,
    -- Une entrée par objectif, dans l'ordre réglé au back-office.
    specific_objectives platform.i18n_text[] NOT NULL DEFAULT '{}',
    -- NULL : le public cible du cycle (event.webinar_settings.target_audiences).
    target_audiences    platform.i18n_text[],
    -- Codes de reference.locales, comme programme.proposals.language_codes.
    language_codes      text[]      NOT NULL DEFAULT '{fr}',
    updated_at          timestamptz NOT NULL DEFAULT now(),
    CONSTRAINT ck_webinar_session_pages_languages CHECK (cardinality(language_codes) >= 1)
);

DROP TRIGGER IF EXISTS tg_webinar_session_pages_updated_at ON programme.webinar_session_pages;
CREATE TRIGGER tg_webinar_session_pages_updated_at
    BEFORE UPDATE ON programme.webinar_session_pages
    FOR EACH ROW EXECUTE FUNCTION platform.tg_set_updated_at();

COMMENT ON TABLE programme.webinar_session_pages IS
    'Blocs de la page publique d''une séance de webinaire : libellé d''édition, titre court, numéro dans le programme, objectifs, public cible propre (NULL : celui du cycle), langues.';

-- « Contenu et axes thématiques » : un titre et une phrase par thème, dans
-- l'ordre réglé. Rédigés pour la séance, pas une taxonomie : ils ne se
-- filtrent ni ne se comptent (les thématiques classantes restent
-- reference.entity_terms, `activity_theme`).
CREATE TABLE IF NOT EXISTS programme.webinar_session_themes (
    id          uuid        PRIMARY KEY DEFAULT platform.uuid_v7(),
    session_id  uuid        NOT NULL REFERENCES programme.sessions(id) ON DELETE CASCADE,
    title       platform.i18n_text NOT NULL,
    body        platform.i18n_text,
    sort_order  smallint    NOT NULL DEFAULT 0,
    created_at  timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS ix_webinar_session_themes_session ON programme.webinar_session_themes (session_id, sort_order);

COMMENT ON TABLE programme.webinar_session_themes IS
    'Axes thématiques d''une séance de webinaire (titre et phrase), dans l''ordre d''affichage. Texte rédigé, pas une classification.';

-- La photo d'un panéliste vit sur sa ligne (050, rôle `avatar` de
-- session_speakers) : la ligne supprimée emporte son rattachement.
DROP TRIGGER IF EXISTS tg_session_speakers_drop_attachments ON programme.session_speakers;
CREATE TRIGGER tg_session_speakers_drop_attachments
    AFTER DELETE ON programme.session_speakers
    FOR EACH ROW EXECUTE FUNCTION media.tg_drop_owner_attachments();

-- ORIGINE D'UNE INSCRIPTION : le lien de partage suivi qui l'a apportée
-- (`?via=linkedin`), lu dans l'adresse par le site et non demandé à la
-- personne. Complète `answers ->> 'referral_source'`, qui est ce qu'elle dit.
-- Code libre et court : l'équipe crée ses liens sans migration.
ALTER TABLE programme.registrations
    ADD COLUMN IF NOT EXISTS acquisition_via text
        CONSTRAINT ck_registrations_acquisition_via
        CHECK (acquisition_via IS NULL OR acquisition_via ~ '^[a-z0-9][a-z0-9_-]{0,39}$');

COMMENT ON COLUMN programme.registrations.acquisition_via IS
    'Lien de partage suivi qui a apporté l''inscription (paramètre via de l''adresse), en minuscules ; NULL : arrivée directe. Compté par analytics.webinar_*_stats.';

-- PRÉSENCE CONSTATÉE APRÈS COUP : rapport Teams importé, rapport ou
-- notifications Zoom (live.attendance_segments, 080). Pose la première entrée
-- (jamais retardée : LEAST) et la durée totale, recalculée par l'appelant sur
-- tous les segments. Le statut n'est pas touché : la présence se lit sur
-- `joined_at`, comme pour un clic sur « Rejoindre », et passer en `attended`
-- relancerait la validation des réponses (tg_registrations_validate) sur des
-- inscriptions anciennes.
CREATE OR REPLACE FUNCTION programme.record_attendance(
    p_registration_id    uuid,
    p_first_joined_at    timestamptz,
    p_attendance_minutes integer
)
RETURNS void
LANGUAGE sql
AS $$
    UPDATE programme.registrations
       SET joined_at = LEAST(joined_at, p_first_joined_at),
           attendance_minutes = GREATEST(p_attendance_minutes, 0)
     WHERE id = p_registration_id
       AND p_first_joined_at IS NOT NULL;
$$;

COMMENT ON FUNCTION programme.record_attendance(uuid, timestamptz, integer) IS
    'Présence importée d''une inscription : première entrée (jamais retardée) et durée totale en minutes. Appelée par live.tg_attendance_segments_record.';

-- FORMULAIRE COMMUN DES WEBINAIRES (maquette validée le 12/11) : profil compté
-- dans le bilan remis aux partenaires, et accord d'enregistrement exigé (le
-- site refuse une inscription sans lui ; `boolean` obligatoire ne vérifie ici
-- que la présence de la réponse). Un cycle qui ne pose pas les questions de
-- profil (`asks_profile` faux) prend le formulaire `default`.
INSERT INTO programme.registration_forms (code, name, description, is_default, allows_anonymous)
VALUES ('webinar_default', '{"fr":"Inscription à un webinaire","en":"Webinar registration"}',
        '{"fr":"Questions de profil communes aux webinaires, comptées dans le bilan du cycle","en":"Profile questions shared by webinars, counted in the cycle report"}',
        false, true)
ON CONFLICT (code) DO NOTHING;

INSERT INTO programme.registration_form_fields (form_id, code, label, field_type, is_required, options, sort_order, is_active)
SELECT f.id, v.code, v.label::platform.i18n_text, v.field_type::programme.form_field_type, v.is_required, v.options::jsonb, v.sort_order, true
FROM programme.registration_forms f
CROSS JOIN (VALUES
    ('gender',              '{"fr":"Genre","en":"Gender"}',                              'single_choice', true,  '{"taxonomy":"respondent_gender"}',   10),
    ('age_range',           '{"fr":"Tranche d''âge","en":"Age range"}',                 'single_choice', true,  '{"taxonomy":"age_range"}',           20),
    ('city',                '{"fr":"Ville","en":"City"}',                                'text',          true,  '{}',                                 30),
    ('country',             '{"fr":"Pays","en":"Country"}',                              'country',       true,  '{}',                                 40),
    ('professional_status', '{"fr":"Statut professionnel","en":"Professional status"}',  'single_choice', true,  '{"taxonomy":"professional_status"}', 50),
    ('organization',        '{"fr":"Organisation","en":"Organisation"}',                 'text',          false, '{}',                                 60),
    ('recording_consent',   '{"fr":"J''accepte que la séance soit enregistrée et diffusée en replay","en":"I agree that the session is recorded and published as a replay"}',
                            'boolean',       true,  '{}',                                 70)
) AS v(code, label, field_type, is_required, options, sort_order)
WHERE f.code = 'webinar_default'
ON CONFLICT (form_id, code) DO NOTHING;

-- 080 ---------------------------------------------------------------------
ALTER TABLE live.meetings DROP CONSTRAINT IF EXISTS ck_meetings_external_shape;
ALTER TABLE live.meetings ADD CONSTRAINT ck_meetings_external_shape
    CHECK (status IN ('draft', 'failed', 'cancelled') OR external_id IS NOT NULL
           OR sync_status = 'not_required');

ALTER TABLE live.streams DROP CONSTRAINT IF EXISTS ck_streams_playable;
ALTER TABLE live.streams ADD CONSTRAINT ck_streams_playable
    CHECK (status IN ('scheduled', 'cancelled') OR embed_id IS NOT NULL OR watch_url IS NOT NULL
           OR recording_asset_id IS NOT NULL);

CREATE OR REPLACE VIEW live.meetings_public AS
SELECT m.id, m.session_id, m.event_id, m.provider, m.topic,
       m.scheduled_start_at, m.duration_minutes, m.timezone,
       m.actual_start_at, m.actual_end_at,
       CASE WHEN m.provider = 'teams' THEN NULL::platform.url ELSE m.join_url END AS join_url,
       m.registration_url, m.requires_registration, m.status,
       m.track_id
FROM live.meetings m;
COMMENT ON VIEW live.meetings_public IS
    'Projection sans secret de live.meetings. Interdire tout SELECT * sur la table depuis les couches exposées. join_url est NULL pour Teams (passerelle des webinaires).';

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
COMMENT ON COLUMN programme.v_public_schedule.replay_is_file IS
    'La rediffusion est un fichier déposé (vidéo de la médiathèque, lue par un lecteur vidéo), et non une vidéo hébergée (YouTube…). Faux sans rediffusion.';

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
CREATE TABLE IF NOT EXISTS live.attendance_segments (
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

CREATE INDEX IF NOT EXISTS ix_attendance_segments_registration ON live.attendance_segments (registration_id)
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

DROP TRIGGER IF EXISTS tg_attendance_segments_record ON live.attendance_segments;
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

-- 110 ---------------------------------------------------------------------
INSERT INTO engagement.notification_types (code, module_code, label, default_channels, criticality, expected_variables) VALUES
    ('programme.session.replay_published', 'programme', '{"fr":"Le replay est disponible","en":"The replay is available"}', '{email}', 'normal', '{prenom,titre_session,date_session,lien_replay}')
ON CONFLICT (code) DO NOTHING;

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

-- 130 ---------------------------------------------------------------------
-- -----------------------------------------------------------------------------
-- 13. Webinaires : le bilan d'un cycle et d'une séance (12/11/2026)
--
-- Le bilan d'un cycle est remis aux partenaires du programme : inscrits,
-- présents, taux, rythme d'inscription, fidélité, profil des participants,
-- origine des inscriptions, connexions et durées, vues du replay. Des
-- FONCTIONS et non des vues matérialisées : un cycle compte une douzaine de
-- séances et quelques milliers d'inscriptions, le calcul à la demande reste
-- court, et le chiffre du jour même (inscriptions à J-3) n'attend aucun
-- rafraîchissement. Elles rendent du jsonb : l'écran en dessine la forme, et
-- une question de profil ajoutée au formulaire y paraît sans migration.
--
-- Définitions, tenues à l'identique dans les deux fonctions :
--   inscrit      inscription non annulée (liste d'attente comprise) ;
--   présent      `joined_at` posé (clic « Rejoindre », présence importée par
--                programme.record_attendance) ou statut `attended` ;
--   tenue        séance non annulée dont la fin est passée ; taux et durées ne
--                se calculent que sur les séances tenues (NULL sinon) ;
--   fidélité     pour les inscrits d'une séance, au regard des séances
--                ANTÉRIEURES du même cycle : `new` aucune inscription avant,
--                `regular` présent à au moins deux séances avant, `returning`
--                les autres ;
--   profil       une ligne par PERSONNE (ses réponses les plus récentes) ;
--                origine une ligne par INSCRIPTION (chaque inscription vient
--                d'un lien) ; « non_renseigne » pour une réponse absente,
--                « direct » pour une inscription sans lien suivi ;
--   courbe       uniquement depuis les passages Zoom (live.attendance_segments,
--                sources zoom_*), à défaut la première entrée et la dernière
--                sortie de chaque inscrit vues par Zoom
--                (live.meeting_participants) ; NULL sans l'une ni l'autre (un
--                rapport Teams ne donne pas la courbe) ;
--   replay       pages vues désignant un replay de la séance
--                (analytics.page_views, content `live.streams`) ; NULL si la
--                séance n'a pas de replay.
-- -----------------------------------------------------------------------------

-- Profil et origine sur un ensemble de séances (une, ou toutes celles d'un
-- cycle). Les questions comptées sont les questions à choix des formulaires
-- de ces séances (choix simple ou multiple, oui ou non, terme), plus le pays.
CREATE OR REPLACE FUNCTION analytics.webinar_profile(p_session_ids uuid[])
RETURNS jsonb
LANGUAGE sql
STABLE
AS $$
    WITH regs AS (
        SELECT r.id, r.person_id, r.answers, r.acquisition_via, r.created_at,
               (r.joined_at IS NOT NULL OR r.status = 'attended') AS present
        FROM programme.registrations r
        WHERE r.session_id = ANY (p_session_ids) AND r.status <> 'cancelled'
    ),
    personnes AS (
        SELECT DISTINCT ON (r.person_id) r.person_id, r.answers,
               bool_or(r.present) OVER (PARTITION BY r.person_id) AS present
        FROM regs r
        ORDER BY r.person_id, r.created_at DESC
    ),
    champs AS (
        SELECT DISTINCT ON (f.code) f.code, f.sort_order
        FROM programme.sessions s
        JOIN programme.registration_form_fields f
          ON f.form_id = COALESCE(s.registration_form_id,
                                  (SELECT d.id FROM programme.registration_forms d
                                    WHERE d.is_default AND d.event_id IS NULL))
        WHERE s.id = ANY (p_session_ids)
          AND f.is_active
          AND f.field_type IN ('single_choice', 'multiple_choice', 'boolean', 'taxonomy_term')
        ORDER BY f.code, f.sort_order
    ),
    reponses AS (
        SELECT c.code AS champ, v.valeur, p.present
        FROM champs c
        CROSS JOIN personnes p
        CROSS JOIN LATERAL (
            SELECT jsonb_array_elements_text(p.answers -> c.code) AS valeur
             WHERE jsonb_typeof(p.answers -> c.code) = 'array'
            UNION ALL
            SELECT COALESCE(NULLIF(btrim(p.answers ->> c.code), ''), 'non_renseigne')
             WHERE jsonb_typeof(p.answers -> c.code) IS DISTINCT FROM 'array'
        ) v
    ),
    par_champ AS (
        SELECT x.champ, jsonb_agg(jsonb_build_object(
                   'value', x.valeur, 'registered', x.inscrits, 'attended', x.presents)
                   ORDER BY x.inscrits DESC, x.valeur) AS valeurs
        FROM (SELECT champ, valeur, count(*) AS inscrits, count(*) FILTER (WHERE present) AS presents
                FROM reponses GROUP BY champ, valeur) x
        GROUP BY x.champ
    ),
    pays AS (
        SELECT COALESCE(NULLIF(upper(btrim(p.answers ->> 'country')), ''), 'non_renseigne') AS valeur,
               count(*) AS inscrits, count(*) FILTER (WHERE p.present) AS presents
        FROM personnes p GROUP BY 1
    ),
    via AS (
        SELECT COALESCE(r.acquisition_via, 'direct') AS valeur,
               count(*) AS inscrits, count(*) FILTER (WHERE r.present) AS presents
        FROM regs r GROUP BY 1
    ),
    declaree AS (
        SELECT COALESCE(NULLIF(btrim(r.answers ->> 'referral_source'), ''), 'non_renseigne') AS valeur,
               count(*) AS inscrits, count(*) FILTER (WHERE r.present) AS presents
        FROM regs r GROUP BY 1
    )
    SELECT jsonb_build_object(
        'registrants', (SELECT count(*) FROM personnes),
        'attendees',   (SELECT count(*) FILTER (WHERE present) FROM personnes),
        'answers',     COALESCE((SELECT jsonb_object_agg(champ, valeurs) FROM par_champ), '{}'::jsonb),
        'countries',   COALESCE((SELECT jsonb_agg(jsonb_build_object(
                           'value', valeur, 'registered', inscrits, 'attended', presents)
                           ORDER BY inscrits DESC, valeur) FROM pays), '[]'::jsonb),
        'origins', jsonb_build_object(
            'via', COALESCE((SELECT jsonb_agg(jsonb_build_object(
                       'value', valeur, 'registered', inscrits, 'attended', presents)
                       ORDER BY inscrits DESC, valeur) FROM via), '[]'::jsonb),
            'referral_source', COALESCE((SELECT jsonb_agg(jsonb_build_object(
                       'value', valeur, 'registered', inscrits, 'attended', presents)
                       ORDER BY inscrits DESC, valeur) FROM declaree), '[]'::jsonb)));
$$;

COMMENT ON FUNCTION analytics.webinar_profile(uuid[]) IS
    'Profil et origine des inscrits d''un ensemble de séances. Forme : {registrants, attendees, answers: {<code de question>: [{value, registered, attended}]}, countries: [{value (ISO2 ou non_renseigne), registered, attended}], origins: {via: [{value (code via ou direct), registered, attended}], referral_source: [{value, registered, attended}]}}. Profil et pays par personne, origine par inscription ; listes triées par inscrits décroissants.';

CREATE OR REPLACE FUNCTION analytics.webinar_session_stats(p_session_id uuid)
RETURNS jsonb
LANGUAGE sql
STABLE
AS $$
    WITH s AS (
        SELECT se.*, (se.status <> 'cancelled' AND se.ends_at < now()) AS tenue,
               (se.starts_at AT TIME ZONE se.timezone)::date AS jour
        FROM programme.sessions se WHERE se.id = p_session_id
    ),
    regs AS (
        SELECT r.*, (r.joined_at IS NOT NULL OR r.status = 'attended') AS present
        FROM programme.registrations r WHERE r.session_id = p_session_id
    ),
    comptes AS (
        SELECT count(*) FILTER (WHERE status <> 'cancelled')             AS inscrits,
               count(*) FILTER (WHERE status = 'waitlisted')             AS attente,
               count(*) FILTER (WHERE status = 'cancelled')              AS annulations,
               count(*) FILTER (WHERE status <> 'cancelled' AND present) AS presents
        FROM regs
    ),
    -- J-n : écart en jours LOCAUX entre l'inscription et la séance. Au plus
    -- soixante jours ; les inscriptions plus anciennes comptent dès le début.
    ecarts AS (
        SELECT s.jour - (r.created_at AT TIME ZONE s.timezone)::date AS j
        FROM regs r, s WHERE r.status <> 'cancelled'
    ),
    rythme AS (
        SELECT jsonb_agg(jsonb_build_object(
                   'days_before', d,
                   'cumulative', (SELECT count(*) FROM ecarts e WHERE e.j >= d))
                   ORDER BY d DESC) AS serie
        FROM generate_series(LEAST(60, GREATEST(0, (SELECT max(j) FROM ecarts))), 0, -1) AS d
        WHERE EXISTS (SELECT 1 FROM ecarts)
    ),
    anterieures AS (
        SELECT r2.person_id,
               count(*) AS inscriptions,
               count(*) FILTER (WHERE r2.joined_at IS NOT NULL OR r2.status = 'attended') AS presences
        FROM s
        JOIN programme.sessions s2
          ON s2.event_id = s.event_id AND s2.starts_at < s.starts_at AND s2.status <> 'cancelled'
        JOIN programme.registrations r2 ON r2.session_id = s2.id AND r2.status <> 'cancelled'
        GROUP BY r2.person_id
    ),
    fidelite AS (
        SELECT count(*) FILTER (WHERE a.person_id IS NULL)                     AS nouveaux,
               count(*) FILTER (WHERE a.person_id IS NOT NULL AND a.presences < 2) AS revenants,
               count(*) FILTER (WHERE a.presences >= 2)                         AS assidus
        FROM (SELECT DISTINCT person_id FROM regs WHERE status <> 'cancelled') i
        LEFT JOIN anterieures a ON a.person_id = i.person_id
    ),
    reunions AS (
        SELECT m.id FROM live.meetings m WHERE m.session_id = p_session_id
    ),
    -- Intervalles de la courbe : passages Zoom d'abord, à défaut la première
    -- entrée et la dernière sortie de chaque inscrit vues par Zoom. Un passage
    -- encore ouvert court jusqu'à la fin prévue de la séance.
    passages_zoom AS (
        SELECT sg.participant_key AS cle,
               tstzrange(sg.joined_at, GREATEST(sg.joined_at, COALESCE(sg.left_at, s.ends_at)), '[)') AS r
        FROM live.attendance_segments sg, s
        WHERE sg.meeting_id IN (SELECT id FROM reunions) AND sg.source IN ('zoom_webhook', 'zoom_report')
    ),
    passages_inscrits AS (
        SELECT mp.id::text AS cle,
               tstzrange(mp.joined_at,
                         GREATEST(mp.joined_at, COALESCE(mp.left_at,
                                  mp.joined_at + make_interval(secs => mp.attendance_seconds), s.ends_at)), '[)') AS r
        FROM live.meeting_participants mp, s
        WHERE mp.meeting_id IN (SELECT id FROM reunions) AND mp.joined_at IS NOT NULL
    ),
    source_courbe AS (
        SELECT CASE WHEN EXISTS (SELECT 1 FROM passages_zoom) THEN 'zoom_segments'
                    WHEN EXISTS (SELECT 1 FROM passages_inscrits) THEN 'zoom_participants'
               END AS source
    ),
    passages AS (
        SELECT cle, r FROM passages_zoom WHERE (SELECT source FROM source_courbe) = 'zoom_segments'
        UNION ALL
        SELECT cle, r FROM passages_inscrits WHERE (SELECT source FROM source_courbe) = 'zoom_participants'
    ),
    -- Minutes relatives au début prévu, bornées à une heure avant et deux après.
    grille AS (
        SELECT m AS minute, s.starts_at + make_interval(mins => m) AS instant
        FROM s, generate_series(
            GREATEST(-60, floor(extract(epoch FROM (SELECT min(lower(r)) FROM passages) - s.starts_at) / 60)::int),
            LEAST(ceil(extract(epoch FROM s.ends_at - s.starts_at) / 60)::int + 120,
                  ceil(extract(epoch FROM (SELECT max(upper(r)) FROM passages) - s.starts_at) / 60)::int),
            1) AS m
        WHERE EXISTS (SELECT 1 FROM passages)
    ),
    courbe AS (
        SELECT mi.minute, (SELECT count(DISTINCT p.cle) FROM passages p WHERE p.r @> mi.instant) AS connectes
        FROM grille mi
    ),
    -- Durée par inscrit présent : la présence importée, à défaut la durée vue
    -- par Zoom sur sa place.
    durees AS (
        SELECT COALESCE(r.attendance_minutes,
                        (SELECT round(max(mp.attendance_seconds) / 60.0)::int
                           FROM live.meeting_participants mp
                          WHERE mp.registration_id = r.id AND mp.attendance_seconds IS NOT NULL)) AS minutes
        FROM regs r
        WHERE r.status <> 'cancelled' AND r.present
    ),
    durees_connues AS (SELECT minutes FROM durees WHERE minutes IS NOT NULL),
    replays AS (
        SELECT array_agg(ls.id) AS ids
        FROM live.streams ls
        WHERE ls.session_id = p_session_id AND ls.status <> 'cancelled'
          AND (ls.kind = 'replay' OR ls.replay_url IS NOT NULL)
    )
    SELECT jsonb_build_object(
        'session_id',      s.id,
        'event_id',        s.event_id,
        'sequence_number', s.sequence_number,
        'title',           s.title,
        'starts_at',       s.starts_at,
        'ends_at',         s.ends_at,
        'timezone',        s.timezone,
        'status',          s.status,
        'is_held',         s.tenue,
        'registered',      c.inscrits,
        'waitlisted',      c.attente,
        'cancelled',       c.annulations,
        'attended',        c.presents,
        'attendance_rate', CASE WHEN s.tenue THEN round(c.presents::numeric / NULLIF(c.inscrits, 0), 4) END,
        'registration_pace', COALESCE((SELECT serie FROM rythme), '[]'::jsonb),
        'loyalty', (SELECT jsonb_build_object('new', nouveaux, 'returning', revenants, 'regular', assidus) FROM fidelite),
        'profile', analytics.webinar_profile(ARRAY[s.id]),
        'connections', jsonb_build_object(
            'source',     (SELECT source FROM source_courbe),
            'per_minute', (SELECT jsonb_agg(jsonb_build_object('minute', minute, 'connected', connectes) ORDER BY minute) FROM courbe),
            'peak',       (SELECT max(connectes) FROM courbe),
            'unique_participants', CASE WHEN (SELECT source FROM source_courbe) IS NOT NULL
                                        THEN (SELECT count(DISTINCT cle) FROM passages) END),
        'durations', jsonb_build_object(
            'measured',       (SELECT count(*) FROM durees_connues),
            'average_minutes', (SELECT round(avg(minutes), 1) FROM durees_connues),
            'median_minutes',  (SELECT round((percentile_cont(0.5) WITHIN GROUP (ORDER BY minutes))::numeric, 1) FROM durees_connues),
            'buckets', CASE WHEN EXISTS (SELECT 1 FROM durees_connues) THEN jsonb_build_array(
                jsonb_build_object('from_minutes', 0,  'to_minutes', 15,   'count', (SELECT count(*) FROM durees_connues WHERE minutes < 15)),
                jsonb_build_object('from_minutes', 15, 'to_minutes', 30,   'count', (SELECT count(*) FROM durees_connues WHERE minutes >= 15 AND minutes < 30)),
                jsonb_build_object('from_minutes', 30, 'to_minutes', 60,   'count', (SELECT count(*) FROM durees_connues WHERE minutes >= 30 AND minutes < 60)),
                jsonb_build_object('from_minutes', 60, 'to_minutes', 90,   'count', (SELECT count(*) FROM durees_connues WHERE minutes >= 60 AND minutes < 90)),
                jsonb_build_object('from_minutes', 90, 'to_minutes', NULL, 'count', (SELECT count(*) FROM durees_connues WHERE minutes >= 90)))
            END),
        'replay_views', CASE WHEN (SELECT ids FROM replays) IS NOT NULL THEN (
            SELECT count(*) FROM analytics.page_views pv, replays rp
             WHERE pv.content_schema = 'live' AND pv.content_table = 'streams'
               AND pv.content_id = ANY (rp.ids)) END)
    FROM s, comptes c;
$$;

COMMENT ON FUNCTION analytics.webinar_session_stats(uuid) IS
    'Bilan d''une séance de webinaire (NULL si la séance n''existe pas). Forme : {session_id, event_id, sequence_number, title, starts_at, ends_at, timezone, status, is_held, registered, waitlisted, cancelled, attended, attendance_rate (NULL avant la séance ou sans inscrit), registration_pace: [{days_before, cumulative}] de J-60 au plus à J-0, loyalty: {new, returning, regular}, profile (voir analytics.webinar_profile), connections: {source (zoom_segments, zoom_participants ou NULL), per_minute: [{minute (relative au début prévu), connected}] ou NULL, peak, unique_participants}, durations: {measured, average_minutes, median_minutes, buckets: [{from_minutes, to_minutes (NULL : au-delà), count}] ou NULL}, replay_views (NULL sans replay)}. Définitions en tête du § 13 de 130_analytics.sql.';

CREATE OR REPLACE FUNCTION analytics.webinar_cycle_stats(p_event_id uuid)
RETURNS jsonb
LANGUAGE sql
STABLE
AS $$
    WITH e AS (
        SELECT ev.id, ev.timezone FROM event.events ev WHERE ev.id = p_event_id
    ),
    seances AS (
        SELECT se.id, se.starts_at, (se.status <> 'cancelled' AND se.ends_at < now()) AS tenue
        FROM programme.sessions se
        WHERE se.event_id = p_event_id AND se.status <> 'cancelled'
    ),
    regs AS (
        SELECT r.person_id, r.session_id, sc.tenue,
               (r.joined_at IS NOT NULL OR r.status = 'attended') AS present
        FROM programme.registrations r
        JOIN seances sc ON sc.id = r.session_id
        WHERE r.status <> 'cancelled'
    ),
    frequence AS (
        SELECT n AS seances_suivies, count(*) AS personnes
        FROM (SELECT person_id, count(*) FILTER (WHERE present) AS n FROM regs GROUP BY person_id) x
        WHERE n > 0
        GROUP BY n
    )
    SELECT jsonb_build_object(
        'event_id',            e.id,
        'timezone',            e.timezone,
        'sessions_count',      (SELECT count(*) FROM seances),
        'held_sessions',       (SELECT count(*) FROM seances WHERE tenue),
        'registrations',       (SELECT count(*) FROM regs),
        'unique_registrants',  (SELECT count(DISTINCT person_id) FROM regs),
        'attendances',         (SELECT count(*) FROM regs WHERE present),
        'unique_attendees',    (SELECT count(DISTINCT person_id) FROM regs WHERE present),
        'attendance_rate',     (SELECT round((count(*) FILTER (WHERE present))::numeric / NULLIF(count(*), 0), 4)
                                  FROM regs WHERE tenue),
        'sessions', COALESCE((SELECT jsonb_agg(
                        analytics.webinar_session_stats(sc.id) - 'profile' - 'connections'
                        ORDER BY sc.starts_at) FROM seances sc), '[]'::jsonb),
        'attendance_frequency', COALESCE((SELECT jsonb_agg(jsonb_build_object(
                        'sessions_attended', seances_suivies, 'persons', personnes)
                        ORDER BY seances_suivies) FROM frequence), '[]'::jsonb),
        'profile', analytics.webinar_profile(ARRAY(SELECT id FROM seances)))
    FROM e;
$$;

COMMENT ON FUNCTION analytics.webinar_cycle_stats(uuid) IS
    'Bilan d''un cycle de webinaires (NULL si l''édition n''existe pas). Forme : {event_id, timezone, sessions_count, held_sessions, registrations, unique_registrants, attendances, unique_attendees, attendance_rate (présences / inscriptions des séances tenues), sessions: [bilan de chaque séance non annulée, sans profile ni connections, voir analytics.webinar_session_stats], attendance_frequency: [{sessions_attended, persons}], profile (voir analytics.webinar_profile, par personne sur tout le cycle)}.';

COMMIT;
