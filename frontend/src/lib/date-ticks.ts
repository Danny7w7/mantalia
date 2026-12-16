import { addDays, addMonths, startOfMonth } from '@/lib/dates'
import type { ISODate } from '@/types/fleet'

const DAY = 86_400_000

/** Días desde 1970: en el eje, las fechas quedan a su distancia real. */
export const dayNumber = (date: ISODate) => Math.round(Date.parse(date) / DAY)

/** Marcas del eje: el primer día de cada mes o, en un rango corto, días sueltos. */
export function dateTicks(min: number, max: number): { days: number[]; monthly: boolean } {
  const months: number[] = []
  let month = addMonths(startOfMonth(addDays('1970-01-01', min)), 1)
  while (dayNumber(month) <= max) {
    months.push(dayNumber(month))
    month = addMonths(month, 1)
  }
  if (months.length >= 2) {
    const step = Math.ceil(months.length / 8)
    return { days: months.filter((_, i) => i % step === 0), monthly: true }
  }
  const step = Math.max(1, Math.ceil((max - min) / 5))
  const days: number[] = []
  for (let day = min; day <= max; day += step) days.push(day)
  return { days, monthly: false }
}
