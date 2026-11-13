//! Les permissions du module, déclarées une fois.
//!
//! L'autorisation se teste par **permission**, jamais par nom de rôle : ces
//! constantes sont les seules chaînes que le code compare.
//!
//! **Détenir l'une n'accorde aucune autre**, et les combinaisons sont testées.
//! Deux conséquences valent d'être dites ici, parce qu'elles surprennent :
//!
//! - le rôle d'administration **ne détient pas** `programme.review.write` — il
//!   ne peut donc pas demander de corrections. C'est une ligne de la table des
//!   droits, modifiable au back-office, pas une fatalité du code (écart n° 50) ;
//! - `programme.proposal.submit` **ne s'appuie sur aucune portée** : c'est le
//!   droit du membre d'organisation, et le vrai contrôle est l'**adhésion
//!   active** (`domain/ownership.rs`).

use kernel::auth::PermissionSpec;

pub const PROPOSAL_SUBMIT: &str = "programme.proposal.submit";
pub const PROPOSAL_READ_ALL: &str = "programme.proposal.read_all";
pub const REVIEW_WRITE: &str = "programme.review.write";
pub const PROPOSAL_DECIDE: &str = "programme.proposal.decide";
/// Corriger un dossier déposé sans être membre de son organisation.
pub const PROPOSAL_EDIT: &str = "programme.proposal.edit";
/// Agir dans l'espace d'un dossier comme son organisation, à sa demande (30/10).
/// Portée globale seulement : super_admin.
pub const PROPOSAL_ACT_FOR_ORGANIZATION: &str = "programme.proposal.act_for_organization";
/// Répondre à l'assistance (01/11) : les sujets des dossiers du périmètre et,
/// en portée globale, ceux qui ne concernent aucun dossier.
pub const SUPPORT_ANSWER: &str = "programme.support.answer";

/// **Permission d'un autre module, et cela ne crée aucune arête.**
///
/// C'est elle qui garde l'**affectation** d'un membre du comité à un dossier,
/// et non une permission de ce module : composer le comité et répartir sa
/// charge sont le même geste, celui de qui tient la campagne. L'écart n° 48 a
/// été tranché en ce sens par l'écran A7.
///
/// Le garde vit dans `kernel` depuis B1, et une permission est une **chaîne lue
/// en base**, pas un symbole d'un autre crate : `cargo tree -p programme` reste
/// sans arête (research.md § R12, précédent de B3).
pub const CALL_MANAGE: &str = "event.call.manage";

/// **Les deux permissions de B5.** Détenir l'une n'accorde pas l'autre, et le
/// modèle en tire une conséquence qui surprend : le rôle de programmation
/// détient la première et **pas** la seconde (écart n° 119). Une chargée de
/// programmation compose la grille sans pouvoir ouvrir la liste nominative des
/// inscrits — une ligne de la table des droits, modifiable au back-office, pas
/// une fatalité du code.
pub const SESSION_SCHEDULE: &str = "programme.session.schedule";
pub const REGISTRATION_MANAGE: &str = "programme.registration.manage";
/// Permission du module event : gérer un webinaire, testée sur son édition ;
/// la base l'accorde à la portée `webinars` pour un webinaire, jamais pour une COP.
pub const EVENT_WEBINAR_MANAGE: &str = "event.webinar.manage";

pub struct ProposalSubmit;
impl PermissionSpec for ProposalSubmit {
    const CODE: &'static str = PROPOSAL_SUBMIT;
}

pub struct ProposalReadAll;
impl PermissionSpec for ProposalReadAll {
    const CODE: &'static str = PROPOSAL_READ_ALL;
}

pub struct ReviewWrite;
impl PermissionSpec for ReviewWrite {
    const CODE: &'static str = REVIEW_WRITE;
}

pub struct ProposalDecide;
impl PermissionSpec for ProposalDecide {
    const CODE: &'static str = PROPOSAL_DECIDE;
}

pub struct CallManage;
impl PermissionSpec for CallManage {
    const CODE: &'static str = CALL_MANAGE;
}

pub struct SessionSchedule;
impl PermissionSpec for SessionSchedule {
    const CODE: &'static str = SESSION_SCHEDULE;
}

pub struct RegistrationManage;
impl PermissionSpec for RegistrationManage {
    const CODE: &'static str = REGISTRATION_MANAGE;
}
