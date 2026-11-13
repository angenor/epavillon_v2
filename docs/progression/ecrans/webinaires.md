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
