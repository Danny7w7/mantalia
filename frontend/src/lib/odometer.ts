import { formatDistance } from '@/lib/format'
import type { ISODate, Trip, Vehicle } from '@/types/fleet'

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

/** Más que esto en una ruta suele ser el odómetro escrito como recorrido. */
const LONG_TRIP = 2_000

export const tripWarning = (distance: number | null, vehicle: Vehicle | undefined) =>
  vehicle !== undefined &&
  distance !== null &&
  distance > LONG_TRIP &&
  'Escribe lo recorrido, no lo que marca. ¿Está bien?'

/**
 * Lo que marcará el vehículo al terminar la ruta. `null` si es de otro día: depende de
 * lo que marcaba entonces y lo calcula el servidor.
 */
export function tripEnd(
  { distance, madeOn }: Pick<Trip, 'distance' | 'madeOn'>,
  old: Trip | undefined,
  vehicle: Vehicle,
  today: ISODate,
): number | null {
  // Con décimas, la suma puede dejar una cola: 0,1 + 0,2.
  const add = (start: number) => Math.round((start + distance) * 10) / 10
  if (old && old.madeOn === madeOn)
    return old.odometer === null ? null : add(old.odometer - old.distance)
  return !old && madeOn === today ? add(vehicle.odometer) : null
}
