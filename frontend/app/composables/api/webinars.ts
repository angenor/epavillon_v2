/**
 * Les webinaires du site public : sa part de `useApi()`. Routes pas encore
 * servies (12/11) : `pending()` lit les exemples et le dit. Le jour où l'API
 * répond, `pending` devient `call`, et `callOrNull` pour les deux fiches (404 :
 * cycle ou séance inconnus, non publiés).
 *
 * L'inscription et l'accès au direct ne sont pas ici : ce sont ceux des
 * activités (`pavillon.inscrire`, `meetings.access`).
 */
import type { WebinarCyclePage, WebinarListPage, WebinarSessionPage } from '~/types/webinar'
import type { ApiTransport } from './proposal-review'

export function createWebinarsApi({ pending }: Pick<ApiTransport, 'pending'>) {
  return {
    list: (): Promise<WebinarListPage> => pending('/webinars', (m) => m.webinarList()),

    /** Nul : cycle inconnu, non publié, ou réunion ponctuelle (elle n'a pas de page de cycle). */
    cycle: (slug: string): Promise<WebinarCyclePage | null> => pending(`/webinars/${slug}`, (m) => m.webinarCycle(slug)),

    /** `slug` : le cycle, ou la réunion ponctuelle. Nulle : séance inconnue ou non publiée. */
    session: (slug: string, session: string): Promise<WebinarSessionPage | null> =>
      pending(`/webinars/${slug}/sessions/${session}`, (m) => m.webinarSession(slug, session)),
  }
}
