/**
 * Back-office des webinaires : sa part de `useApi()`. L'API n'existe pas encore :
 * tout passe par `pending()` (données d'exemple, et le bandeau le dit). Le chemin
 * de chaque appel est la route attendue, documentée dans `types/admin-webinars.ts`.
 * À l'arrivée de l'API : `call` pour les lectures, `send` pour les écritures.
 */
import type {
  AddWebinarSessionPayload,
  AddWebinarSpeakerPayload,
  AttendanceImportResult,
  CreateWebinarPayload,
  CyclePeopleFilter,
  RegistrantFilter,
  RescheduleWebinarSessionPayload,
  ResendToRegistrantPayload,
  TeamsAttendanceImport,
  TeamsMeetingPayload,
  UpdateWebinarPayload,
  UpdateWebinarSpeakerPayload,
  WebinarCreated,
  WebinarCsvExport,
  WebinarCycleStats,
  WebinarCyclePeoplePage,
  WebinarDetail,
  WebinarListScreen,
  WebinarOccurrence,
  WebinarRegistrantPage,
  WebinarSchedule,
  WebinarSessionConnection,
  WebinarSessionContent,
  WebinarSessionContentPayload,
  WebinarSessionDetail,
  WebinarSessionRow,
  WebinarSessionStats,
  WebinarSpeaker,
  WebinarSpeakerCandidate,
  WebinarSpeakerGroup,
} from '~/types/admin-webinars'
import type { EventId, SessionId, Uuid } from '~/types/shared'

type Mocks = typeof import('~/mocks')
type Pending = <T>(path: string, fromMocks: (m: Mocks) => T | Promise<T>, kind?: 'read' | 'write') => Promise<T>

export function createAdminWebinarsApi({ pending }: { pending: Pending }) {
  const w = (eventId: EventId): string => `/admin/webinars/${eventId}`
  const s = (sessionId: SessionId): string => `/admin/webinar-sessions/${sessionId}`

  return {
    list: (): Promise<WebinarListScreen> => pending('/admin/webinars', (m) => m.webinarAdminList()),
    /** Aperçu des séances d'une règle, avant création (`event.webinar_rule_occurrences`). */
    preview: (payload: WebinarSchedule): Promise<WebinarOccurrence[]> =>
      pending('/admin/webinars/preview', (m) => m.webinarPreview(payload)),
    create: (payload: CreateWebinarPayload): Promise<WebinarCreated> =>
      pending('/admin/webinars', (m) => m.webinarCreate(payload), 'write'),

    detail: (eventId: EventId): Promise<WebinarDetail> => pending(w(eventId), (m) => m.webinarAdminDetail(eventId)),
    update: (eventId: EventId, payload: UpdateWebinarPayload): Promise<WebinarDetail> =>
      pending(w(eventId), (m) => m.webinarAdminUpdate(eventId, payload), 'write'),
    occurrences: (eventId: EventId): Promise<WebinarOccurrence[]> =>
      pending(`${w(eventId)}/occurrences`, (m) => m.webinarOccurrences(eventId)),
    restoreOccurrence: (eventId: EventId, originalDate: string): Promise<WebinarSessionRow> =>
      pending(`${w(eventId)}/occurrences/${originalDate}/restore`, (m) => m.webinarRestore(eventId, originalDate), 'write'),
    sessions: (eventId: EventId): Promise<WebinarSessionRow[]> => pending(`${w(eventId)}/sessions`, (m) => m.webinarSessions(eventId)),
    addSession: (eventId: EventId, payload: AddWebinarSessionPayload): Promise<WebinarSessionRow> =>
      pending(`${w(eventId)}/sessions`, (m) => m.webinarAddSession(eventId, payload), 'write'),
    speakerGroups: (eventId: EventId): Promise<WebinarSpeakerGroup[]> =>
      pending(`${w(eventId)}/speakers`, (m) => m.webinarSpeakerGroups(eventId)),
    people: (eventId: EventId, filter: CyclePeopleFilter, q: string, page: number): Promise<WebinarCyclePeoplePage> =>
      pending(`${w(eventId)}/registrants`, (m) => m.webinarCyclePeople(eventId, filter, q, page)),
    peopleCsv: (eventId: EventId): Promise<WebinarCsvExport> =>
      pending(`${w(eventId)}/registrants.csv`, (m) => m.webinarCyclePeopleCsv(eventId)),
    stats: (eventId: EventId): Promise<WebinarCycleStats> => pending(`${w(eventId)}/stats`, (m) => m.webinarCycleStats(eventId)),

    session: (sessionId: SessionId): Promise<WebinarSessionDetail> => pending(s(sessionId), (m) => m.webinarSessionDetail(sessionId)),
    reschedule: (sessionId: SessionId, payload: RescheduleWebinarSessionPayload): Promise<WebinarSessionRow> =>
      pending(`${s(sessionId)}/schedule`, (m) => m.webinarReschedule(sessionId, payload), 'write'),
    withdraw: (sessionId: SessionId): Promise<WebinarSessionRow> =>
      pending(`${s(sessionId)}/withdraw`, (m) => m.webinarWithdraw(sessionId), 'write'),
    content: (sessionId: SessionId): Promise<WebinarSessionContent> =>
      pending(`${s(sessionId)}/content`, (m) => m.webinarSessionContent(sessionId)),
    saveContent: (sessionId: SessionId, payload: WebinarSessionContentPayload): Promise<WebinarSessionContent> =>
      pending(`${s(sessionId)}/content`, (m) => m.webinarSaveSessionContent(sessionId, payload), 'write'),
    speakers: (sessionId: SessionId): Promise<WebinarSpeaker[]> =>
      pending(`${s(sessionId)}/speakers`, (m) => m.webinarSessionSpeakers(sessionId)),
    addSpeaker: (sessionId: SessionId, payload: AddWebinarSpeakerPayload): Promise<WebinarSpeaker> =>
      pending(`${s(sessionId)}/speakers`, (m) => m.webinarAddSpeaker(sessionId, payload), 'write'),
    updateSpeaker: (sessionId: SessionId, speakerId: Uuid, payload: UpdateWebinarSpeakerPayload): Promise<WebinarSpeaker> =>
      pending(`${s(sessionId)}/speakers/${speakerId}`, (m) => m.webinarUpdateSpeaker(sessionId, speakerId, payload), 'write'),
    removeSpeaker: (sessionId: SessionId, speakerId: Uuid): Promise<{ removed: boolean }> =>
      pending(`${s(sessionId)}/speakers/${speakerId}`, (m) => m.webinarRemoveSpeaker(sessionId, speakerId), 'write'),
    reorderSpeakers: (sessionId: SessionId, speakerIds: Uuid[]): Promise<WebinarSpeaker[]> =>
      pending(`${s(sessionId)}/speakers/order`, (m) => m.webinarReorderSpeakers(sessionId, speakerIds), 'write'),
    speakerCandidates: (q: string): Promise<WebinarSpeakerCandidate[]> =>
      pending('/admin/webinar-speakers/candidates', (m) => m.webinarSpeakerCandidates(q)),
    registrants: (sessionId: SessionId, filter: RegistrantFilter, q: string, page: number): Promise<WebinarRegistrantPage> =>
      pending(`${s(sessionId)}/registrants`, (m) => m.webinarRegistrants(sessionId, filter, q, page)),
    registrantsCsv: (sessionId: SessionId): Promise<WebinarCsvExport> =>
      pending(`${s(sessionId)}/registrants.csv`, (m) => m.webinarRegistrantsCsv(sessionId)),
    resend: (sessionId: SessionId, registrationId: Uuid, payload: ResendToRegistrantPayload): Promise<{ sent: boolean }> =>
      pending(`${s(sessionId)}/registrants/${registrationId}/resend`, (m) => m.webinarResend(sessionId, registrationId), 'write'),
    sessionStats: (sessionId: SessionId): Promise<WebinarSessionStats> =>
      pending(`${s(sessionId)}/stats`, (m) => m.webinarSessionStats(sessionId)),

    setTeamsLink: (sessionId: SessionId, payload: TeamsMeetingPayload): Promise<WebinarSessionConnection> =>
      pending(`/admin/sessions/${sessionId}/meeting/teams`, (m) => m.webinarSetTeams(sessionId, payload), 'write'),
    /** Les lignes du rapport sont lues dans le navigateur (`utils/teams-attendance.ts`) : seul le résultat part. */
    importAttendance: (sessionId: SessionId, payload: TeamsAttendanceImport): Promise<AttendanceImportResult> =>
      pending(`/admin/sessions/${sessionId}/attendance`, (m) => m.webinarImportAttendance(sessionId, payload), 'write'),
  }
}
