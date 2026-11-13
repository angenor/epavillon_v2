import type { WebinarReplayCard, WebinarTimelineItem } from '~/types/webinar'
import { dayKeyInZone } from './datetime.ts'

/**
 * Les webinaires (12/11) : état d'une séance, filtres de la médiathèque, pauses
 * du cycle, grille de l'année, dessin du bloc « Contenu ». Sans Vue, pour les tests.
 */

/**
 * `today` : le jour même, avant l'heure ; la salle s'ouvre `ROOM_OPENS_MIN`
 * minutes avant. Une séance de webinaire n'est jamais diffusée (`is_streamed`
 * faux) : son « en direct » vient de l'horloge, pas de la régie.
 */
export type WebinarState = 'upcoming' | 'today' | 'live' | 'past' | 'cancelled'

export const ROOM_OPENS_MIN = 15

export interface WebinarClockSession {
  starts_at: string
  ends_at: string
  timezone: string
  status?: string
  temporal_state?: string
}

export function webinarStateAt(session: WebinarClockSession, now: number | null): WebinarState {
  if (session.status === 'cancelled' || session.temporal_state === 'cancelled') return 'cancelled'
  if (session.status === 'completed') return 'past'
  // Avant le montage, l'état du serveur : le rendu ne change pas à l'hydratation.
  if (now === null) {
    if (session.temporal_state === 'past') return 'past'
    if (session.temporal_state === 'ongoing') return 'live'
    return 'upcoming'
  }
  const start = Date.parse(session.starts_at)
  const end = Date.parse(session.ends_at)
  if (now >= end) return 'past'
  if (now >= start) return 'live'
  return dayKeyInZone(now, session.timezone) === dayKeyInZone(start, session.timezone) ? 'today' : 'upcoming'
}

/** La salle est ouverte : on peut entrer, la séance n'a pas commencé ou bat son plein. */
export function webinarRoomOpen(session: WebinarClockSession, now: number | null): boolean {
  if (now === null) return false
  return now >= Date.parse(session.starts_at) - ROOM_OPENS_MIN * 60_000 && now < Date.parse(session.ends_at)
}

/** Minuscules, sans accents ni espaces en trop : « Touré » se trouve en tapant « toure ». */
export function foldSearch(text: string): string {
  return text.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase().replace(/\s+/g, ' ').trim()
}

export interface ReplayFilter {
  query: string
  year: string | null
  person: string | null
}

/** Années des replays, la plus récente d'abord, dans le fuseau de chaque séance. */
export function replayYears(cards: WebinarReplayCard[]): string[] {
  return [...new Set(cards.map((card) => dayKeyInZone(card.starts_at, card.timezone).slice(0, 4)))].sort().reverse()
}

/** La médiathèque filtrée : titre ou panéliste, année, et une personne choisie. `title` résout le titre multilingue. */
export function filterReplays(
  cards: WebinarReplayCard[],
  filter: ReplayFilter,
  title: (card: WebinarReplayCard) => string,
): WebinarReplayCard[] {
  const query = foldSearch(filter.query)
  return cards.filter((card) => {
    if (filter.year && dayKeyInZone(card.starts_at, card.timezone).slice(0, 4) !== filter.year) return false
    if (filter.person && !card.speakers.some((speaker) => speaker.person_key === filter.person)) return false
    if (!query) return true
    const haystack = foldSearch([title(card), ...card.speakers.map((speaker) => speaker.display_name)].join(' '))
    return haystack.includes(query)
  })
}

const monthKey = (value: string, timeZone: string) => dayKeyInZone(value, timeZone).slice(0, 7)

function nextMonth(key: string): string {
  const [year, month] = key.split('-').map(Number)
  const date = new Date(Date.UTC(year ?? 0, month ?? 1, 1))
  return `${date.getUTCFullYear()}-${String(date.getUTCMonth() + 1).padStart(2, '0')}`
}

/**
 * Les mois sautés d'un cycle mensuel entre deux séances consécutives :
 * « Pas de séance en décembre ». Clé du mois `AAAA-MM`, après la séance d'indice `after`.
 */
export function monthlyPauses(sessions: { starts_at: string; timezone: string }[]): { after: number; months: string[] }[] {
  const pauses: { after: number; months: string[] }[] = []
  for (let index = 0; index < sessions.length - 1; index += 1) {
    const current = sessions[index]
    const following = sessions[index + 1]
    if (!current || !following) continue
    const last = monthKey(following.starts_at, following.timezone)
    const months: string[] = []
    for (let key = nextMonth(monthKey(current.starts_at, current.timezone)); key < last; key = nextMonth(key)) months.push(key)
    if (months.length) pauses.push({ after: index, months })
  }
  return pauses
}

/** L'année du cycle, un mois une case : la séance du mois, ou rien. */
export function yearGrid(timeline: WebinarTimelineItem[], year: string): (WebinarTimelineItem | null)[] {
  return Array.from({ length: 12 }, (_, month) => {
    const key = `${year}-${String(month + 1).padStart(2, '0')}`
    return timeline.find((item) => monthKey(item.starts_at, item.timezone) === key) ?? null
  })
}

/**
 * Le dessin « Bento » (maquette, variante A) : le premier thème en grande tuile
 * sur la photo (4 colonnes sur 6, deux rangs), les deux suivants à côté, le
 * reste en rangées de trois au plus, qui remplissent toujours la largeur.
 */
export function bentoSpans(count: number): { columns: number; rows: number }[] {
  return Array.from({ length: count }, (_, index) => {
    if (count === 1) return { columns: 6, rows: 1 }
    if (count === 2) return { columns: index === 0 ? 4 : 2, rows: 1 }
    if (index === 0) return { columns: 4, rows: 2 }
    if (index < 3) return { columns: 2, rows: 1 }
    const rest = count - 3
    const rowStart = index - 3 - ((index - 3) % 3)
    return { columns: 6 / Math.min(3, rest - rowStart), rows: 1 }
  })
}

const THEME_ICONS: [RegExp, string][] = [
  [/sante|epidem|malad|canicul|sanitaire/, 'droplet'],
  [/donnee|suivi|outil|mesur|indicat|evaluat|essai|method|calcul/, 'chart'],
  [/intelligence|\bia\b|numeri|technolog|innov|scientif/, 'monitor'],
  [/carbone|emission|bilan/, 'sprout'],
  [/\beau\b|hydro|cotier|littoral|mer\b/, 'wave'],
  [/justice|equit|genre|inclusi|droit|vulnerab/, 'handshake'],
  [/restaur|ecosyst|biodivers|foret|nature|conserv|mangrove/, 'tree'],
  [/jeune|educat|sensibil|ecole|format|capacit/, 'users'],
  [/savoir|connaiss|autochton|endogen|communaut|tradition/, 'book'],
  [/financ|budget|fonds|guichet|dossier/, 'coins'],
  [/gouvernance|politique|institution|plans? nation|collectiv|local|territ/, 'building'],
  [/climat|meteo|pluie|risque/, 'globe'],
  [/cas|experience|exemple|action|echelle|pratique|solution|temoign/, 'mic'],
]
const SPARE_ICONS = ['document', 'star', 'grid', 'chat', 'globe']

/** Un pictogramme par thème, sans doublon dans la séance : le titre compte avant la phrase. */
export function themeIcons(themes: { title: string; description: string }[]): string[] {
  const used = new Set<string>()
  return themes.map((theme) => {
    const candidates = [theme.title, theme.description].flatMap((text) =>
      THEME_ICONS.filter(([pattern]) => pattern.test(foldSearch(text))).map(([, icon]) => icon),
    )
    const icon = candidates.find((name) => !used.has(name)) ?? SPARE_ICONS.find((name) => !used.has(name)) ?? 'document'
    used.add(icon)
    return icon
  })
}

const AUDIENCE_ICONS: [RegExp, string][] = [
  [/sante|epidem/, 'droplet'],
  [/meteo|hydrolog/, 'globe'],
  [/collectiv|municipal|autorites|maire|commune/, 'home'],
  [/ministere|institution|decideur|politique|services|public|point focal|negoci/, 'building'],
  [/aires protegees|conservation|ressources naturelles/, 'tree'],
  [/autochton|communautes/, 'book'],
  [/universit|recherche|chercheu|etudiant|enseignant|format/, 'document'],
  [/jeune|influenc/, 'sprout'],
  [/paysann|cooperativ|entreprise|prive/, 'handshake'],
  [/media|communication/, 'mic'],
  [/bailleur|financ/, 'coins'],
  [/societe civile|ong|mouvement|association/, 'chat'],
  [/innovat|numeri|\bia\b/, 'monitor'],
]

/** Le pictogramme d'un public cible ; à défaut, un groupe. */
export function audienceIcon(audience: string): string {
  const folded = foldSearch(audience)
  return AUDIENCE_ICONS.find(([pattern]) => pattern.test(folded))?.[1] ?? 'users'
}

/**
 * Le rang d'une séance dans la frise : son numéro dans la série s'il est posé,
 * sa place dans le cycle sinon. Une occurrence prévue n'a pas encore de titre.
 */
export function timelineRank(timeline: WebinarTimelineItem[], item: WebinarTimelineItem): number {
  return item.series_number ?? timeline.indexOf(item) + 1
}
