-- =============================================================================
-- ePavillon v2 — 060_events.sql
-- Module Événements : séries, éditions, journées, lieux et salles,
-- appels à propositions et grilles d'évaluation.
--
-- Dépend de : 000, 010, 020, 030, 040, 050
--
-- DÉCISION STRUCTURANTE N°1 — séparer la SÉRIE de l'ÉDITION
-- La v1 posait une table `events` plate, avec une colonne `year`. Impossible
-- d'exprimer que la COP29, la COP30 et la COP31 sont trois éditions du MÊME
-- rendez-vous : chaque comparaison inter-annuelle (« combien d'organisations
-- reviennent d'une COP à l'autre ? ») demandait un rapprochement manuel sur les
-- titres. En v2, `event_series` porte l'identité durable, `events` porte
-- l'édition. Les tableaux de bord pluriannuels deviennent une simple jointure.
--
-- DÉCISION STRUCTURANTE N°2 — l'APPEL À PROPOSITIONS devient une entité
-- La v1 plaçait `submission_deadline` et `submission_status` directement sur
-- l'événement. Or le métier distingue les deux :
--   « Contrairement à la COP climat, les autres COP n'ont pas forcément droit à
--     un stand puis défilé d'organisations. Parfois oui et parfois non. Quand il
--     n'y a pas de stand, on ne fait pas d'appel à propositions. »
--
-- CARDINALITÉ : un événement porte ZÉRO ou UN appel — jamais plusieurs.
-- Zéro pour une COP sans pavillon, où l'IFDD n'envoie qu'un représentant ; un
-- pour une COP climat classique. La règle est garantie par index unique
-- (ux_calls_one_per_event) et non laissée à l'application.
--
-- Note de conception : une première version de ce modèle autorisait plusieurs
-- appels par événement, en imaginant qu'une journée thématique puisse ouvrir sa
-- propre fenêtre de soumission avec ses propres critères. L'IFDD a tranché :
-- une seule campagne de soumission par édition, les journées thématiques étant
-- composées APRÈS sélection, à partir du vivier commun (event.programme_tracks).
-- C'est plus simple et cela reflète la pratique réelle. Si le besoin d'un second
-- appel apparaissait un jour, il suffirait de retirer cet index unique : rien
-- d'autre dans le schéma ne présuppose l'unicité.
--
-- La grille de notation reste attachée à l'appel, ce qui permet de la faire
-- évoluer d'une année sur l'autre sans réécrire l'historique.
-- =============================================================================

-- -----------------------------------------------------------------------------
-- 1. Séries d'événements
-- -----------------------------------------------------------------------------
CREATE TYPE event.series_kind AS ENUM (
    'cop_climate',        -- Conférence des Parties CCNUCC
    'cop_biodiversity',   -- Conférence des Parties CDB
    'cop_desertification',-- Conférence des Parties CNULCD
    'un_conference',      -- autre conférence onusienne (FPHN, Sommet de l'avenir...)
    'webinar_series',     -- cycle périodique organisé par l'IFDD (type PACO)
    'standalone',         -- rendez-vous ponctuel sans récurrence
    'other'
);

CREATE TABLE event.event_series (
    id              uuid        PRIMARY KEY DEFAULT platform.uuid_v7(),
    code            text        NOT NULL UNIQUE CHECK (code ~ '^[a-z][a-z0-9_]*$'),
    kind            event.series_kind NOT NULL,
    name            platform.i18n_text NOT NULL,
    description     platform.i18n_text,
    slug            platform.slug NOT NULL UNIQUE,
    -- Convention internationale de rattachement (code de reference.taxonomy_terms,
    -- taxonomie `negotiation_track`) : permet de croiser programmation et espace
    -- de négociation sur la même filière.
    track_code      text,
    organizer_organization_id uuid CONSTRAINT xmod_fk_event_series_organizer
                                REFERENCES org.organizations(id) ON DELETE SET NULL,
    is_active       boolean     NOT NULL DEFAULT true,
    created_at      timestamptz NOT NULL DEFAULT now(),
    updated_at      timestamptz NOT NULL DEFAULT now()
);

CREATE TRIGGER tg_event_series_updated_at
    BEFORE UPDATE ON event.event_series
    FOR EACH ROW EXECUTE FUNCTION platform.tg_set_updated_at();

COMMENT ON TABLE event.event_series IS
    'Rendez-vous récurrent (COP climat, cycle de webinaires...). Porte l''identité durable ; les éditions sont dans event.events.';

-- -----------------------------------------------------------------------------
-- 2. Éditions
-- -----------------------------------------------------------------------------
CREATE TYPE event.event_status AS ENUM ('draft', 'announced', 'ongoing', 'completed', 'cancelled', 'suspended');
CREATE TYPE event.participation_mode AS ENUM ('online', 'in_person', 'hybrid');

CREATE TABLE event.events (
    id                 uuid        PRIMARY KEY DEFAULT platform.uuid_v7(),
    series_id          uuid        REFERENCES event.event_series(id) ON DELETE RESTRICT,
    -- Libellé de l'édition dans sa série : « COP30 », « Session 7 ».
    edition_label      text,
    edition_year       smallint    NOT NULL CHECK (edition_year BETWEEN 2000 AND 2100),

    title              platform.i18n_text NOT NULL,
    acronym            text,
    slug               platform.slug NOT NULL,
    description        platform.i18n_text NOT NULL,
    status             event.event_status NOT NULL DEFAULT 'draft',

    participation_mode event.participation_mode NOT NULL,
    -- Fuseau de référence de l'événement : toutes les heures affichées au public
    -- sont converties depuis l'UTC vers ce fuseau, puis vers celui du visiteur.
    timezone           platform.timezone_name NOT NULL,
    starts_at          timestamptz NOT NULL,
    ends_at            timestamptz NOT NULL,

    country_id         uuid        REFERENCES reference.countries(id) ON DELETE SET NULL,
    city               text,
    address            text,
    -- COORDONNÉES DU LIEU, facultatives et indépendantes de l'adresse.
    -- Une adresse de parc des expositions ne se géocode pas toujours : « Parc du
    -- Hangar, avenida Doutor Freitas » place un marqueur à deux kilomètres du
    -- pavillon. L'équipe relève donc le point sur place et le saisit. Deux
    -- colonnes numériques plutôt qu'un type géométrique : PostGIS n'est pas une
    -- dépendance du projet, et rien ici ne demande de calcul spatial — seulement
    -- d'ouvrir un plan à la bonne épingle.
    latitude           numeric(9,6) CHECK (latitude  IS NULL OR latitude  BETWEEN -90  AND 90),
    longitude          numeric(9,6) CHECK (longitude IS NULL OR longitude BETWEEN -180 AND 180),

    -- L'OIF tient-elle un stand/pavillon sur cette édition ? Détermine, côté
    -- métier, s'il y a lieu d'ouvrir un appel à propositions.
    has_pavilion       boolean     NOT NULL DEFAULT false,
    -- La programmation publique est-elle visible ? Remplace
    -- `is_programmation_available`, avec en plus une date de publication.
    programme_published_at timestamptz,

    -- Contenus éditoriaux légers propres à l'édition (message d'accueil,
    -- consignes d'accès). Les visuels passent par media.attachments.
    highlights         platform.i18n_text,

    created_by         uuid        CONSTRAINT xmod_fk_events_creator
                                   REFERENCES identity.people(id) ON DELETE SET NULL,
    created_at         timestamptz NOT NULL DEFAULT now(),
    updated_at         timestamptz NOT NULL DEFAULT now(),

    CONSTRAINT ck_events_period CHECK (ends_at > starts_at),
    -- Un point se donne EN ENTIER ou pas du tout : une latitude sans longitude ne
    -- désigne rien, et laisserait une carte s'ouvrir sur le méridien de Greenwich.
    CONSTRAINT ck_events_coordinates
        CHECK ((latitude IS NULL) = (longitude IS NULL)),
    CONSTRAINT ck_events_physical_location
        CHECK (participation_mode = 'online' OR (country_id IS NOT NULL AND city IS NOT NULL)),
    CONSTRAINT ux_events_slug UNIQUE (slug),
    CONSTRAINT ux_events_series_edition UNIQUE (series_id, edition_year, edition_label)
);

CREATE INDEX ix_events_series   ON event.events (series_id, edition_year DESC);
CREATE INDEX ix_events_status   ON event.events (status, starts_at DESC);
CREATE INDEX ix_events_year     ON event.events (edition_year DESC);
CREATE INDEX ix_events_public   ON event.events (starts_at DESC) WHERE programme_published_at IS NOT NULL;

CREATE TRIGGER tg_events_updated_at
    BEFORE UPDATE ON event.events
    FOR EACH ROW EXECUTE FUNCTION platform.tg_set_updated_at();

CREATE TRIGGER tg_events_audit
    AFTER INSERT OR UPDATE OR DELETE ON event.events
    FOR EACH ROW EXECUTE FUNCTION platform.tg_audit();

COMMENT ON COLUMN event.events.has_pavilion IS
    'Vrai si l''OIF tient un stand sur cette édition. Sans pavillon, l''IFDD envoie un représentant et n''ouvre pas d''appel.';
COMMENT ON COLUMN event.events.timezone IS
    'Fuseau de référence. Les horaires sont stockés en timestamptz et convertis à l''affichage — jamais l''inverse.';
COMMENT ON COLUMN event.events.latitude IS
    'Point relevé du lieu, facultatif. Sert à ouvrir un plan ; aucun calcul spatial n''en dépend, d''où deux numeric plutôt que PostGIS.';

-- -----------------------------------------------------------------------------
-- 3. Journées du calendrier et JOURNÉES SPÉCIALES
--
-- Cette table est le CALENDRIER de l'événement : une ligne par jour, rien de
-- plus. Le rattachement d'une session à son jour se déduit de sa date.
--
-- Les journées spéciales (« Journée finance durable », « Journée jeunesse et
-- climat ») ne sont PAS modélisées ici, mais dans event.programme_tracks —
-- voir la section suivante et la justification qui l'accompagne.
--
-- La v1 codait ces journées en dur dans le routeur Vue :
-- `/programmations/2025/journee-jeunesse`, `/programmations/2025/journee-finance`.
-- Créer une journée demandait un déploiement du frontend. Ici, c'est une donnée :
-- le slug alimente directement la route Nuxt `/programmation/[event]/[day]`.
-- -----------------------------------------------------------------------------
CREATE TABLE event.event_days (
    id           uuid        PRIMARY KEY DEFAULT platform.uuid_v7(),
    event_id     uuid        NOT NULL REFERENCES event.events(id) ON DELETE CASCADE,
    day_date     date        NOT NULL,
    title        platform.i18n_text,
    slug         platform.slug,
    description  platform.i18n_text,
    -- Jour remarquable du calendrier (ouverture, clôture, segment de haut niveau).
    is_featured  boolean     NOT NULL DEFAULT false,
    color_hex    text        CHECK (color_hex ~ '^#[0-9a-fA-F]{6}$'),
    sort_order   smallint    NOT NULL DEFAULT 0,
    created_at   timestamptz NOT NULL DEFAULT now(),
    updated_at   timestamptz NOT NULL DEFAULT now(),
    CONSTRAINT ux_event_days_date UNIQUE (event_id, day_date),
    CONSTRAINT ux_event_days_slug UNIQUE (event_id, slug)
);

CREATE INDEX ix_event_days_event ON event.event_days (event_id, day_date);

CREATE TRIGGER tg_event_days_updated_at
    BEFORE UPDATE ON event.event_days
    FOR EACH ROW EXECUTE FUNCTION platform.tg_set_updated_at();

-- -----------------------------------------------------------------------------
-- 3 bis. Fils de programmation — les JOURNÉES SPÉCIALES
--
-- RÈGLE MÉTIER : pendant une COP, l'IFDD construit des journées spéciales —
-- « Journée finance durable », « Journée jeunesse et climat ». Leur composition
-- est une DÉCISION ÉDITORIALE : c'est l'équipe qui choisit les activités qui en
-- font partie, parmi celles qui ont été retenues.
--
-- POURQUOI UNE TABLE À PART, ET NON UN DRAPEAU SUR event_days
-- Assimiler une journée spéciale à un jour du calendrier paraît naturel et
-- serait faux sur trois points, chacun observable dès la première édition :
--   1. une journée spéciale occupe rarement le jour entier — la Journée finance
--      durable peut n'être qu'une matinée, et les activités de l'après-midi ne
--      doivent pas s'y retrouver aspirées par leur seule date ;
--   2. un même jour peut porter deux fils (jeunesse le matin, genre l'après-midi) ;
--   3. certains fils débordent d'un jour (« Séminaire de Chypre », que la v1
--      avait dû coder en dur faute de pouvoir l'exprimer).
-- Le rattachement est donc explicite, N-N, et porte la main de l'équipe.
--
-- Les thématiques d'un fil passent par reference.entity_terms
-- ('event', 'programme_tracks', <id>) : aucune table de liaison à maintenir.
-- -----------------------------------------------------------------------------
CREATE TYPE event.track_kind AS ENUM (
    'special_day',     -- journée thématique (finance durable, jeunesse climat)
    'thematic_track',  -- fil transversal courant sur plusieurs jours
    'side_programme'   -- programme parallèle (séminaire, atelier hors pavillon)
);

CREATE TABLE event.programme_tracks (
    id            uuid        PRIMARY KEY DEFAULT platform.uuid_v7(),
    event_id      uuid        NOT NULL REFERENCES event.events(id) ON DELETE CASCADE,
    code          text        NOT NULL CHECK (code ~ '^[a-z][a-z0-9_]*$'),
    slug          platform.slug NOT NULL,
    kind          event.track_kind NOT NULL DEFAULT 'special_day',
    title         platform.i18n_text NOT NULL,
    subtitle      platform.i18n_text,
    description   platform.i18n_text,
    -- Portée indicative, affichée au public. Elle n'impose rien : une session
    -- hors de cette plage peut être rattachée si l'équipe le décide.
    starts_on     date,
    ends_on       date,
    color_hex     text        CHECK (color_hex ~ '^#[0-9a-fA-F]{6}$'),
    -- Responsable du fil au sein de l'IFDD.
    curated_by    uuid        CONSTRAINT xmod_fk_programme_tracks_curator
                              REFERENCES identity.people(id) ON DELETE SET NULL,
    -- Page publique du fil ; NULL tant qu'elle n'est pas ouverte.
    published_at  timestamptz,
    sort_order    smallint    NOT NULL DEFAULT 0,
    created_at    timestamptz NOT NULL DEFAULT now(),
    updated_at    timestamptz NOT NULL DEFAULT now(),

    -- LA PAGE PUBLIQUE DU FIL (30/10), en queue de table comme toute colonne
    -- arrivée par ALTER. Voir § 4 ter pour le lieu, les parties, les moments et
    -- les partenaires, qui ont chacun leur table.
    --
    -- Accroche courte posée en pastille sous le titre : « Hackathon, pitchs,
    -- jeu, scène ». Distincte du sous-titre, qui est une phrase.
    tagline       platform.i18n_text,
    -- PUBLICS CIBLES, un par entrée : même forme que
    -- programme.proposals.target_audiences, pour la même raison (une chaîne
    -- « Négociateurs, ONG, experts » ne se compte ni ne se réaffiche). Texte
    -- libre et non taxonomie, comme sur le dossier : les deux listes se
    -- recopient l'une dans l'autre sans correspondance à tenir.
    target_audiences platform.i18n_text[] NOT NULL DEFAULT '{}',
    -- Mention de soutien imprimée sous les logos des partenaires : « Avec le
    -- soutien financier du gouvernement du Québec, dans le cadre du Plan pour
    -- une économie verte 2030 ». Une phrase rédigée, pas une liste : elle
    -- engage le bailleur dans ses propres mots.
    support_note  platform.i18n_text,
    -- L'ENCART MIS EN AVANT : le Guide des négociations pour l'atelier
    -- préparatoire. Un seul par fil. Surtitre (« Présenté pendant l'atelier »),
    -- titre, texte, et un lien : adresse absolue, ou chemin du site (« /guide-nego »)
    -- pour mener vers une autre page de la plateforme sans figer son nom d'hôte.
    -- Son visuel et ses pièces passent par media.attachments (rôles
    -- `thumbnail` et `document` de event.programme_tracks).
    feature_kicker     platform.i18n_text,
    feature_title      platform.i18n_text,
    feature_body       platform.i18n_text,
    feature_link_label platform.i18n_text,
    feature_link_url   text,

    CONSTRAINT ux_programme_tracks_code UNIQUE (event_id, code),
    CONSTRAINT ux_programme_tracks_slug UNIQUE (event_id, slug),
    CONSTRAINT ck_programme_tracks_period
        CHECK (ends_on IS NULL OR starts_on IS NULL OR ends_on >= starts_on),
    -- Un lien se donne avec son libellé, ou pas du tout : une adresse nue
    -- s'afficherait telle quelle, un libellé seul ne mènerait nulle part.
    CONSTRAINT ck_programme_tracks_feature_link
        CHECK ((feature_link_url IS NULL) = (feature_link_label IS NULL)),
    CONSTRAINT ck_programme_tracks_feature_link_url
        CHECK (feature_link_url IS NULL
               OR (feature_link_url ~ '^(https?://|/)[^\s]*$' AND length(feature_link_url) <= 2048)),
    -- Un encart sans titre n'a pas de sujet : surtitre, texte ou lien exigent le titre.
    CONSTRAINT ck_programme_tracks_feature_title
        CHECK (feature_title IS NOT NULL
               OR (feature_kicker IS NULL AND feature_body IS NULL AND feature_link_url IS NULL))
);

CREATE INDEX ix_programme_tracks_event ON event.programme_tracks (event_id, sort_order);
CREATE INDEX ix_programme_tracks_public
    ON event.programme_tracks (event_id, starts_on)
    WHERE published_at IS NOT NULL;

CREATE TRIGGER tg_programme_tracks_updated_at
    BEFORE UPDATE ON event.programme_tracks
    FOR EACH ROW EXECUTE FUNCTION platform.tg_set_updated_at();

COMMENT ON TABLE event.programme_tracks IS
    'Journée spéciale ou fil thématique composé par l''IFDD. La composition est explicite (programme.session_tracks), jamais déduite des dates.';
COMMENT ON COLUMN event.programme_tracks.starts_on IS
    'Portée annoncée au public. Purement indicative : elle ne contraint pas le rattachement des sessions.';

-- -----------------------------------------------------------------------------
-- 4. Lieux et salles
--
-- Absents de la v1 : le pavillon francophone n'existait nulle part en base, et
-- les conflits de créneaux se réglaient à l'œil dans le calendrier — faute de
-- salle en base, personne ne pouvait seulement les NOMMER. Les salles
-- introduites ici donnent au conflit un sujet identifiable : `detect_conflicts()`
-- (075) peut dire « salle Baobab, réservée deux fois » au lieu d'un vague
-- « deux sessions à 14 h ». Nommer n'est pas interdire : le chevauchement reste
-- parfaitement écrivable, il est signalé à l'équipe, pas refusé par le SGBD.
-- -----------------------------------------------------------------------------
CREATE TABLE event.venues (
    id          uuid        PRIMARY KEY DEFAULT platform.uuid_v7(),
    event_id    uuid        NOT NULL REFERENCES event.events(id) ON DELETE CASCADE,
    name        platform.i18n_text NOT NULL,
    -- 'pavilion' : le stand de la Francophonie ; 'partner' : espace partenaire ;
    -- 'virtual' : salle en ligne sans existence physique.
    kind        text        NOT NULL DEFAULT 'pavilion'
                            CHECK (kind IN ('pavilion', 'partner', 'plenary', 'virtual', 'other')),
    address     text,
    map_url     platform.url,
    created_at  timestamptz NOT NULL DEFAULT now(),

    -- 30/10, en queue de table : ce que le plan d'accès d'une page de fil
    -- affiche (l'atelier préparatoire se tient dans un hôtel, hors du pavillon).
    -- Secteur du site, court, à côté du nom : « Zone bleue ».
    area        platform.i18n_text,
    -- Consigne d'accès, une phrase : « En ville, hors de la zone bleue. »
    access_note platform.i18n_text,
    -- Point relevé, même parti que event.events : deux numeric et pas PostGIS,
    -- aucun calcul spatial, seulement une épingle sur un plan.
    latitude    numeric(9,6) CHECK (latitude  IS NULL OR latitude  BETWEEN -90  AND 90),
    longitude   numeric(9,6) CHECK (longitude IS NULL OR longitude BETWEEN -180 AND 180),
    CONSTRAINT ck_venues_coordinates CHECK ((latitude IS NULL) = (longitude IS NULL))
);

CREATE TABLE event.rooms (
    id            uuid        PRIMARY KEY DEFAULT platform.uuid_v7(),
    venue_id      uuid        NOT NULL REFERENCES event.venues(id) ON DELETE CASCADE,
    name          platform.i18n_text NOT NULL,
    code          text        NOT NULL,
    capacity      smallint    CHECK (capacity IS NULL OR capacity > 0),
    -- Salle virtuelle : plusieurs sessions peuvent légitimement s'y tenir en
    -- même temps. `detect_conflicts()` écarte donc ces salles de la détection
    -- des doubles réservations — sans quoi elle noierait les vrais conflits
    -- sous des signalements que personne n'a à arbitrer.
    is_virtual    boolean     NOT NULL DEFAULT false,
    has_streaming boolean     NOT NULL DEFAULT false,
    equipment     text[]      NOT NULL DEFAULT '{}',
    sort_order    smallint    NOT NULL DEFAULT 0,
    created_at    timestamptz NOT NULL DEFAULT now(),
    CONSTRAINT ux_rooms_code UNIQUE (venue_id, code)
);

CREATE INDEX ix_rooms_venue ON event.rooms (venue_id);

COMMENT ON COLUMN event.rooms.is_virtual IS
    'Une salle virtuelle accepte des sessions simultanées : programme.detect_conflicts() ne signale pas de double réservation dessus.';

-- CHAQUE ÉDITION NAÎT AVEC SON LIEU ET SA SALLE (arbitré le 29/09). Une COP se
-- tient dans une seule salle, le stand : personne ne devrait avoir à la déclarer
-- pour planifier. Sans elle, le planificateur ne pouvait rien placer — une
-- séance sans salle est, par définition, « à placer » (075) —, et la
-- production l'a montré le 29/09 : l'activité déposée dans le calendrier
-- revenait aussitôt au panneau. D'autres salles s'ajoutent au back-office.
CREATE OR REPLACE FUNCTION event.tg_create_default_venue()
RETURNS trigger
LANGUAGE plpgsql
AS $$
DECLARE
    v_venue uuid;
BEGIN
    IF NEW.participation_mode = 'online' THEN
        INSERT INTO event.venues (event_id, name, kind)
        VALUES (NEW.id, '{"fr":"En ligne","en":"Online"}', 'virtual')
        RETURNING id INTO v_venue;
        INSERT INTO event.rooms (venue_id, name, code, is_virtual, has_streaming)
        VALUES (v_venue, '{"fr":"En ligne","en":"Online"}', 'en-ligne', true, true);
    ELSIF NEW.has_pavilion THEN
        INSERT INTO event.venues (event_id, name, kind)
        VALUES (NEW.id, '{"fr":"Pavillon de la Francophonie","en":"Francophonie Pavilion"}', 'pavilion')
        RETURNING id INTO v_venue;
        INSERT INTO event.rooms (venue_id, name, code, has_streaming)
        VALUES (v_venue, '{"fr":"Stand","en":"Stand"}', 'stand', true);
    ELSE
        INSERT INTO event.venues (event_id, name, kind)
        VALUES (NEW.id, '{"fr":"Lieu principal","en":"Main venue"}', 'other')
        RETURNING id INTO v_venue;
        INSERT INTO event.rooms (venue_id, name, code)
        VALUES (v_venue, '{"fr":"Salle principale","en":"Main room"}', 'salle-principale');
    END IF;
    RETURN NULL;
END;
$$;

CREATE TRIGGER tg_events_default_venue
    AFTER INSERT ON event.events
    FOR EACH ROW EXECUTE FUNCTION event.tg_create_default_venue();

-- -----------------------------------------------------------------------------
-- 4 ter. La PAGE PUBLIQUE d'un fil (30/10)
--
-- Le commanditaire veut une page par journée spéciale (« Journée finance
-- durable », « Journée action jeunesse pour le climat ») et une pour l'ATELIER
-- PRÉPARATOIRE francophone, la veille de chaque COP, dans un hôtel : un fil
-- `side_programme`. Les maquettes retenues (docs/maquettes/journees-speciales/,
-- direction 2) affichaient quatre choses que le modèle ne portait pas :
--
--   1. LE LIEU DU FIL. L'atelier n'a pas lieu au pavillon. `venue_id` nul veut
--      dire « le pavillon de l'édition » : c'est le cas de toutes les journées
--      spéciales, et l'imposer forcerait à saisir deux fois le même lieu.
--   2. LES PARTIES DU DÉROULÉ (« Partie 1 : Opportunités de financement… »,
--      « Matin », « S'inspirer »). Un regroupement éditorial, ni horaire ni
--      calendaire : ses heures se lisent sur ce qu'il contient.
--   3. LES MOMENTS SANS ACTIVITÉ : accueil, déjeuner, pause, clôture. Ce ne
--      sont PAS des activités. En faire des programme.sessions les ferait passer
--      par l'inscription, la détection de conflits (« un seul stand » signalerait
--      le déjeuner contre l'activité de 13 h) et la programmation publique, où
--      « Déjeuner » n'a rien à faire entre deux tables rondes. Une ligne du
--      déroulé du fil, sans lien, et rien d'autre.
--   4. LES PARTENAIRES DE LA JOURNÉE (OIF, GIZ, Fonds pour l'adaptation),
--      distincts des organisations des activités : le bailleur d'une journée
--      n'anime souvent aucune activité. Une vraie référence à org.organizations
--      (règle n° 1 : « GCF » et « Fonds vert pour le climat » sont une seule
--      fiche, et l'unicité par fil empêche de la citer deux fois, comme le
--      programme PDF de la journée finance l'a fait).
--
-- Ce qui n'a PAS été ajouté, parce que le modèle le porte déjà : le fuseau
-- (event.events.timezone, celui de l'édition), la couleur (color_hex), les
-- heures de la journée (lues sur son déroulé, jamais saisies : le PDF de
-- l'atelier annonçait 16:00 quand sa clôture finissait à 15:00), le temps fort
-- (programme.session_tracks.is_highlight), les intervenants (ceux des
-- activités). L'appartenance d'une activité à une partie vit sur son
-- rattachement au fil, programme.session_tracks.part_id (075).
-- -----------------------------------------------------------------------------
ALTER TABLE event.programme_tracks
    ADD COLUMN venue_id uuid REFERENCES event.venues(id) ON DELETE SET NULL;

COMMENT ON COLUMN event.programme_tracks.venue_id IS
    'Lieu du fil quand il n''est pas le pavillon : l''atelier préparatoire à l''hôtel. NULL = le pavillon de l''édition.';

-- Un fil ne se tient que dans un lieu de SON édition. Une clé composite
-- demanderait un index unique (id, event_id) sur les lieux pour une seule
-- vérification ; le déclencheur dit en français ce qui ne va pas.
CREATE OR REPLACE FUNCTION event.tg_check_track_venue()
RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    IF NEW.venue_id IS NOT NULL AND NOT EXISTS (
        SELECT 1 FROM event.venues v WHERE v.id = NEW.venue_id AND v.event_id = NEW.event_id
    ) THEN
        RAISE EXCEPTION 'Lieu refusé : il n''appartient pas à l''édition de ce fil.'
            USING ERRCODE = 'check_violation';
    END IF;
    RETURN NEW;
END;
$$;

CREATE TRIGGER tg_programme_tracks_check_venue
    BEFORE INSERT OR UPDATE OF venue_id, event_id ON event.programme_tracks
    FOR EACH ROW EXECUTE FUNCTION event.tg_check_track_venue();

-- PICTOGRAMME DU FIL (31/10). Un petit dessin au trait posé dans un rond blanc
-- à gauche du nom de la journée : pièces pour la finance, pousse pour la
-- jeunesse. La v1 mettait un emoji dans le titre (sac d'argent, pousse), que la charte
-- interdit comme icône. L'équipe le choisit au back-office dans une liste
-- fixe, réutilisable d'une COP à l'autre.
--
-- La liste des dessins vit dans le CODE DU SITE, pas dans une taxonomie : un
-- pictogramme est du dessin, une ligne sans son tracé ne dessinerait rien
-- (même arbitrage que les modèles de l'atelier de couverture, 29/10). La base
-- n'en contraint que la forme ; un code que le site ne connaît plus ne dessine
-- rien, et le fil s'affiche comme sans pictogramme. NULL : pas de pictogramme.
-- En queue de table, après venue_id, comme en production.
ALTER TABLE event.programme_tracks
    ADD COLUMN icon_code text
        CONSTRAINT ck_programme_tracks_icon_code CHECK (icon_code ~ '^[a-z][a-z0-9-]{1,40}$');

COMMENT ON COLUMN event.programme_tracks.icon_code IS
    'Pictogramme du fil, code d''un dessin connu du site (« coins », « sprout »). NULL : aucun. Forme seule contrainte : la liste vit dans le code du site.';

-- DIRECT DE LA JOURNÉE (07/11). Une journée se suivait toujours en ligne : un
-- seul direct, né avec la première inscription (075, 080). L'atelier de la
-- CdP31 du 08/11 s'est tenu exclusivement en présentiel, décidé la veille.
-- Éteint : la page le dit, l'inscription à la journée se refuse, aucune
-- réunion ne naît, et celle qui existe est annulée chez Zoom par le module du
-- direct (événement event.track.streaming_disabled). Les inscriptions déjà
-- faites restent, pour qu'on puisse leur écrire.
ALTER TABLE event.programme_tracks
    ADD COLUMN is_streamed boolean NOT NULL DEFAULT true;

COMMENT ON COLUMN event.programme_tracks.is_streamed IS
    'La journée se suit en ligne (un direct, une inscription). Faux : présentiel seulement, ni inscription ni réunion.';

-- Parties du déroulé. `label` est le nom court (« Matin », « S'inspirer ») ;
-- nul, l'écran écrit « Partie N ». `title` est l'intitulé long, `summary` sa
-- version d'une ligne pour le sommaire « La journée en trois temps ». Les trois
-- sont facultatifs, mais une partie sans nom ni intitulé n'aurait rien à dire.
CREATE TABLE event.programme_track_parts (
    id          uuid        PRIMARY KEY DEFAULT platform.uuid_v7(),
    track_id    uuid        NOT NULL REFERENCES event.programme_tracks(id) ON DELETE CASCADE,
    label       platform.i18n_text,
    title       platform.i18n_text,
    summary     platform.i18n_text,
    sort_order  smallint    NOT NULL DEFAULT 0,
    created_at  timestamptz NOT NULL DEFAULT now(),
    updated_at  timestamptz NOT NULL DEFAULT now(),
    CONSTRAINT ck_programme_track_parts_heading CHECK (label IS NOT NULL OR title IS NOT NULL),
    -- Cible des clés composites (part_id, track_id) : un moment ou une activité
    -- ne peut appartenir qu'à une partie de SON fil.
    CONSTRAINT ux_programme_track_parts_track UNIQUE (id, track_id)
);

CREATE INDEX ix_programme_track_parts_track ON event.programme_track_parts (track_id, sort_order);

CREATE TRIGGER tg_programme_track_parts_updated_at
    BEFORE UPDATE ON event.programme_track_parts
    FOR EACH ROW EXECUTE FUNCTION platform.tg_set_updated_at();

COMMENT ON TABLE event.programme_track_parts IS
    'Parties du déroulé d''un fil (« Partie 1 », « Matin »). Regroupement éditorial : leurs heures se lisent sur leur contenu.';

-- Moments sans activité. Heures absolues, converties dans le fuseau de
-- l'édition à l'affichage comme celles des séances. Fin facultative : la
-- clôture de la journée finance n'a qu'une heure de début.
CREATE TABLE event.programme_track_moments (
    id          uuid        PRIMARY KEY DEFAULT platform.uuid_v7(),
    track_id    uuid        NOT NULL REFERENCES event.programme_tracks(id) ON DELETE CASCADE,
    part_id     uuid,
    starts_at   timestamptz NOT NULL,
    ends_at     timestamptz,
    label       platform.i18n_text NOT NULL,
    -- Précision facultative sous le libellé (« Mot de l'OIF »).
    description platform.i18n_text,
    created_at  timestamptz NOT NULL DEFAULT now(),
    updated_at  timestamptz NOT NULL DEFAULT now(),
    -- Temps fort du fil (02/11/2026) : le hackathon de la journée jeunesse
    -- n'est pas une activité. Même rôle que programme.session_tracks.is_highlight.
    -- Clôt la table : arrivée par ALTER sur une base en service.
    is_highlight boolean    NOT NULL DEFAULT false,
    -- Lien d'un moment (10/11/2026) : le bandeau du temps fort mène à l'article
    -- du hackathon sur francophonie.org, faute de fiche d'activité. Libellé et
    -- adresse vont ensemble, même forme d'adresse que feature_link_url.
    -- Arrivées par ALTER, après is_highlight.
    link_label  platform.i18n_text,
    link_url    text,
    CONSTRAINT ck_programme_track_moments_period CHECK (ends_at IS NULL OR ends_at > starts_at),
    CONSTRAINT ck_programme_track_moments_link CHECK ((link_url IS NULL) = (link_label IS NULL)),
    CONSTRAINT ck_programme_track_moments_link_url
        CHECK (link_url IS NULL OR (link_url ~ '^(https?://|/)[^\s]*$' AND length(link_url) <= 2048)),
    -- Retirer une partie remet ses moments hors partie, sans toucher au fil :
    -- SET NULL sur la seule colonne de la partie (PostgreSQL 15 et plus).
    CONSTRAINT fk_programme_track_moments_part FOREIGN KEY (part_id, track_id)
        REFERENCES event.programme_track_parts (id, track_id) ON DELETE SET NULL (part_id),
    -- Cible de la clé composite (moment_id, track_id) de programme.session_tracks
    -- (03/11/2026) : une activité ne se range que sous un moment de SON fil.
    CONSTRAINT ux_programme_track_moments_track UNIQUE (id, track_id)
);

CREATE INDEX ix_programme_track_moments_track ON event.programme_track_moments (track_id, starts_at);

CREATE TRIGGER tg_programme_track_moments_updated_at
    BEFORE UPDATE ON event.programme_track_moments
    FOR EACH ROW EXECUTE FUNCTION platform.tg_set_updated_at();

COMMENT ON TABLE event.programme_track_moments IS
    'Moments du déroulé d''un fil qui ne sont pas des activités : accueil, déjeuner, pause, clôture. Ni inscription, ni conflit, ni programmation publique.';

-- Rôle d'un partenaire de fil : vocabulaire ouvert, jamais un ENUM (le rôle
-- d'une co-organisation d'activité, programme.organization_role, est une
-- machine fermée ; celui-ci se complète au back-office).
INSERT INTO reference.taxonomies (code, label, description, is_multi_select, is_hierarchical, is_system) VALUES
    ('track_partner_role', '{"fr":"Rôles des partenaires d''une journée","en":"Day partner roles"}',
     '{"fr":"Ce qu''apporte une organisation à une journée spéciale ou à un atelier","en":"What an organisation brings to a special day or a workshop"}',
     false, false, false)
ON CONFLICT (code) DO NOTHING;

INSERT INTO reference.taxonomy_terms (taxonomy_code, code, label, sort_order) VALUES
    ('track_partner_role', 'organizer',         '{"fr":"Organisateur","en":"Organiser"}', 10),
    ('track_partner_role', 'partner',           '{"fr":"Partenaire","en":"Partner"}', 20),
    ('track_partner_role', 'technical_partner', '{"fr":"Partenaire technique","en":"Technical partner"}', 30),
    ('track_partner_role', 'financial_support', '{"fr":"Soutien financier","en":"Financial support"}', 40)
ON CONFLICT (taxonomy_code, code) DO NOTHING;

CREATE TABLE event.programme_track_partners (
    track_id        uuid        NOT NULL REFERENCES event.programme_tracks(id) ON DELETE CASCADE,
    organization_id uuid        NOT NULL CONSTRAINT xmod_fk_programme_track_partners_org
                                REFERENCES org.organizations(id) ON DELETE RESTRICT,
    role_term_id    uuid        NOT NULL REFERENCES reference.taxonomy_terms(id) ON DELETE RESTRICT,
    sort_order      smallint    NOT NULL DEFAULT 0,
    added_at        timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (track_id, organization_id)
);

CREATE INDEX ix_programme_track_partners_org ON event.programme_track_partners (organization_id);

COMMENT ON TABLE event.programme_track_partners IS
    'Partenaires d''un fil (« Avec » : OIF, GIZ…), distincts des organisations de ses activités. Une organisation au plus une fois par fil.';

-- Le rôle relève de SA taxonomie : un CHECK ne lit pas une autre table.
CREATE OR REPLACE FUNCTION event.tg_check_track_partner_role()
RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM reference.taxonomy_terms t
        WHERE t.id = NEW.role_term_id AND t.taxonomy_code = 'track_partner_role'
    ) THEN
        RAISE EXCEPTION 'Rôle refusé : il ne relève pas des rôles de partenaire d''une journée.'
            USING ERRCODE = 'check_violation';
    END IF;
    RETURN NEW;
END;
$$;

CREATE TRIGGER tg_programme_track_partners_check_role
    BEFORE INSERT OR UPDATE OF role_term_id ON event.programme_track_partners
    FOR EACH ROW EXECUTE FUNCTION event.tg_check_track_partner_role();

-- LIENS VERS UNE PAGE DE TÉLÉCHARGEMENT (05/11/2026). À côté des PDF déposés
-- (media.attachments, rôle `document`), un fil mène vers la page où son
-- éditeur publie un document, sans en héberger de copie : le Guide des
-- négociations sur le site de l'OIF. Une table et non media.attachments : un
-- lien n'est pas un fichier, il n'a ni poids ni type. Sur la page, les liens
-- suivent les fichiers. Libellé obligatoire : une adresse nue ne dit pas où
-- elle mène. Même forme d'adresse que feature_link_url.
--
-- RESSOURCES DE LA JOURNÉE (10/11/2026) : la page publique les montre selon
-- leur genre (page, PDF, vidéo), lu dans l'adresse et non saisi. Un lien peut
-- attendre sa date (`visible_from`) : la page de l'appel à manifestation
-- d'intérêt de l'IFDD existe, masquée, et ne paraît que le 12 ou le 13. Avant,
-- l'API publique ne le rend pas ; le back-office le voit toujours.
CREATE TABLE event.programme_track_links (
    id         uuid        PRIMARY KEY DEFAULT platform.uuid_v7(),
    track_id   uuid        NOT NULL REFERENCES event.programme_tracks(id) ON DELETE CASCADE,
    label      platform.i18n_text NOT NULL,
    url        text        NOT NULL,
    sort_order smallint    NOT NULL DEFAULT 0,
    created_at timestamptz NOT NULL DEFAULT now(),
    -- NULL : public tout de suite. Arrivée par ALTER, en dernier.
    visible_from timestamptz,
    CONSTRAINT ck_programme_track_links_url
        CHECK (url ~ '^(https?://|/)[^\s]*$' AND length(url) <= 2048)
);

CREATE INDEX ix_programme_track_links_track ON event.programme_track_links (track_id, sort_order);

COMMENT ON TABLE event.programme_track_links IS
    'Liens d''un fil vers une ressource hébergée ailleurs (page, PDF, vidéo). Remplacés en bloc par l''éditeur de la page ; publics à partir de visible_from.';

-- Signal du programme public (temps réel, 31/10) : un fil publié, ou qui cesse
-- de l'être, et sa page (parties, moments, partenaires) changent ce que
-- montrent la programmation et la page du fil. `edition:<id>:public:schedule`,
-- sujet public relu par le pouls ; même sujet que les séances
-- (075_programme_sessions.sql, `tg_sessions_public_signal`).
CREATE OR REPLACE FUNCTION event.signal_public_track(p_track_id uuid)
RETURNS void
LANGUAGE plpgsql
AS $$
DECLARE
    v_event uuid;
BEGIN
    SELECT event_id INTO v_event FROM event.programme_tracks
     WHERE id = p_track_id AND published_at IS NOT NULL;
    IF v_event IS NOT NULL THEN
        PERFORM platform.signal('edition:' || v_event || ':public:schedule');
    END IF;
END;
$$;

CREATE OR REPLACE FUNCTION event.tg_programme_tracks_public_signal()
RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    IF (TG_OP <> 'INSERT' AND OLD.published_at IS NOT NULL)
       OR (TG_OP <> 'DELETE' AND NEW.published_at IS NOT NULL) THEN
        PERFORM platform.signal('edition:'
            || CASE WHEN TG_OP = 'DELETE' THEN OLD.event_id ELSE NEW.event_id END
            || ':public:schedule');
    END IF;
    RETURN NULL;
END;
$$;

CREATE TRIGGER tg_programme_tracks_public_signal
    AFTER INSERT OR UPDATE OR DELETE ON event.programme_tracks
    FOR EACH ROW EXECUTE FUNCTION event.tg_programme_tracks_public_signal();

CREATE OR REPLACE FUNCTION event.tg_programme_track_page_signal()
RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    PERFORM event.signal_public_track(
        CASE WHEN TG_OP = 'DELETE' THEN OLD.track_id ELSE NEW.track_id END);
    RETURN NULL;
END;
$$;

CREATE TRIGGER tg_programme_track_parts_public_signal
    AFTER INSERT OR UPDATE OR DELETE ON event.programme_track_parts
    FOR EACH ROW EXECUTE FUNCTION event.tg_programme_track_page_signal();

CREATE TRIGGER tg_programme_track_moments_public_signal
    AFTER INSERT OR UPDATE OR DELETE ON event.programme_track_moments
    FOR EACH ROW EXECUTE FUNCTION event.tg_programme_track_page_signal();

CREATE TRIGGER tg_programme_track_partners_public_signal
    AFTER INSERT OR UPDATE OR DELETE ON event.programme_track_partners
    FOR EACH ROW EXECUTE FUNCTION event.tg_programme_track_page_signal();

CREATE TRIGGER tg_programme_track_links_public_signal
    AFTER INSERT OR UPDATE OR DELETE ON event.programme_track_links
    FOR EACH ROW EXECUTE FUNCTION event.tg_programme_track_page_signal();

-- -----------------------------------------------------------------------------
-- 4 bis. Canaux de diffusion
--
-- RÈGLE MÉTIER : l'IFDD ne diffuse jamais deux activités en direct simultanément.
-- Une seule équipe technique, un seul flux, un seul lecteur sur la page d'accueil.
--
-- Le canal de diffusion est donc modélisé comme une RESSOURCE RÉSERVABLE, au
-- même titre qu'une salle : deux sessions diffusées qui l'occupent sur des
-- créneaux qui se recouvrent sont remontées par `programme.detect_conflicts()`
-- (075) avec la gravité « blocking », et `programme.publication_readiness()`
-- interdit de publier le programme tant que le conflit n'est pas arbitré. À
-- l'écriture, rien n'est refusé : l'équipe doit pouvoir poser deux directs au
-- même moment le temps d'en décaler un. Le seul verrou dur se situe plus tard,
-- au moment du direct lui-même, dans live.streams (080).
-- Ce n'est pas une contrainte codée en dur sur l'événement : si l'IFDD
-- ouvre un second canal — une chaîne dédiée à une journée thématique, une
-- diffusion en langue étrangère — il suffit d'ajouter une ligne, et les deux
-- flux peuvent alors coexister sans aucune migration.
-- -----------------------------------------------------------------------------
CREATE TABLE event.broadcast_channels (
    id          uuid        PRIMARY KEY DEFAULT platform.uuid_v7(),
    event_id    uuid        REFERENCES event.events(id) ON DELETE CASCADE,
    code        text        NOT NULL CHECK (code ~ '^[a-z][a-z0-9_-]*$'),
    name        platform.i18n_text NOT NULL,
    provider    text        NOT NULL DEFAULT 'youtube'
                            CHECK (provider IN ('youtube', 'vimeo', 'facebook', 'linkedin', 'dailymotion', 'custom')),
    -- Compte diffuseur (ex. '@ifddoif') : point de départ de la détection
    -- automatique du direct en cours.
    channel_ref text,
    locale      text        REFERENCES reference.locales(code),
    -- Canal retenu par défaut pour toute session marquée comme diffusée.
    -- L'équipe n'a donc rien à saisir pour que la règle « un seul direct »
    -- s'applique : c'est l'oubli qui serait dangereux, pas la saisie.
    is_default  boolean     NOT NULL DEFAULT false,
    is_active   boolean     NOT NULL DEFAULT true,
    created_at  timestamptz NOT NULL DEFAULT now(),
    updated_at  timestamptz NOT NULL DEFAULT now(),
    -- NULLS NOT DISTINCT : les canaux généraux de la plateforme portent
    -- event_id = NULL et doivent malgré tout rester uniques par code.
    CONSTRAINT ux_broadcast_channels_code UNIQUE NULLS NOT DISTINCT (event_id, code)
);

-- Un seul canal par défaut par événement (et un seul pour les diffusions hors
-- événement, portées par la ligne event_id IS NULL).
CREATE UNIQUE INDEX ux_broadcast_channels_default
    ON event.broadcast_channels (COALESCE(event_id, '00000000-0000-0000-0000-000000000000'::uuid))
    WHERE is_default AND is_active;

CREATE INDEX ix_broadcast_channels_event ON event.broadcast_channels (event_id) WHERE is_active;

CREATE TRIGGER tg_broadcast_channels_updated_at
    BEFORE UPDATE ON event.broadcast_channels
    FOR EACH ROW EXECUTE FUNCTION platform.tg_set_updated_at();

COMMENT ON TABLE event.broadcast_channels IS
    'Canal de diffusion en direct, traité comme une ressource réservable : une seule session peut l''occuper à la fois.';

-- -----------------------------------------------------------------------------
-- 5. Appels à propositions
-- -----------------------------------------------------------------------------
CREATE TYPE event.call_status AS ENUM ('draft', 'open', 'closed', 'under_review', 'published', 'cancelled');

CREATE TABLE event.calls_for_proposals (
    id                uuid        PRIMARY KEY DEFAULT platform.uuid_v7(),
    event_id          uuid        NOT NULL REFERENCES event.events(id) ON DELETE CASCADE,
    code              text        NOT NULL CHECK (code ~ '^[a-z][a-z0-9_]*$'),
    title             platform.i18n_text NOT NULL,
    description       platform.i18n_text,
    status            event.call_status NOT NULL DEFAULT 'draft',
    opens_at          timestamptz NOT NULL,
    closes_at         timestamptz NOT NULL,
    -- Prolongation : conservée à part pour garder la trace de l'échéance
    -- initialement annoncée aux organisations.
    extended_until    timestamptz,
    results_expected_at date,

    -- Règles de recevabilité, appliquées à la soumission.
    max_proposals_per_organization smallint CHECK (max_proposals_per_organization IS NULL OR max_proposals_per_organization > 0),
    requires_verified_organization boolean NOT NULL DEFAULT false,
    min_speakers      smallint    NOT NULL DEFAULT 1,
    max_speakers      smallint    NOT NULL DEFAULT 10,
    -- Durée proposée par défaut, et bornes acceptées. Les trois valeurs sont des
    -- règles de la CAMPAGNE, pas du dossier : le pavillon d'une COP tient des
    -- séances d'une heure, un cycle de webinaires peut en vouloir de trois. La
    -- colonne `programme.proposals.duration_minutes` garde sa borne large
    -- (15 à 600) : c'est un garde-fou de données, pas une règle d'appel.
    default_duration_minutes smallint NOT NULL DEFAULT 60,
    min_duration_minutes smallint NOT NULL DEFAULT 45,
    max_duration_minutes smallint NOT NULL DEFAULT 150,
    -- Plage horaire d'accueil du pavillon, en heure LOCALE de l'événement
    -- (`events.timezone`). Une proposition doit commencer après l'ouverture et
    -- se terminer avant la fermeture — c'est la contrainte matérielle d'un stand
    -- ouvert de 9 h à 17 h, que la v1 laissait découvrir au moment de la
    -- planification, une fois les dossiers acceptés.
    daily_start_time  time        NOT NULL DEFAULT '09:00',
    daily_end_time    time        NOT NULL DEFAULT '17:00',
    -- PAS DE FORMATS ACCEPTÉS PROPRES À L'APPEL (retirés le 27/09). Les formats
    -- d'activité se déduisent du mode de participation de l'édition, par
    -- `event.activity_formats()` : le demander une seconde fois sur l'appel
    -- donnait deux réponses à une même question. Les lectures l'exposent sous le
    -- nom `allowed_formats`.
    --
    -- Nombre de revues visé par dossier. Objectif d'avancement affiché au
    -- back-office, JAMAIS un préalable à la décision (arbitré le 16/09) : l'IFDD
    -- retient parfois un dossier de partenaire sans l'évaluer — sur ordre de la
    -- directrice ou du spécialiste de programme. NUL PAR DÉFAUT depuis le 27/09 :
    -- nul = aucun objectif affiché.
    required_reviews  smallint    CHECK (required_reviews >= 0),
    -- La grille de critères pondérés est FACULTATIVE (27/09). Éteinte, elle ne
    -- s'affiche ni au site public ni à l'évaluation, qui se fait alors par la
    -- seule note sur 20 ; les critères déjà saisis sont conservés, pas effacés.
    uses_scoring_grid boolean     NOT NULL DEFAULT true,
    -- Les révisionnistes voient-ils les notes de leurs pairs avant d'avoir posé
    -- la leur ? Faux = évaluation en aveugle, pour éviter l'effet d'ancrage.
    blind_review      boolean     NOT NULL DEFAULT true,

    guidelines_url    platform.url,
    -- « Ce qui se passe après l'envoi », montré au déposant juste avant qu'il
    -- n'envoie. Texte brut, UNE ÉTAPE PAR LIGNE : l'écran en fait une liste.
    -- Rédigé au back-office, parce que le circuit change d'une campagne à
    -- l'autre — nombre d'évaluateurs, accusé de réception, calendrier.
    -- **AUCUN DÉCOMPTE dans le texte par défaut.** Annoncer « deux membres du
    -- comité » suppose que le comité soit tenu dans la plateforme : des
    -- évaluateurs peuvent n'y avoir aucun compte, et le nombre de revues exigées
    -- vaut zéro sur une campagne qui arbitre autrement. Un nombre qui peut
    -- valoir zéro à l'écran n'informe pas, il inquiète (mesuré le 16/09).
    submission_next_steps platform.i18n_text DEFAULT jsonb_build_object(
        'fr', E'Un accusé de réception part à l''adresse de votre compte, avec le numéro de dossier.\nLe comité examine le dossier sur les critères publiés.\nLes résultats vous sont communiqués par courriel dès la fin de l''évaluation.\nLe comité peut demander des compléments : vous recevrez alors un message, et le dossier redeviendra modifiable.',
        'en', E'An acknowledgement is sent to your account address, with your submission number.\nThe committee reviews the submission against the published criteria.\nResults are sent to you by email once the assessment is complete.\nThe committee may ask for additions: you will then receive a message, and the submission will become editable again.'),
    created_by        uuid        CONSTRAINT xmod_fk_calls_creator
                                  REFERENCES identity.people(id) ON DELETE SET NULL,
    created_at        timestamptz NOT NULL DEFAULT now(),
    updated_at        timestamptz NOT NULL DEFAULT now(),

    CONSTRAINT ux_calls_code UNIQUE (event_id, code),
    CONSTRAINT ck_calls_window CHECK (closes_at > opens_at),
    CONSTRAINT ck_calls_extension CHECK (extended_until IS NULL OR extended_until > closes_at),
    CONSTRAINT ck_calls_speakers CHECK (max_speakers >= min_speakers),
    -- La durée par défaut doit être proposable : sans cette vérification, un
    -- appel pourrait offrir d'office une durée que ses propres bornes refusent.
    CONSTRAINT ck_calls_duration_bounds
        CHECK (min_duration_minutes BETWEEN 15 AND 600
               AND max_duration_minutes BETWEEN min_duration_minutes AND 600
               AND default_duration_minutes BETWEEN min_duration_minutes AND max_duration_minutes),
    CONSTRAINT ck_calls_daily_window CHECK (daily_end_time > daily_start_time)
);

-- CARDINALITÉ 0..1 : un événement n'ouvre qu'une seule campagne de soumission.
-- Les appels annulés sont exclus, ce qui permet de repartir après une annulation
-- sans avoir à supprimer l'historique.
CREATE UNIQUE INDEX ux_calls_one_per_event
    ON event.calls_for_proposals (event_id)
    WHERE status <> 'cancelled';

CREATE INDEX ix_calls_event  ON event.calls_for_proposals (event_id, status);
CREATE INDEX ix_calls_open   ON event.calls_for_proposals (closes_at) WHERE status = 'open';

CREATE TRIGGER tg_calls_updated_at
    BEFORE UPDATE ON event.calls_for_proposals
    FOR EACH ROW EXECUTE FUNCTION platform.tg_set_updated_at();

CREATE TRIGGER tg_calls_audit
    AFTER INSERT OR UPDATE OR DELETE ON event.calls_for_proposals
    FOR EACH ROW EXECUTE FUNCTION platform.tg_audit();

COMMENT ON COLUMN event.calls_for_proposals.daily_start_time IS
    'Heure d''ouverture du pavillon, en heure locale de l''événement. Une proposition ne peut pas commencer avant.';
COMMENT ON COLUMN event.calls_for_proposals.daily_end_time IS
    'Heure de fermeture, en heure locale de l''événement. Une proposition doit se TERMINER avant — début + durée comprise.';
COMMENT ON COLUMN event.calls_for_proposals.min_duration_minutes IS
    'Durée minimale acceptée pour une proposition de cet appel. Distincte du CHECK large de programme.proposals.duration_minutes, qui est un garde-fou de données.';
COMMENT ON COLUMN event.calls_for_proposals.submission_next_steps IS
    'Ce qui se passe après l''envoi, affiché à la relecture du formulaire de dépôt. Une étape par ligne. Nul ou vide : le bloc ne s''affiche pas.';
COMMENT ON COLUMN event.calls_for_proposals.uses_scoring_grid IS
    'Grille de critères pondérés en usage. Faux : ni le site public ni l''évaluation ne la montrent, l''évaluation se fait par la note sur 20.';
COMMENT ON COLUMN event.calls_for_proposals.required_reviews IS
    'Nombre de revues visé par dossier : objectif d''avancement, jamais un préalable à la décision. Nul = aucun objectif.';
COMMENT ON COLUMN event.calls_for_proposals.blind_review IS
    'Évaluation en aveugle : un révisionniste ne voit les notes des autres qu''après avoir soumis la sienne.';

-- Échéance effective, prolongation comprise : une seule expression, utilisée
-- partout (interface, contrôle de recevabilité, tâches de clôture).
CREATE OR REPLACE FUNCTION event.effective_deadline(p_call_id uuid)
RETURNS timestamptz
LANGUAGE sql
STABLE
AS $$
    SELECT COALESCE(extended_until, closes_at)
    FROM event.calls_for_proposals WHERE id = p_call_id;
$$;

-- Les formats qu'un déposant peut choisir, selon le mode de l'édition (27/09).
-- Hybride : présentiel OU en ligne — l'activité elle-même n'est pas « hybride ».
-- Présentiel : au moins un représentant sur place ; les autres panélistes
-- peuvent intervenir à distance, sans que l'activité change de format.
CREATE OR REPLACE FUNCTION event.activity_formats(p_mode event.participation_mode)
RETURNS event.participation_mode[]
LANGUAGE sql
IMMUTABLE
AS $$
    SELECT CASE p_mode
        WHEN 'hybrid' THEN ARRAY['in_person', 'online']::event.participation_mode[]
        ELSE ARRAY[p_mode]
    END;
$$;

CREATE OR REPLACE FUNCTION event.is_call_open(p_call_id uuid)
RETURNS boolean
LANGUAGE sql
STABLE
AS $$
    SELECT EXISTS (
        SELECT 1 FROM event.calls_for_proposals c
        WHERE c.id = p_call_id
          AND c.status = 'open'
          AND now() BETWEEN c.opens_at AND COALESCE(c.extended_until, c.closes_at)
    );
$$;

-- -----------------------------------------------------------------------------
-- 6. Grille d'évaluation
--
-- La v1 se contentait d'une note libre sur 20 (`activity_ratings.rating`), sans
-- justification structurée : impossible de savoir pourquoi une proposition
-- l'emportait, ni d'expliquer un refus à l'organisation qui le conteste.
-- Ici, la note est la somme pondérée de critères explicites, définis par appel.
-- -----------------------------------------------------------------------------
CREATE TABLE event.review_criteria (
    id           uuid        PRIMARY KEY DEFAULT platform.uuid_v7(),
    call_id      uuid        NOT NULL REFERENCES event.calls_for_proposals(id) ON DELETE CASCADE,
    code         text        NOT NULL CHECK (code ~ '^[a-z][a-z0-9_]*$'),
    label        platform.i18n_text NOT NULL,
    description  platform.i18n_text,
    max_score    numeric(5,2) NOT NULL DEFAULT 5 CHECK (max_score > 0),
    weight       numeric(5,2) NOT NULL DEFAULT 1 CHECK (weight > 0),
    -- Critère éliminatoire : une note nulle disqualifie la proposition quelle
    -- que soit la moyenne générale.
    is_knockout  boolean     NOT NULL DEFAULT false,
    sort_order   smallint    NOT NULL DEFAULT 0,
    CONSTRAINT ux_review_criteria UNIQUE (call_id, code)
);

CREATE INDEX ix_review_criteria_call ON event.review_criteria (call_id, sort_order);

-- Grille par défaut proposée à la création d'un appel, alignée sur les usages
-- observés à l'IFDD. Modifiable appel par appel.
CREATE OR REPLACE FUNCTION event.seed_default_criteria(p_call_id uuid)
RETURNS void
LANGUAGE sql
AS $$
    INSERT INTO event.review_criteria (call_id, code, label, max_score, weight, is_knockout, sort_order) VALUES
        (p_call_id, 'relevance',    '{"fr":"Pertinence au regard des priorités de l''IFDD","en":"Relevance to IFDD priorities"}', 5, 2.0, true,  10),
        (p_call_id, 'quality',      '{"fr":"Qualité et clarté de la proposition","en":"Quality and clarity of the proposal"}',    5, 1.5, false, 20),
        (p_call_id, 'impact',       '{"fr":"Impact et retombées attendues","en":"Expected impact and outcomes"}',                 5, 1.5, false, 30),
        (p_call_id, 'innovation',   '{"fr":"Caractère innovant","en":"Innovation"}',                                              5, 1.0, false, 40),
        (p_call_id, 'inclusiveness', '{"fr":"Inclusion (genre, jeunesse, sociétés civiles)","en":"Inclusiveness"}',               5, 1.0, false, 50),
        (p_call_id, 'feasibility',  '{"fr":"Faisabilité logistique","en":"Logistical feasibility"}',                              5, 1.0, false, 60)
    ON CONFLICT (call_id, code) DO NOTHING;
$$;

-- Note maximale atteignable sur un appel : sert à normaliser l'affichage
-- (« 17,5 / 20 ») quelle que soit la grille retenue.
CREATE OR REPLACE FUNCTION event.max_weighted_score(p_call_id uuid)
RETURNS numeric
LANGUAGE sql
STABLE
AS $$
    SELECT COALESCE(sum(max_score * weight), 0)
    FROM event.review_criteria WHERE call_id = p_call_id;
$$;

-- -----------------------------------------------------------------------------
-- 7. Comité de sélection
--
-- Qui évalue quel appel. Complète le RBAC : le rôle `reviewer` peut être
-- attribué globalement, cette table dit qui siège effectivement sur cet appel
-- et permet de répartir la charge (voir programme.review_assignments).
-- -----------------------------------------------------------------------------
CREATE TABLE event.call_reviewers (
    call_id     uuid        NOT NULL REFERENCES event.calls_for_proposals(id) ON DELETE CASCADE,
    person_id   uuid        NOT NULL CONSTRAINT xmod_fk_call_reviewers_person
                            REFERENCES identity.people(id) ON DELETE CASCADE,
    is_lead     boolean     NOT NULL DEFAULT false,
    -- Plafond indicatif de propositions confiées à ce membre.
    workload_cap smallint,
    added_at    timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (call_id, person_id)
);

COMMENT ON TABLE event.call_reviewers IS
    'Composition du comité de sélection d''un appel. L''autorisation reste portée par identity.role_assignments (portée event).';

-- -----------------------------------------------------------------------------
-- 8. Déclaration des références vers les organisations
--
-- Permet à org.merge_organizations() de réaffecter automatiquement ce module
-- lors d'une fusion de fiches.
-- -----------------------------------------------------------------------------
INSERT INTO org.organization_references (ref_schema, ref_table, ref_column, strategy) VALUES
    ('event', 'event_series', 'organizer_organization_id', 'reassign')
ON CONFLICT DO NOTHING;

-- Partenaire d'un fil (30/10) : la fusion de « GCF » dans « Fonds vert pour le
-- climat » ne doit pas laisser deux lignes pour le même fil.
INSERT INTO org.organization_references (ref_schema, ref_table, ref_column, strategy, dedupe_on) VALUES
    ('event', 'programme_track_partners', 'organization_id', 'reassign', '{track_id}')
ON CONFLICT DO NOTHING;

-- -----------------------------------------------------------------------------
-- 9. Les éditions publiques, prêtes à afficher
--
-- L'HISTORIQUE DES ÉVÉNEMENTS — passés, en cours et à venir — est un écran à
-- lui seul : la page d'accueil le déroule en frise, la page de programmation
-- s'en sert de sélecteur. Sans cette vue, chaque écran recomposait la même
-- jointure (série, pays, bannière, appel) et calculait l'état temporel à sa
-- façon ; la v1 en est morte, son accueil filtrant sur `upcoming|ongoing` avant
-- de trier sur `completed`, si bien qu'aucun événement passé ne s'y affichait
-- jamais.
--
-- LE CRITÈRE DE PUBLICITÉ EST CELUI DU MODÈLE, pas une convention d'écran : une
-- édition est publique dès lors qu'elle n'est ni un brouillon ni annulée. Une
-- édition ANNONCÉE dont le programme n'est pas encore publié en fait donc
-- partie — sa page existe, elle annonce ses échéances, et c'est précisément là
-- qu'on dépose un dossier. Ne pas confondre avec `programme_published_at`, qui
-- ne dit que la visibilité du PROGRAMME.
--
-- `temporal_state` reprend mot pour mot la sémantique de
-- `programme.v_public_schedule` : deux écrans qui parlent du même temps doivent
-- employer le même vocabulaire, sinon « en cours » finit par ne plus vouloir
-- dire la même chose d'une page à l'autre.
-- -----------------------------------------------------------------------------
CREATE OR REPLACE VIEW event.v_public_editions AS
SELECT
    e.id,
    e.slug,
    e.title,
    e.description,
    e.acronym,
    e.edition_label,
    e.edition_year,
    e.status,
    e.participation_mode,
    e.timezone,
    e.starts_at,
    e.ends_at,
    e.has_pavilion,
    e.programme_published_at,
    e.highlights,

    -- La série situe l'édition dans son cycle : c'est elle, et non une liste de
    -- slugs recopiée dans un composant, qui distingue une COP d'un cycle de
    -- webinaires.
    e.series_id,
    s.kind        AS series_kind,
    s.name        AS series_name,
    s.slug        AS series_slug,

    e.country_id,
    c.iso2        AS country_code,
    c.name        AS country_name,
    e.city,

    -- LES TROIS DÉCLINAISONS, ET NON UNE SEULE RECADRÉE (19/08). Chacune est
    -- téléversée à la main pour un usage précis — 32:9 pour le bandeau, 16:9
    -- pour la carte et le partage, 1:1 pour la liste dense et les réseaux
    -- carrés — et `media.attachable_roles` refuse un fichier qui n'a pas la
    -- forme du rôle. La vue les rend TOUTES LES TROIS plutôt que de choisir :
    -- l'écran sait seul de quelle largeur il dispose, et un repli décidé ici
    -- serait le même pour la fiche pleine largeur et pour une liste de 48 px.
    --
    -- Les trois sont nullables, et c'est le cas courant : une édition sans
    -- image reste publique, chaque écran portant déjà son repli.
    media.attached_image('event', 'events', e.id, 'banner')    AS banner,
    media.attached_image('event', 'events', e.id, 'cover')     AS cover,
    media.attached_image('event', 'events', e.id, 'thumbnail') AS thumbnail,

    CASE
        WHEN now() < e.starts_at                      THEN 'upcoming'
        WHEN now() BETWEEN e.starts_at AND e.ends_at  THEN 'ongoing'
        ELSE 'past'
    END AS temporal_state,

    -- L'APPEL À PROPOSITIONS, EN TROIS COLONNES ET PAS UNE DE PLUS. Une édition
    -- n'en porte qu'un (règle métier n° 5, garantie par ux_calls_one_per_event),
    -- mais son état ne se déduit ni de `has_pavilion` ni de l'existence de la
    -- ligne : un appel peut être en brouillon, clos ou annulé. `is_open` et
    -- l'échéance effective viennent des fonctions du module, pour que la
    -- prolongation s'affiche là où elle a été décidée.
    cfp.id                                AS call_id,
    cfp.status                            AS call_status,
    (cfp.id IS NOT NULL AND event.is_call_open(cfp.id))  AS call_is_open,
    event.effective_deadline(cfp.id)      AS call_deadline,

    -- CE QUE CETTE VUE NE PORTE PAS, ET POURQUOI : le nombre d'activités
    -- publiées. Il rendrait la frise plus parlante, mais `event` se charge AVANT
    -- `programme` et la dépendance va dans l'autre sens — c'est la
    -- programmation qui connaît son édition, jamais l'inverse. Le compte vit
    -- donc dans `programme.v_edition_stats` (075), et l'API joint les deux en
    -- une requête.
    reference.terms_of('event', 'events', e.id, 'activity_theme')    AS theme_codes,
    reference.term_badges('event', 'events', e.id, 'activity_theme') AS themes
FROM event.events e
-- LEFT JOIN et non INNER : `series_id` est nullable, et une jointure stricte
-- ferait disparaître les rendez-vous hors série de tout historique.
LEFT JOIN event.event_series s  ON s.id = e.series_id
LEFT JOIN reference.countries c ON c.id = e.country_id
LEFT JOIN event.calls_for_proposals cfp
       ON cfp.event_id = e.id AND cfp.status <> 'cancelled'
WHERE e.status NOT IN ('draft', 'cancelled');

COMMENT ON VIEW event.v_public_editions IS
    'Les éditions publiques prêtes à l''affichage : série, pays, les trois déclinaisons d''image (32:9, 16:9, 1:1), état temporel et appel à propositions. Trier par starts_at.';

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
CREATE TABLE event.webinar_settings (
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

CREATE TRIGGER tg_webinar_settings_updated_at
    BEFORE UPDATE ON event.webinar_settings
    FOR EACH ROW EXECUTE FUNCTION platform.tg_set_updated_at();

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
CREATE TABLE event.webinar_date_exceptions (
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
CREATE TABLE event.webinar_partners (
    event_id        uuid        NOT NULL REFERENCES event.webinar_settings(event_id) ON DELETE CASCADE,
    organization_id uuid        NOT NULL CONSTRAINT xmod_fk_webinar_partners_org
                                REFERENCES org.organizations(id) ON DELETE RESTRICT,
    role_term_id    uuid        NOT NULL REFERENCES reference.taxonomy_terms(id) ON DELETE RESTRICT,
    sort_order      smallint    NOT NULL DEFAULT 0,
    added_at        timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (event_id, organization_id)
);

CREATE INDEX ix_webinar_partners_org ON event.webinar_partners (organization_id);

COMMENT ON TABLE event.webinar_partners IS
    'Partenaires par défaut d''un cycle de webinaires (« Avec »), recopiés sur chaque séance créée. Une organisation au plus une fois par cycle.';

-- Garde de rôle partagée avec les partenaires d'un fil : même colonne, même vocabulaire.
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
