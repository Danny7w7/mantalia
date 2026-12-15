import type { ISODate } from '@/types/fleet'
import { formatDistance } from '@/lib/format'

/** Un salto mayor a este suele ser un dígito de más. */
const ODOMETER_JUMP = 10_000

/** Hoy no puede marcar menos que la última lectura; un registro atrasado sí. */
export const odometerError = (
  reading: number | null,
  current: number,
  on: ISODate,
  today: ISODate,
) =>
  reading !== null &&
  on === today &&
  reading < current &&
  `El vehículo ya marca ${formatDistance(current)}`

export const odometerWarning = (reading: number | null, current: number) =>
  reading !== null &&
  reading - current > ODOMETER_JUMP &&
  `Son ${formatDistance(reading - current)} más que la última lectura. ¿Está bien?`
