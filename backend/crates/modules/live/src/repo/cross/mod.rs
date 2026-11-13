//! **Ce qu'un découplage aurait à couper**, et rien d'autre.
//!
//! Trois fichiers, trois schémas métier lus en lecture seule : `event`,
//! `programme`, `org`. Le module y pose des questions sur **ses propres**
//! entités (dans quel fuseau se lit la fenêtre d'un message, que puis-je viser,
//! que se joue-t-il aujourd'hui, qui est inscrit à quelle séance) et
//! n'y écrit jamais, sauf par une fonction du modèle :
//! `programme.record_join()`, la première présence notée depuis Zoom.
//! `webinaires.rs` (12/11) : la plateforme d'un cycle et les inscriptions à
//! rapprocher d'un rapport de présence.
//!
//! **`platform` et `reference` n'y sont pas**, et c'est délibéré : le principe
//! III les nomme comme noyau partagé. Les y ranger ferait perdre au dossier son
//! sens, qui est de lister exactement les frontières à trancher le jour où le
//! module deviendrait un service autonome. Le vocabulaire des natures
//! d'incident vit donc dans `repo/kinds.rs`.

pub mod event;
pub mod identity;
pub mod intervenants;
pub mod org;
pub mod programme;
pub mod webinaires;
