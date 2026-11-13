/**
 * Les webinaires du site public : sa part de `useApi()`, servie depuis le 13/11.
 * Les deux fiches passent par `callOrNull` : un 404 (cycle ou séance inconnus,
 * non publiés) est une réponse.
 *
 * L'inscription et l'accès au direct ne sont pas ici : ce sont ceux des
 * activités (`pavillon.inscrire`, `meetings.access`).
 */
import type { WebinarCyclePage, WebinarListPage, WebinarSessionPage } from '~/types/webinar'
import type { ApiTransport } from './proposal-review'

export function createWebinarsApi({ call, callOrNull }: Pick<ApiTransport, 'call' | 'callOrNull'>) {
  return {
    list: (): Promise<WebinarListPage> => call('/webinars', (m) => m.webinarList()),

    /** Nul : cycle inconnu, non publié, ou réunion ponctuelle (elle n'a pas de page de cycle). */
    cycle: (slug: string): Promise<WebinarCyclePage | null> => callOrNull(`/webinars/${slug}`, (m) => m.webinarCycle(slug)),

    /** `slug` : le cycle, ou la réunion ponctuelle. Nulle : séance inconnue ou non publiée. */
    session: (slug: string, session: string): Promise<WebinarSessionPage | null> =>
      callOrNull(`/webinars/${slug}/sessions/${session}`, (m) => m.webinarSession(slug, session)),
  }
}
