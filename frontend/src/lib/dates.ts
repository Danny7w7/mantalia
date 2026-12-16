import type { ISODate, Period, Weekday } from '@/types/fleet'
import { account } from '@/lib/account'

const DAY_MS = 86_400_000

const isoInAccountZone = new Intl.DateTimeFormat('en-CA', {
  timeZone: account.timeZone,
  year: 'numeric',
  month: '2-digit',
  day: '2-digit',
})

// Las fechas sin hora se operan en UTC para que ningún cambio de horario las corra.
const toUtc = (date: ISODate) => new Date(`${date}T00:00:00Z`)
const fromUtc = (date: Date): ISODate => date.toISOString().slice(0, 10)

export function todayISO(now = new Date()): ISODate {
  return isoInAccountZone.format(now)
}

const timeInAccountZone = new Intl.DateTimeFormat('en-GB', {
  timeZone: account.timeZone,
  hour: '2-digit',
  minute: '2-digit',
})

/** La hora de la cuenta, `HH:MM` en 24 horas. */
export function currentTime(now = new Date()): string {
  return timeInAccountZone.format(now)
}

export function addDays(date: ISODate, days: number): ISODate {
  return fromUtc(new Date(toUtc(date).getTime() + days * DAY_MS))
}

/** Suma meses sin desbordar: 31 de enero + 1 mes = 28 (o 29) de febrero. */
export function addMonths(date: ISODate, months: number): ISODate {
  const base = toUtc(date)
  const target = new Date(Date.UTC(base.getUTCFullYear(), base.getUTCMonth() + months, 1))
  const lastDay = new Date(
    Date.UTC(target.getUTCFullYear(), target.getUTCMonth() + 1, 0),
  ).getUTCDate()
  target.setUTCDate(Math.min(base.getUTCDate(), lastDay))
  return fromUtc(target)
}

/** Con `times` en -1, resta el periodo. */
export function addPeriod(date: ISODate, { count, unit }: Period, times: 1 | -1 = 1): ISODate {
  const n = count * times
  switch (unit) {
    case 'day':
      return addDays(date, n)
    case 'week':
      return addDays(date, n * 7)
    case 'month':
      return addMonths(date, n)
    case 'year':
      return addMonths(date, n * 12)
  }
}

/** Días desde `from` hasta `to`; negativo si `to` es anterior. */
export function daysBetween(from: ISODate, to: ISODate): number {
  return Math.round((toUtc(to).getTime() - toUtc(from).getTime()) / DAY_MS)
}

export function startOfMonth(date: ISODate): ISODate {
  return `${date.slice(0, 7)}-01`
}

export function endOfMonth(date: ISODate): ISODate {
  return addDays(addMonths(startOfMonth(date), 1), -1)
}

export const weekdayOf = (date: ISODate) => toUtc(date).getUTCDay() as Weekday

/** Los siete días en el orden en que la cuenta empieza la semana. */
export const WEEKDAYS = Array.from(
  { length: 7 },
  (_, i) => ((account.weekStartsOn + i) % 7) as Weekday,
)

export function isValidISODate(value: string): value is ISODate {
  return /^\d{4}-\d{2}-\d{2}$/.test(value) && !Number.isNaN(toUtc(value).getTime())
}

const monthShort = new Intl.DateTimeFormat(account.locale, { month: 'short', timeZone: 'UTC' })
const monthLong = new Intl.DateTimeFormat(account.locale, {
  month: 'long',
  year: 'numeric',
  timeZone: 'UTC',
})

const weekdayShort = new Intl.DateTimeFormat(account.locale, { weekday: 'short', timeZone: 'UTC' })
const weekdayLong = new Intl.DateTimeFormat(account.locale, { weekday: 'long', timeZone: 'UTC' })
// El 4 de enero de 1970 fue domingo.
const sampleDay = (weekday: Weekday) => new Date((3 + weekday) * DAY_MS)

/** lun */
export const formatWeekdayShort = (weekday: Weekday) =>
  weekdayShort.format(sampleDay(weekday)).replace('.', '')

/** lunes */
export const formatWeekdayLong = (weekday: Weekday) => weekdayLong.format(sampleDay(weekday))

/** 15/12/2026, 12/15/2026 o 2026-12-15, según la cuenta. */
export function formatDate(date: ISODate, format = account.dateFormat): string {
  const [year, month, day] = date.split('-')
  switch (format) {
    case 'dd/mm/yyyy':
      return `${day}/${month}/${year}`
    case 'mm/dd/yyyy':
      return `${month}/${day}/${year}`
    case 'yyyy-mm-dd':
      return date
  }
}

/** dic */
export const formatMonthShort = (date: ISODate) => monthShort.format(toUtc(date)).replace('.', '')

/** 15 dic, o dic 15 si la cuenta escribe primero el mes. */
export function formatDayMonth(date: ISODate): string {
  const day = String(toUtc(date).getUTCDate())
  const month = formatMonthShort(date)
  return account.dateFormat === 'mm/dd/yyyy' ? `${month} ${day}` : `${day} ${month}`
}

/** diciembre de 2026 */
export const formatMonthLong = (date: ISODate) => monthLong.format(toUtc(date))

/** hoy, mañana, ayer, en 6 días, hace 3 días, en 4 meses */
export function formatRelativeDays(days: number): string {
  if (days === 0) return 'hoy'
  if (days === 1) return 'mañana'
  if (days === -1) return 'ayer'
  const distance = Math.abs(days)
  const amount = distance >= 60 ? `${Math.floor(distance / 30)} meses` : `${distance} días`
  return days > 0 ? `en ${amount}` : `hace ${amount}`
}
