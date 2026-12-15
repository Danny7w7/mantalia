import { account } from '@/lib/account'
import { serviceKey } from '@/lib/catalog'
import { addDays, daysBetween } from '@/lib/dates'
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
  lastKm: number
  lastOn: ISODate
}

/** La última vez que se hizo un servicio, según el historial. */
export const lastService = (ref: ServiceRef, logs: MaintenanceLog[]) =>
  logs
    .filter((l) => serviceKey(l) === serviceKey(ref))
    .reduce<MaintenanceLog | null>(
      (latest, l) => (!latest || l.performedOn >= latest.performedOn ? l : latest),
      null,
    )

export function planStatus(
  plan: MaintenancePlan,
  vehicle: Vehicle,
  logs: MaintenanceLog[],
  today: ISODate,
): PlanStatus {
  const last = lastService(plan, logs)
  const lastKm = last?.odometer ?? plan.baselineKm
  const lastOn = last?.performedOn ?? plan.baselineOn

  const candidates: { daysLeft: number; progress: number }[] = []
  let dueKm: number | null = null
  let kmLeft: number | null = null

  if (plan.everyKm !== null) {
    dueKm = lastKm + plan.everyKm
    kmLeft = dueKm - vehicle.odometer
    const perDay = Math.max(1, vehicle.averageDailyKm)
    candidates.push({
      // Pasarse por pocos kilómetros ya es un vencimiento, no «hoy».
      daysLeft: kmLeft < 0 ? Math.min(-1, Math.ceil(kmLeft / perDay)) : Math.floor(kmLeft / perDay),
      progress: (vehicle.odometer - lastKm) / plan.everyKm,
    })
  }
  if (plan.everyDays !== null) {
    candidates.push({
      daysLeft: daysBetween(today, addDays(lastOn, plan.everyDays)),
      progress: daysBetween(lastOn, today) / plan.everyDays,
    })
  }

  const daysLeft = Math.min(...candidates.map((c) => c.daysLeft))
  return {
    plan,
    tone: toneForDays(daysLeft),
    daysLeft,
    kmLeft,
    dueOn: addDays(today, daysLeft),
    dueKm,
    progress: Math.min(1, Math.max(0, ...candidates.map((c) => c.progress))),
    lastKm,
    lastOn,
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
