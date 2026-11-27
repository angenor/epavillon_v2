//! Configuration typée, lue de l'environnement au démarrage et validée là.
//!
//! Une durée mal écrite fait échouer le démarrage, jamais une requête. Les
//! réglages d'exploitation vivent ici et non dans `platform.settings` : un
//! seuil relu en base à chaque connexion serait un point de panne, et une
//! donnée modifiable sans trace de déploiement (écarts n° 18 et 19).

use figment::providers::Env;
use figment::Figment;
use lettre::message::Mailbox;
use serde::Deserialize;
use std::time::Duration;

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    // Mise en boîte : l'erreur de figment pèse 200 octets, et une
    // configuration refusée n'est renvoyée qu'une fois, au démarrage.
    #[error("configuration illisible : {0}")]
    Read(#[from] Box<figment::Error>),
    #[error("{0}")]
    Invalid(String),
}

mod zoom;
pub use zoom::{ZoomConfig, ZOOM_API_BASE_URL, ZOOM_OAUTH_URL};

fn invalid(message: impl Into<String>) -> ConfigError {
    ConfigError::Invalid(message.into())
}

/// Sépare `APP_PUBLIC_URL` en ce que le navigateur annonce et ce sous quoi le
/// site est servi.
///
/// `https://exemple.org/v2` rend `("https://exemple.org", "/v2")` ;
/// `https://exemple.org/` rend `("https://exemple.org", "")`.
fn decouper_url_publique(url: &str) -> Result<(String, String), ConfigError> {
    let url = url.trim().trim_end_matches('/');
    let (schema, reste) = url.split_once("://").ok_or_else(|| {
        invalid("APP_PUBLIC_URL doit être une adresse absolue (http:// ou https://).")
    })?;
    let (autorite, chemin) = match reste.split_once('/') {
        Some((a, c)) => (a, format!("/{}", c.trim_end_matches('/'))),
        None => (reste, String::new()),
    };
    if autorite.is_empty() {
        return Err(invalid("APP_PUBLIC_URL ne porte aucun nom d'hôte."));
    }
    Ok((format!("{schema}://{autorite}"), chemin))
}

/// L'adresse portée en tête des courriels, analysée **au démarrage**.
///
/// `SMTP_FROM` accepte les deux écritures d'usage, `boite@domaine.org` et
/// `ePavillon <boite@domaine.org>` ; `SMTP_FROM_NAME` impose le nom affiché
/// quand elle est renseignée.
///
/// Un serveur de soumission n'accepte le plus souvent qu'un expéditeur
/// appartenant au compte authentifié : une adresse d'un autre domaine se fait
/// refuser à l'envoi, pas ici.
fn adresse_expediteur(brut: &str, nom: &str) -> Result<Mailbox, ConfigError> {
    let brut = brut.trim();
    if brut.is_empty() {
        return Err(invalid(
            "SMTP_FROM est vide : un courriel sans expéditeur est refusé par tout serveur.",
        ));
    }
    let adresse: Mailbox = brut.parse().map_err(|e| {
        invalid(format!(
            "SMTP_FROM (« {brut} ») n'est pas une adresse exploitable : {e}"
        ))
    })?;
    let nom = nom.trim();
    if nom.is_empty() {
        return Ok(adresse);
    }
    Ok(Mailbox::new(Some(nom.to_owned()), adresse.email))
}

/// Reflet plat de l'environnement. Les noms de champs sont ceux des variables,
/// en minuscules — `AUTH_LOCKOUT_DURATION` devient `auth_lockout_duration`.
#[derive(Debug, Deserialize)]
struct Raw {
    database_url: String,
    #[serde(default = "default_bind_addr")]
    api_bind_addr: String,
    #[serde(default = "vrai")]
    api_docs_enabled: bool,
    #[serde(default = "default_public_url")]
    app_public_url: String,
    #[serde(default)]
    worker_id: String,

    #[serde(default = "default_lockout_threshold")]
    auth_lockout_threshold: u16,
    #[serde(with = "humantime_serde", default = "minutes_15")]
    auth_lockout_duration: Duration,
    #[serde(with = "humantime_serde", default = "minutes_15")]
    auth_access_token_ttl: Duration,
    #[serde(with = "humantime_serde", default = "hours_12")]
    auth_session_ttl: Duration,
    #[serde(with = "humantime_serde", default = "days_30")]
    auth_session_ttl_remembered: Duration,
    /// La durée d'une session ouverte depuis l'application Guide Négo, **sans
    /// case à cocher**. Douze heures déconnecteraient une négociatrice en salle,
    /// là où aucun réseau ne permet de se reconnecter.
    #[serde(with = "humantime_serde", default = "days_90")]
    auth_session_ttl_app: Duration,
    /// Combien de temps l'ancien jeton de rafraîchissement reste présentable
    /// après sa rotation : onglets qui rafraîchissent ensemble, réponse perdue
    /// au retour. **Zéro rend la règle stricte** de R3 : tout rejeu coupe tout.
    /// ADR-024 de Guide Négo.
    #[serde(with = "humantime_serde", default = "seconds_60")]
    auth_refresh_grace: Duration,

    #[serde(with = "humantime_serde", default = "hours_24")]
    auth_token_ttl_email_verification: Duration,
    #[serde(with = "humantime_serde", default = "hours_1")]
    auth_token_ttl_password_reset: Duration,
    #[serde(with = "humantime_serde", default = "days_7")]
    auth_token_ttl_invitation: Duration,
    #[serde(with = "humantime_serde", default = "minutes_15")]
    auth_token_ttl_magic_link: Duration,
    #[serde(with = "humantime_serde", default = "days_14")]
    auth_token_ttl_speaker_confirmation: Duration,

    #[serde(default)]
    auth_signing_key: String,
    // Le défaut FERME au lieu d'ouvrir : une clé oubliée en production poserait
    // sinon le cookie de session sans l'attribut Secure, sans que rien ne le dise.
    #[serde(default = "default_cookie_secure")]
    auth_cookie_secure: bool,
    #[serde(default)]
    auth_cookie_domain: String,

    /// Adresses ou préfixes des mandataires dont on accepte `X-Forwarded-For`.
    /// Vide : personne — le défaut ferme au lieu d'ouvrir.
    #[serde(default)]
    trusted_proxies: String,

    #[serde(default = "default_mail_transport")]
    mail_transport: String,
    #[serde(default)]
    mail_relay_url: String,
    #[serde(default)]
    mail_relay_token: String,
    /// Jeton du sens INVERSE — le relais qui remonte ce que le fournisseur dit
    /// d'un courriel. **Vide vaut « route non montée »**, jamais « route
    /// ouverte » (B6, R30).
    #[serde(default)]
    mail_webhook_token: String,

    /// Le serveur de courriel du domaine, joint en client authentifié — pas
    /// besoin d'héberger le domaine pour émettre en son nom (01/09).
    #[serde(default)]
    smtp_host: String,
    #[serde(default = "default_smtp_port")]
    smtp_port: u16,
    #[serde(default = "default_smtp_encryption")]
    smtp_encryption: String,
    #[serde(default)]
    smtp_username: String,
    #[serde(default)]
    smtp_password: String,
    #[serde(default)]
    smtp_from: String,
    #[serde(default)]
    smtp_from_name: String,

    #[serde(default = "default_media_storage")]
    media_storage: String,
    #[serde(default = "default_media_fs_root")]
    media_fs_root: String,
    #[serde(default = "default_media_max_upload_bytes")]
    media_max_upload_bytes: u64,
    #[serde(default = "default_media_scanner")]
    media_scanner: String,
    #[serde(default)]
    media_clamd_addr: String,
    #[serde(default = "default_media_scan_max_bytes")]
    media_scan_max_bytes: u64,
    #[serde(with = "humantime_serde", default = "hours_6")]
    media_purge_interval: Duration,
    #[serde(with = "humantime_serde", default = "hours_24")]
    media_reconcile_interval: Duration,

    #[serde(default = "default_s3_endpoint")]
    s3_endpoint: String,
    #[serde(default = "default_s3_region")]
    s3_region: String,
    #[serde(default = "default_s3_bucket")]
    s3_bucket: String,
    #[serde(default)]
    s3_access_key_id: String,
    #[serde(default)]
    s3_secret_access_key: String,
    #[serde(default = "vrai")]
    s3_force_path_style: bool,

    #[serde(with = "humantime_serde", default = "hours_24")]
    engagement_partition_interval: Duration,

    /// Dossier de la bibliothèque PDFium, que seul le worker charge. Vide : les
    /// documents de Guide Négo ne s'extraient pas, et leur travail le dit.
    #[serde(default)]
    pdfium_lib_path: String,

    /// Clé d'OpenRouter (ADR-005). Vide : les titres des sessions officielles
    /// restent en anglais seul.
    #[serde(default)]
    openrouter_api_key: Option<Secret>,

    /// Zoom (17/10) : les sept réglages vont ensemble. Tous vides, la
    /// visioconférence est éteinte ; à moitié remplis, le démarrage est refusé.
    #[serde(default)]
    zoom_account_id: String,
    #[serde(default)]
    zoom_client_id: String,
    #[serde(default)]
    zoom_client_secret: String,
    #[serde(default)]
    zoom_host_user: String,
    #[serde(default)]
    zoom_sdk_key: String,
    #[serde(default)]
    zoom_sdk_secret: String,
    #[serde(default)]
    zoom_webhook_secret_token: String,
    #[serde(default)]
    live_secrets_key: String,

    #[serde(default = "default_duplicate_score_threshold")]
    org_duplicate_score_threshold: u16,
    #[serde(default = "default_duplicate_scan_batch")]
    org_duplicate_scan_batch: u32,
    #[serde(with = "humantime_serde", default = "minutes_5")]
    org_scorecard_refresh_window: Duration,

    #[serde(with = "humantime_serde", default = "hours_1")]
    event_call_autoclose_interval: Duration,

    #[serde(with = "humantime_serde", default = "minutes_15")]
    analytics_refresh_interval: Duration,
    #[serde(with = "humantime_serde", default = "minutes_5")]
    analytics_refresh_debounce: Duration,
    #[serde(default)]
    analytics_visitor_secret: String,

    #[serde(default)]
    otel_exporter_otlp_endpoint: String,
    #[serde(default = "default_service_name")]
    otel_service_name: String,
    #[serde(default = "default_rust_log")]
    rust_log: String,
}

fn default_bind_addr() -> String {
    "127.0.0.1:8080".to_owned()
}
fn default_public_url() -> String {
    "http://localhost:3000".to_owned()
}
fn default_mail_transport() -> String {
    "relay".to_owned()
}

/// 587, le port de soumission. Le 25 est celui du transit entre serveurs, que
/// presque tout hébergeur bloque en sortie.
fn default_smtp_port() -> u16 {
    587
}

/// **Le défaut chiffre.** Une clé oubliée au déploiement doit coûter une
/// connexion refusée, jamais un mot de passe de boîte aux lettres traversant
/// l'Internet en clair — c'est le même parti que `AUTH_COOKIE_SECURE`.
fn default_smtp_encryption() -> String {
    "starttls".to_owned()
}
fn default_service_name() -> String {
    "epavillon-api".to_owned()
}
fn default_rust_log() -> String {
    "info".to_owned()
}
fn default_lockout_threshold() -> u16 {
    5
}
fn default_cookie_secure() -> bool {
    true
}
fn vrai() -> bool {
    true
}
fn default_duplicate_score_threshold() -> u16 {
    60
}
fn default_duplicate_scan_batch() -> u32 {
    200
}
fn default_media_storage() -> String {
    "s3".to_owned()
}
fn default_media_fs_root() -> String {
    "./.media".to_owned()
}
/// 200 Mio : le poids du fond vidéo de la page d'accueil, le plus gros fichier
/// que la plateforme accepte.
fn default_media_max_upload_bytes() -> u64 {
    209_715_200
}
fn default_media_scanner() -> String {
    "none".to_owned()
}
/// 50 Mio. Au-delà, verdict « non pris en charge » plutôt qu'une analyse de
/// cinq minutes qui bloque un fil du worker.
fn default_media_scan_max_bytes() -> u64 {
    52_428_800
}
fn default_s3_endpoint() -> String {
    "http://localhost:3900".to_owned()
}
fn default_s3_region() -> String {
    "garage".to_owned()
}
fn default_s3_bucket() -> String {
    "epavillon".to_owned()
}
fn hours_6() -> Duration {
    Duration::from_secs(6 * 3600)
}
fn seconds_60() -> Duration {
    Duration::from_secs(60)
}
fn minutes_5() -> Duration {
    Duration::from_secs(5 * 60)
}
fn minutes_15() -> Duration {
    Duration::from_secs(15 * 60)
}
fn hours_1() -> Duration {
    Duration::from_secs(3600)
}
fn hours_12() -> Duration {
    Duration::from_secs(12 * 3600)
}
fn hours_24() -> Duration {
    Duration::from_secs(24 * 3600)
}
fn days_7() -> Duration {
    Duration::from_secs(7 * 86_400)
}
fn days_14() -> Duration {
    Duration::from_secs(14 * 86_400)
}
fn days_30() -> Duration {
    Duration::from_secs(30 * 86_400)
}
fn days_90() -> Duration {
    Duration::from_secs(90 * 86_400)
}

#[derive(Debug, Clone)]
pub struct Config {
    pub database_url: Secret,
    pub api_bind_addr: String,
    /// La documentation générée est-elle servie ? Ouverte par défaut — le
    /// contrat la veut accessible partout **sauf en production**, où elle
    /// décrirait à qui sonde le port la totalité de la surface d'appel.
    pub api_docs_enabled: bool,
    /// Adresse du SITE, pas de l'API : un lien de courriel mène à un écran.
    pub app_public_url: String,
    /// Ce que le navigateur ANNONCE dans son en-tête `Origin` : schéma et
    /// autorité, jamais le chemin. Dérivée d'`APP_PUBLIC_URL` et non réglée à
    /// part — deux valeurs à tenir d'accord finissent par diverger, et le jour
    /// où elles divergent toute écriture est refusée sans que rien ne l'explique.
    pub app_public_origin: String,
    /// Ce sous quoi le site est servi : `/v2` en cohabitation, **vide** à la
    /// racine. Jamais de barre oblique finale. Il commande le chemin des
    /// cookies : un cookie posé sur `/api/auth` alors que le navigateur appelle
    /// `/v2/api/auth` n'est jamais renvoyé, et la session expire au bout de
    /// quinze minutes sans message ni trace.
    pub app_base_path: String,
    pub worker_id: String,
    /// Ceux dont on croit l'en-tête d'adresse d'origine. Vide par défaut : sans
    /// eux, n'importe quel client choisirait l'adresse qu'on enregistre.
    pub trusted_proxies: crate::net::TrustedProxies,
    pub auth: AuthConfig,
    pub org: OrgConfig,
    pub event: EventConfig,
    pub analytics: AnalyticsConfig,
    pub media: MediaConfig,
    pub engagement: EngagementConfig,
    pub negotiation: NegotiationConfig,
    /// `None` : Zoom n'est pas configuré, et toute route qui en a besoin répond 503.
    pub zoom: Option<ZoomConfig>,
    pub mail: MailConfig,
    pub telemetry: TelemetryConfig,
}

#[derive(Debug, Clone)]
pub struct AuthConfig {
    pub lockout_threshold: u16,
    pub lockout_duration: Duration,
    pub access_token_ttl: Duration,
    pub session_ttl: Duration,
    pub session_ttl_remembered: Duration,
    pub session_ttl_app: Duration,
    pub refresh_grace: Duration,
    pub token_ttl: TokenTtls,
    pub signing_key: Secret,
    pub cookie_secure: bool,
    pub cookie_domain: Option<String>,
}

/// Réglages du module Organisations. Le seuil s'exprime sur l'échelle de
/// `org.find_similar_organizations()`, qui monte à 175 — nom entier 100,
/// domaine partagé 40, sigle exact 25, pays 10.
#[derive(Debug, Clone)]
pub struct OrgConfig {
    pub duplicate_score_threshold: u16,
    pub duplicate_scan_batch: u32,
    pub scorecard_refresh_window: Duration,
}

/// Réglages du module Événements. Une seule clé : la cadence à laquelle le
/// worker clôt les appels dont l'échéance effective est passée.
#[derive(Debug, Clone)]
pub struct EventConfig {
    pub call_autoclose_interval: Duration,
}

/// Réglages du module Tableaux de bord. La cadence du rafraîchissement des
/// projections matérialisées, et la fenêtre d'anti-rebond que la mise en file
/// applique.
///
/// **L'INTERVALLE DOIT DÉPASSER LA FENÊTRE D'ANTI-REBOND**, et le contrôle est
/// au démarrage. La clé d'unicité d'`analytics.enqueue_refresh()` est
/// `refresh_all:<tranche>`, la tranche étant l'horloge arrondie au pas
/// d'anti-rebond ; le conflit de `platform.jobs` porte sur `(task,
/// idempotency_key)` **quel que soit l'état du travail**, `cancelled` excepté.
/// Un travail déjà réussi bloque donc une nouvelle mise en file de la même
/// tranche : si l'intervalle était plus court, la chaîne récurrente se
/// dédoublonnerait contre elle-même et **s'arrêterait sans erreur ni trace**.
#[derive(Debug, Clone)]
pub struct AnalyticsConfig {
    pub refresh_interval: Duration,
    pub refresh_debounce: Duration,
    /// Secret dont l'API dérive le sel quotidien des empreintes de visiteur
    /// (`analytics.page_views.visitor_hash`). Absent : un secret tiré au
    /// démarrage, ce qui recompte un visiteur après chaque redémarrage du jour.
    pub visitor_secret: Option<Secret>,
}

/// Où le module Média dépose les octets. Deux implémentations, choisies par la
/// configuration — exactement le patron de `MailTransport`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MediaStorage {
    /// Garage, ou tout stockage compatible S3. Le mode normal.
    S3,
    /// Des fichiers sous `fs_root`. Celui des tests d'intégration : `check-db`
    /// efface le layout de Garage, et des tests qui le frapperaient
    /// échoueraient après chaque vérification complète (B6, R7).
    Filesystem,
}

/// Le moteur d'analyse antivirus. `None` est un moteur DÉCLARÉ, pas une
/// absence : il rend « non pris en charge » et jamais « sain » (B6, R13).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MediaScanner {
    None,
    Clamd,
}

/// Identifiants du stockage objet. Ils existent dans `.env.example` depuis le
/// 16/08 et n'avaient jamais servi : B6 est le premier jalon qui écrit un octet.
#[derive(Debug, Clone)]
pub struct S3Config {
    pub endpoint: String,
    pub region: String,
    pub bucket: String,
    pub access_key_id: String,
    pub secret_access_key: Secret,
    /// `true` : l'adresse porte le nom du bucket dans son chemin plutôt que
    /// dans son nom d'hôte. Garage ne sait faire que cela.
    pub force_path_style: bool,
}

/// Réglages du module Média.
#[derive(Debug, Clone)]
pub struct MediaConfig {
    pub storage: MediaStorage,
    pub fs_root: String,
    /// Plafond ABSOLU d'un dépôt. Il ne remplace pas les limites par rôle, qui
    /// vivent en base (`media.attachable_roles.max_byte_size`) — il les couvre
    /// toutes.
    pub max_upload_bytes: u64,
    pub scanner: MediaScanner,
    pub clamd_addr: String,
    pub scan_max_bytes: u64,
    pub purge_interval: Duration,
    pub reconcile_interval: Duration,
    pub s3: S3Config,
}

/// Réglages du module Engagement. Une seule clé : la cadence à laquelle le
/// worker prépare les partitions mensuelles du journal d'expédition. Le modèle
/// amorce le trimestre courant puis annonce un worker de maintenance qui
/// n'existait pas (écart n° 137) : sans lui, la purge par bascule de partition
/// cesse de fonctionner au bout de trois mois.
#[derive(Debug, Clone)]
pub struct EngagementConfig {
    pub partition_interval: Duration,
}

/// Réglages du module Négociations.
#[derive(Debug, Clone)]
pub struct NegotiationConfig {
    /// Le dossier de PDFium, qui extrait les documents de Guide Négo.
    pub pdfium_lib_path: Option<String>,
    /// Absente : aucune traduction de titre n'est demandée (FR-024).
    pub openrouter_api_key: Option<Secret>,
}

/// Une durée par valeur de `identity.token_purpose`. Aucun appelant ne pose
/// d'expiration lui-même : il donne la finalité, la configuration donne la
/// durée (FR-018).
#[derive(Debug, Clone)]
pub struct TokenTtls {
    pub email_verification: Duration,
    pub password_reset: Duration,
    pub invitation: Duration,
    pub magic_link: Duration,
    pub speaker_confirmation: Duration,
}

impl TokenTtls {
    /// La finalité est donnée par son nom en base : le noyau ne porte pas la
    /// machine à états du module, seulement ses réglages.
    pub fn for_purpose(&self, purpose: &str) -> Option<Duration> {
        match purpose {
            "email_verification" => Some(self.email_verification),
            "password_reset" => Some(self.password_reset),
            "invitation" => Some(self.invitation),
            "magic_link" => Some(self.magic_link),
            "speaker_confirmation" => Some(self.speaker_confirmation),
            _ => None,
        }
    }
}

/// Enveloppe un secret pour qu'il ne parte pas dans une trace : `Debug` ne rend
/// que sa longueur. Les TROIS secrets de la configuration passent par là —
/// l'URL de base porte un mot de passe au même titre que les deux autres.
#[derive(Clone, Deserialize)]
#[serde(transparent)]
pub struct Secret(String);

impl Secret {
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl From<String> for Secret {
    fn from(valeur: String) -> Self {
        Self(valeur)
    }
}

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Secret({} octets)", self.0.len())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MailTransport {
    /// Remise HTTP au serveur du site : le seul chemin autorisé aujourd'hui.
    Relay,
    /// SMTP direct depuis l'API et le worker. **Branché le 01/09** : le serveur
    /// de courriel du domaine accepte la soumission authentifiée sur le port
    /// 587 depuis n'importe quelle machine, ce qui retire au site son rôle de
    /// relais. Émettre au nom d'un domaine ne demande pas de l'héberger.
    Smtp,
}

#[derive(Debug, Clone)]
pub struct MailConfig {
    pub transport: MailTransport,
    pub relay_url: String,
    /// Le secret de SORTIE : l'API se fait reconnaître du site quand elle lui
    /// remet un message.
    pub relay_token: Secret,
    /// Le secret d'ENTRÉE : le site se fait reconnaître de l'API quand il lui
    /// remonte ce que le fournisseur a dit d'un courriel. **Deux jetons et non
    /// un** — confondre les deux ferait d'un jeton de sortie un jeton d'entrée,
    /// donc ouvrirait la porte d'ingestion à qui a seulement lu la
    /// configuration du relais (B6, R30).
    ///
    /// `None` ne signifie pas « route ouverte » mais **route non montée** :
    /// elle rend 404, comme un module éteint.
    pub webhook_token: Option<Secret>,
    /// `Some` dès que `SMTP_HOST` est renseignée, même quand `transport` vaut
    /// `Relay` : décrire les deux chemins à la fois rend la bascule — et le
    /// retour en arrière — réversible par la seule variable `MAIL_TRANSPORT`,
    /// sans redéploiement. `None` est l'absence de serveur déclaré, et le
    /// démarrage la refuse si le transport SMTP est celui qu'on a choisi.
    pub smtp: Option<SmtpConfig>,
}

/// Comment la connexion au serveur de courriel se chiffre. Ce n'est pas un
/// détail de transport : c'est ce qui décide si le mot de passe de la boîte
/// traverse le réseau en clair.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SmtpEncryption {
    /// Connexion ouverte en clair, puis élevée par la commande STARTTLS — le
    /// mode du port 587, et celui que le serveur du domaine annonce.
    StartTls,
    /// Chiffrée dès l'ouverture, avant le moindre octet de protocole — le
    /// mode du port 465.
    Implicit,
    /// Aucun chiffrement. **Mailpit en local, et rien d'autre** : la
    /// configuration refuse ce mode dès qu'un identifiant l'accompagne.
    None,
}

#[derive(Debug, Clone)]
pub struct SmtpConfig {
    pub host: String,
    pub port: u16,
    pub encryption: SmtpEncryption,
    /// Vide : on n'ouvre pas de session authentifiée. Mailpit n'en veut pas, un
    /// serveur de soumission l'exige.
    pub username: String,
    pub password: Secret,
    /// **Déjà analysée**, et c'est délibéré : le démarrage refuse une adresse
    /// mal formée plutôt que de laisser le premier envoi échouer une heure
    /// plus tard dans un travail différé. L'analyse emploie la bibliothèque qui
    /// enverra — deux analyseurs d'adresses dans une même chaîne, c'est le
    /// défaut qui a fait tomber le formulaire du front sur les fuseaux.
    pub from: Mailbox,
}

#[derive(Debug, Clone)]
pub struct TelemetryConfig {
    pub otlp_endpoint: Option<String>,
    pub service_name: String,
    pub log_filter: String,
}

impl Config {
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_figment(Figment::from(Env::raw()))
    }

    pub fn from_figment(figment: Figment) -> Result<Self, ConfigError> {
        let raw: Raw = figment.extract().map_err(Box::new)?;
        let zoom = zoom::depuis(&raw)?;

        if raw.database_url.trim().is_empty() {
            return Err(invalid("DATABASE_URL est vide."));
        }
        if raw.auth_signing_key.trim().is_empty() {
            return Err(invalid(
                "AUTH_SIGNING_KEY est vide : le jeton d'accès ne peut pas être signé.",
            ));
        }
        if raw.auth_lockout_threshold == 0 {
            return Err(invalid(
                "AUTH_LOCKOUT_THRESHOLD vaut 0 : aucun compte ne pourrait se connecter.",
            ));
        }
        if !raw.app_public_url.starts_with("http://") && !raw.app_public_url.starts_with("https://")
        {
            return Err(invalid(
                "APP_PUBLIC_URL doit être une adresse absolue (http:// ou https://).",
            ));
        }
        let (app_public_origin, app_base_path) = decouper_url_publique(&raw.app_public_url)?;

        let transport = match raw.mail_transport.as_str() {
            "relay" => MailTransport::Relay,
            "smtp" => MailTransport::Smtp,
            other => {
                return Err(invalid(format!(
                    "MAIL_TRANSPORT vaut « {other} » : valeurs acceptées, relay ou smtp."
                )))
            }
        };
        if transport == MailTransport::Relay {
            if raw.mail_relay_url.trim().is_empty() {
                return Err(invalid("MAIL_RELAY_URL est vide alors que MAIL_TRANSPORT vaut relay : aucun courriel ne partirait."));
            }
            if !raw.mail_relay_url.starts_with("http://")
                && !raw.mail_relay_url.starts_with("https://")
            {
                return Err(invalid(
                    "MAIL_RELAY_URL doit être une adresse absolue (http:// ou https://).",
                ));
            }
            if raw.mail_relay_token.trim().is_empty() {
                return Err(invalid(
                    "MAIL_RELAY_TOKEN est vide : le site refuserait la remise.",
                ));
            }
        }

        let encryption = match raw.smtp_encryption.as_str() {
            "starttls" => SmtpEncryption::StartTls,
            "implicit" => SmtpEncryption::Implicit,
            "none" => SmtpEncryption::None,
            other => {
                return Err(invalid(format!(
                    "SMTP_ENCRYPTION vaut « {other} » : starttls, implicit ou none."
                )))
            }
        };
        // Refus le plus utile du lot : sans lui, une variable oubliée ferait
        // traverser l'Internet au mot de passe de la boîte, en clair, à chaque
        // courriel — sans que rien ne le signale.
        if encryption == SmtpEncryption::None && !raw.smtp_username.trim().is_empty() {
            return Err(invalid(
                "SMTP_ENCRYPTION vaut none alors que SMTP_USERNAME est renseigné : le mot de passe partirait en clair.",
            ));
        }
        if !raw.smtp_username.trim().is_empty() && raw.smtp_password.is_empty() {
            return Err(invalid(
                "SMTP_USERNAME est renseigné mais SMTP_PASSWORD est vide : le serveur refuserait la session.",
            ));
        }

        let smtp_host = raw.smtp_host.trim().to_owned();
        if transport == MailTransport::Smtp && smtp_host.is_empty() {
            return Err(invalid(
                "SMTP_HOST est vide alors que MAIL_TRANSPORT vaut smtp : aucun courriel ne partirait.",
            ));
        }

        let smtp = if smtp_host.is_empty() {
            None
        } else {
            let from = adresse_expediteur(&raw.smtp_from, &raw.smtp_from_name)?;
            Some(SmtpConfig {
                host: smtp_host,
                port: raw.smtp_port,
                encryption,
                username: raw.smtp_username.trim().to_owned(),
                password: Secret(raw.smtp_password),
                from,
            })
        };

        for (cle, duree) in [
            ("AUTH_LOCKOUT_DURATION", raw.auth_lockout_duration),
            ("AUTH_ACCESS_TOKEN_TTL", raw.auth_access_token_ttl),
            ("AUTH_SESSION_TTL", raw.auth_session_ttl),
            (
                "AUTH_SESSION_TTL_REMEMBERED",
                raw.auth_session_ttl_remembered,
            ),
            ("AUTH_SESSION_TTL_APP", raw.auth_session_ttl_app),
            (
                "AUTH_TOKEN_TTL_EMAIL_VERIFICATION",
                raw.auth_token_ttl_email_verification,
            ),
            (
                "AUTH_TOKEN_TTL_PASSWORD_RESET",
                raw.auth_token_ttl_password_reset,
            ),
            ("AUTH_TOKEN_TTL_INVITATION", raw.auth_token_ttl_invitation),
            ("AUTH_TOKEN_TTL_MAGIC_LINK", raw.auth_token_ttl_magic_link),
            (
                "AUTH_TOKEN_TTL_SPEAKER_CONFIRMATION",
                raw.auth_token_ttl_speaker_confirmation,
            ),
        ] {
            if duree.is_zero() {
                return Err(invalid(format!("{cle} vaut une durée nulle.")));
            }
        }

        // L'échelle du score va de 0 à 175 : un seuil au-delà ne laisserait
        // jamais entrer une paire, et la file resterait vide sans que rien ne
        // le dise.
        if raw.org_duplicate_score_threshold > 175 {
            return Err(invalid(format!(
                "ORG_DUPLICATE_SCORE_THRESHOLD vaut {} : l'échelle du score va de 0 à 175, et aucune paire n'entrerait dans la file.",
                raw.org_duplicate_score_threshold
            )));
        }
        if raw.org_duplicate_scan_batch == 0 {
            return Err(invalid(
                "ORG_DUPLICATE_SCAN_BATCH vaut 0 : le balayage n'avancerait jamais.",
            ));
        }
        if raw.org_scorecard_refresh_window.is_zero() {
            return Err(invalid(
                "ORG_SCORECARD_REFRESH_WINDOW vaut une durée nulle.",
            ));
        }

        // Une cadence nulle ferait replanifier la clôture des appels à
        // l'instant même où elle vient de tourner : la file se remplirait
        // aussi vite que le worker la vide.
        if raw.event_call_autoclose_interval.is_zero() {
            return Err(invalid(
                "EVENT_CALL_AUTOCLOSE_INTERVAL vaut une durée nulle : la clôture des appels se replanifierait sans fin.",
            ));
        }

        // LE DÉFAUT LE PLUS SILENCIEUX DU JALON. Voir `AnalyticsConfig` : une
        // chaîne récurrente dont l'intervalle n'excède pas sa propre fenêtre
        // d'anti-rebond se dédoublonne contre elle-même et s'arrête. Rien ne
        // lève, rien ne se journalise, et le tableau de bord vieillit en
        // affichant sa fraîcheur.
        if raw.analytics_refresh_interval.is_zero() {
            return Err(invalid(
                "ANALYTICS_REFRESH_INTERVAL vaut une durée nulle : le rafraîchissement des projections se replanifierait sans fin.",
            ));
        }
        if raw.analytics_refresh_interval <= raw.analytics_refresh_debounce {
            return Err(invalid(format!(
                "ANALYTICS_REFRESH_INTERVAL ({:?}) doit dépasser ANALYTICS_REFRESH_DEBOUNCE ({:?}) : à durée égale ou moindre, la chaîne de rafraîchissement se dédoublonne contre elle-même et s'arrête sans erreur ni trace.",
                raw.analytics_refresh_interval, raw.analytics_refresh_debounce
            )));
        }

        let media_storage = match raw.media_storage.as_str() {
            "s3" => MediaStorage::S3,
            "filesystem" => MediaStorage::Filesystem,
            other => {
                return Err(invalid(format!(
                    "MEDIA_STORAGE vaut « {other} » : valeurs acceptées, s3 ou filesystem."
                )))
            }
        };
        if media_storage == MediaStorage::S3 {
            // Sans clé, chaque dépôt échouerait en 403 au moment de signer —
            // une panne à l'exécution là où le démarrage peut le dire.
            if raw.s3_access_key_id.trim().is_empty() || raw.s3_secret_access_key.trim().is_empty()
            {
                return Err(invalid(
                    "S3_ACCESS_KEY_ID ou S3_SECRET_ACCESS_KEY est vide alors que MEDIA_STORAGE vaut s3 : aucun fichier ne pourrait être déposé. Lancer `make garage-init`.",
                ));
            }
            if !raw.s3_endpoint.starts_with("http://") && !raw.s3_endpoint.starts_with("https://") {
                return Err(invalid(
                    "S3_ENDPOINT doit être une adresse absolue (http:// ou https://).",
                ));
            }
        }
        if media_storage == MediaStorage::Filesystem && raw.media_fs_root.trim().is_empty() {
            return Err(invalid(
                "MEDIA_FS_ROOT est vide alors que MEDIA_STORAGE vaut filesystem.",
            ));
        }

        let media_scanner = match raw.media_scanner.as_str() {
            "none" => MediaScanner::None,
            "clamd" => MediaScanner::Clamd,
            other => {
                return Err(invalid(format!(
                    "MEDIA_SCANNER vaut « {other} » : valeurs acceptées, none ou clamd."
                )))
            }
        };
        if media_scanner == MediaScanner::Clamd && raw.media_clamd_addr.trim().is_empty() {
            return Err(invalid(
                "MEDIA_CLAMD_ADDR est vide alors que MEDIA_SCANNER vaut clamd : aucun fichier ne serait analysé.",
            ));
        }

        if raw.media_max_upload_bytes == 0 {
            return Err(invalid(
                "MEDIA_MAX_UPLOAD_BYTES vaut 0 : aucun fichier ne pourrait être déposé.",
            ));
        }

        // Une cadence nulle ferait replanifier le travail à l'instant même où
        // il vient de tourner : la file se remplirait aussi vite qu'elle se
        // vide. Même raisonnement que pour la clôture des appels de B3.
        for (cle, duree) in [
            ("MEDIA_PURGE_INTERVAL", raw.media_purge_interval),
            ("MEDIA_RECONCILE_INTERVAL", raw.media_reconcile_interval),
            (
                "ENGAGEMENT_PARTITION_INTERVAL",
                raw.engagement_partition_interval,
            ),
        ] {
            if duree.is_zero() {
                return Err(invalid(format!(
                    "{cle} vaut une durée nulle : le travail se replanifierait sans fin."
                )));
            }
        }

        let trusted_proxies = crate::net::TrustedProxies::parse(&raw.trusted_proxies)
            .map_err(|e| invalid(format!("TRUSTED_PROXIES : {e}")))?;

        let worker_id = if raw.worker_id.trim().is_empty() {
            format!("worker-{}", uuid::Uuid::now_v7())
        } else {
            raw.worker_id
        };

        Ok(Self {
            database_url: Secret(raw.database_url),
            api_bind_addr: raw.api_bind_addr,
            api_docs_enabled: raw.api_docs_enabled,
            app_public_url: raw.app_public_url.trim_end_matches('/').to_owned(),
            app_public_origin,
            app_base_path,
            worker_id,
            trusted_proxies,
            auth: AuthConfig {
                lockout_threshold: raw.auth_lockout_threshold,
                lockout_duration: raw.auth_lockout_duration,
                access_token_ttl: raw.auth_access_token_ttl,
                session_ttl: raw.auth_session_ttl,
                session_ttl_remembered: raw.auth_session_ttl_remembered,
                session_ttl_app: raw.auth_session_ttl_app,
                refresh_grace: raw.auth_refresh_grace,
                token_ttl: TokenTtls {
                    email_verification: raw.auth_token_ttl_email_verification,
                    password_reset: raw.auth_token_ttl_password_reset,
                    invitation: raw.auth_token_ttl_invitation,
                    magic_link: raw.auth_token_ttl_magic_link,
                    speaker_confirmation: raw.auth_token_ttl_speaker_confirmation,
                },
                signing_key: Secret(raw.auth_signing_key),
                cookie_secure: raw.auth_cookie_secure,
                cookie_domain: Some(raw.auth_cookie_domain).filter(|d| !d.trim().is_empty()),
            },
            org: OrgConfig {
                duplicate_score_threshold: raw.org_duplicate_score_threshold,
                duplicate_scan_batch: raw.org_duplicate_scan_batch,
                scorecard_refresh_window: raw.org_scorecard_refresh_window,
            },
            event: EventConfig {
                call_autoclose_interval: raw.event_call_autoclose_interval,
            },
            analytics: AnalyticsConfig {
                refresh_interval: raw.analytics_refresh_interval,
                refresh_debounce: raw.analytics_refresh_debounce,
                visitor_secret: Some(raw.analytics_visitor_secret.trim().to_owned())
                    .filter(|s| !s.is_empty())
                    .map(Secret),
            },
            media: MediaConfig {
                storage: media_storage,
                fs_root: raw.media_fs_root,
                max_upload_bytes: raw.media_max_upload_bytes,
                scanner: media_scanner,
                clamd_addr: raw.media_clamd_addr,
                scan_max_bytes: raw.media_scan_max_bytes,
                purge_interval: raw.media_purge_interval,
                reconcile_interval: raw.media_reconcile_interval,
                s3: S3Config {
                    endpoint: raw.s3_endpoint.trim_end_matches('/').to_owned(),
                    region: raw.s3_region,
                    bucket: raw.s3_bucket,
                    access_key_id: raw.s3_access_key_id,
                    secret_access_key: Secret(raw.s3_secret_access_key),
                    force_path_style: raw.s3_force_path_style,
                },
            },
            engagement: EngagementConfig {
                partition_interval: raw.engagement_partition_interval,
            },
            negotiation: NegotiationConfig {
                pdfium_lib_path: Some(raw.pdfium_lib_path).filter(|c| !c.trim().is_empty()),
                openrouter_api_key: raw
                    .openrouter_api_key
                    .map(|c| Secret(c.0.trim().to_owned()))
                    .filter(|c| !c.0.is_empty()),
            },
            zoom,
            mail: MailConfig {
                transport,
                relay_url: raw.mail_relay_url,
                relay_token: Secret(raw.mail_relay_token),
                webhook_token: Some(raw.mail_webhook_token)
                    .filter(|j| !j.trim().is_empty())
                    .map(Secret),
                smtp,
            },
            telemetry: TelemetryConfig {
                otlp_endpoint: Some(raw.otel_exporter_otlp_endpoint)
                    .filter(|e| !e.trim().is_empty()),
                service_name: raw.otel_service_name,
                log_filter: raw.rust_log,
            },
        })
    }
}
