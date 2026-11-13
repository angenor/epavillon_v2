/**
 * Back-office des webinaires : sa part de `useApi()`, servie depuis le 13/11.
 * Les formes et les routes sont décrites dans `types/admin-webinars.ts`.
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
import type { ApiTransport } from './proposal-review'

export function createAdminWebinarsApi({ call, send }: Pick<ApiTransport, 'call' | 'send'>) {
  const w = (eventId: EventId): string => `/admin/webinars/${eventId}`
  const s = (sessionId: SessionId): string => `/admin/webinar-sessions/${sessionId}`

  return {
    list: (): Promise<WebinarListScreen> => call('/admin/webinars', (m) => m.webinarAdminList()),
    /** Aperçu des séances d'une règle, avant création (`event.webinar_rule_occurrences`). */
    preview: (payload: WebinarSchedule): Promise<WebinarOccurrence[]> =>
      send('/admin/webinars/preview', payload, (m) => m.webinarPreview(payload)),
    create: (payload: CreateWebinarPayload): Promise<WebinarCreated> =>
      send('/admin/webinars', payload, (m) => m.webinarCreate(payload)),

    detail: (eventId: EventId): Promise<WebinarDetail> => call(w(eventId), (m) => m.webinarAdminDetail(eventId)),
    update: (eventId: EventId, payload: UpdateWebinarPayload): Promise<WebinarDetail> =>
      send(w(eventId), payload, (m) => m.webinarAdminUpdate(eventId, payload), 'PATCH'),
    occurrences: (eventId: EventId): Promise<WebinarOccurrence[]> =>
      call(`${w(eventId)}/occurrences`, (m) => m.webinarOccurrences(eventId)),
    restoreOccurrence: (eventId: EventId, originalDate: string): Promise<WebinarSessionRow> =>
      send(`${w(eventId)}/occurrences/${originalDate}/restore`, {}, (m) => m.webinarRestore(eventId, originalDate)),
    sessions: (eventId: EventId): Promise<WebinarSessionRow[]> => call(`${w(eventId)}/sessions`, (m) => m.webinarSessions(eventId)),
    addSession: (eventId: EventId, payload: AddWebinarSessionPayload): Promise<WebinarSessionRow> =>
      send(`${w(eventId)}/sessions`, payload, (m) => m.webinarAddSession(eventId, payload)),
    speakerGroups: (eventId: EventId): Promise<WebinarSpeakerGroup[]> =>
      call(`${w(eventId)}/speakers`, (m) => m.webinarSpeakerGroups(eventId)),
    people: (eventId: EventId, filter: CyclePeopleFilter, q: string, page: number): Promise<WebinarCyclePeoplePage> =>
      call(`${w(eventId)}/registrants`, (m) => m.webinarCyclePeople(eventId, filter, q, page), { filter, q: q || undefined, page }),
    peopleCsv: (eventId: EventId): Promise<WebinarCsvExport> =>
      call(`${w(eventId)}/registrants.csv`, (m) => m.webinarCyclePeopleCsv(eventId)),
    stats: (eventId: EventId): Promise<WebinarCycleStats> => call(`${w(eventId)}/stats`, (m) => m.webinarCycleStats(eventId)),

    session: (sessionId: SessionId): Promise<WebinarSessionDetail> => call(s(sessionId), (m) => m.webinarSessionDetail(sessionId)),
    reschedule: (sessionId: SessionId, payload: RescheduleWebinarSessionPayload): Promise<WebinarSessionRow> =>
      send(`${s(sessionId)}/schedule`, payload, (m) => m.webinarReschedule(sessionId, payload), 'PATCH'),
    withdraw: (sessionId: SessionId): Promise<WebinarSessionRow> =>
      send(`${s(sessionId)}/withdraw`, {}, (m) => m.webinarWithdraw(sessionId)),
    content: (sessionId: SessionId): Promise<WebinarSessionContent> =>
      call(`${s(sessionId)}/content`, (m) => m.webinarSessionContent(sessionId)),
    saveContent: (sessionId: SessionId, payload: WebinarSessionContentPayload): Promise<WebinarSessionContent> =>
      send(`${s(sessionId)}/content`, payload, (m) => m.webinarSaveSessionContent(sessionId, payload), 'PUT'),
    speakers: (sessionId: SessionId): Promise<WebinarSpeaker[]> =>
      call(`${s(sessionId)}/speakers`, (m) => m.webinarSessionSpeakers(sessionId)),
    addSpeaker: (sessionId: SessionId, payload: AddWebinarSpeakerPayload): Promise<WebinarSpeaker> =>
      send(`${s(sessionId)}/speakers`, payload, (m) => m.webinarAddSpeaker(sessionId, payload)),
    updateSpeaker: (sessionId: SessionId, speakerId: Uuid, payload: UpdateWebinarSpeakerPayload): Promise<WebinarSpeaker> =>
      send(`${s(sessionId)}/speakers/${speakerId}`, payload, (m) => m.webinarUpdateSpeaker(sessionId, speakerId, payload), 'PATCH'),
    removeSpeaker: (sessionId: SessionId, speakerId: Uuid): Promise<{ removed: boolean }> =>
      send(`${s(sessionId)}/speakers/${speakerId}`, {}, (m) => m.webinarRemoveSpeaker(sessionId, speakerId), 'DELETE'),
    reorderSpeakers: (sessionId: SessionId, speakerIds: Uuid[]): Promise<WebinarSpeaker[]> =>
      send(`${s(sessionId)}/speakers/order`, { speaker_ids: speakerIds }, (m) => m.webinarReorderSpeakers(sessionId, speakerIds), 'PUT'),
    speakerCandidates: (q: string): Promise<WebinarSpeakerCandidate[]> =>
      call('/admin/webinar-speakers/candidates', (m) => m.webinarSpeakerCandidates(q), { q }),
    registrants: (sessionId: SessionId, filter: RegistrantFilter, q: string, page: number): Promise<WebinarRegistrantPage> =>
      call(`${s(sessionId)}/registrants`, (m) => m.webinarRegistrants(sessionId, filter, q, page), { filter, q: q || undefined, page }),
    registrantsCsv: (sessionId: SessionId): Promise<WebinarCsvExport> =>
      call(`${s(sessionId)}/registrants.csv`, (m) => m.webinarRegistrantsCsv(sessionId)),
    resend: (sessionId: SessionId, registrationId: Uuid, payload: ResendToRegistrantPayload): Promise<{ sent: boolean }> =>
      send(`${s(sessionId)}/registrants/${registrationId}/resend`, payload, (m) => m.webinarResend(sessionId, registrationId)),
    sessionStats: (sessionId: SessionId): Promise<WebinarSessionStats> =>
      call(`${s(sessionId)}/stats`, (m) => m.webinarSessionStats(sessionId)),

    setTeamsLink: (sessionId: SessionId, payload: TeamsMeetingPayload): Promise<WebinarSessionConnection> =>
      send(`/admin/sessions/${sessionId}/meeting/teams`, payload, (m) => m.webinarSetTeams(sessionId, payload), 'PUT'),
    /** Les lignes du rapport sont lues dans le navigateur (`utils/teams-attendance.ts`) : seul le résultat part. */
    importAttendance: (sessionId: SessionId, payload: TeamsAttendanceImport): Promise<AttendanceImportResult> =>
      send(`/admin/sessions/${sessionId}/attendance`, payload, (m) => m.webinarImportAttendance(sessionId, payload)),
  }
}
