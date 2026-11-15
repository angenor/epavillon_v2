-- Contenus de la « Concertation francophone : bilan de la première semaine de
-- négociations » (IFDD, lundi 16/11/2026), repris de l'invitation officielle
-- (brouillons/Invitation.docx, 15/11). Données seulement : aucun changement de
-- la plateforme. Le dossier CDP31-00260 a été créé hors appel, le back-office
-- ne l'ouvre donc pas en modification.
--
-- Écrit : résumé et présentation de la séance (page publique), objectifs,
-- présentation détaillée et publics visés du dossier (fiche du back-office).
-- Le créneau n'est PAS touché ici. Idempotent : relancé, il réécrit les mêmes
-- valeurs.

\set ON_ERROR_STOP on
BEGIN;

DO $$
DECLARE
    v_session  uuid := '01a198d3-12e2-771c-bafa-ac00d5b87379';
    v_dossier  uuid := '01a198d3-12d4-7d18-8c27-cc16e43f37bd';
    v_resume   text := 'Bilan de la semaine 1 des négociations climat de la CdP31, ouverte le 9 novembre 2026 à Antalya, avec les délégations des États et gouvernements membres de la Francophonie.';
    v_objectifs text := 'Faire le bilan de la première semaine des négociations de la 31e Conférence des Nations Unies sur le climat (CdP31), ouverte le 9 novembre 2026 à Antalya (Turquie).

Permettre aux délégués francophones de prendre connaissance :
• de l''état d''avancement des négociations menées au cours de la première semaine sur les thématiques majeures ;
• des points critiques et points d''achoppement identifiés dans les négociations en cours ;
• des informations pertinentes et des prochaines étapes relatives au segment de haut niveau de la seconde semaine de la CdP31.';
    v_presentation text := '<p>L''Organisation internationale de la Francophonie (OIF), à travers son organe subsidiaire l''Institut de la Francophonie pour le développement durable (IFDD), convie les délégations des États et gouvernements membres à une Concertation francophone de bilan de la première semaine des négociations de la CdP31.</p>'
        || '<h3>Déroulé (heure d''Antalya)</h3>'
        || '<ul>'
        || '<li><strong>13:15 à 13:20, séance 1 : ouverture officielle.</strong> Mot de bienvenue de l''Organisation internationale de la Francophonie (OIF).</li>'
        || '<li><strong>13:20 à 13:50, séance 2 : avancées et points de vigilance des négociations sur les enjeux thématiques pour la seconde semaine.</strong> Thématiques couvertes : atténuation, transfert de technologies, finance climat, adaptation. Deux axes abordés par les expert·e·s : l''état des avancées depuis le 9 novembre 2026 (rappel des points négociés, progrès enregistrés, points d''achoppement et prochaines étapes), puis les prochaines étapes pour la seconde semaine et les points de vigilance.</li>'
        || '<li><strong>13:50 à 14:40, séance 3 : déclarations, initiatives et annonces des chef·fe·s de délégation.</strong> Prise de parole des chef·fe·s de délégation pour partager leurs initiatives, des déclarations visant à favoriser l''harmonisation des points de vue dans le processus, ou toute annonce pertinente concernant l''action climatique en Francophonie.</li>'
        || '<li><strong>14:40 à 14:50, séance 4 : clôture de la concertation.</strong></li>'
        || '</ul>'
        || '<p>Pavillon de la Francophonie, Zone bleue, C515.</p>'
        || '<h3>Note à l''attention des délégations</h3>'
        || '<p>La participation d''un·e chef·fe de délégation doit être communiquée au préalable à l''adresse issa.bado@francophonie.org.</p>';
    v_publics platform.i18n_text[] := ARRAY[
        '{"fr":"Chef·fe·s de délégation"}',
        '{"fr":"Négociateurs·trices et points focaux de la Convention"}',
        '{"fr":"Président·e·s de groupes régionaux"}',
        '{"fr":"Organisations internationales et régionales"}',
        '{"fr":"Secteur privé"}',
        '{"fr":"Société civile francophone"}'
    ]::platform.i18n_text[];
BEGIN
    IF NOT EXISTS (SELECT 1 FROM programme.sessions WHERE id = v_session AND proposal_id = v_dossier) THEN
        RAISE EXCEPTION 'Séance ou dossier de la concertation introuvable : rien n''est écrit.';
    END IF;

    UPDATE programme.sessions
       SET summary     = jsonb_build_object('fr', v_resume)::platform.i18n_text,
           description = jsonb_build_object('fr', v_presentation)::platform.i18n_text
     WHERE id = v_session;

    UPDATE programme.proposals
       SET objectives            = jsonb_build_object('fr', v_objectifs)::platform.i18n_text,
           detailed_presentation = jsonb_build_object('fr', v_presentation)::platform.i18n_text,
           target_audiences      = v_publics
     WHERE id = v_dossier;

    RAISE NOTICE 'Contenus de la concertation écrits.';
END $$;

COMMIT;
