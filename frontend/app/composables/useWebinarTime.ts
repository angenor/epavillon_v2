import type { WebinarProvider, WebinarRecurrence } from '~/types/webinar'

/**
 * Les heures d'un webinaire. Un cycle réglé sur UTC s'annonce en « GMT », comme
 * la v1 et ses publics d'Afrique de l'Ouest ; ailleurs, l'heure du lieu. L'heure
 * du visiteur ne se calcule qu'une fois monté (`now`) : le serveur ne la connaît pas.
 */
export function useWebinarTime() {
  const { t } = useI18n()
  const { time, zoneLabel, zoneOffsetShort, intlLocale } = useDateTime()

  const isUtc = (timeZone: string) => ['UTC', 'Etc/UTC', 'GMT', 'Etc/GMT'].includes(timeZone)

  /** « GMT », « heure de Paris ». */
  const zoneName = (timeZone: string) => (isUtc(timeZone) ? t('webinar.time.gmt') : zoneLabel(timeZone))

  /** « 14:00 à 15:30 GMT », « 15:00 à 16:30, heure de Paris ». */
  const hours = (start: string, end: string, timeZone: string) =>
    t(isUtc(timeZone) ? 'webinar.time.hoursUtc' : 'webinar.time.hours', {
      start: time(start, timeZone),
      end: time(end, timeZone),
      zone: zoneLabel(timeZone),
    })

  /** « Heure GMT (UTC+0), celle du cycle », « Heure de Paris (UTC+1) ». */
  const reference = (start: string, timeZone: string) =>
    t(isUtc(timeZone) ? 'webinar.time.referenceUtc' : 'webinar.time.reference', {
      zone: zoneLabel(timeZone),
      offset: zoneOffsetShort(timeZone, start),
    })

  /** L'heure chez le visiteur ; nulle avant montage. */
  function visitorLine(start: string, end: string, timeZone: string, now: number | null): string | null {
    if (now === null) return null
    const visitor = Intl.DateTimeFormat().resolvedOptions().timeZone
    if (!visitor) return null
    const city = timeZoneCityLabel(visitor)
    if (zoneOffsetShort(visitor, start) === zoneOffsetShort(timeZone, start)) return t('webinar.time.sameAsYours', { city })
    return t('webinar.time.yours', {
      city,
      offset: zoneOffsetShort(visitor, start),
      start: time(start, visitor),
      end: time(end, visitor),
    })
  }

  /** « Un jeudi par mois, 14:00 à 15:30 GMT ». */
  function rhythm(recurrence: WebinarRecurrence): string {
    // Le 1er janvier 2024 est un lundi : le jour ISO n tombe le n janvier.
    const weekday = new Intl.DateTimeFormat(intlLocale.value, { weekday: 'long', timeZone: 'UTC' }).format(
      new Date(Date.UTC(2024, 0, recurrence.weekday)),
    )
    const when = t(`webinar.time.frequency.${recurrence.frequency}`, { weekday })
    const span = t(isUtc(recurrence.timezone) ? 'webinar.time.hoursUtc' : 'webinar.time.hours', {
      start: recurrence.local_start,
      end: recurrence.local_end,
      zone: zoneLabel(recurrence.timezone),
    })
    return t('webinar.time.rhythm', { when, hours: span })
  }

  const platformName = (provider: WebinarProvider) => t(`webinar.platform.${provider}`)

  return { isUtc, zoneName, hours, reference, visitorLine, rhythm, platformName }
}
