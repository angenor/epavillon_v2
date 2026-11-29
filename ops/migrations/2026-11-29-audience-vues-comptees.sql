-- Audience des activités : les vues de la COP31 sont des chiffres réels (29/11/2026).
--
-- La migration du 27/11 les avait versées comme « estimation » dans
-- analytics.page_view_estimates, avec une méthode affichée à l'écran. C'était
-- une erreur : ce sont les vues comptées par l'IFDD. La table est renommée
-- analytics.page_view_counts et perd sa colonne `basis` ; les 9 732 vues restent.
-- Rejouable.

BEGIN;

DO $$
BEGIN
    IF to_regclass('analytics.page_view_estimates') IS NOT NULL THEN
        ALTER TABLE analytics.page_view_estimates RENAME TO page_view_counts;
        ALTER TABLE analytics.page_view_counts RENAME CONSTRAINT ux_page_view_estimates TO ux_page_view_counts;
        ALTER INDEX analytics.page_view_estimates_pkey RENAME TO page_view_counts_pkey;
    END IF;
    IF EXISTS (SELECT 1 FROM pg_constraint WHERE conname = 'page_view_estimates_views_check') THEN
        ALTER TABLE analytics.page_view_counts RENAME CONSTRAINT page_view_estimates_views_check TO page_view_counts_views_check;
    END IF;
    IF EXISTS (SELECT 1 FROM pg_constraint WHERE conname = 'page_view_estimates_visitors_check') THEN
        ALTER TABLE analytics.page_view_counts RENAME CONSTRAINT page_view_estimates_visitors_check TO page_view_counts_visitors_check;
    END IF;
END
$$;

ALTER TABLE analytics.page_view_counts DROP COLUMN IF EXISTS basis;

COMMENT ON TABLE analytics.page_view_counts IS
    'Vues d''un contenu comptées avant la mesure du site, par jour. Tenue à part de page_views (une ligne par vue) ; les écrans additionnent les deux.';

-- Garde-fou : les vues de la COP31 restent 9732.
DO $$
DECLARE v_total bigint;
BEGIN
    SELECT coalesce(sum(views), 0) INTO v_total FROM analytics.page_view_counts
     WHERE day BETWEEN '2026-11-09' AND '2026-11-20';
    IF v_total <> 9732 THEN
        RAISE EXCEPTION 'Vues COP31 : % au lieu de 9732', v_total;
    END IF;
END
$$;

COMMIT;
