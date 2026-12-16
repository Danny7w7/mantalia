import { formatDistance } from '@/lib/format'
import type { ISODate, Vehicle } from '@/types/fleet'

/** Un salto mayor a este suele ser un dígito de más. */
const ODOMETER_JUMP = 10_000

/** Hoy no puede marcar menos que la última lectura; un registro atrasado sí. */
export const odometerError = (
  reading: number | null,
  vehicle: Vehicle | undefined,
  on: ISODate,
  today: ISODate,
) =>
  vehicle !== undefined &&
  reading !== null &&
  on === today &&
  reading < vehicle.odometer &&
  `El vehículo ya marca ${formatDistance(vehicle.odometer, vehicle.distanceUnit)}`

export const odometerWarning = (reading: number | null, vehicle: Vehicle | undefined) =>
  vehicle !== undefined &&
  reading !== null &&
  reading - vehicle.odometer > ODOMETER_JUMP &&
  `Son ${formatDistance(reading - vehicle.odometer, vehicle.distanceUnit)} más que la última lectura. ¿Está bien?`
