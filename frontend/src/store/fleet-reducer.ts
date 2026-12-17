import { withCharge, withoutCharge } from '@/lib/rates'
import type {
  Contract,
  Driver,
  Expense,
  ExtraCharge,
  FleetData,
  ISODate,
  MaintenanceLog,
  MaintenancePlan,
  PaymentRecord,
  Reading,
  Refuel,
  ServiceRef,
  Trip,
  Vehicle,
  VehicleDocument,
  VisitDetails,
} from '@/types/fleet'

export type FleetAction =
  | { type: 'loaded'; data: FleetData }
  | { type: 'payment/added'; payment: PaymentRecord }
  /** Con `previousOdometer`, deshace también la lectura que trajo el pago. */
  | { type: 'payment/removed'; paymentId: string; previousOdometer?: number }
  /** Crea un ingreso que no es una cuota o corrige cualquiera. */
  | { type: 'income/saved'; income: PaymentRecord }
  | { type: 'maintenance/added'; log: MaintenanceLog; details?: VisitDetails }
  | { type: 'service/added'; service: ServiceRef }
  /** Programa un servicio o reemplaza su intervalo. */
  | { type: 'plan/saved'; plan: MaintenancePlan }
  | { type: 'plan/removed'; planId: string }
  /**
   * Cambia los registros de una visita por los corregidos. Con `previousOdometer`,
   * deshace también la lectura del vehículo. Sin `details`, conserva los que tenía.
   */
  | {
      type: 'visit/updated'
      replaced: MaintenanceLog[]
      logs: MaintenanceLog[]
      details?: VisitDetails
      previousOdometer?: number
    }
  | { type: 'visit/removed'; entryIds: string[] }
  | { type: 'document/added'; document: VehicleDocument }
  | { type: 'vehicle/added'; vehicle: Vehicle; plans: MaintenancePlan[] }
  | { type: 'vehicle/updated'; vehicle: Vehicle }
  /** Lo saca de servicio o lo devuelve; sus registros se conservan. */
  | { type: 'vehicle/activated'; vehicleId: string; active: boolean }
  /** Borra también todo lo que tiene registrado. */
  | { type: 'vehicle/removed'; vehicleId: string }
  /** Crea el conductor o reemplaza sus datos. */
  | { type: 'driver/saved'; driver: Driver }
  | { type: 'contract/started'; contract: Contract; deposit: PaymentRecord | null }
  | { type: 'contract/closed'; contractId: string; on: ISODate }
  /** Cambios de tarifa, en uno o en varios contratos a la vez. */
  | { type: 'contracts/updated'; contracts: Contract[] }
  /** Agrega o corrige un cobro adicional en un contrato (abierto o cerrado). */
  | { type: 'charge/saved'; contractId: string; charge: ExtraCharge }
  /** Elimina un cobro adicional de un contrato (abierto o cerrado). */
  | { type: 'charge/removed'; contractId: string; chargeId: string }
  /** Crea el gasto o reemplaza sus datos. */
  | { type: 'expense/saved'; expense: Expense }
  | { type: 'expense/removed'; expenseId: string }
  /** Crea el repostaje o reemplaza sus datos. */
  | { type: 'refuel/saved'; refuel: Refuel }
  | { type: 'refuel/removed'; refuelId: string }
  | { type: 'reading/added'; reading: Reading }
  | { type: 'reading/removed'; readingId: string }
  /** Crea la ruta o reemplaza sus datos. */
  | { type: 'trip/saved'; trip: Trip }
  | { type: 'trip/removed'; tripId: string }

/**
 * Cambian algo que calcula el servidor: el consumo, la última lectura, los ids de los
 * registros o qué recordatorio se cumplió. Después de guardarlos se vuelven a pedir los datos.
 */
const DERIVED: FleetAction['type'][] = [
  'payment/added',
  'contract/started',
  'income/saved',
  'maintenance/added',
  'visit/updated',
  'visit/removed',
  'document/added',
  'vehicle/added',
  'vehicle/updated',
  'vehicle/activated',
  'vehicle/removed',
  'expense/saved',
  'expense/removed',
  'refuel/saved',
  'refuel/removed',
  'reading/added',
  'reading/removed',
  'trip/saved',
  'trip/removed',
]
export const needsReload = (actions: FleetAction[]) => actions.some((a) => DERIVED.includes(a.type))

export const emptyFleet: FleetData = {
  vehicles: [],
  inactiveVehicles: [],
  drivers: [],
  contracts: [],
  payments: [],
  services: [],
  maintenancePlans: [],
  maintenanceLogs: [],
  visits: [],
  documents: [],
  expenses: [],
  expenseTypes: [],
  incomeTypes: [],
  reasons: [],
  paymentMethods: [],
  people: [],
  fuels: [],
  refuels: [],
  readings: [],
  trips: [],
  attachments: [],
}

export function fleetReducer(data: FleetData, action: FleetAction): FleetData {
  switch (action.type) {
    case 'loaded':
      return action.data

    case 'payment/added':
      return {
        ...data,
        payments: [...data.payments, action.payment],
        vehicles: updateVehicle(data.vehicles, action.payment.vehicleId, (v) => ({
          ...v,
          odometer: Math.max(v.odometer, action.payment.odometer ?? 0),
        })),
      }

    case 'payment/removed': {
      const removed = data.payments.find((p) => p.id === action.paymentId)
      if (!removed) return data
      const { previousOdometer } = action
      return {
        ...data,
        payments: data.payments.filter((p) => p.id !== removed.id),
        // Si otra lectura posterior ya lo movió, se respeta.
        vehicles: updateVehicle(data.vehicles, removed.vehicleId, (v) =>
          previousOdometer !== undefined && v.odometer === removed.odometer
            ? { ...v, odometer: previousOdometer }
            : v,
        ),
      }
    }

    case 'income/saved': {
      const { income } = action
      return {
        ...data,
        payments: saved(data.payments, income),
        vehicles: raiseOdometer(data.vehicles, income.vehicleId, income.odometer ?? 0),
      }
    }

    case 'maintenance/added': {
      const { log } = action
      return {
        ...data,
        maintenanceLogs: [...data.maintenanceLogs, log],
        vehicles: updateVehicle(data.vehicles, log.vehicleId, (vehicle) => ({
          ...vehicle,
          odometer: Math.max(vehicle.odometer, log.odometer),
        })),
      }
    }

    case 'visit/updated': {
      const { replaced, logs, previousOdometer } = action
      const [old] = replaced
      const [corrected] = logs
      if (!old || !corrected) return data
      const ids = new Set(replaced.map((l) => l.id))
      const at = data.maintenanceLogs.findIndex((l) => ids.has(l.id))
      if (at < 0) return data
      const others = data.maintenanceLogs.filter((l) => !ids.has(l.id))
      const next = { ...data, maintenanceLogs: others.toSpliced(at, 0, ...logs) }
      return {
        ...next,
        vehicles: updateVehicle(data.vehicles, old.vehicleId, (v) => ({
          ...v,
          odometer:
            // Si el vehículo marcaba lo de esta visita, la corrección también puede bajarlo.
            v.odometer === old.odometer
              ? (previousOdometer ?? highestReading(next, v.id))
              : Math.max(v.odometer, corrected.odometer),
        })),
      }
    }

    case 'visit/removed':
      return {
        ...data,
        maintenanceLogs: data.maintenanceLogs.filter(
          (log) => !log.entryId || !action.entryIds.includes(log.entryId),
        ),
      }

    case 'service/added':
      return { ...data, services: [...data.services, action.service] }

    case 'plan/saved': {
      const { plan } = action
      const known = data.maintenancePlans.some((p) => p.id === plan.id)
      return {
        ...data,
        maintenancePlans: known
          ? data.maintenancePlans.map((p) => (p.id === plan.id ? plan : p))
          : [...data.maintenancePlans, plan],
      }
    }

    case 'plan/removed':
      return {
        ...data,
        maintenancePlans: data.maintenancePlans.filter((p) => p.id !== action.planId),
      }

    case 'document/added':
      return { ...data, documents: [...data.documents, action.document] }

    case 'vehicle/added':
      return {
        ...data,
        vehicles: [...data.vehicles, action.vehicle],
        maintenancePlans: [...data.maintenancePlans, ...action.plans],
      }

    case 'vehicle/updated': {
      const { vehicle } = action
      const change = (vehicles: Vehicle[]) => updateVehicle(vehicles, vehicle.id, () => vehicle)
      return {
        ...data,
        vehicles: change(data.vehicles),
        inactiveVehicles: change(data.inactiveVehicles),
      }
    }

    case 'vehicle/activated': {
      const { vehicleId, active } = action
      const all = [...data.vehicles, ...data.inactiveVehicles]
      const moved = all.filter((v) => v.id === vehicleId)
      const rest = (vehicles: Vehicle[]) => vehicles.filter((v) => v.id !== vehicleId)
      return {
        ...data,
        vehicles: [...rest(data.vehicles), ...(active ? moved : [])],
        inactiveVehicles: [...rest(data.inactiveVehicles), ...(active ? [] : moved)],
      }
    }

    case 'vehicle/removed': {
      const rest = (vehicles: Vehicle[]) => vehicles.filter((v) => v.id !== action.vehicleId)
      return {
        ...data,
        vehicles: rest(data.vehicles),
        inactiveVehicles: rest(data.inactiveVehicles),
      }
    }

    case 'driver/saved': {
      const known = data.drivers.some((d) => d.id === action.driver.id)
      return {
        ...data,
        drivers: known
          ? data.drivers.map((d) => (d.id === action.driver.id ? action.driver : d))
          : [...data.drivers, action.driver],
      }
    }

    case 'contract/started': {
      const { contract, deposit } = action
      return {
        ...data,
        contracts: [...data.contracts, contract],
        payments: deposit ? [...data.payments, deposit] : data.payments,
        vehicles: updateVehicle(data.vehicles, contract.vehicleId, (v) => ({
          ...v,
          driverId: contract.driverId,
          status: 'active',
        })),
      }
    }

    case 'contract/closed': {
      const contract = data.contracts.find((c) => c.id === action.contractId)
      if (!contract) return data
      return {
        ...data,
        contracts: data.contracts.map((c) =>
          c.id === contract.id ? { ...c, closedOn: action.on } : c,
        ),
        vehicles: updateVehicle(data.vehicles, contract.vehicleId, (v) => ({
          ...v,
          driverId: null,
          status: 'idle',
        })),
      }
    }

    case 'contracts/updated': {
      const changed = new Map(action.contracts.map((c) => [c.id, c]))
      return { ...data, contracts: data.contracts.map((c) => changed.get(c.id) ?? c) }
    }

    case 'charge/saved':
      return {
        ...data,
        contracts: data.contracts.map((c) =>
          c.id === action.contractId ? withCharge(c, action.charge) : c,
        ),
      }

    case 'charge/removed':
      return {
        ...data,
        contracts: data.contracts.map((c) =>
          c.id === action.contractId ? withoutCharge(c, action.chargeId) : c,
        ),
      }

    case 'expense/saved': {
      const { expense } = action
      return {
        ...data,
        expenses: saved(data.expenses, expense),
        vehicles: raiseOdometer(data.vehicles, expense.vehicleId, expense.odometer ?? 0),
      }
    }

    case 'expense/removed':
      return { ...data, expenses: data.expenses.filter((e) => e.id !== action.expenseId) }

    case 'refuel/saved': {
      const { refuel } = action
      return {
        ...data,
        refuels: saved(data.refuels, refuel),
        vehicles: raiseOdometer(data.vehicles, refuel.vehicleId, refuel.odometer),
      }
    }

    case 'refuel/removed':
      return { ...data, refuels: data.refuels.filter((r) => r.id !== action.refuelId) }

    case 'reading/added': {
      const { reading } = action
      return {
        ...data,
        readings: [...data.readings, reading],
        vehicles: raiseOdometer(data.vehicles, reading.vehicleId, reading.odometer),
      }
    }

    case 'reading/removed':
      return { ...data, readings: data.readings.filter((r) => r.id !== action.readingId) }

    case 'trip/saved': {
      const { trip } = action
      const old = data.trips.find((t) => t.id === trip.id)
      return {
        ...data,
        trips: saved(data.trips, trip),
        vehicles: updateVehicle(data.vehicles, trip.vehicleId, (v) => ({
          ...v,
          odometer:
            // Si el vehículo marcaba lo de esta ruta, la corrección también puede bajarlo.
            trip.odometer !== null && old?.odometer === v.odometer
              ? trip.odometer
              : Math.max(v.odometer, trip.odometer ?? 0),
        })),
      }
    }

    case 'trip/removed':
      return { ...data, trips: data.trips.filter((t) => t.id !== action.tripId) }
  }
}

/** Reemplaza el registro con el mismo id o lo agrega al final. */
function saved<T extends { id: string }>(rows: T[], row: T): T[] {
  return rows.some((r) => r.id === row.id)
    ? rows.map((r) => (r.id === row.id ? row : r))
    : [...rows, row]
}

const raiseOdometer = (vehicles: Vehicle[], id: string, reading: number) =>
  updateVehicle(vehicles, id, (v) => ({ ...v, odometer: Math.max(v.odometer, reading) }))

/** La lectura más alta que consta en los registros del vehículo. */
function highestReading(data: FleetData, vehicleId: string): number {
  const own = <T extends { vehicleId: string }>(rows: T[]) =>
    rows.filter((row) => row.vehicleId === vehicleId)
  return Math.max(
    0,
    ...own(data.maintenanceLogs).map((l) => l.odometer),
    ...own(data.payments).map((p) => p.odometer ?? 0),
    ...own(data.maintenancePlans).map((p) => p.baselineKm),
    ...own(data.expenses).map((e) => e.odometer ?? 0),
    ...own(data.refuels).map((r) => r.odometer),
    ...own(data.readings).map((r) => r.odometer),
    ...own(data.trips).map((t) => t.odometer ?? 0),
  )
}

function updateVehicle(
  vehicles: Vehicle[],
  id: string,
  change: (vehicle: Vehicle) => Vehicle,
): Vehicle[] {
  return vehicles.map((v) => (v.id === id ? change(v) : v))
}
