import { formatDistance } from '@/lib/format'
import type { FleetData, ISODate, Trip, Vehicle } from '@/types/fleet'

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

type Records = Pick<
  FleetData,
  'maintenanceLogs' | 'payments' | 'expenses' | 'refuels' | 'readings' | 'trips'
>

/**
 * Lo que marcaba el vehículo al terminar un día: la lectura más alta hasta esa fecha y el
 * día en que se registró, que puede ser anterior. `null` si no hay ninguna.
 */
export function odometerOn(
  data: Records,
  vehicleId: string,
  day: ISODate,
): { odometer: number; on: ISODate } | null {
  const records = [
    ...data.maintenanceLogs.map((l) => ({ ...l, on: l.performedOn })),
    ...data.payments.map((p) => ({ ...p, on: p.paidOn })),
    ...data.expenses.map((e) => ({ ...e, on: e.spentOn })),
    ...data.refuels.map((r) => ({ ...r, on: r.filledOn })),
    ...data.readings.map((r) => ({ ...r, on: r.readOn })),
    ...data.trips.map((t) => ({ ...t, on: t.madeOn })),
  ]
  let last: { odometer: number; on: ISODate } | null = null
  for (const { vehicleId: owner, odometer, on } of records) {
    if (owner !== vehicleId || !odometer || on > day) continue
    if (!last || odometer > last.odometer || (odometer === last.odometer && on > last.on)) {
      last = { odometer, on }
    }
  }
  return last
}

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
