/**
 * Les webinaires sans API (12/11) : le cycle PACO et une réunion ponctuelle sur
 * Teams, composés en réponses de `GET /webinars…` d'après `types/webinar.ts`.
 * Les textes sont dans `webinars-paco.ts`. Les dates sont celles de la maquette :
 * l'état d'une séance (passée, à venir) se calcule à la lecture, comme la vue.
 */
import type { I18nText } from '~/types/shared'
import type { AttachedImage } from '~/types/media'
import type { PublicEditionRow, PublicScheduleRow } from '~/types/views'
import type { SessionOrganization } from '~/types/programme/session'
import type {
  WebinarCycleCard,
  WebinarCyclePage,
  WebinarCycleRef,
  WebinarListPage,
  WebinarPartner,
  WebinarPersonRef,
  WebinarPlatform,
  WebinarRecurrence,
  WebinarReplayCard,
  WebinarSessionCard,
  WebinarSessionLink,
  WebinarSessionPage,
  WebinarSpeaker,
  WebinarTimelineItem,
} from '~/types/webinar'
import { EVENT } from './ids'
import { publicEditions } from './home'
import { COP_MEETING, PACO_AUDIENCE, PACO_PARTNERS, PACO_PEOPLE, PACO_PLANNED, PACO_SESSIONS, type PacoSessionText } from './webinars-paco'

const fr = (text: string): I18nText => ({ fr: text })
const hex = (prefix: string, n: number) => `0199b000-0000-7000-8000-${prefix}${String(n).padStart(12 - prefix.length, '0')}`
const slugOf = (text: string) =>
  text
    .normalize('NFD')
    .replace(/\p{M}/gu, '')
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-|-$/g, '')

function image(file: string, alt: string, n: number): AttachedImage {
  return {
    asset_id: hex('a', n),
    url: `/mocks/covers/${file}`,
    width: 1600,
    height: 900,
    alt_text: fr(alt),
    caption: null,
    credit: 'IFDD',
    sources: {},
  }
}

const UTC = 'UTC'
const PACO_COLOR = '#00A1E4'
const COP_EVENT_ID = hex('e', 2)

const ZOOM: WebinarPlatform = { provider: 'zoom', teams_mode: null, external_registration_url: null }
const TEAMS: WebinarPlatform = { provider: 'teams', teams_mode: 'gateway', external_registration_url: null }

const RECURRENCE: WebinarRecurrence = {
  frequency: 'monthly',
  weekday: 4,
  week_of_month: -1,
  local_start: '14:00',
  local_end: '15:30',
  timezone: UTC,
}

const PACO_REF: WebinarCycleRef = { event_id: EVENT.paco2026, slug: 'paco', title: fr('Webinaires PACO'), color: PACO_COLOR }

function baseEdition(): PublicEditionRow {
  const row = publicEditions().find((edition) => edition.id === EVENT.paco2026)
  if (!row) throw new Error('Édition PACO absente des exemples')
  return row
}

function pacoEdition(): PublicEditionRow {
  return {
    ...baseEdition(),
    slug: 'paco',
    title: fr('Webinaires PACO'),
    acronym: 'PACO',
    edition_label: 'PACO',
    timezone: UTC,
    city: null,
    country_id: null,
    country_code: null,
    country_name: null,
    banner: image('cycle-paco-32-9.jpg', "Grille de vignettes de participants lors d'un webinaire du cycle PACO", 1),
    cover: image('cycle-paco-16-9.jpg', "Grille de vignettes de participants lors d'un webinaire du cycle PACO", 2),
  }
}

function copEdition(): PublicEditionRow {
  return {
    ...baseEdition(),
    id: COP_EVENT_ID,
    slug: COP_MEETING.slug,
    title: fr(COP_MEETING.title),
    acronym: null,
    edition_label: null,
    timezone: COP_MEETING.timezone,
    starts_at: COP_MEETING.starts_at,
    ends_at: COP_MEETING.ends_at,
    city: null,
    country_id: null,
    country_code: null,
    country_name: null,
    banner: image('pavillon-cop31-32-9.jpg', 'Pavillon de la Francophonie à la CdP31', 3),
    cover: image('pavillon-cop31-16-9.jpg', 'Pavillon de la Francophonie à la CdP31', 4),
    logo_inverse: null,
  }
}

// ---------------------------------------------------------------------------
// Séances du cycle
// ---------------------------------------------------------------------------

interface PacoSession {
  text: PacoSessionText
  id: string
  slug: string
  starts_at: string
  ends_at: string
  cover: AttachedImage
}

const PACO: PacoSession[] = PACO_SESSIONS.map((text, index) => ({
  text,
  id: hex('5', index + 1),
  slug: slugOf(text.title),
  starts_at: `${text.date}T14:00:00Z`,
  ends_at: `${text.date}T15:30:00Z`,
  cover: image(text.cover, text.title, 100 + index),
}))

const isPast = (session: { ends_at: string }, now: number) => Date.parse(session.ends_at) <= now

function temporal(session: { starts_at: string; ends_at: string }, now: number): PublicScheduleRow['temporal_state'] {
  if (Date.parse(session.ends_at) <= now) return 'past'
  return Date.parse(session.starts_at) <= now ? 'ongoing' : 'upcoming'
}

function scheduleRow(
  base: { id: string; slug: string; starts_at: string; ends_at: string; cover: AttachedImage | null; youtube?: string | null; duration?: number | null },
  eventId: string,
  timezone: string,
  title: string,
  subtitle: string,
  now: number,
): PublicScheduleRow {
  const state = temporal(base, now)
  return {
    id: base.id,
    event_id: eventId,
    event_day_id: null,
    proposal_id: null,
    slug: base.slug,
    title: fr(title),
    summary: fr(subtitle),
    starts_at: base.starts_at,
    ends_at: base.ends_at,
    timezone,
    format: 'online',
    status: state === 'past' ? 'completed' : 'scheduled',
    room_id: null,
    room_name: fr('En ligne'),
    organization_id: null,
    organization_name: null,
    organization_acronym: null,
    organization_country_code: null,
    organization_country: null,
    is_streamed: false,
    broadcast_channel_id: null,
    capacity: 300,
    tracks: [],
    cover: base.cover,
    temporal_state: state,
    registered_count: 0,
    theme_codes: [],
    themes: [],
    waitlist_enabled: true,
    registration_required: true,
    registration_opens_at: null,
    registration_closes_at: base.ends_at,
    language_codes: ['fr'],
    replay_url: base.youtube ? `https://www.youtube.com/watch?v=${base.youtube}` : null,
    replay_duration_seconds: base.duration ?? null,
  }
}

const pacoRow = (session: PacoSession, now: number) =>
  scheduleRow(
    { ...session, youtube: isPast(session, now) ? session.text.youtube : null, duration: session.text.duration },
    EVENT.paco2026,
    UTC,
    session.text.title,
    session.text.subtitle,
    now,
  )

const personRef = (key: string): WebinarPersonRef => ({ person_key: slugOf(PACO_PEOPLE[key]?.name ?? key), display_name: PACO_PEOPLE[key]?.name ?? key, avatar: null })

function pacoSpeakers(session: PacoSession): WebinarSpeaker[] {
  return session.text.panel.map((key, index) => {
    const person = PACO_PEOPLE[key]
    return {
      id: hex('7', Number(session.id.slice(-3)) * 20 + index),
      session_id: session.id,
      role: index === 0 ? 'moderator' : key === 'amegan' ? 'keynote' : 'panelist',
      job_title_snapshot: person?.job ?? null,
      organization_snapshot: person?.organization ?? null,
      bio: person ? fr(person.bio) : null,
      sort_order: index,
      created_at: '2026-01-05T09:00:00Z',
      display_name: person?.name ?? key,
      avatar: null,
      person_key: slugOf(person?.name ?? key),
      cycle_session_count: PACO.filter((other) => other.text.panel.includes(key)).length,
    }
  })
}

function partnersOf(sessionId: string, list: [string, string, ...string[]][]): SessionOrganization[] {
  return list.map(([acronym, name], index) => ({
    session_id: sessionId,
    organization_id: hex('0', 900 + index),
    role: 'partner',
    sort_order: index,
    added_at: '2026-01-05T09:00:00Z',
    name,
    acronym,
    logo: null,
  }))
}

function timelineItem(session: PacoSession, now: number): WebinarTimelineItem {
  return {
    session_id: session.id,
    slug: session.slug,
    short_title: fr(session.text.short),
    title: fr(session.text.title),
    starts_at: session.starts_at,
    ends_at: session.ends_at,
    timezone: UTC,
    series_number: session.text.num,
    has_replay: isPast(session, now) && Boolean(session.text.youtube || session.text.duration),
  }
}

function pacoTimeline(now: number): WebinarTimelineItem[] {
  return [
    ...PACO.map((session) => timelineItem(session, now)),
    ...PACO_PLANNED.map((planned) => ({
      session_id: null,
      slug: null,
      short_title: fr(planned.short),
      title: fr(planned.title),
      starts_at: planned.starts_at,
      ends_at: planned.ends_at,
      timezone: UTC,
      series_number: planned.num,
      has_replay: false,
    })),
  ]
}

function pacoCard(session: PacoSession): WebinarSessionCard {
  return {
    session_id: session.id,
    slug: session.slug,
    event_slug: 'paco',
    cycle_title: PACO_REF.title,
    title: fr(session.text.title),
    subtitle: fr(session.text.subtitle),
    starts_at: session.starts_at,
    ends_at: session.ends_at,
    timezone: UTC,
    availability: 'open',
    platform: ZOOM,
    speakers: session.text.panel.map(personRef),
  }
}

const plannedCards = (): WebinarSessionCard[] =>
  PACO_PLANNED.map((planned) => ({
    session_id: null,
    slug: null,
    event_slug: 'paco',
    cycle_title: PACO_REF.title,
    title: fr(planned.title),
    subtitle: fr(planned.subtitle),
    starts_at: planned.starts_at,
    ends_at: planned.ends_at,
    timezone: UTC,
    availability: 'planned',
    platform: ZOOM,
    speakers: [],
  }))

const COP_ID = hex('5', 99)
const copSession = { id: COP_ID, slug: 'restitution', starts_at: COP_MEETING.starts_at, ends_at: COP_MEETING.ends_at, cover: image('pavillon-cop31-16-9.jpg', COP_MEETING.title, 300) }

function copCard(): WebinarSessionCard {
  return {
    session_id: COP_ID,
    slug: copSession.slug,
    event_slug: COP_MEETING.slug,
    cycle_title: null,
    title: fr(COP_MEETING.title),
    subtitle: fr(COP_MEETING.subtitle),
    starts_at: COP_MEETING.starts_at,
    ends_at: COP_MEETING.ends_at,
    timezone: COP_MEETING.timezone,
    availability: 'open',
    platform: TEAMS,
    speakers: COP_MEETING.panel.map((person) => ({ person_key: person.key, display_name: person.name, avatar: null })),
  }
}

// ---------------------------------------------------------------------------
// Les trois réponses
// ---------------------------------------------------------------------------

export function webinarList(now: number = Date.now()): WebinarListPage {
  const open = PACO.filter((session) => !isPast(session, now)).map(pacoCard)
  const upcoming = [...open, copCard(), ...plannedCards()].sort((a, b) => a.starts_at.localeCompare(b.starts_at))
  const cycles: WebinarCycleCard[] = [
    {
      event_id: EVENT.paco2026,
      slug: 'paco',
      title: PACO_REF.title,
      tagline: fr("Adaptation au changement climatique dans l'espace francophone."),
      cover: image('cycle-paco-16-9.jpg', "Grille de vignettes de participants lors d'un webinaire du cycle PACO", 2),
      color: PACO_COLOR,
      recurrence: RECURRENCE,
      next_session: open[0] ?? null,
      replay_count: PACO.filter((session) => isPast(session, now)).length,
    },
  ]
  return { upcoming, cycles }
}

export function webinarCycle(slug: string, now: number = Date.now()): WebinarCyclePage | null {
  if (slug !== 'paco') return null
  const past = PACO.filter((session) => isPast(session, now))
  const open = PACO.filter((session) => !isPast(session, now))
  const next = open[0] ?? null
  const nextCountries = next ? new Set(next.text.panel.map((key) => PACO_PEOPLE[key]?.country)).size : 0
  return {
    cycle: {
      ...PACO_REF,
      tagline: fr(
        "Un cycle mensuel sur l'adaptation au changement climatique dans l'espace francophone : décideurs, chercheurs, collectivités et société civile partagent ce qui fonctionne sur le terrain.",
      ),
      about: fr(
        "<p>Les webinaires PACO réunissent chaque mois des actrices et acteurs de l'adaptation de toute la Francophonie autour d'un thème : collectivités, santé, données, financement, biodiversité. Chaque séance fait intervenir une institution, une ou un chercheur et une expérience de terrain.</p><p>Le cycle s'inscrit dans l'action « Renforcement des capacités et de la collaboration des pays francophones sur l'adaptation au changement climatique et l'accès au financement », mise en œuvre par l'IFDD avec l'appui du programme régional PACO, financé par le BMUKN au titre de l'Initiative internationale pour le climat (IKI) et mis en œuvre par la GIZ.</p>",
      ),
      banner: image('cycle-paco-32-9.jpg', "Grille de vignettes de participants lors d'un webinaire du cycle PACO", 1),
      recurrence: RECURRENCE,
      platform: ZOOM,
    },
    figures: {
      session_count: past.length,
      first_session_at: PACO[0]?.starts_at ?? null,
      participant_count: past.reduce((sum, session) => sum + session.text.attendance, 0),
      country_count: 41,
    },
    next_session: next ? pacoCard(next) : null,
    next_session_country_count: nextCountries,
    upcoming: [...open.slice(1).map(pacoCard), ...plannedCards()],
    timeline: pacoTimeline(now),
    replays: [...past].reverse().map((session) => ({
      session_id: session.id,
      slug: session.slug,
      title: fr(session.text.title),
      starts_at: session.starts_at,
      timezone: UTC,
      series_number: session.text.num,
      thumbnail: session.cover,
      youtube_id: session.text.youtube,
      duration_seconds: session.text.duration,
      has_documents: session.text.documents,
      speakers: session.text.panel.map(personRef),
    })) satisfies WebinarReplayCard[],
    partners: PACO_PARTNERS.map(([acronym, name, role], index): WebinarPartner => ({
      organization_id: hex('0', 900 + index),
      name,
      acronym,
      logo: null,
      role: fr(role),
    })),
  }
}

const link = (session: PacoSession | undefined, now: number): WebinarSessionLink | null =>
  session
    ? { slug: session.slug, title: fr(session.text.title), starts_at: session.starts_at, timezone: UTC, registration_open: !isPast(session, now) }
    : null

const plannedLink = (): WebinarSessionLink | null => {
  const planned = PACO_PLANNED[0]
  return planned ? { slug: null, title: fr(planned.title), starts_at: planned.starts_at, timezone: UTC, registration_open: false } : null
}

const paragraphs = (list: string[]) => fr(list.map((text) => `<p>${text}</p>`).join(''))

export function webinarSession(eventSlug: string, sessionSlug: string, now: number = Date.now()): WebinarSessionPage | null {
  if (eventSlug === COP_MEETING.slug && sessionSlug === copSession.slug) return copPage(now)
  if (eventSlug !== 'paco') return null
  const index = PACO.findIndex((session) => session.slug === sessionSlug)
  const session = PACO[index]
  if (!session) return null
  const text = session.text
  const ended = isPast(session, now)
  return {
    edition: pacoEdition(),
    cycle: PACO_REF,
    session: pacoRow(session, now),
    context: paragraphs(text.context),
    content: {
      edition_label: fr(text.edition),
      series_number: text.num,
      general_objective: fr(text.goal),
      specific_objectives: text.objectives.map(fr),
      target_audience: (text.audience.length ? text.audience : PACO_AUDIENCE).map(fr),
      themes: text.themes.map(([title, description]) => ({ title: fr(title), description: description ? fr(description) : null })),
    },
    platform: ZOOM,
    speakers: pacoSpeakers(session),
    partners: partnersOf(session.id, PACO_PARTNERS),
    documents: ended && text.documents
      ? [{ asset_id: hex('d', index + 1), url: '/mocks/documents/presentation.pdf', mime_type: 'application/pdf', bytes: 2_400_000, filename: 'presentations.pdf', caption: fr('Présentations des panélistes (PDF)') }]
      : [],
    // La séance du 26 février 2026 montre le replay déposé dans la médiathèque, les autres YouTube.
    replay: !ended
      ? null
      : text.date === '2026-02-26'
        ? { source: 'file', url: 'https://interactive-examples.mdn.mozilla.net/media/cc0-videos/flower.mp4', mime_type: 'video/mp4', duration_seconds: text.duration }
        : text.youtube
          ? { source: 'youtube', youtube_id: text.youtube, duration_seconds: text.duration }
          : null,
    previous: link(PACO[index - 1], now),
    next: link(PACO[index + 1], now) ?? plannedLink(),
    timeline: pacoTimeline(now),
  }
}

function copPage(now: number): WebinarSessionPage {
  const speakers: WebinarSpeaker[] = COP_MEETING.panel.map((person, index) => ({
    id: hex('7', 9000 + index),
    session_id: COP_ID,
    role: index === 0 ? 'moderator' : 'panelist',
    job_title_snapshot: person.job,
    organization_snapshot: person.organization,
    bio: fr(person.bio),
    sort_order: index,
    created_at: '2026-11-01T09:00:00Z',
    display_name: person.name,
    avatar: null,
    person_key: person.key,
    cycle_session_count: 1,
  }))
  return {
    edition: copEdition(),
    cycle: null,
    session: scheduleRow(copSession, COP_EVENT_ID, COP_MEETING.timezone, COP_MEETING.title, COP_MEETING.subtitle, now),
    context: paragraphs(COP_MEETING.context),
    content: {
      edition_label: fr(COP_MEETING.edition),
      series_number: null,
      general_objective: fr(COP_MEETING.goal),
      specific_objectives: COP_MEETING.objectives.map(fr),
      target_audience: COP_MEETING.audience.map(fr),
      themes: (COP_MEETING.themes as [string, string][]).map(([title, description]) => ({ title: fr(title), description: description ? fr(description) : null })),
    },
    platform: TEAMS,
    speakers,
    partners: partnersOf(COP_ID, COP_MEETING.partners as [string, string][]),
    documents: [],
    replay: null,
    previous: null,
    next: null,
    timeline: [],
  }
}

/** La ligne de programme d'une séance de webinaire : l'inscription simulée (`pavillon.inscrire`) la retrouve ici. */
export function webinarScheduleRow(sessionId: string, now: number = Date.now()): PublicScheduleRow | null {
  if (sessionId === COP_ID) return scheduleRow(copSession, COP_EVENT_ID, COP_MEETING.timezone, COP_MEETING.title, COP_MEETING.subtitle, now)
  const session = PACO.find((candidate) => candidate.id === sessionId)
  return session ? pacoRow(session, now) : null
}
