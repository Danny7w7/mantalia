import { account } from '@/lib/account'
import { formatPeriod, serviceKey, serviceLabel } from '@/lib/catalog'
import { addDays, addPeriod, daysBetween } from '@/lib/dates'
import { formatDistance } from '@/lib/format'
import type { ModalState } from '@/store/ui-store'
import type {
  DocumentType,
  ISODate,
  MaintenanceLog,
  MaintenancePlan,
  ServiceRef,
  StatusTone,
  Vehicle,
  VehicleDocument,
} from '@/types/fleet'

/** Verde si está vigente, ámbar dentro de la ventana de alerta, rojo si venció. */
export function toneForDays(daysLeft: number): StatusTone {
  if (daysLeft < 0) return 'danger'
  return daysLeft <= account.alertWindowDays ? 'warning' : 'active'
}

export interface PlanStatus {
  plan: MaintenancePlan
  tone: StatusTone
  /** Días que faltan según la fecha o el recorrido promedio, lo que pase primero. */
  daysLeft: number
  kmLeft: number | null
  dueOn: ISODate
  dueKm: number | null
  /** Avance del intervalo, de 0 a 1. */
  progress: number
  /** Desde dónde se cuenta un servicio que se repite; `null` en los demás. */
  last: { km: number; on: ISODate } | null
  /** La del vehículo. */
  distanceUnit: string
}

export const planRepeats = (plan: MaintenancePlan) => plan.everyKm !== null || plan.every !== null

/** «Cada 5.000 km o 6 meses» o «Una sola vez». */
export function planInterval({ plan, distanceUnit }: PlanStatus): string {
  if (!planRepeats(plan)) return 'Una sola vez'
  if (plan.everyKm === null && plan.every?.count === 1) {
    return `Cada ${formatPeriod(plan.every).slice(2)}`
  }
  const parts = [
    plan.everyKm !== null && formatDistance(plan.everyKm, distanceUnit),
    plan.every !== null && formatPeriod(plan.every),
  ].filter(Boolean)
  return `Cada ${parts.join(' o ')}`
}

/** El formulario con el que se cumple un recordatorio. */
export const fulfilModal = (plan: MaintenancePlan): ModalState =>
  plan.target === 'expense'
    ? { kind: 'expense', vehicleId: plan.vehicleId, expenseType: serviceLabel(plan) }
    : { kind: 'maintenance', vehicleId: plan.vehicleId, service: serviceKey(plan) }

/** La última vez que se hizo un servicio, según el historial. */
export const lastService = (ref: ServiceRef, logs: MaintenanceLog[]) =>
  logs
    .filter((l) => serviceKey(l) === serviceKey(ref))
    .reduce<MaintenanceLog | null>(
      (latest, l) => (!latest || l.performedOn >= latest.performedOn ? l : latest),
      null,
    )

/** Lo que costó la última vez, antes del descuento; `null` si nunca se ha hecho. */
export function lastCost(ref: ServiceRef, logs: MaintenanceLog[]): number | null {
  const last = lastService(ref, logs)
  return last?.price ?? last?.cost ?? null
}

export function planStatus(
  plan: MaintenancePlan,
  vehicle: Vehicle,
  logs: MaintenanceLog[],
  today: ISODate,
): PlanStatus {
  const { everyKm, every } = plan
  let last: PlanStatus['last'] = null
  let { dueKm, dueOn: dueDate, baselineKm: fromKm, baselineOn: fromOn } = plan
  if (plan.target === 'service' && planRepeats(plan)) {
    const log = lastService(plan, logs)
    last = { km: log?.odometer ?? plan.baselineKm, on: log?.performedOn ?? plan.baselineOn }
    fromKm = last.km
    fromOn = last.on
    dueKm = everyKm === null ? null : fromKm + everyKm
    dueDate = every && addPeriod(fromOn, every)
  } else {
    // El intervalo en curso empieza uno antes del próximo vencimiento.
    if (everyKm !== null && dueKm !== null) fromKm = dueKm - everyKm
    if (every && dueDate) fromOn = addPeriod(dueDate, every, -1)
  }

  const candidates: { daysLeft: number; progress: number }[] = []
  const progress = (done: number, total: number) => (total > 0 ? done / total : 1)
  let kmLeft: number | null = null

  if (dueKm !== null) {
    kmLeft = dueKm - vehicle.odometer
    const perDay = Math.max(1, vehicle.averageDailyKm)
    candidates.push({
      // Pasarse por pocos kilómetros ya es un vencimiento, no «hoy».
      daysLeft: kmLeft < 0 ? Math.min(-1, Math.ceil(kmLeft / perDay)) : Math.floor(kmLeft / perDay),
      progress: progress(vehicle.odometer - fromKm, dueKm - fromKm),
    })
  }
  if (dueDate !== null) {
    candidates.push({
      daysLeft: daysBetween(today, dueDate),
      progress: progress(daysBetween(fromOn, today), daysBetween(fromOn, dueDate)),
    })
  }

  const daysLeft = Math.min(...candidates.map((c) => c.daysLeft))
  const tone = toneForDays(daysLeft)
  const nearByDistance = kmLeft !== null && kmLeft <= account.alertWindowDistance
  return {
    plan,
    tone: tone === 'active' && nearByDistance ? 'warning' : tone,
    daysLeft,
    kmLeft,
    dueOn: addDays(today, daysLeft),
    dueKm,
    progress: Math.min(1, Math.max(0, ...candidates.map((c) => c.progress))),
    last,
    distanceUnit: vehicle.distanceUnit,
  }
}

export interface DocumentStatus {
  document: VehicleDocument
  tone: StatusTone
  daysLeft: number
}

/** El documento más reciente de cada tipo; los anteriores quedan como historial. */
export function currentDocuments(documents: VehicleDocument[], today: ISODate): DocumentStatus[] {
  const latest = new Map<DocumentType, VehicleDocument>()
  for (const doc of documents) {
    const known = latest.get(doc.type)
    if (!known || doc.expiresOn > known.expiresOn) latest.set(doc.type, doc)
  }
  return [...latest.values()]
    .map((document) => {
      const daysLeft = daysBetween(today, document.expiresOn)
      return { document, daysLeft, tone: toneForDays(daysLeft) }
    })
    .sort((a, b) => a.daysLeft - b.daysLeft)
}
