/**
 * Données d'exemple du back-office des webinaires, reprises de la maquette
 * `docs/maquettes/webinaires/back-office.html` : le cycle PACO (six séances, une
 * retirée), un cycle d'ateliers dont Zoom n'a pas encore créé les réunions, deux
 * réunions ponctuelles à venir (Teams par formulaire externe, Zoom en échec) et
 * une terminée. `admin-webinars.ts` les compose en réponses d'API.
 */
import type {
  WebinarConnectionSettings,
  WebinarPartner,
  WebinarRecurrence,
  WebinarSessionPhase,
  WebinarSpeaker,
  WebinarStatSlice,
  WebinarTheme,
  ZoomSyncState,
} from '~/types/admin-webinars'
import type { AttachedImage } from '~/types/media'
import type { EventStatus, ParticipationMode } from '~/types/event/edition'
import type { I18nText, IsoDate, IsoDateTime, Uuid } from '~/types/shared'

export const PARIS = 'Europe/Paris'
/** L'« aujourd'hui » des données : la maquette est datée du 12 novembre 2026, 15:04 à Paris. */
export const MOCK_NOW = '2026-11-12T14:04:00Z'

const uid = (n: number): Uuid => `0195f0a0-7b1e-7000-8000-${String(n).padStart(12, '0')}`

export const WEBINAR_IDS = {
  paco: uid(1),
  sig: uid(2),
  focal: uid(3),
  debrief: uid(4),
  restitution: uid(5),
} as const

export const fr = (text: string, en?: string): I18nText => (en ? { fr: text, en } : { fr: text })

export function image(path: string, alt: string, width = 2400, height = 675): AttachedImage {
  return { asset_id: uid(900 + path.length), url: path, width, height, alt_text: fr(alt), caption: null, credit: null, sources: {} }
}

export const PACO_BANNER = image('/mocks/covers/cycle-paco-32-9.jpg', "Une rue de village inondée, des maisons au bord de l'eau.")

// ---------------------------------------------------------------------------
// Organisations partenaires (annuaire)
// ---------------------------------------------------------------------------

export const PARTNER_ROLES = [
  { code: 'organizer', label: fr('Organisateur', 'Organiser') },
  { code: 'partner', label: fr('Partenaire', 'Partner') },
  { code: 'technical_partner', label: fr('Partenaire technique', 'Technical partner') },
  { code: 'financial_support', label: fr('Soutien financier', 'Financial support') },
]

const partner = (n: number, name: string, acronym: string | null, role_code: string, sort_order: number): WebinarPartner => ({
  organization_id: uid(700 + n),
  name,
  acronym,
  logo: null,
  role_code,
  sort_order,
})

export const PACO_PARTNERS: WebinarPartner[] = [
  partner(1, 'Institut de la Francophonie pour le développement durable', 'IFDD', 'organizer', 0),
  partner(2, 'Deutsche Gesellschaft für Internationale Zusammenarbeit', 'GIZ', 'partner', 1),
  partner(3, 'Association internationale des maires francophones', 'AIMF', 'partner', 2),
]

// ---------------------------------------------------------------------------
// Webinaires
// ---------------------------------------------------------------------------

export interface MockSession {
  id: Uuid
  local_date: IsoDate
  starts_at: IsoDateTime
  ends_at: IsoDateTime
  title: string | null
  short_title: string | null
  subtitle: string | null
  edition_label: string | null
  phase: WebinarSessionPhase
  provider: 'zoom' | 'teams'
  sync: ZoomSyncState | null
  registrations: number
  /** Présents mesurés ; nul : inconnu ou à venir. */
  present: number | null
  /** Présence Teams en attente du rapport. */
  report_missing: boolean
  moved_from: IsoDateTime | null
  links_failed: number
  replay_published: boolean
  context: string | null
  goal: string | null
  objectives: string[]
  themes: [string, string][]
  speakers: { key: string; role: 'moderator' | 'speaker'; link: 'sent' | 'pending' | 'not_applicable' }[]
}

export interface MockWebinar {
  id: Uuid
  kind: 'cycle' | 'standalone'
  slug: string
  title: I18nText
  subtitle: I18nText | null
  status: EventStatus
  is_listed: boolean
  rule: WebinarRecurrence
  local_start: string
  duration: number
  connection: WebinarConnectionSettings
  capacity: number | null
  waitlist_enabled: boolean
  closes_before: number | null
  asks_profile: boolean
  auto_publish_replay: boolean
  banner: AttachedImage | null
  format: ParticipationMode
  target_audiences: I18nText[]
  partners: WebinarPartner[]
  removed: IsoDate[]
  sessions: MockSession[]
}

const at = (date: IsoDate, utcTime: string): IsoDateTime => `${date}T${utcTime}:00Z`
const plus = (iso: IsoDateTime, minutes: number): IsoDateTime => new Date(Date.parse(iso) + minutes * 60_000).toISOString().replace('.000Z', 'Z')

function session(n: number, date: IsoDate, utcStart: string, minutes: number, rest: Partial<MockSession>): MockSession {
  const starts_at = at(date, utcStart)
  return {
    id: uid(100 + n),
    local_date: date,
    starts_at,
    ends_at: plus(starts_at, minutes),
    title: null,
    short_title: null,
    subtitle: null,
    edition_label: null,
    phase: 'draft',
    provider: 'zoom',
    sync: 'synced',
    registrations: 0,
    present: null,
    report_missing: false,
    moved_from: null,
    links_failed: 0,
    replay_published: false,
    context: null,
    goal: null,
    objectives: [],
    themes: [],
    speakers: [],
    ...rest,
  }
}

const PACO_CONTEXT =
  "Dans les pays francophones, les collectivités décentralisées jouent un rôle stratégique dans la mise en œuvre concrète des politiques d'adaptation au changement climatique. Situées au plus près des populations, elles sont responsables de la planification locale, de l'aménagement du territoire et de la coordination des services essentiels."

const PACO_THEMES: [string, string][] = [
  ['Gouvernance locale', "Comment les communes intègrent l'adaptation dans leurs plans de développement."],
  ['Financements', "Les guichets accessibles aux collectivités et les conditions d'accès direct."],
  ['Savoirs locaux', 'Associer les communautés et leurs connaissances aux diagnostics de vulnérabilité.'],
]

export const MOCK_WEBINARS: MockWebinar[] = [
  {
    id: WEBINAR_IDS.paco,
    kind: 'cycle',
    slug: 'paco',
    title: fr('Webinaires PACO', 'PACO webinars'),
    subtitle: fr("Priorités d'adaptation en Afrique centrale et de l'Ouest"),
    status: 'announced',
    is_listed: true,
    rule: { kind: 'monthly_last_weekday', weekday: 4, week_interval: 1, month_rank: null, first_date: '2026-09-24', last_date: '2027-03-25', occurrence_count: null, dates: [] },
    local_start: '10:00',
    duration: 90,
    connection: { provider: 'zoom', zoom_format: 'meeting', records_to_cloud: true },
    capacity: 300,
    waitlist_enabled: true,
    closes_before: 60,
    asks_profile: true,
    auto_publish_replay: true,
    banner: PACO_BANNER,
    format: 'online',
    target_audiences: [fr('Élus locaux'), fr('Agents des collectivités'), fr('Points focaux climat'), fr('Chercheurs')],
    partners: PACO_PARTNERS,
    removed: ['2027-03-25'],
    sessions: [
      session(1, '2026-09-24', '08:00', 90, {
        title: 'Collectivités locales face au changement climatique', short_title: 'Collectivités locales',
        subtitle: "Gouvernance, planification et financements pour l'adaptation", edition_label: 'Sociétés et communautés',
        phase: 'held', provider: 'teams', sync: null, registrations: 312, report_missing: true, replay_published: true,
        context: PACO_CONTEXT, goal: "Renforcer les capacités des collectivités locales pour planifier, financer et mettre en œuvre des actions d'adaptation.",
        objectives: ['Partager des expériences de planification locale', 'Identifier les guichets de financement accessibles'], themes: PACO_THEMES,
        speakers: [{ key: 'aminata', role: 'moderator', link: 'not_applicable' }, { key: 'bertrand', role: 'speaker', link: 'not_applicable' }, { key: 'fatou', role: 'speaker', link: 'not_applicable' }],
      }),
      session(2, '2026-10-29', '09:00', 90, {
        title: 'Justice climatique et inclusion sociale', short_title: 'Justice climatique',
        subtitle: "Pour une adaptation qui n'oublie personne", edition_label: 'Équité et inclusion',
        phase: 'held', sync: 'ended', registrations: 381, present: 224, replay_published: true,
        context: PACO_CONTEXT, goal: "Placer l'équité au cœur des plans d'adaptation locaux.",
        objectives: ['Comprendre les vulnérabilités différenciées', 'Présenter des outils de participation'], themes: PACO_THEMES.slice(0, 2),
        speakers: [{ key: 'aminata', role: 'moderator', link: 'sent' }, { key: 'aissatou', role: 'speaker', link: 'sent' }, { key: 'po', role: 'speaker', link: 'sent' }, { key: 'mamadou', role: 'speaker', link: 'sent' }],
      }),
      session(3, '2026-11-26', '09:00', 90, {
        title: "Financer l'adaptation à l'échelle locale : l'accès direct aux fonds climat", short_title: 'Financer l’adaptation',
        subtitle: "Fonds pour l'adaptation, Fonds vert : ce qui marche pour les communes", edition_label: 'Finance climat',
        phase: 'next', registrations: 212, links_failed: 3,
        context: PACO_CONTEXT, goal: "Donner aux collectivités les clés de l'accès direct aux fonds climat.",
        objectives: ["Présenter les modalités d'accès direct", 'Partager deux dossiers financés', 'Lister les erreurs fréquentes'], themes: PACO_THEMES,
        speakers: [{ key: 'aminata', role: 'moderator', link: 'sent' }, { key: 'jb', role: 'speaker', link: 'sent' }, { key: 'sophie', role: 'speaker', link: 'sent' }, { key: 'koffi', role: 'speaker', link: 'sent' }],
      }),
      session(4, '2026-12-17', '09:00', 90, {
        title: 'Après la COP31 : ce que les décisions changent pour les territoires', short_title: 'Après la COP31',
        phase: 'postponed', registrations: 38, moved_from: at('2026-12-31', '09:00'),
        speakers: [{ key: 'aminata', role: 'moderator', link: 'sent' }, { key: 'hamid', role: 'speaker', link: 'pending' }],
      }),
      session(5, '2027-01-28', '09:00', 90, {}),
      session(6, '2027-02-25', '09:00', 90, {}),
    ],
  },
  {
    id: WEBINAR_IDS.sig,
    kind: 'cycle',
    slug: 'ateliers-sig',
    title: fr("Ateliers SIG pour l'adaptation", 'GIS workshops for adaptation'),
    subtitle: null,
    status: 'draft',
    is_listed: true,
    rule: { kind: 'weekly', weekday: 2, week_interval: 1, month_rank: null, first_date: '2027-01-12', last_date: null, occurrence_count: 4, dates: [] },
    local_start: '14:00',
    duration: 120,
    connection: { provider: 'zoom', zoom_format: 'meeting', records_to_cloud: true },
    capacity: 100,
    waitlist_enabled: true,
    closes_before: null,
    asks_profile: true,
    auto_publish_replay: true,
    banner: null,
    format: 'online',
    target_audiences: [],
    partners: PACO_PARTNERS.slice(0, 1),
    removed: [],
    sessions: ['2027-01-12', '2027-01-19', '2027-01-26', '2027-02-02'].map((date, index) =>
      session(20 + index, date, '13:00', 120, { phase: 'draft', sync: 'queued' }),
    ),
  },
  {
    id: WEBINAR_IDS.focal,
    kind: 'standalone',
    slug: 'points-focaux-paco',
    title: fr('Réunion des points focaux PACO'),
    subtitle: fr('Point d’étape trimestriel du programme'),
    status: 'announced',
    is_listed: false,
    rule: { kind: 'dates', weekday: null, week_interval: 1, month_rank: null, first_date: null, last_date: null, occurrence_count: null, dates: ['2026-11-19'] },
    local_start: '14:00',
    duration: 90,
    connection: { provider: 'teams', teams_mode: 'external', teams_join_url: 'https://teams.microsoft.com/l/meetup-join/19%3ameeting_NjE2ZDk4', teams_registration_url: 'https://forms.office.com/r/7KpQx2Lm' },
    capacity: null,
    waitlist_enabled: false,
    closes_before: null,
    asks_profile: true,
    auto_publish_replay: false,
    banner: null,
    format: 'online',
    target_audiences: [fr('Points focaux nationaux')],
    partners: PACO_PARTNERS.slice(0, 2),
    removed: [],
    sessions: [
      session(30, '2026-11-19', '13:00', 90, {
        title: 'Réunion des points focaux PACO', subtitle: 'Point d’étape trimestriel du programme', edition_label: 'Coordination du programme',
        phase: 'next', provider: 'teams', sync: null,
        context: "Chaque trimestre, les points focaux nationaux du programme PACO font le point sur l'avancement des plans d'action d'adaptation.",
        goal: 'Faire le point sur les plans d’action nationaux et arrêter la programmation des webinaires de 2027.',
        speakers: [{ key: 'aminata', role: 'moderator', link: 'not_applicable' }, { key: 'hans', role: 'speaker', link: 'not_applicable' }],
      }),
    ],
  },
  {
    id: WEBINAR_IDS.debrief,
    kind: 'standalone',
    slug: 'debriefing-cop31',
    title: fr('Débriefing de la COP31 pour les négociateurs francophones'),
    subtitle: null,
    status: 'draft',
    is_listed: true,
    rule: { kind: 'dates', weekday: null, week_interval: 1, month_rank: null, first_date: null, last_date: null, occurrence_count: null, dates: ['2026-12-03'] },
    local_start: '15:00',
    duration: 90,
    connection: { provider: 'zoom', zoom_format: 'meeting', records_to_cloud: true },
    capacity: 300,
    waitlist_enabled: true,
    closes_before: 60,
    asks_profile: true,
    auto_publish_replay: true,
    banner: null,
    format: 'online',
    target_audiences: [fr('Négociateurs francophones')],
    partners: PACO_PARTNERS.slice(0, 1),
    removed: [],
    sessions: [session(40, '2026-12-03', '14:00', 90, { title: 'Débriefing de la COP31 pour les négociateurs francophones', phase: 'next', sync: 'failed' })],
  },
  {
    id: WEBINAR_IDS.restitution,
    kind: 'standalone',
    slug: 'restitution-acces-fonds-climat',
    title: fr("Restitution de l'étude sur l'accès des collectivités aux fonds climat"),
    subtitle: null,
    status: 'completed',
    is_listed: true,
    rule: { kind: 'dates', weekday: null, week_interval: 1, month_rank: null, first_date: null, last_date: null, occurrence_count: null, dates: ['2026-10-08'] },
    local_start: '15:00',
    duration: 90,
    connection: { provider: 'teams', teams_mode: 'gateway', teams_join_url: 'https://teams.microsoft.com/l/meetup-join/19%3ameeting_Mj', teams_registration_url: null },
    capacity: 200,
    waitlist_enabled: true,
    closes_before: 60,
    asks_profile: true,
    auto_publish_replay: true,
    banner: null,
    format: 'online',
    target_audiences: [],
    partners: PACO_PARTNERS.slice(0, 1),
    removed: [],
    sessions: [session(50, '2026-10-08', '13:00', 90, { title: "Restitution de l'étude sur l'accès des collectivités aux fonds climat", phase: 'held', provider: 'teams', sync: null, registrations: 148, present: 97, replay_published: true })],
  },
]

// ---------------------------------------------------------------------------
// Panélistes
// ---------------------------------------------------------------------------

type MockPerson = Pick<WebinarSpeaker, 'display_name' | 'position' | 'organization_name' | 'country_name' | 'photo'>
const person = (name: string, position: string, organization: string, country: string, photo: string | null): MockPerson => ({
  display_name: name,
  position: fr(position),
  organization_name: organization,
  country_name: fr(country),
  photo: photo ? image(`/mocks/showcase/${photo}`, name, 600, 600) : null,
})

export const MOCK_PEOPLE: Record<string, MockPerson> = {
  aminata: person('Aminata Diallo', 'Chargée de programme', 'IFDD', 'Sénégal', 'temoignage-faye-vignette.jpg'),
  bertrand: person('Bertrand Ndong', "Directeur de l'environnement", "Ministère de l'Environnement", 'Gabon', 'temoignage-koivogui-vignette.jpg'),
  fatou: person('Fatou Sarr', 'Adjointe au maire', 'Ville de Thiès', 'Sénégal', 'temoignage-genevee-vignette.jpg'),
  aissatou: person('Aïssatou Ndiaye', 'Chercheuse', 'Enda Énergie', 'Sénégal', 'temoignage-tirouvi-vignette.jpg'),
  po: person('Pierre-Olivier Tremblay', 'Conseiller', 'Ville de Montréal', 'Canada', null),
  mamadou: person('Mamadou Bah', 'Coordonnateur', 'Réseau des femmes rurales', 'Guinée', null),
  jb: person('Jean-Baptiste Mbarga', 'Maire', 'Commune de Bangangté', 'Cameroun', null),
  sophie: person('Sophie Lavoie', 'Conseillère', "Fonds pour l'adaptation", 'Canada', null),
  koffi: person('Koffi Agbodjan', 'Directeur', "Agence béninoise pour l'environnement", 'Bénin', null),
  hamid: person('Hamid Ould Ahmed', 'Négociateur', "Ministère de l'Environnement", 'Mauritanie', null),
  hans: person('Hans Becker', 'Chef de projet PACO', 'GIZ', 'Allemagne', null),
  clemence: person('Clémence Ndayishimiye', 'Enseignante-chercheuse', 'Université du Burundi', 'Burundi', null),
}

export const themesOf = (pairs: [string, string][]): WebinarTheme[] => pairs.map(([title, body]) => ({ title: fr(title), body: fr(body) }))

// ---------------------------------------------------------------------------
// Inscrits : engendrés de façon déterministe à partir de quelques listes
// ---------------------------------------------------------------------------

export const FIRST_NAMES = ['Mariam', 'Yves', 'Nadège', 'Ousmane', 'Claire', 'Hamza', 'Rachel', 'Aïcha', 'Bintou', 'Patrice', 'Lina', 'Moussa', 'Estelle', 'Didier', 'Sylvie', 'Komlan', 'Théo', 'Awa', 'Ibrahim', 'Grâce']
export const LAST_NAMES = ['Ouédraogo', 'Tchoumi', 'Kouassi', 'Faye', 'Rakotomalala', 'El Idrissi', 'Mukendi', 'Mahamadou', 'Coulibaly', 'Nzé', 'Haddad', 'Diop', 'Hounkpè', 'Kabongo', 'Ango', 'Amegah', 'Girard', 'Traoré', 'Sow', 'Mbemba']
export const ORGANIZATIONS = ['Commune de Koudougou', 'Université de Dschang', "Ministère de l'Environnement", 'Enda Énergie', 'Région Analamanga', "Agence marocaine de l'efficacité énergétique", 'Hôtel de ville de Kinshasa', 'Ville de Niamey', 'Conseil régional de Sikasso', 'Union des communes du Togo', 'Cités Unies France']
export const COUNTRIES: I18nText[] = [
  fr('Burkina Faso'), fr('Cameroun', 'Cameroon'), fr("Côte d'Ivoire"), fr('Sénégal', 'Senegal'), fr('Madagascar'), fr('Maroc', 'Morocco'),
  fr('RD Congo', 'DR Congo'), fr('Niger'), fr('Mali'), fr('Gabon'), fr('Tunisie', 'Tunisia'), fr('Bénin', 'Benin'), fr('Togo'), fr('France'),
]
export const ORIGINS: I18nText[] = [fr("Courriel d'annonce", 'Announcement email'), fr('LinkedIn'), fr('WhatsApp'), fr('Site du ePavillon', 'ePavillon website'), fr('Partenaires', 'Partners')]

// ---------------------------------------------------------------------------
// Profils du cycle (maquette, 702 personnes)
// ---------------------------------------------------------------------------

const slice = (code: string, label: I18nText, count: number, kind: WebinarStatSlice['kind'] = 'value'): WebinarStatSlice => ({ code, label, count, kind })

export const CYCLE_PROFILE = {
  gender: [slice('female', fr('Femmes', 'Women'), 318), slice('male', fr('Hommes', 'Men'), 351), slice('other', fr('Autre', 'Other'), 4), slice('unknown', fr('Non renseigné', 'Not stated'), 29, 'unknown')],
  age_range: [
    slice('under_25', fr('Moins de 25 ans', 'Under 25'), 74), slice('25_34', fr('25 à 34 ans', '25 to 34'), 249), slice('35_44', fr('35 à 44 ans', '35 to 44'), 198),
    slice('45_54', fr('45 à 54 ans', '45 to 54'), 102), slice('55_plus', fr('55 ans et plus', '55 and over'), 47), slice('unknown', fr('Non renseigné', 'Not stated'), 32, 'unknown'),
  ],
  professional_status: [
    slice('employee', fr('Salarié', 'Employee'), 398), slice('student', fr('Étudiant', 'Student'), 121), slice('entrepreneur', fr('Entrepreneur'), 63),
    slice('unemployed', fr('Sans emploi', 'Unemployed'), 41), slice('other', fr('Autre', 'Other'), 38), slice('unknown', fr('Non renseigné', 'Not stated'), 41, 'unknown'),
  ],
  countries: [
    slice('SN', fr('Sénégal', 'Senegal'), 74), slice('CI', fr("Côte d'Ivoire"), 68), slice('CM', fr('Cameroun', 'Cameroon'), 61), slice('BJ', fr('Bénin', 'Benin'), 52),
    slice('BF', fr('Burkina Faso'), 47), slice('CD', fr('RD Congo', 'DR Congo'), 44), slice('TG', fr('Togo'), 39), slice('MA', fr('Maroc', 'Morocco'), 33),
    slice('FR', fr('France'), 31), slice('MG', fr('Madagascar'), 28), slice('NE', fr('Niger'), 26), slice('TN', fr('Tunisie', 'Tunisia'), 22),
    slice('others', fr('19 autres pays', '19 other countries'), 177, 'others'),
  ],
  regions: [
    slice('west', fr("Afrique de l'Ouest", 'West Africa'), 336), slice('central', fr('Afrique centrale', 'Central Africa'), 158), slice('maghreb', fr('Maghreb'), 71),
    slice('europe', fr('Europe'), 52), slice('indian', fr('Océan Indien', 'Indian Ocean'), 44), slice('americas', fr('Amériques', 'Americas'), 31), slice('asia', fr('Asie-Pacifique', 'Asia-Pacific'), 10),
  ],
  origins: [
    slice('courriel', fr("Courriel d'annonce", 'Announcement email'), 362), slice('linkedin', fr('LinkedIn'), 171), slice('whatsapp', fr('WhatsApp'), 138),
    slice('site', fr('Site du ePavillon', 'ePavillon website'), 119), slice('partenaires', fr('Partenaires (GIZ)', 'Partners (GIZ)'), 84), slice('unknown', fr('Lien direct ou inconnu', 'Direct link or unknown'), 69, 'unknown'),
  ],
  organizations: [
    { name: "Ministère de l'Environnement et du Développement durable", hint: 'Sénégal ; 3 dénominations regroupées', first: 18, second: 31 },
    { name: 'Université Cheikh Anta Diop', hint: 'Sénégal', first: 15, second: 22 },
    { name: 'Enda Énergie', hint: 'Sénégal', first: 12, second: 19 },
    { name: 'GIZ', hint: 'bureaux de 6 pays', first: 11, second: 24 },
    { name: "Agence béninoise pour l'environnement", hint: 'Bénin', first: 10, second: 17 },
    { name: 'Union des communes du Togo', hint: 'Togo', first: 8, second: 14 },
  ],
}
