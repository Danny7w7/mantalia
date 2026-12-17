import { DOCUMENTS, serviceLabel } from '@/lib/catalog'
import { startOfMonth } from '@/lib/dates'
import { collectionInPeriod, summarizeFinance, type FinanceSummary } from '@/lib/finance'
import { formatQuantity, normalize } from '@/lib/format'
import { expenseTotal, refuelTotal } from '@/lib/refuel'
import { currentDocuments, planStatus, type DocumentStatus, type PlanStatus } from '@/lib/upkeep'
import type {
  Contract,
  Driver,
  FleetData,
  ISODate,
  MaintenanceLog,
  OperationalStatus,
  PaymentRecord,
  StatusTone,
  Vehicle,
} from '@/types/fleet'

/** Un gasto que no es de mantenimiento: un documento, un repostaje u otro gasto. */
export interface Outlay {
  id: string
  kind: 'document' | 'expense' | 'refuel'
  name: string
  on: ISODate
  amount: number
  /** Dónde se pagó, cuánto se puso. */
  detail: string[]
  note: string | null
}

/** Lo que ha dejado el vehículo con todo lo registrado. */
export interface UnitResult {
  income: number
  maintenance: number
  outlays: number
  net: number
}

/** Un contrato con su conductor, lo que se le ha pagado y cómo va. */
export interface ContractAccount {
  contract: Contract
  driver: Driver | null
  payments: PaymentRecord[]
  finance: FinanceSummary
}

/** Un vehículo con todo lo que las pantallas necesitan saber de él, ya calculado. */
export interface FleetUnit {
  vehicle: Vehicle
  driver: Driver | null
  /** El contrato abierto y sus cuentas; los dos son `null` si no hay ninguno. */
  contract: Contract | null
  finance: FinanceSummary | null
  /** Contratos cerrados, del más reciente al más antiguo. */
  closed: ContractAccount[]
  /** Todos los pagos del vehículo, del más reciente al más antiguo. */
  payments: PaymentRecord[]
  logs: MaintenanceLog[]
  /** Del más urgente al menos urgente. */
  plans: PlanStatus[]
  documents: DocumentStatus[]
  /** Documentos, también los ya renovados, repostajes y otros gastos; lo más reciente primero. */
  outlays: Outlay[]
  result: UnitResult
  tone: StatusTone
}

function groupByVehicle<T extends { vehicleId: string }>(rows: T[]): Map<string, T[]> {
  return Map.groupBy(rows, (row) => row.vehicleId)
}

export function buildUnits(data: FleetData, today: ISODate): FleetUnit[] {
  const drivers = new Map(data.drivers.map((d) => [d.id, d]))
  const payments = groupByVehicle(data.payments)
  const contracts = groupByVehicle(data.contracts)
  const logs = groupByVehicle(data.maintenanceLogs)
  const plans = groupByVehicle(data.maintenancePlans)
  const documents = groupByVehicle(data.documents)
  const expenses = groupByVehicle(data.expenses)
  const refuels = groupByVehicle(data.refuels)

  return data.vehicles.map((vehicle) => {
    const ownPayments = (payments.get(vehicle.id) ?? []).toSorted((a, b) =>
      b.paidOn.localeCompare(a.paidOn),
    )
    const ownLogs = (logs.get(vehicle.id) ?? []).toSorted((a, b) =>
      b.performedOn.localeCompare(a.performedOn),
    )
    const accounts = (contracts.get(vehicle.id) ?? [])
      .toSorted((a, b) => b.startsOn.localeCompare(a.startsOn))
      .map((contract): ContractAccount => {
        const own = ownPayments.filter((p) => p.contractId === contract.id)
        return {
          contract,
          driver: drivers.get(contract.driverId) ?? null,
          payments: own,
          finance: summarizeFinance(contract, own, today),
        }
      })
    const open = accounts.find((a) => a.contract.closedOn === null)
    const ownDocuments = documents.get(vehicle.id) ?? []
    const outlays = [
      ...ownDocuments.map((d): Outlay => ({
        id: d.id,
        kind: 'document',
        name: DOCUMENTS[d.type].label,
        on: d.issuedOn,
        amount: d.cost,
        detail: [d.issuer],
        note: null,
      })),
      ...(expenses.get(vehicle.id) ?? [])
        .filter((e) => !e.forDocument)
        .map((e): Outlay => ({
          id: e.id,
          kind: 'expense',
          name: e.items.map((item) => item.name).join(', '),
          on: e.spentOn,
          amount: expenseTotal(e),
          detail: [e.place, e.installments ? `${e.installments.count} cuotas` : ''],
          note: e.note,
        })),
      ...(refuels.get(vehicle.id) ?? []).map((r): Outlay => ({
        id: r.id,
        kind: 'refuel',
        name: 'Repostaje',
        on: r.filledOn,
        amount: refuelTotal(r),
        detail: [
          ...r.lines.map((line) => `${formatQuantity(line.quantity)} ${line.unit}`),
          r.consumption ?? '',
          r.station,
        ],
        note: r.note,
      })),
    ].sort((a, b) => b.on.localeCompare(a.on))
    const unit = {
      vehicle,
      driver: vehicle.driverId ? (drivers.get(vehicle.driverId) ?? null) : null,
      contract: open?.contract ?? null,
      finance: open?.finance ?? null,
      closed: accounts.filter((a) => a !== open),
      payments: ownPayments,
      logs: ownLogs,
      plans: (plans.get(vehicle.id) ?? [])
        .map((plan) => planStatus(plan, vehicle, ownLogs, today))
        .sort((a, b) => a.daysLeft - b.daysLeft),
      documents: currentDocuments(ownDocuments, today),
      outlays,
      result: unitResult(ownPayments, ownLogs, outlays),
    }
    return { ...unit, tone: unitTone(unit) }
  })
}

function unitResult(
  payments: PaymentRecord[],
  logs: MaintenanceLog[],
  outlays: Outlay[],
): UnitResult {
  const income = payments.reduce((sum, p) => sum + p.amount, 0)
  const maintenance = logs.reduce((sum, l) => sum + l.cost, 0)
  const other = outlays.reduce((sum, o) => sum + o.amount, 0)
  return { income, maintenance, outlays: other, net: income - maintenance - other }
}

/** Los servicios que se hicieron juntos: misma fecha, odómetro y taller. */
export interface ServiceVisit {
  id: string
  performedOn: ISODate
  odometer: number
  workshop: string
  /** El más costoso primero. */
  items: MaintenanceLog[]
  cost: number
}

/** Respeta el orden en que vienen los registros. */
export function serviceVisits(logs: MaintenanceLog[]): ServiceVisit[] {
  const visits = Map.groupBy(logs, (l) => `${l.performedOn}|${l.odometer}|${l.workshop}`)
  return [...visits.values()].flatMap((group) => {
    const [first] = group
    if (!first) return []
    const { id, performedOn, odometer, workshop } = first
    const items = group.toSorted((a, b) => b.cost - a.cost)
    const cost = group.reduce((sum, l) => sum + l.cost, 0)
    return [{ id, performedOn, odometer, workshop, items, cost }]
  })
}

/** La visita a la que pertenece un registro. */
export const findVisit = (logs: MaintenanceLog[], logId: string | undefined) =>
  serviceVisits(logs).find((visit) => visit.items.some((log) => log.id === logId))

/** El contrato abierto y los cerrados, en una sola lista. */
export function unitAccounts({
  contract,
  driver,
  finance,
  payments,
  closed,
}: FleetUnit): ContractAccount[] {
  if (!contract || !finance) return closed
  const own = payments.filter((p) => p.contractId === contract.id)
  return [{ contract, driver, finance, payments: own }, ...closed]
}

/** Las cuentas del contrato abierto, si hay uno. */
export const openAccount = (unit: FleetUnit): ContractAccount | undefined =>
  unitAccounts(unit).find((account) => account.contract.closedOn === null)

/** El peor estado manda: ordena las unidades por urgencia. */
function unitTone(unit: Omit<FleetUnit, 'tone'>): StatusTone {
  const tones = [...unit.plans, ...unit.documents].map((item) => item.tone)
  if (unit.finance?.status === 'overdue' || tones.includes('danger')) return 'danger'
  if (tones.includes('warning')) return 'warning'
  return unit.vehicle.status === 'idle' ? 'idle' : 'active'
}

export const vehicleName = (vehicle: Vehicle) => `${vehicle.brand} ${vehicle.model}`

const needsAttention = (item: { tone: StatusTone }) =>
  item.tone === 'danger' || item.tone === 'warning'

// ---------------------------------------------------------------------------
// Filtros
// ---------------------------------------------------------------------------

export type UnitFilter = 'all' | 'current' | 'overdue' | 'maintenance' | 'documents'

export const UNIT_FILTERS: { value: UnitFilter; label: string }[] = [
  { value: 'all', label: 'Todos' },
  { value: 'current', label: 'Al día' },
  { value: 'overdue', label: 'En mora' },
  { value: 'maintenance', label: 'Mantenimiento' },
  { value: 'documents', label: 'Docs por vencer' },
]

export function matchesFilter(unit: FleetUnit, filter: UnitFilter): boolean {
  switch (filter) {
    case 'all':
      return true
    case 'current':
      return unit.finance?.status === 'current'
    case 'overdue':
      return unit.finance?.status === 'overdue'
    case 'maintenance':
      return unit.plans.some(needsAttention)
    case 'documents':
      return unit.documents.some(needsAttention)
  }
}

/** Busca por placa o por nombre del conductor. */
export function matchesQuery(
  query: string,
  plate: string | undefined,
  driverName: string | undefined,
): boolean {
  const needle = normalize(query)
  if (!needle) return true
  return [plate, driverName].some((text) => text && normalize(text).includes(needle))
}

export const unitMatchesQuery = (unit: FleetUnit, query: string) =>
  matchesQuery(query, unit.vehicle.plate, unit.driver?.name)

// ---------------------------------------------------------------------------
// Indicadores
// ---------------------------------------------------------------------------

export interface Collection {
  collected: number
  expected: number
  /** Parte de lo esperado en el periodo que ya está cubierta, de 0 a 1. */
  compliance: number
}

export interface FleetKpis {
  /** Contratos considerados en el cálculo. Sin ninguno, no hay meta ni mora que calcular. */
  contracts: number
  today: Collection
  month: Collection
  dueTodayAmount: number
  dueTodayCount: number
  overdueAmount: number
  overdueDrivers: number
  status: Record<OperationalStatus, number>
  upcomingDocuments: number
  upcomingMaintenance: number
  expired: number
}

function collection(units: FleetUnit[], from: ISODate, today: ISODate): Collection {
  let collected = 0
  let expected = 0
  let covered = 0
  for (const unit of units) {
    for (const p of unit.payments) if (p.paidOn >= from && p.paidOn <= today) collected += p.amount
    for (const { contract, finance } of unitAccounts(unit)) {
      const period = collectionInPeriod(contract, finance, from, today)
      expected += period.expected
      covered += period.covered
    }
  }
  return { collected, expected, compliance: expected === 0 ? 1 : covered / expected }
}

export interface AccountsScope {
  /** Si es `false`, ignora contratos cerrados (deudas viejas de conductores inactivos). */
  includeClosed?: boolean
}

function scopedAccounts(unit: FleetUnit, includeClosed: boolean): ContractAccount[] {
  if (includeClosed) return unitAccounts(unit)
  const open = openAccount(unit)
  return open ? [open] : []
}

/** Quién debe cuotas de días anteriores; por defecto incluye también contratos cerrados. */
export function overdueAccounts(
  units: FleetUnit[],
  { includeClosed = true }: AccountsScope = {},
): { unit: FleetUnit; account: ContractAccount }[] {
  return units
    .flatMap((unit) => scopedAccounts(unit, includeClosed).map((account) => ({ unit, account })))
    .filter(({ account }) => account.finance.status === 'overdue')
    .sort((a, b) => b.account.finance.overdueDays - a.account.finance.overdueDays)
}

/** Quién tiene parte de la cuota de hoy sin cubrir, aunque además esté en mora. */
export function dueTodayAccounts(
  units: FleetUnit[],
  { includeClosed = true }: AccountsScope = {},
): { unit: FleetUnit; account: ContractAccount }[] {
  return units
    .flatMap((unit) => scopedAccounts(unit, includeClosed).map((account) => ({ unit, account })))
    .filter(({ account }) => account.finance.dueToday > 0)
}

export function fleetKpis(
  units: FleetUnit[],
  today: ISODate,
  { includeClosed = true }: AccountsScope = {},
): FleetKpis {
  const overdue = overdueAccounts(units, { includeClosed })
  const dueToday = dueTodayAccounts(units, { includeClosed })
  const documents = units.flatMap((u) => u.documents)
  const plans = units.flatMap((u) => u.plans)
  const count = (items: { tone: StatusTone }[], tone: StatusTone) =>
    items.filter((i) => i.tone === tone).length

  const status: Record<OperationalStatus, number> = { active: 0, idle: 0 }
  for (const { vehicle } of units) status[vehicle.status]++

  return {
    contracts: units.flatMap((u) => scopedAccounts(u, includeClosed)).length,
    today: collection(units, today, today),
    month: collection(units, startOfMonth(today), today),
    dueTodayAmount: dueToday.reduce((sum, { account }) => sum + account.finance.dueToday, 0),
    dueTodayCount: dueToday.length,
    overdueAmount: overdue.reduce((sum, { account }) => sum + account.finance.overdueAmount, 0),
    overdueDrivers: new Set(overdue.map(({ account }) => account.contract.driverId)).size,
    status,
    upcomingDocuments: count(documents, 'warning'),
    upcomingMaintenance: count(plans, 'warning'),
    expired: count(documents, 'danger') + count(plans, 'danger'),
  }
}

// ---------------------------------------------------------------------------
// Radar operativo
// ---------------------------------------------------------------------------

export type RadarItem = { id: string; unit: FleetUnit; title: string } & (
  | { kind: 'payment'; driver: Driver | null; amount: number; days: number }
  | { kind: 'document'; document: DocumentStatus; days: number }
  | { kind: 'maintenance'; plan: PlanStatus; days: number }
)

export interface Radar {
  /** Lo que lleva más tiempo vencido primero. */
  critical: RadarItem[]
  /** Lo que vence antes primero. */
  upcoming: RadarItem[]
  /** Cuotas de hoy sin cubrir, también de conductores con cuotas anteriores en mora. */
  chargesToday: RadarItem[]
  /** Cuotas de hoy ya cubiertas. */
  chargesDone: number
}

/** Radar operativo del panel principal: solo considera contratos activos. */
export function buildRadar(units: FleetUnit[]): Radar {
  const dated: RadarItem[] = overdueAccounts(units, { includeClosed: false }).map(
    ({ unit, account: { contract, driver, finance } }) => ({
      id: `payment-${contract.id}`,
      kind: 'payment',
      unit,
      driver,
      title:
        finance.feesBalance === 0 && finance.extraBalance > 0
          ? 'Cobros adicionales en mora'
          : finance.extraBalance > 0
            ? 'Saldo en mora'
            : 'Cuotas en mora',
      amount: finance.overdueAmount,
      days: -finance.overdueDays,
    }),
  )
  const chargesToday: RadarItem[] = []
  let chargesDone = 0

  for (const unit of units) {
    const { documents, plans } = unit
    const active = openAccount(unit)
    if (active) {
      const { contract, driver, finance } = active
      if (finance.chargedToday + finance.extraToday > 0) {
        if (finance.dueToday > 0) {
          chargesToday.push({
            id: `charge-${contract.id}`,
            kind: 'payment',
            unit,
            driver,
            title:
              finance.chargedToday > 0
                ? finance.extraToday > 0
                  ? 'Cuota y cobros de hoy'
                  : 'Cuota de hoy'
                : 'Cobro adicional de hoy',
            amount: finance.dueToday,
            days: 0,
          })
        } else {
          chargesDone++
        }
      }
    }
    for (const status of documents.filter(needsAttention)) {
      dated.push({
        id: status.document.id,
        kind: 'document',
        unit,
        title: DOCUMENTS[status.document.type].label,
        document: status,
        days: status.daysLeft,
      })
    }
    for (const status of plans.filter(needsAttention)) {
      dated.push({
        id: status.plan.id,
        kind: 'maintenance',
        unit,
        title: serviceLabel(status.plan),
        plan: status,
        days: status.daysLeft,
      })
    }
  }

  dated.sort((a, b) => a.days - b.days)
  return {
    critical: dated.filter((i) => i.days < 0),
    upcoming: dated.filter((i) => i.days >= 0),
    chargesToday,
    chargesDone,
  }
}
