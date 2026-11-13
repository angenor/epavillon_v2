-- =============================================================================
-- ePavillon v2 — 020_reference.sql
-- Référentiels partagés : locales, pays et espace francophone, taxonomies.
--
-- Dépend de : 000_bootstrap.sql, 010_platform.sql
--
-- DÉCISION STRUCTURANTE — sortie des ENUM PostgreSQL
-- La v1 encodait les thématiques, catégories et secteurs en types ENUM
-- (`activity_theme` comptait 15 valeurs). Conséquences : ajouter un thème pour
-- la COP31 imposait une migration DDL, on ne pouvait ni renommer, ni retirer,
-- ni traduire, ni ordonner une valeur, et le libellé affiché vivait dans les
-- fichiers i18n du frontend.
-- Ici, les taxonomies ouvertes deviennent des données (reference.taxonomy_terms)
-- administrables depuis le back-office. Les ENUM restent réservés aux machines
-- à états fermées (statuts de workflow) : leur liste engage le code métier.
-- =============================================================================

-- -----------------------------------------------------------------------------
-- 1. Locales
-- -----------------------------------------------------------------------------
CREATE TABLE reference.locales (
    code         text        PRIMARY KEY CHECK (code ~ '^[a-z]{2}(-[A-Z]{2})?$'),
    native_label text        NOT NULL,
    english_label text       NOT NULL,
    is_default   boolean     NOT NULL DEFAULT false,
    is_active    boolean     NOT NULL DEFAULT true,
    sort_order   smallint    NOT NULL DEFAULT 0,
    -- Configuration du dictionnaire de recherche plein texte associé.
    text_search_config regconfig NOT NULL DEFAULT 'simple'
);

-- Une seule locale par défaut, garantie par index unique partiel.
CREATE UNIQUE INDEX ux_locales_single_default ON reference.locales ((true)) WHERE is_default;

INSERT INTO reference.locales (code, native_label, english_label, is_default, sort_order, text_search_config) VALUES
    ('fr', 'Français', 'French',  true,  1, 'french'),
    ('en', 'English',  'English', false, 2, 'english')
ON CONFLICT (code) DO NOTHING;

COMMENT ON TABLE reference.locales IS
    'Langues supportées par la plateforme. Ajouter une locale ne nécessite aucune migration de schéma.';

-- -----------------------------------------------------------------------------
-- 2. Pays et espace francophone
--
-- Ajout par rapport à la v1 : le statut au sein de l'OIF. C'est une donnée
-- structurante pour l'IFDD (priorisation des propositions, quotas de
-- participation, statistiques par collège) qui était jusqu'ici traitée à la
-- main dans des fichiers Excel.
-- -----------------------------------------------------------------------------
CREATE TYPE reference.oif_membership AS ENUM ('member', 'associate', 'observer', 'none');

CREATE TABLE reference.countries (
    id             uuid        PRIMARY KEY DEFAULT platform.uuid_v7(),
    iso2           char(2)     NOT NULL UNIQUE,
    iso3           char(3)     NOT NULL UNIQUE,
    numeric_code   char(3),
    name           platform.i18n_text NOT NULL,
    official_name  platform.i18n_text,
    -- Nom canonique pour la recherche floue (« côte d'ivoire » = « cote divoire »).
    name_normalized text GENERATED ALWAYS AS (platform.normalize_label(name ->> 'fr')) STORED,
    region_code    text,               -- ex. 'africa-west', 'europe', 'caribbean'
    continent      text        CHECK (continent IN ('africa','europe','asia','oceania','north_america','south_america','antarctica')),
    oif_status     reference.oif_membership NOT NULL DEFAULT 'none',
    default_timezone platform.timezone_name,
    calling_code   text,
    flag_emoji     text,
    is_active      boolean     NOT NULL DEFAULT true,
    created_at     timestamptz NOT NULL DEFAULT now(),
    updated_at     timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX ix_countries_name_trgm ON reference.countries USING gin (name_normalized gin_trgm_ops);
CREATE INDEX ix_countries_oif        ON reference.countries (oif_status) WHERE is_active;

CREATE TRIGGER tg_countries_updated_at
    BEFORE UPDATE ON reference.countries
    FOR EACH ROW EXECUTE FUNCTION platform.tg_set_updated_at();

COMMENT ON COLUMN reference.countries.oif_status IS
    'Statut au sein de l''Organisation internationale de la Francophonie : membre, membre associé, observateur.';

-- -----------------------------------------------------------------------------
-- 3. Taxonomies administrables
--
-- Un vocabulaire = une ligne dans `taxonomies` ; ses valeurs = des lignes dans
-- `taxonomy_terms`, éventuellement hiérarchiques (un thème « Adaptation » peut
-- porter des sous-thèmes). Chaque terme est traduit, ordonné, activable, et
-- conserve son code stable : le frontend et les exports statistiques
-- s'appuient sur `code`, jamais sur le libellé.
-- -----------------------------------------------------------------------------
CREATE TABLE reference.taxonomies (
    code            text        PRIMARY KEY CHECK (code ~ '^[a-z][a-z0-9_]*$'),
    label           platform.i18n_text NOT NULL,
    description     platform.i18n_text,
    -- Un terme peut-il être choisi plusieurs fois sur une même entité ?
    is_multi_select boolean     NOT NULL DEFAULT true,
    is_hierarchical boolean     NOT NULL DEFAULT false,
    -- Verrouillage : certaines taxonomies (ex. types d'organisation) pilotent
    -- des règles métier ; leurs codes ne doivent pas être modifiés librement.
    is_system       boolean     NOT NULL DEFAULT false,
    created_at      timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE reference.taxonomy_terms (
    id             uuid        PRIMARY KEY DEFAULT platform.uuid_v7(),
    taxonomy_code  text        NOT NULL REFERENCES reference.taxonomies(code) ON DELETE RESTRICT,
    parent_id      uuid        REFERENCES reference.taxonomy_terms(id) ON DELETE RESTRICT,
    code           text        NOT NULL CHECK (code ~ '^[a-z][a-z0-9_]*$'),
    label          platform.i18n_text NOT NULL,
    description    platform.i18n_text,
    -- Identité visuelle du terme (pastilles du calendrier, filtres) : évite de
    -- disséminer des `switch` de couleurs dans le frontend.
    color_hex      text        CHECK (color_hex ~ '^#[0-9a-fA-F]{6}$'),
    icon           text,
    sort_order     smallint    NOT NULL DEFAULT 0,
    is_active      boolean     NOT NULL DEFAULT true,
    -- Terme remplacé : on ne supprime jamais un terme utilisé historiquement,
    -- on le déprécie et on pointe vers son successeur.
    superseded_by  uuid        REFERENCES reference.taxonomy_terms(id) ON DELETE SET NULL,
    metadata       jsonb       NOT NULL DEFAULT '{}'::jsonb,
    created_at     timestamptz NOT NULL DEFAULT now(),
    updated_at     timestamptz NOT NULL DEFAULT now(),
    CONSTRAINT ux_taxonomy_terms_code UNIQUE (taxonomy_code, code),
    CONSTRAINT ck_taxonomy_terms_not_self CHECK (parent_id IS DISTINCT FROM id)
);

CREATE INDEX ix_taxonomy_terms_taxonomy ON reference.taxonomy_terms (taxonomy_code, sort_order) WHERE is_active;
CREATE INDEX ix_taxonomy_terms_parent   ON reference.taxonomy_terms (parent_id) WHERE parent_id IS NOT NULL;

CREATE TRIGGER tg_taxonomy_terms_updated_at
    BEFORE UPDATE ON reference.taxonomy_terms
    FOR EACH ROW EXECUTE FUNCTION platform.tg_set_updated_at();

-- Un terme doit appartenir à la même taxonomie que son parent.
CREATE OR REPLACE FUNCTION reference.tg_taxonomy_term_check_parent()
RETURNS trigger
LANGUAGE plpgsql
AS $$
DECLARE
    v_parent_taxonomy text;
BEGIN
    IF NEW.parent_id IS NULL THEN
        RETURN NEW;
    END IF;

    SELECT taxonomy_code INTO v_parent_taxonomy
    FROM reference.taxonomy_terms WHERE id = NEW.parent_id;

    IF v_parent_taxonomy IS DISTINCT FROM NEW.taxonomy_code THEN
        RAISE EXCEPTION 'Le terme parent appartient à la taxonomie % et non %',
            v_parent_taxonomy, NEW.taxonomy_code
            USING ERRCODE = 'integrity_constraint_violation';
    END IF;
    RETURN NEW;
END;
$$;

CREATE TRIGGER tg_taxonomy_terms_check_parent
    BEFORE INSERT OR UPDATE OF parent_id, taxonomy_code ON reference.taxonomy_terms
    FOR EACH ROW EXECUTE FUNCTION reference.tg_taxonomy_term_check_parent();

COMMENT ON TABLE reference.taxonomy_terms IS
    'Valeurs des vocabulaires métier (thèmes, catégories, secteurs...). Remplace les ENUM de la v1.';

-- -----------------------------------------------------------------------------
-- 4. Rattachement générique d'une entité à des termes
--
-- Une seule table pour « cette proposition traite d'adaptation et de finance »,
-- « cet article relève de la biodiversité », « cette formation cible
-- l'agriculture ». Les modules n'ont plus à créer leur propre table de liaison
-- ni à empiler des colonnes tableau (`main_themes activity_theme[]` en v1, qui
-- n'offrait aucune intégrité référentielle).
--
-- Le lien vers l'entité porteuse est volontairement souple (schéma + table +
-- id) : c'est le prix à payer pour rester transversal aux modules sans créer de
-- dépendances croisées. Le nettoyage est assuré par platform.purge_term_links().
-- -----------------------------------------------------------------------------
CREATE TABLE reference.entity_terms (
    entity_schema text     NOT NULL,
    entity_table  text     NOT NULL,
    entity_id     uuid     NOT NULL,
    term_id       uuid     NOT NULL REFERENCES reference.taxonomy_terms(id) ON DELETE RESTRICT,
    -- Rôle du rattachement : distingue « thème principal » de « thème secondaire »
    -- sur la même taxonomie.
    role          text     NOT NULL DEFAULT 'primary',
    sort_order    smallint NOT NULL DEFAULT 0,
    created_at    timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (entity_schema, entity_table, entity_id, term_id, role)
);

CREATE INDEX ix_entity_terms_term ON reference.entity_terms (term_id, entity_schema, entity_table);

COMMENT ON TABLE reference.entity_terms IS
    'Rattachement N-N entre une entité de n''importe quel module et des termes de taxonomie.';

-- Aide à la lecture : agrège les termes d'une entité sous forme de tableau de codes.
CREATE OR REPLACE FUNCTION reference.terms_of(
    p_schema text, p_table text, p_entity_id uuid, p_taxonomy text DEFAULT NULL
)
RETURNS text[]
LANGUAGE sql
STABLE
AS $$
    SELECT COALESCE(array_agg(t.code ORDER BY et.sort_order, t.sort_order), '{}')
    FROM reference.entity_terms et
    JOIN reference.taxonomy_terms t ON t.id = et.term_id
    WHERE et.entity_schema = p_schema
      AND et.entity_table = p_table
      AND et.entity_id = p_entity_id
      AND (p_taxonomy IS NULL OR t.taxonomy_code = p_taxonomy);
$$;

-- La même chose, PRÊTE À AFFICHER : code, libellé traduit, couleur, icône.
--
-- POURQUOI DEUX FONCTIONS PLUTÔT QU'UNE. `terms_of()` sert à FILTRER — un tableau
-- de codes se compare avec les opérateurs de tableau (`&&`, `@>`) et s'indexe ;
-- un jsonb ne le fait pas aussi bien. `term_badges()` sert à AFFICHER : une
-- pastille thématique a besoin de son libellé et de sa couleur, tous deux en
-- base et modifiables au back-office. Une vue qui n'exposerait que les codes
-- obligerait chaque écran à recharger la taxonomie et à refaire la
-- correspondance lui-même — c'est-à-dire à réécrire dans le frontend ce que la
-- v1 y avait figé, défaut n° 1 de cette version.
--
-- Fonction plutôt que jointure latérale recopiée dans chaque vue, pour la même
-- raison que `media.attached_image()` : le rattachement est polymorphe, et trois
-- vues qui le déroulent à la main sont trois occasions de diverger.
-- Rend '[]' — jamais NULL — quand l'entité ne porte aucun terme : la boucle
-- d'affichage n'a alors aucune garde à écrire.
CREATE OR REPLACE FUNCTION reference.term_badges(
    p_schema text, p_table text, p_entity_id uuid, p_taxonomy text DEFAULT NULL
)
RETURNS jsonb
LANGUAGE sql
STABLE
AS $$
    SELECT COALESCE(
        jsonb_agg(
            jsonb_build_object(
                'code',  t.code,
                'label', t.label,
                'color', t.color_hex,
                'icon',  t.icon
            )
            ORDER BY et.sort_order, t.sort_order
        ),
        '[]'::jsonb
    )
    FROM reference.entity_terms et
    JOIN reference.taxonomy_terms t ON t.id = et.term_id
    WHERE et.entity_schema = p_schema
      AND et.entity_table = p_table
      AND et.entity_id = p_entity_id
      AND t.is_active
      AND (p_taxonomy IS NULL OR t.taxonomy_code = p_taxonomy);
$$;

COMMENT ON FUNCTION reference.term_badges(text, text, uuid, text) IS
    'Termes d''une entité prêts à afficher (code, libellé, couleur, icône). Pour filtrer, utiliser reference.terms_of().';

-- -----------------------------------------------------------------------------
-- 5. Amorçage des vocabulaires
--
-- Les codes reprennent ceux de la v1 afin que la reprise de données soit une
-- simple correspondance, sans réécriture des contenus existants.
-- -----------------------------------------------------------------------------
INSERT INTO reference.taxonomies (code, label, description, is_multi_select, is_hierarchical, is_system) VALUES
    ('activity_theme',    '{"fr":"Thématiques","en":"Themes"}',                    '{"fr":"Thématiques traitées par une activité ou une publication","en":"Themes covered by an activity or a publication"}', true,  true,  false),
    ('activity_category', '{"fr":"Catégories d''activité","en":"Activity categories"}', '{"fr":"Nature de l''activité proposée","en":"Nature of the proposed activity"}', true,  false, false),
    ('organization_type', '{"fr":"Types d''organisation","en":"Organization types"}',   '{"fr":"Nature juridique de l''organisation","en":"Legal nature of the organization"}', false, false, true),
    ('application_sector','{"fr":"Secteurs d''application","en":"Application sectors"}','{"fr":"Secteur économique visé","en":"Targeted economic sector"}', true,  false, false),
    ('document_type',     '{"fr":"Types de document","en":"Document types"}',           NULL, false, false, true),
    ('negotiation_track', '{"fr":"Filières de négociation","en":"Negotiation tracks"}',  '{"fr":"Convention de rattachement : climat, biodiversité, désertification","en":"Related convention"}', false, false, true),
    ('referral_source',   '{"fr":"Canaux d''acquisition","en":"Referral sources"}',      '{"fr":"Comment le participant a connu l''activité","en":"How the attendee heard about the activity"}', false, false, false),
    ('media_license',     '{"fr":"Licences des médias","en":"Media licences"}',          '{"fr":"Conditions de réutilisation d''un fichier téléversé","en":"Reuse terms of an uploaded file"}', false, false, true),
    -- Réseaux de négociation : l'appartenance vient du code d'invitation
    -- utilisé, jamais d'une case « genre » sur l'identité (ADR-007).
    ('negotiation_network','{"fr":"Réseaux de négociation","en":"Negotiation networks"}', '{"fr":"Réseaux auxquels un code d''invitation peut donner l''appartenance","en":"Networks a invitation code may grant membership to"}', false, false, true),
    -- Thématiques de négociation : ce qu'une personne SUIT en salle, pas ce que
    -- le Pavillon programme. `activity_theme` classe les activités et les
    -- publications de l'ePavillon ; les mêler ferait voir « Élevage durable »
    -- à une négociatrice et « Article 6 » dans les filtres du site. Cinq codes
    -- coexistent avec un homonyme sous `activity_theme` : la clé est
    -- (taxonomy_code, code), et c'est voulu. is_system : le vocabulaire commande
    -- les alertes de Guide Négo, aucun écran ne le modifie.
    ('negotiation_theme',  '{"fr":"Thématiques de négociation","en":"Negotiation themes"}', '{"fr":"Filières suivies par une négociatrice ou un négociateur : adaptation, finance, genre…","en":"Tracks followed by a negotiator: adaptation, finance, gender…"}', true, false, true),
    -- Rubriques de la FAQ et familles du lexique de Guide Négo (étape 2).
    -- is_system : l'application les désigne par leur code, et la rubrique porte
    -- le nom de son pictogramme dans `icon`.
    ('faq_section',        '{"fr":"Rubriques de la FAQ","en":"FAQ sections"}', '{"fr":"Rubriques de la FAQ de Guide Négo","en":"Guide Négo FAQ sections"}', false, false, true),
    ('glossary_family',    '{"fr":"Familles du lexique","en":"Glossary families"}', '{"fr":"Filtres du lexique de Guide Négo : réunions, textes, thématiques","en":"Guide Négo glossary filters: meetings, texts, themes"}', false, false, true)
ON CONFLICT (code) DO NOTHING;

INSERT INTO reference.taxonomy_terms (taxonomy_code, code, label, sort_order) VALUES
    -- Thématiques (reprise fidèle de l'ENUM activity_theme v1)
    ('activity_theme', 'mitigation',                        '{"fr":"Atténuation","en":"Mitigation"}', 10),
    ('activity_theme', 'adaptation',                        '{"fr":"Adaptation","en":"Adaptation"}', 20),
    ('activity_theme', 'climate_ambition_ndc',              '{"fr":"Ambition climatique et CDN","en":"Climate ambition and NDCs"}', 30),
    ('activity_theme', 'loss_and_damage',                   '{"fr":"Pertes et préjudices","en":"Loss and damage"}', 40),
    ('activity_theme', 'water_fisheries',                   '{"fr":"Eau et pêche","en":"Water and fisheries"}', 50),
    ('activity_theme', 'renewable_energy_land',             '{"fr":"Énergies renouvelables et territoires","en":"Renewable energy and land"}', 60),
    ('activity_theme', 'health_solidarity',                 '{"fr":"Santé et solidarité","en":"Health and solidarity"}', 70),
    ('activity_theme', 'industry_transition_and_technology','{"fr":"Transition industrielle et technologie","en":"Industrial transition and technology"}', 80),
    ('activity_theme', 'transport_urbanization',            '{"fr":"Transport et urbanisation","en":"Transport and urbanization"}', 90),
    ('activity_theme', 'climate_justice_indigenous',        '{"fr":"Justice climatique et peuples autochtones","en":"Climate justice and indigenous peoples"}', 100),
    ('activity_theme', 'agriculture_food',                  '{"fr":"Agriculture et alimentation","en":"Agriculture and food"}', 110),
    ('activity_theme', 'sustainable_livestock',             '{"fr":"Élevage durable","en":"Sustainable livestock"}', 120),
    ('activity_theme', 'climate_finance',                   '{"fr":"Finance climatique","en":"Climate finance"}', 130),
    ('activity_theme', 'gender',                            '{"fr":"Genre","en":"Gender"}', 140),
    ('activity_theme', 'transparency',                      '{"fr":"Transparence","en":"Transparency"}', 150),
    ('activity_theme', 'biodiversity',                      '{"fr":"Biodiversité","en":"Biodiversity"}', 160),
    ('activity_theme', 'desertification',                   '{"fr":"Désertification","en":"Desertification"}', 170),

    -- Catégories d'activité
    ('activity_category', 'capacity_building',       '{"fr":"Renforcement de capacités","en":"Capacity building"}', 10),
    ('activity_category', 'results_sharing',         '{"fr":"Partage de résultats","en":"Results sharing"}', 20),
    ('activity_category', 'technological_innovation','{"fr":"Innovation technologique","en":"Technological innovation"}', 30),
    ('activity_category', 'field_project',           '{"fr":"Projet de terrain","en":"Field project"}', 40),
    ('activity_category', 'best_practices',          '{"fr":"Bonnes pratiques","en":"Best practices"}', 50),
    ('activity_category', 'awareness',               '{"fr":"Sensibilisation","en":"Awareness"}', 60),
    ('activity_category', 'concertation',            '{"fr":"Concertation","en":"Consultation"}', 70),

    -- Types d'organisation
    ('organization_type', 'public_national_institution', '{"fr":"Institution publique nationale","en":"National public institution"}', 10),
    ('organization_type', 'international_organization',  '{"fr":"Organisation internationale","en":"International organization"}', 20),
    ('organization_type', 'regional_organization',       '{"fr":"Organisation régionale","en":"Regional organization"}', 30),
    ('organization_type', 'ngo_association',             '{"fr":"ONG / Association","en":"NGO / Association"}', 40),
    ('organization_type', 'private_sector',              '{"fr":"Secteur privé","en":"Private sector"}', 50),
    ('organization_type', 'academic_research',           '{"fr":"Université / Recherche","en":"Academia / Research"}', 60),
    ('organization_type', 'media',                       '{"fr":"Média","en":"Media"}', 70),

    -- Secteurs d'application
    ('application_sector', 'agriculture', '{"fr":"Agriculture","en":"Agriculture"}', 10),
    ('application_sector', 'livestock',   '{"fr":"Élevage","en":"Livestock"}', 20),
    ('application_sector', 'industry',    '{"fr":"Industrie","en":"Industry"}', 30),
    ('application_sector', 'energy',      '{"fr":"Énergie","en":"Energy"}', 40),
    ('application_sector', 'other',       '{"fr":"Autre","en":"Other"}', 90),

    -- Filières de négociation (ex-ENUM session_category_v2)
    ('negotiation_track', 'climate',         '{"fr":"Climat (CCNUCC)","en":"Climate (UNFCCC)"}', 10),
    ('negotiation_track', 'biodiversity',    '{"fr":"Biodiversité (CDB)","en":"Biodiversity (CBD)"}', 20),
    ('negotiation_track', 'desertification', '{"fr":"Désertification (CNULCD)","en":"Desertification (UNCCD)"}', 30),

    -- Types de document
    ('document_type', 'negotiation_guide',   '{"fr":"Guide","en":"Guide"}', 10),
    ('document_type', 'summary',             '{"fr":"Résumé","en":"Summary"}', 15),
    ('document_type', 'technical_note',      '{"fr":"Note technique","en":"Technical note"}', 20),
    ('document_type', 'bulletin',            '{"fr":"Bulletin","en":"Bulletin"}', 25),
    ('document_type', 'relevant_document',   '{"fr":"Document de référence","en":"Reference document"}', 30),
    ('document_type', 'presentation',        '{"fr":"Présentation","en":"Presentation"}', 40),
    ('document_type', 'report',              '{"fr":"Rapport","en":"Report"}', 50),
    ('document_type', 'other',               '{"fr":"Autre","en":"Other"}', 90),

    -- Canaux d'acquisition (généralisation de la feature 006 de la v1)
    ('referral_source', 'ifdd_website',      '{"fr":"Site web de l''IFDD","en":"IFDD website"}', 10),
    ('referral_source', 'ifdd_linkedin',     '{"fr":"LinkedIn de l''IFDD","en":"IFDD LinkedIn"}', 20),
    ('referral_source', 'ifdd_facebook',     '{"fr":"Facebook de l''IFDD","en":"IFDD Facebook"}', 30),
    ('referral_source', 'ifdd_x',            '{"fr":"X (Twitter) de l''IFDD","en":"IFDD X (Twitter)"}', 40),
    ('referral_source', 'email_newsletter',  '{"fr":"Infolettre","en":"Newsletter"}', 50),
    ('referral_source', 'word_of_mouth',     '{"fr":"Bouche-à-oreille","en":"Word of mouth"}', 60),
    ('referral_source', 'other',             '{"fr":"Autre","en":"Other"}', 90),

    -- Licences des médias : condition de réutilisation d'un fichier téléversé.
    -- Renseignée à l'import, elle évite d'avoir à retrouver après coup si une
    -- photo de COP peut être republiée par un partenaire.
    ('media_license', 'all_rights_reserved', '{"fr":"Tous droits réservés","en":"All rights reserved"}', 10),
    ('media_license', 'cc_by',               '{"fr":"CC BY","en":"CC BY"}', 20),
    ('media_license', 'cc_by_sa',            '{"fr":"CC BY-SA","en":"CC BY-SA"}', 30),
    ('media_license', 'cc_by_nc',            '{"fr":"CC BY-NC","en":"CC BY-NC"}', 40),
    ('media_license', 'cc_by_nc_sa',         '{"fr":"CC BY-NC-SA","en":"CC BY-NC-SA"}', 50),
    ('media_license', 'public_domain',       '{"fr":"Domaine public","en":"Public domain"}', 60),
    ('media_license', 'ifdd_internal',       '{"fr":"Usage interne IFDD","en":"IFDD internal use"}', 70),

    -- Réseaux de négociation
    ('negotiation_network', 'women_negotiators', '{"fr":"Réseau des négociatrices francophones","en":"Francophone women negotiators network"}', 10),

    -- Thématiques de négociation, dans l'ordre de la maquette de Guide Négo
    ('negotiation_theme', 'adaptation',      '{"fr":"Adaptation","en":"Adaptation"}', 10),
    ('negotiation_theme', 'mitigation',      '{"fr":"Atténuation","en":"Mitigation"}', 20),
    ('negotiation_theme', 'finance',         '{"fr":"Finance","en":"Finance"}', 30),
    ('negotiation_theme', 'loss_and_damage', '{"fr":"Pertes et préjudices","en":"Loss and damage"}', 40),
    ('negotiation_theme', 'article_6',       '{"fr":"Article 6","en":"Article 6"}', 50),
    ('negotiation_theme', 'transparency',    '{"fr":"Transparence","en":"Transparency"}', 60),
    ('negotiation_theme', 'gender',          '{"fr":"Genre","en":"Gender"}', 70),
    ('negotiation_theme', 'just_transition', '{"fr":"Transition juste","en":"Just transition"}', 80),
    ('negotiation_theme', 'agriculture',     '{"fr":"Agriculture","en":"Agriculture"}', 90),
    ('negotiation_theme', 'technology',      '{"fr":"Technologie","en":"Technology"}', 100)
ON CONFLICT (taxonomy_code, code) DO NOTHING;

-- Couleurs des thématiques (30/09). La programmation publique les porte : pastille
-- du filtre, aplat d'une activité dans la semaine, carrés de la bande des jours.
-- Sans elles, tout s'affichait en gris. Distinctes deux à deux, et à l'écart du
-- rouge (le direct) : ce sont des données — une couleur changée en base l'emporte,
-- d'où `color_hex IS NULL`, et la migration de production fait de même.
UPDATE reference.taxonomy_terms AS t
SET color_hex = v.color_hex
FROM (VALUES
    ('mitigation', '#00A1E4'),
    ('adaptation', '#F28C28'),
    ('climate_ambition_ndc', '#5B6CD9'),
    ('loss_and_damage', '#A8456B'),
    ('water_fisheries', '#14A3A3'),
    ('renewable_energy_land', '#E3B51B'),
    ('health_solidarity', '#F2A07B'),
    ('industry_transition_and_technology', '#7A8795'),
    ('transport_urbanization', '#9C7BD6'),
    ('climate_justice_indigenous', '#A0522D'),
    ('agriculture_food', '#A3B82C'),
    ('sustainable_livestock', '#8B6B3E'),
    ('climate_finance', '#2E8B57'),
    ('gender', '#D85FA8'),
    ('transparency', '#4A90A4'),
    ('biodiversity', '#57A639'),
    ('desertification', '#C8A165')
) AS v(code, color_hex)
WHERE t.taxonomy_code = 'activity_theme'
  AND t.code = v.code
  AND t.color_hex IS NULL;

-- Rubriques de la FAQ de Guide Négo, dans l'ordre de la maquette. `icon` nomme un
-- pictogramme de l'application (frontend/app/utils/guide-nego/pictogrammes.ts).
INSERT INTO reference.taxonomy_terms (taxonomy_code, code, label, icon, sort_order) VALUES
    ('faq_section',     'first_cop',          '{"fr":"Ma première COP","en":"My first COP"}',                  'star', 10),
    ('faq_section',     'process',            '{"fr":"Le processus","en":"The process"}',                      'toc',  20),
    ('faq_section',     'negotiating_groups', '{"fr":"Les groupes de négociation","en":"Negotiating groups"}', 'user', 30),
    ('faq_section',     'on_site',            '{"fr":"Sur place","en":"On site"}',                             'pin',  40),
    ('glossary_family', 'meetings',           '{"fr":"Réunions","en":"Meetings"}',                             NULL,   10),
    ('glossary_family', 'texts',              '{"fr":"Textes","en":"Texts"}',                                  NULL,   20),
    ('glossary_family', 'themes',             '{"fr":"Thématiques","en":"Themes"}',                            NULL,   30)
ON CONFLICT (taxonomy_code, code) DO NOTHING;

-- -----------------------------------------------------------------------------
-- 5 bis. Guide Négo — les sessions de négociation (étape 3a)
--
-- Deux vocabulaires lus par l'import de la source officielle
-- (specs/014-guide-nego-sessions-agenda, R4). Le tri et le rattachement des
-- réunions de la CCNUCC se font par leur `metadata`, jamais par une liste
-- écrite dans le code :
--
--   negotiation_meeting_type
--     source_categories    catégories de la source (`typeofevent`, lues dans le
--                          calendrier de la COP30) qui admettent ce type. Une
--                          réunion dont la catégorie n'est admise par aucun type
--                          est écartée : événements parallèles, conférences de
--                          presse, la plupart des événements de la présidence.
--     denominations        fragments de titre qui désignent ce type.
--     requires_title_match le type n'admet que les titres qui le nomment, même
--                          dans une catégorie qui l'accepte.
--     default_for          catégories dont c'est le type quand aucun titre ne
--                          nomme un autre type.
--   negotiation_group
--     denominations        noms et sigles sous lesquels la source nomme le
--                          groupe, relevés dans les titres réels (COP29, COP30).
--
-- Chaînes comparées après normalisation — minuscules, sans accents ni
-- ponctuation — et EN MOTS ENTIERS : « EIG » est dans « Sovereign » et « LDC »
-- dans « LLDCs », qui ne sont ni l'un ni l'autre. L'ordre de `sort_order` est
-- aussi l'ordre de résolution des types : le plus précis d'abord (« informal
-- informal consultations » contient « informal consultations »).
--
-- `label.en` des types est le terme passé au lexique. Libellés fr/en : des
-- données, jamais un fichier i18n. is_system : aucun écran ne les modifie.
-- -----------------------------------------------------------------------------
INSERT INTO reference.taxonomies (code, label, description, is_multi_select, is_hierarchical, is_system) VALUES
    ('negotiation_meeting_type', '{"fr":"Types de réunion de négociation","en":"Negotiation meeting types"}', '{"fr":"Nature d''une session officielle : plénière, groupe de contact, consultations informelles…","en":"Nature of an official session: plenary, contact group, informal consultations…"}', false, false, true),
    ('negotiation_group',        '{"fr":"Groupes de négociation","en":"Negotiating groups"}',             '{"fr":"Groupes de Parties qui se coordonnent pendant une COP : Groupe africain, PMA, G77 et Chine…","en":"Party groupings that coordinate during a COP: African Group, LDCs, G77 and China…"}', true, false, true)
ON CONFLICT (code) DO NOTHING;

INSERT INTO reference.taxonomy_terms (taxonomy_code, code, label, description, sort_order, metadata) VALUES
    ('negotiation_meeting_type', 'plenary', '{"fr":"Plénière","en":"Plenary"}', NULL, 10,
     '{"source_categories":["Plenary"],"denominations":["plenary","plenaries"],"requires_title_match":false,"default_for":["Plenary"]}'),
    ('negotiation_meeting_type', 'heads_of_delegation', '{"fr":"Chefs de délégation","en":"Heads of delegation"}', NULL, 20,
     '{"source_categories":["Negotiations"],"denominations":["hods","hod","heads of delegation","head of delegation"],"requires_title_match":false,"default_for":[]}'),
    ('negotiation_meeting_type', 'presidency_consultation', '{"fr":"Consultation de la présidence","en":"Presidency consultation"}', NULL, 30,
     '{"source_categories":["Negotiations","Presidency event"],"denominations":["presidency consultation","presidency consultations"],"requires_title_match":true,"default_for":[]}'),
    ('negotiation_meeting_type', 'informal_informals', '{"fr":"Aparté","en":"Informal informals"}', NULL, 40,
     '{"source_categories":["Negotiations"],"denominations":["informal informal","informal informals","informal-informal","informal-informals"],"requires_title_match":false,"default_for":[]}'),
    ('negotiation_meeting_type', 'informal_consultations', '{"fr":"Consultations informelles","en":"Informal consultations"}', NULL, 50,
     '{"source_categories":["Negotiations"],"denominations":["informal consultation","informal consultations"],"requires_title_match":false,"default_for":[]}'),
    ('negotiation_meeting_type', 'contact_group', '{"fr":"Groupe de contact","en":"Contact group"}', NULL, 60,
     '{"source_categories":["Negotiations"],"denominations":["contact group","contact groups"],"requires_title_match":false,"default_for":[]}'),
    ('negotiation_meeting_type', 'mandated_event', '{"fr":"Événement mandaté","en":"Mandated event"}', NULL, 70,
     '{"source_categories":["Mandated events"],"denominations":["mandated event","mandated events"],"requires_title_match":false,"default_for":["Mandated events"]}'),
    ('negotiation_meeting_type', 'group_coordination', '{"fr":"Coordination de groupe","en":"Group coordination"}', NULL, 80,
     '{"source_categories":["Coordination meetings"],"denominations":[],"requires_title_match":false,"default_for":["Coordination meetings"]}'),
    ('negotiation_meeting_type', 'negotiation_other', '{"fr":"Autre réunion de négociation","en":"Other negotiation meeting"}', NULL, 90,
     '{"source_categories":["Negotiations"],"denominations":[],"requires_title_match":false,"default_for":["Negotiations"]}'),

    ('negotiation_group', 'african_group', '{"fr":"Groupe africain","en":"African Group"}', '{"fr":"Groupe africain des négociateurs (AGN)","en":"African Group of Negotiators (AGN)"}', 10,
     '{"denominations":["African Group","African Group of Negotiators","AGN"]}'),
    ('negotiation_group', 'ldc', '{"fr":"PMA","en":"LDCs"}', '{"fr":"Groupe des pays les moins avancés","en":"Least Developed Countries Group"}', 20,
     '{"denominations":["LDC","LDCs","Least Developed Countries"]}'),
    ('negotiation_group', 'g77_china', '{"fr":"G77 et Chine","en":"G77 and China"}', '{"fr":"Groupe des 77 et la Chine","en":"Group of 77 and China"}', 30,
     '{"denominations":["G77 & China","G77 and China","G77","Group of 77"]}'),
    ('negotiation_group', 'aosis', '{"fr":"AOSIS","en":"AOSIS"}', '{"fr":"Alliance des petits États insulaires","en":"Alliance of Small Island States"}', 40,
     '{"denominations":["AOSIS","Alliance of Small Island States","SIDS","Small Island Developing States"]}'),
    ('negotiation_group', 'arab_group', '{"fr":"Groupe arabe","en":"Arab Group"}', NULL, 50,
     '{"denominations":["Arab Group","Arab Group of Negotiators"]}'),
    ('negotiation_group', 'lmdc', '{"fr":"LMDC","en":"LMDC"}', '{"fr":"Pays en développement animés du même esprit","en":"Like-Minded Developing Countries"}', 60,
     '{"denominations":["LMDC","LMDCs","Like-Minded Developing Countries"]}'),
    ('negotiation_group', 'ailac', '{"fr":"AILAC","en":"AILAC"}', '{"fr":"Association indépendante de l''Amérique latine et des Caraïbes","en":"Independent Association of Latin America and the Caribbean"}', 70,
     '{"denominations":["AILAC"]}'),
    ('negotiation_group', 'eu', '{"fr":"Union européenne","en":"European Union"}', NULL, 80,
     '{"denominations":["EU","European Union"]}'),
    ('negotiation_group', 'eig', '{"fr":"GIE","en":"EIG"}', '{"fr":"Groupe de l''intégrité environnementale","en":"Environmental Integrity Group"}', 90,
     '{"denominations":["EIG","Environmental Integrity Group"]}'),
    ('negotiation_group', 'basic', '{"fr":"BASIC","en":"BASIC"}', '{"fr":"Brésil, Afrique du Sud, Inde et Chine","en":"Brazil, South Africa, India and China"}', 100,
     '{"denominations":["BASIC"]}'),
    ('negotiation_group', 'umbrella_group', '{"fr":"Groupe de l''Ombrelle","en":"Umbrella Group"}', NULL, 110,
     '{"denominations":["Umbrella Group"]}'),
    ('negotiation_group', 'alba', '{"fr":"ALBA","en":"ALBA"}', '{"fr":"Alliance bolivarienne pour les peuples de notre Amérique","en":"Bolivarian Alliance for the Peoples of Our America"}', 120,
     '{"denominations":["ALBA"]}'),
    ('negotiation_group', 'grulac', '{"fr":"GRULAC","en":"GRULAC"}', '{"fr":"Groupe des États d''Amérique latine et des Caraïbes","en":"Group of Latin American and Caribbean States"}', 130,
     '{"denominations":["GRULAC"]}')
ON CONFLICT (taxonomy_code, code) DO NOTHING;

-- -----------------------------------------------------------------------------
-- 5 ter. Guide Négo — les réunions de la Francophonie (étape 4)
--
-- Nature fine d'une réunion saisie par l'IFDD (specs/016-guide-nego-reunions,
-- R2). Le `kind` fermé de negotiation.meetings porte le parcours applicatif ;
-- ce vocabulaire porte ce que la personne lit. Correspondance gardée par
-- negotiation.tg_check_meeting_francophone_kind :
--   preparatory_workshop                          → kind preparatory_workshop
--   negotiators_consultation, ministerial_consultation → kind francophone_consultation
-- is_system : la correspondance lit ces codes.
-- -----------------------------------------------------------------------------
INSERT INTO reference.taxonomies (code, label, description, is_multi_select, is_hierarchical, is_system) VALUES
    ('francophone_meeting_type', '{"fr":"Natures de réunion de la Francophonie","en":"Francophonie meeting types"}', '{"fr":"Nature d''une réunion organisée pour les négociatrices et négociateurs francophones : atelier préparatoire, concertation…","en":"Nature of a meeting held for Francophone negotiators: preparatory workshop, consultation…"}', false, false, true)
ON CONFLICT (code) DO NOTHING;

INSERT INTO reference.taxonomy_terms (taxonomy_code, code, label, sort_order) VALUES
    ('francophone_meeting_type', 'preparatory_workshop',     '{"fr":"Atelier préparatoire","en":"Preparatory workshop"}', 10),
    ('francophone_meeting_type', 'negotiators_consultation', '{"fr":"Concertation des négociatrices et négociateurs","en":"Negotiators'' consultation"}', 20),
    ('francophone_meeting_type', 'ministerial_consultation', '{"fr":"Concertation ministérielle","en":"Ministerial consultation"}', 30)
ON CONFLICT (taxonomy_code, code) DO NOTHING;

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
