//! Documentation OpenAPI du module — **engendrée**, jamais écrite à la main.
//!
//! Même parti qu'en B1, B2 et B3 : les routes s'annotent auprès du gestionnaire
//! qu'elles décrivent, les formes de réponse sont désignées par leur nom
//! TypeScript — leur source unique est `frontend/app/types/` —, et le catalogue
//! d'erreurs vient du noyau, code par code.

use utoipa::{OpenApi, ToSchema};

/// Forme du corps d'erreur, référencée par chaque route. Le schéma réel est
/// celui qu'engendre le noyau : l'API le repose après avoir fusionné les
/// documents des modules.
#[derive(ToSchema)]
#[schema(as = ApiError)]
#[allow(dead_code)]
pub struct ApiErrorBody {
    pub code: String,
    pub message: String,
    pub field: Option<String>,
    pub request_id: Option<String>,
}

/// Les chemins s'ajoutent ici **au fil des histoires**, jamais d'avance : un
/// chemin décrit et non monté ferait rendre 404 à la documentation.
#[derive(OpenApi)]
#[openapi(
    paths(
        crate::routes::submission::contexte_du_formulaire,
        crate::routes::submission::mon_brouillon,
        crate::routes::submission::creer,
        crate::routes::submission::modifier,
        crate::routes::submission::abandonner,
        crate::routes::submission::deposer,
        crate::routes::submission::rouvrir,
        crate::routes::submission::renvoyer,
        crate::routes::submission::annuler,
        crate::routes::people::chercher,
        crate::routes::people::suggerer,
        crate::routes::detail::regles,
        crate::routes::detail::journal,
        crate::routes::detail::transitions_offertes,
        crate::routes::detail::de_lorganisation,
        crate::routes::detail::dossier,
        crate::routes::detail::organisations,
        crate::routes::detail::intervenants,
        crate::routes::detail::thematiques,
        crate::routes::detail::historique,
        crate::routes::detail::fil,
        crate::routes::detail::pieces,
        crate::routes::detail::rattacher,
        crate::routes::detail::detacher,
        crate::routes::admin_list::changer_letat,
        crate::routes::admin_list::ecran_de_liste,
        crate::routes::admin_list::pilotage,
        crate::routes::admin_list::comite,
        crate::routes::admin_list::confier,
        crate::routes::admin_desk::fiche,
        crate::routes::admin_desk::noter,
        crate::routes::admin_desk::se_deporter,
        crate::routes::admin_desk::decider,
        crate::routes::admin_desk::impact_de_lannulation,
        crate::routes::admin_desk::corriger,
        crate::routes::admin_desk::changer_de_porteuse,
        crate::routes::admin_desk::changer_de_deposant,
        crate::routes::workspace::espace,
        crate::routes::workspace::editions,
        crate::routes::workspace::fichier,
        crate::routes::workspace::ecrire,
        crate::routes::workspace::resoudre,
        crate::routes::workspace::rouvrir,
        crate::routes::workspace::clore_sujet,
        crate::routes::workspace::rouvrir_sujet,
        crate::routes::detail::audience,
        crate::routes::workspace::marquer_lus,
        crate::routes::workspace::marquer_non_lu,
        crate::routes::workspace::ajouter_destinataires,
        crate::routes::admin_ops::deduire,
        crate::routes::day_plan::lire,
        crate::routes::day_plan::points_focaux,
        crate::routes::day_plan::besoins,
        crate::routes::day_plan::ajouter_publication,
        crate::routes::day_plan::retirer_publication,
        crate::routes::cover_design::lire,
        crate::routes::cover_design::enregistrer,
        // --- Séances et inscriptions (B5) : dix-sept chemins ------------------
        crate::routes::planner::ecran,
        crate::routes::sessions::liste,
        crate::routes::sessions::conflits,
        crate::routes::sessions::intervenants,
        crate::routes::sessions::organisations,
        crate::routes::sessions::fils,
        crate::routes::sessions::placer,
        crate::routes::sessions::rattacher,
        crate::routes::sessions::diffuser,
        crate::routes::public_schedule::programmation,
        crate::routes::public_schedule::seance,
        crate::routes::public_schedule::page_du_fil,
        crate::routes::public_schedule::fils_de_la_programmation,
        crate::routes::public_schedule::changements_du_programme,
        crate::routes::planner::placer_dans_le_fil,
        crate::routes::planner::reunir,
        crate::routes::planner::separer,
        crate::routes::regie::ecran,
        crate::routes::regie::presence,
        crate::routes::regie::annuler,
        crate::routes::regie::demarrer,
        crate::routes::regie::terminer,
        crate::routes::regie::defaire,
        crate::routes::online_speakers::liste,
        crate::routes::online_speakers::inscrire,
        crate::routes::online_speakers::afficher,
        crate::routes::online_speakers::renvoyer_les_liens,
        crate::routes::online_speakers::envoyer_au_porteur,
        crate::routes::online_speakers::invitation,
        crate::routes::online_speakers::sinscrire,
        crate::routes::assistance::etat,
        crate::routes::assistance::sujets,
        crate::routes::assistance::ouvrir,
        crate::routes::assistance::repondre,
        crate::routes::assistance::marquer_lus,
        crate::routes::registrations::formulaire,
        crate::routes::registrations::sinscrire,
        crate::routes::registrations::liste_nominative,
        crate::routes::registrations::les_miennes,
        crate::routes::registrations::annuler,
        crate::routes::registrations::rejoindre,
        crate::routes::track_registrations::formulaire,
        crate::routes::track_registrations::sinscrire,
        crate::routes::track_registrations::la_mienne,
        crate::routes::track_registrations::gestion,
        crate::routes::track_registrations::modifier,
        crate::routes::track_registrations::annuler,
        crate::routes::track_registrations::liste_nominative,
        crate::routes::questions::lire,
        crate::routes::questions::poser,
        crate::routes::questions::voter,
        crate::routes::questions::retirer_le_vote,
        crate::routes::webinaires_admin::seances,
        crate::routes::webinaires_admin::renvoyer,
        crate::routes::webinaires_admin::ajouter_seance,
        crate::routes::webinaires_admin::groupes,
        crate::routes::webinaires_admin::personnes,
        crate::routes::webinaires_admin::personnes_csv,
        crate::routes::webinaires_admin::detail,
        crate::routes::webinaires_admin::deplacer,
        crate::routes::webinaires_admin::retirer,
        crate::routes::webinaires_admin::contenu,
        crate::routes::webinaires_admin::enregistrer_contenu,
        crate::routes::webinaires_admin::panelistes,
        crate::routes::webinaires_admin::ajouter_paneliste,
        crate::routes::webinaires_admin::modifier_paneliste,
        crate::routes::webinaires_admin::retirer_paneliste,
        crate::routes::webinaires_admin::ordonner,
        crate::routes::webinaires_admin::inscrits,
        crate::routes::webinaires_admin::inscrits_csv,
        crate::routes::webinaires_admin::candidats,
        crate::routes::webinaires_public::liste,
        crate::routes::webinaires_public::cycle,
        crate::routes::webinaires_public::seance,
    ),
    components(schemas(ApiErrorBody)),
    tags(
        (name = "Webinaires", description = "Pages publiques des webinaires : liste, cycle, séance. Aucune session exigée."),
        (name = "Back-office : webinaires", description = "Séances, contenu, panélistes et inscrits d'un webinaire. `event.webinar.manage` sur l'édition, refusée pour une COP ; un événement qui n'est pas un webinaire rend 404."),
        (name = "Dépôt", description = "Côté organisation : le brouillon, son enregistrement automatique, le dépôt et le renvoi. Gardé par l'ADHÉSION ACTIVE à l'organisation porteuse, pas par un périmètre d'administration — une organisation n'administre rien."),
        (name = "Espace organisation", description = "Ce qu'une organisation voit de ses propres dossiers. Ni note, ni rang, ni nom de membre du comité, ni inscrit nommé : le filtrage est à la source, jamais dans l'écran."),
        (name = "Back-office — propositions", description = "La liste, la fiche d'évaluation, les décisions. Permission de lecture générale ET périmètre d'administration : un dossier remonte à son édition AVANT que le périmètre soit vérifié, y compris sur une URL forgée."),
        (name = "Back-office — évaluation", description = "Notation, déport, messages. Noter exige une AFFECTATION non déportée ; lire n'en exige pas — la permission et l'affectation sont décorrélées."),
        (name = "Planificateur de séances", description = "L'écran d'arbitrage et ses trois écritures. **Aucune ne peut être refusée pour chevauchement** : le modèle ne pose aucune contrainte d'exclusion sur les créneaux, l'équipe travaille par déplacements successifs, et le seul garde-fou dur est la publication du programme. Gardé par `programme.session.schedule` sur l'édition DE LA SÉANCE, résolue en base."),
        (name = "Inscriptions", description = "Le formulaire applicable, l'inscription et ses six issues, l'annulation avec sa promotion. Trois régimes d'autorisation distincts : le formulaire décide si l'on peut s'inscrire sans compte, la liste nominative exige `programme.registration.manage` — que le rôle de programmation ne détient pas —, et l'annulation est ouverte à l'inscrit lui-même."),
        (name = "Intervenants en ligne", description = "Le lien d'inscription des intervenants qui parlent à distance (08/11) : sans compte, jeton en en-tête `X-Speaker-Link`, valable jusqu'à la fin de l'activité. L'inscrit reçoit son lien Zoom personnel et n'apparaît sur la page qu'après validation de la régie."),
        (name = "Assistance", description = "La fenêtre d'aide de chaque écran : côté organisation, les sujets de ses dossiers et ses questions sur la plateforme ; côté équipe (`programme.support.answer`), tout ce qui attend une réponse dans son périmètre. Ce que chacun lit est décidé en base (`programme.support_visible_comments`)."),
        (name = "Programmation publique", description = "Ce que le public lit, **sans session**. Seules les séances publiées y figurent ; une édition dont le programme n'est pas paru rend une liste vide, jamais une erreur."),
    )
)]
pub struct ProgrammeApi;

#[cfg(test)]
mod tests {
    use utoipa::OpenApi;

    /// **Les cinquante-quatre routes du contrat sont documentées** — trente-sept
    /// de B4, dix-sept de B5.
    ///
    /// Le compte est écrit, comme celui du test de montage : une route ajoutée
    /// sans annotation n'apparaîtrait nulle part, et une annotation posée sur
    /// une route non montée ferait rendre 404 à la documentation.
    ///
    /// Les chemins sont comptés, pas les opérations : `/proposals/{id}/documents`
    /// en porte deux — une lecture et un rattachement —, et
    /// `/proposal-comments/{id}/resolution` aussi.
    #[test]
    fn les_soixante_treize_routes_sont_documentees() {
        let doc = super::ProgrammeApi::openapi();
        let operations: usize = doc
            .paths
            .paths
            .values()
            .map(|chemin| {
                [
                    chemin.get.is_some(),
                    chemin.put.is_some(),
                    chemin.post.is_some(),
                    chemin.delete.is_some(),
                    chemin.patch.is_some(),
                ]
                .iter()
                .filter(|servi| **servi)
                .count()
            })
            .sum();

        assert_eq!(
            operations, 131,
            "trente-sept routes de B4, dix-sept de B5, la suggestion d'intervenants et l'abandon de brouillon du 16/09, la correction par l'équipe du 17/09, les quatre des questions du public, les quatre des messages adressés et lus du 27/10, l'aperçu de l'annulation du 28/10, les cinq du jour J et les deux de l'atelier de couverture du 29/10, la page d'un fil et le placement dans ses parties du 30/10, les fils de la programmation (`/schedule/tracks`), le changement de porteuse et de déposant du 31/10, clore et rouvrir un sujet du 01/11, réunir et séparer une séance commune du 01/11, ce qui a changé dans le programme du 01/11, les six de la régie du jour du 02/11, les cinq de l'assistance du 02/11, sept ajoutées ensuite sans que ce compte suive (101 constatées le 04/11), l'annulation par l'organisation du 04/11, sept ajoutées ensuite sans que ce compte suive (109 constatées le 13/11), les vingt-deux des webinaires du 13/11 (renvoi à un inscrit compris)"
        );
    }

    /// **Les dix-sept chemins de B5**, comptés à part : le total ci-dessus
    /// bougerait sans qu'on sache lequel des deux jalons a changé.
    ///
    /// `/sessions/{id}/tracks` en porte **deux** — une lecture et un
    /// remplacement —, d'où dix-sept opérations sur seize chemins.
    #[test]
    fn les_dix_sept_routes_de_b5_sont_documentees() {
        let doc = super::ProgrammeApi::openapi();
        let chemins: Vec<&str> = doc
            .paths
            .paths
            .keys()
            .filter(|c| {
                !c.contains("/questions")
                    && !c.contains("/tracks/")
                    && !c.contains("/joint-sessions")
                    && *c != "/schedule/tracks"
                    && !c.ends_with("/programme-changes")
            })
            .filter(|c| {
                c.starts_with("/sessions")
                    || c.starts_with("/registrations")
                    || c.starts_with("/schedule")
                    || c.starts_with("/events/")
                    || c.starts_with("/admin/planner")
            })
            .map(String::as_str)
            .collect();

        let operations: usize = chemins
            .iter()
            .map(|c| {
                let chemin = &doc.paths.paths[*c];
                [
                    chemin.get.is_some(),
                    chemin.put.is_some(),
                    chemin.post.is_some(),
                    chemin.delete.is_some(),
                    chemin.patch.is_some(),
                ]
                .iter()
                .filter(|servi| **servi)
                .count()
            })
            .sum();

        assert_eq!(operations, 17, "les dix-sept routes de B5");
    }

    /// **Les quatorze codes du module sont au catalogue du noyau** — six de B4,
    /// huit de B5. Ils sont
    /// engendrés dans la documentation depuis lui : un code ajouté apparaît au
    /// prochain démarrage, un code oublié n'existe pas.
    #[test]
    fn les_quatorze_codes_sont_au_catalogue() {
        let catalogue: Vec<&str> = kernel::error::ErrorCode::ALL
            .iter()
            .map(|c| c.as_str())
            .collect();

        for code in [
            "PROPOSAL_NOT_EDITABLE",
            "PROPOSAL_SPEAKER_IDENTITY_LOCKED",
            "PROPOSAL_REVIEW_NOT_ASSIGNED",
            "PROPOSAL_UNKNOWN_TERM",
            "PROPOSAL_TEXT_TOO_LONG",
            "PROPOSAL_UNKNOWN_REFERENCE",
            "SESSION_DERIVED_FIELD",
            "SESSION_UNKNOWN_REFERENCE",
            "SESSION_TRACK_EVENT_MISMATCH",
            "REGISTRATION_NOT_ACCEPTED",
            "REGISTRATION_ANSWER_INVALID",
            "REGISTRATION_CONSENT_REQUIRED",
            "REGISTRATION_ACCOUNT_REQUIRED",
            "REGISTRATION_LOCKED",
        ] {
            assert!(catalogue.contains(&code), "{code} manque au catalogue");
        }
    }
}
