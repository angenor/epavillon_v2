/**
 * Audience des activités : la vue annoncée par la page publique, et sa lecture
 * au back-office (onglet « Audience » de la fiche d'édition).
 */
import type { ActivityViewInput, AudiencePeriod, EventAudience, SessionAudience } from '~/types/audience'
import type { EventId, SessionId } from '~/types/shared'
import type { ApiTransport } from './proposal-review'

export function createAudienceApi({ call, send }: Pick<ApiTransport, 'call' | 'send'>) {
  const periode = (p: AudiencePeriod) => ({ from: p.from ?? undefined, to: p.to ?? undefined })
  return {
    /** Toujours sans réponse : l'API ignore en silence un robot ou une activité non publiée. */
    recordView: (sessionId: SessionId, payload: ActivityViewInput): Promise<void> =>
      send(`/audience/sessions/${sessionId}/views`, payload, () => undefined),
    edition: (eventId: EventId, period: AudiencePeriod): Promise<EventAudience> =>
      call('/admin/audience', (m) => m.eventAudience(eventId), { event_id: eventId, ...periode(period) }),
    activity: (sessionId: SessionId, period: AudiencePeriod): Promise<SessionAudience> =>
      call(`/admin/audience/sessions/${sessionId}`, (m) => m.sessionAudience(sessionId), periode(period)),
  }
}
