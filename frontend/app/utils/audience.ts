import type { AudiencePeriod } from '~/types/audience'

export type AudiencePeriodChoice = 'all' | 'last7' | 'today' | 'custom'

/** Le jour civil (AAAA-MM-JJ) d'un instant dans un fuseau. */
export function civilDay(at: Date, timeZone: string): string {
  return new Intl.DateTimeFormat('en-CA', { timeZone, year: 'numeric', month: '2-digit', day: '2-digit' }).format(at)
}

function shiftDay(day: string, days: number): string {
  const d = new Date(`${day}T12:00:00Z`)
  d.setUTCDate(d.getUTCDate() + days)
  return d.toISOString().slice(0, 10)
}

/** La période demandée à l'API, en jours de l'édition, bornes comprises. */
export function audiencePeriod(
  choice: AudiencePeriodChoice,
  timeZone: string,
  custom: AudiencePeriod,
  now: Date = new Date(),
): AudiencePeriod {
  const today = civilDay(now, timeZone)
  if (choice === 'today') return { from: today, to: today }
  if (choice === 'last7') return { from: shiftDay(today, -6), to: today }
  if (choice === 'custom') return { from: custom.from || null, to: custom.to || null }
  return { from: null, to: null }
}

/** Les jours de l'édition, de son ouverture à sa clôture, dans son fuseau. */
export function editionPeriod(startsAt: string, endsAt: string, timeZone: string): AudiencePeriod {
  return { from: civilDay(new Date(startsAt), timeZone), to: civilDay(new Date(endsAt), timeZone) }
}

/** Une cellule CSV : guillemets doublés, entourée dès qu'un séparateur s'y trouve. */
function cell(value: string | number | null): string {
  const text = value === null ? '' : String(value)
  return /[";\n]/.test(text) ? `"${text.replace(/"/g, '""')}"` : text
}

/** Point-virgule : c'est ce qu'un tableur réglé en français ouvre sans question. */
export function audienceCsv(rows: Array<Array<string | number | null>>): string {
  return `\uFEFF${rows.map((row) => row.map(cell).join(';')).join('\r\n')}\r\n`
}
