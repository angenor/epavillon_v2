# Webinaires : cycles périodiques et réunions ponctuelles

Demande du 12/11/2026 : équivalent propre des « webinaires PACO » de la v1 (`/paco`, servi par Apache, `ops/paco/LISEZMOI.md`). Maquettes validées : `docs/maquettes/webinaires/public.html`, `back-office.html` (+ `bo.style.css`, `bo.maquette.js`). **Pas de reprise des données v1 pour l'instant.**

## Arbitrages appliqués par défaut (à confirmer au commanditaire)
- Inscription **sans compte** (se connecter préremplit seulement).
- Questions de profil communes par défaut, désactivables par cycle.
- Webinaires **hors règle « un seul direct »** (`is_streamed=false`).
- **Une réunion Zoom par séance** (pas de réunion récurrente) : un lien par séance, changement de plateforme possible en cours de cycle.
- Présence Teams : import du rapport (rappelé, pas imposé). Import des inscrits d'un formulaire Microsoft : plus tard.
- Réunions ponctuelles rattachées à une série partagée `webinaires_ponctuels`.
- Partenaires pris dans l'annuaire des organisations.

## Représentation
- Cycle = `event.event_series` (`kind='webinar_series'`) + **un seul** `event.events` pour le cycle (`participation_mode='online'`, `has_pavilion=false`, aucun appel ; `starts_at`/`ends_at` = bornes des séances). Adresse `/webinaires/{events.slug}`.
- Ponctuel = un `event.events` de la série partagée `webinaires_ponctuels` (`kind='standalone'`, réservé aux webinaires), une seule séance.
- Séance = `programme.sessions` : `proposal_id` NULL, `room_id` = salle `en-ligne` (créée par `event.tg_create_default_venue` ; sans salle, `tg_sessions_unplaced` annule la publication), `format='online'`, `summary` = sous-titre, `description` = contexte, `registration_form_id` = formulaire du cycle, `is_streamed=false`.
- Réutilisé tel quel : inscriptions sans compte (`registrations.manage_token_hash`, accès par `X-Manage-Token`), `session_speakers`, `session_organizations` (rôle `partner`), `live.streams` `kind='replay'` (`embed_id` YouTube ou `recording_asset_id`), `reminder_rules`, `engagement.mailings`, `mv_session_attendance`, taxonomie `referral_source`.

## Ajouts SQL
- `020_reference` : taxonomies `respondent_gender`, `age_range`, `professional_status`.
- `030_identity` : `identity.scope_type` + `'webinars'` (scope_id NULL) ; rôle `webinar_manager` (`allowed_scopes '{webinars}'`) ; permission `event.webinar.manage` ; permissions du rôle : `event.webinar.manage`, `event.event.manage`, `programme.session.schedule`, `programme.registration.manage`, `live.meeting.manage`, `engagement.campaign.send`, `analytics.dashboard.read` ; `admin` reçoit `event.webinar.manage`.
- `050_media` : rôles attachables `session_speakers/avatar`, `sessions/video`.
- `060_events` : `event.webinar_settings` (règle de récurrence, heure locale, durée, fournisseur `zoom|teams`, `teams_mode gateway|external`, jauge, clôture, sous-titre, public cible du cycle, `is_listed`) ; `event.webinar_partners` ; `event.is_webinar(uuid)` ; `event.webinar_occurrences(event_id)` (récurrence calculée en SQL, `AT TIME ZONE` gère l'heure d'été) ; événement `event.webinar.scheduled` ; **`identity.has_permission` et `identity.administered_events` redéfinies** (branche `scope_type='webinars'` : vaut pour `p_scope_type='webinars'` ou pour un `event` qui est un webinaire).
- `075_programme_sessions` : `programme.webinar_session_pages` (libellé d'édition, `series_number`, objectif général, objectifs spécifiques, public cible propre, langues) ; `programme.webinar_session_themes` ; `registrations.acquisition_via` ; `programme.record_attendance()` ; formulaire semé `webinar_default`.
- `080_live` : `ck_meetings_external_shape` accepte `not_required` (Teams) ; `meetings_public.join_url` NULL pour Teams (passerelle) ; `live.attendance_segments` ; replay par fichier dans `v_public_schedule` ; réglage `live.zoom.webinar_host_user`.
- `110_engagement` : notification `programme.session.replay_published` ; audience « inscrits absents ».
- `130_analytics` : `analytics.webinar_cycle_stats(event_id)`, `analytics.webinar_session_stats(session_id)`.
- `900_seed` : série `webinaires_ponctuels`, drapeau `webinars.enabled` éteint.
- Migration `ops/migrations/2026-11-12-webinaires.sql` (format de `2026-11-10-ressources-journee` ; `ALTER TYPE ... ADD VALUE` avant le `BEGIN`).

## Backend (pas de nouveau crate)
- `kernel/src/auth.rs` : `ScopeType::Webinars`, `Scope::Webinars`. Créer : `event.webinar.manage` en `Scope::Webinars` ; le reste en `Scope::Event(id)`, qui marche pour un webinaire et refuse une COP grâce à la branche SQL.
- event : `/admin/webinars` (création, liste, lecture, mise à jour, aperçu des occurrences).
- programme : consommateur `event.webinar.scheduled` (crée et recale les séances futures) ; public `GET /webinars/{slug}`, `GET /webinars/{slug}/sessions/{session}` ; admin contenu, thèmes, panélistes, inscrits, export ; inscription réutilisée + `via` + consentement exigé.
- live : pas de place Zoom si la réunion n'est pas Zoom ; création de la réunion Zoom à la création de la séance ; `PUT /admin/sessions/{id}/meeting/teams` ; passerelle Teams par jeton ; import de présence Teams ; présence Zoom (webhooks existants d'abord, rapport Zoom si la portée existe).
- analytics : statistiques cycle et séance, vues de replay. engagement : rappels, replay aux absents, courriel de confirmation vers `/webinaires/...`. media : gardes `session_speakers`, vidéo de séance.

## Front
- Public : `/webinaires`, `/webinaires/[cycle]`, `/webinaires/[cycle]/[seance]`, `.../direct` (en : `/webinars/...`) ; drapeau `webinars` au registre `utils/feature-modules.ts`. Réutiliser `ActivityHero`, `ActivityPeople`, `ActivityOrganizations`, `ActivityCountdown`, `ActivityRegistrationDialog`, `ActivityStage`, façade YouTube de `TrackResources` (à extraire en `ui/`).
- Back-office : `/admin/webinaires`, `nouveau`, `[id]` (onglets), `[id]/seances/[session]` ; direction de la régie (`assets/css/condensee.css`) ; `AdminEventsImagesPanel`, `AdminEventsI18nField`, `AdminMailingsComposer`, `UiTabs`, `UiTable`, `UiChart`, `AdminTrendChart`, `AdminBreakdown`, `AdminKeyFigures`. Rôle : `ScopeType` + `webinars`, `utils/role-scope.ts`, `RolePanel.vue`, `layouts/admin.vue` (seule entrée « Webinaires » pour ce rôle).
- Listes COP : exclure `webinar_series` et `standalone` des listes d'éditions.

## Risques
- `has_permission` redéfinie : tester COP refusée, webinaire accepté, création en portée `webinars`.
- Un seul hôte Zoom pour COP et webinaires (simultanéité, quota 100/jour) ; portée « report » Zoom non vérifiée.
- Format réel du rapport Teams à confirmer sur un vrai fichier.
- Bascule : retirer `/paco` d'Apache et rediriger vers `/webinaires/paco` le moment venu.

## Avancement
- 12/11 : maquettes validées ; plan ci-dessus ; lot 0 (modèle, rôle, contrat) lancé.
- 13/11 : quatre lots commités (modèle, live/engagement/media, event/programme/analytics/API, site et back-office), puis assemblage (journal du 13/11).

### Ce qui marche (essai complet du 13/11, base jetable, Zoom coupé)
- Création au back-office d'un cycle Teams « passerelle » (5 séances posées par le consommateur `event.webinar.scheduled`) et d'une réunion ponctuelle Zoom ; contenu d'une séance (titre, sous-titre, contexte, objectif, public) ; publication du webinaire.
- Pages publiques `/webinaires`, cycle, séance ; inscription en fenêtre (compte connecté, questions de profil, accord d'enregistrement) ; une adresse de ponctuel sous `/webinaires/{slug}` rend « Cycle introuvable », voulu.
- `/`, `/programmations`, `/events/public`, `/events`, `/admin/events` et `/schedule` sans édition n'ont aucun webinaire ; `/events/{slug}` reste lisible.
- Renvoi à un inscrit (`link` : lien personnel neuf ; `replay` : avis à la personne seule, sans effet tant que le replay n'est pas en ligne).
- Rappels, annulation, déplacement, avis de régie : liens `/webinaires/{cycle}/{séance}` (`/en/webinars/…` dans les courriels anglais).
- Panélistes d'une séance Zoom de webinaire : place Zoom donnée par le balayage de la veille.
- Contrat engendré : zéro route en attente ; 375 px sans défilement horizontal (liste, cycle, séance, back-office).

### Corrigé le 13/11 après l'essai
- Ponctuel, onglet Contenu : enregistrer une barre ne perd plus les changements de l'autre (champ par champ ; vérifié dans les deux ordres).
- Questions de profil : obligatoires quand le cycle les pose, comme en v1 ; le back-office le dit.
- Fenêtre « S'inscrire au webinaire » (prop `dialogTitle`, les activités inchangées) ; fil d'Ariane du cycle sans doublon ; « À propos du cycle » masqué tant que la description ne fait que reprendre le titre (elle le suit quand on le change).
- Frise : une occurrence prévue s'affiche « 31 déc. » en haut d'une séance, « Séance n° 2 » dans la grille de l'année.

### Ce qui reste
- **Basse** : aucun champ du back-office n'écrit la présentation du cycle (`events.description`) : le bloc « À propos du cycle » reste masqué. La liste « À venir » du cycle titre encore une occurrence prévue du nom du cycle.
- 13/11 : migration `ops/migrations/2026-11-12-webinaires.sql` éprouvée sur une copie de la production (deux passes, catalogue comparé au modèle : aucun écart lié aux webinaires), sauvegarde `sauvegardes/epavillon-20261113-145749.sql.gz`, jouée en production. **Reste à allumer `webinars.enabled` avec `rollout_percent = 100`** quand le premier cycle est prêt.
- **Moyenne** : Zoom jamais appelé dans l'essai (identifiants coupés) : création de réunion par séance, lien personnel, présence par webhooks à éprouver sur le compte réel (quota de 100 par jour et par hôte partagé avec la COP sans `live.zoom.webinar_host_user`).
- **Basse** : format réel du rapport de présence Teams à confirmer sur un vrai fichier ; portée « report:read » Zoom non vérifiée (`live.zoom.attendance_report` semé éteint).
- **À venir (demande du 13/11)** : reprendre les séances PACO de la v1 (contenus, panélistes, replays, inscrits), dont **une séance encore ouverte aux inscriptions** sur la v1 : ses inscrits devront être repris sans perte ni double courriel, et `/paco` (Apache) ne basculer vers `/webinaires/paco` qu'une fois la reprise vérifiée. D'ici là, la v1 continue de servir `/paco`.
