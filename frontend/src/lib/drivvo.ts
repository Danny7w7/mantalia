import { DOCUMENTS, serviceKey } from '@/lib/catalog'
import { addDays, addMonths, daysBetween } from '@/lib/dates'
import { normalize } from '@/lib/format'
import { emptyDetails } from '@/lib/refuel'
import type {
  DocumentType,
  Driver,
  Expense,
  FleetData,
  ISODate,
  MaintenanceLog,
  MaintenancePlan,
  PaymentRecord,
  ServiceRef,
  ServiceType,
  Vehicle,
  VehicleDocument,
  VehicleType,
} from '@/types/fleet'

/** Una fila del archivo, por nombre de columna. */
type Row = Record<string, string>

// Los nombres van como los deja `normalize`: sin tildes, espacios ni mayúsculas.
const VEHICLE_TYPES: Record<string, VehicleType> = {
  automovil: 'car',
  carro: 'car',
  coche: 'car',
  motocicleta: 'motorcycle',
  moto: 'motorcycle',
  camion: 'truck',
}
const SERVICE_TYPES: Record<string, ServiceType> = {
  cambiodeaceite: 'oil_change',
  pastillasdefreno: 'brakes',
  bandastraseras: 'brakes',
  llantatrasera: 'tires',
  llantadelantera: 'tires',
  kitdearrastre: 'drivetrain',
  bateria: 'battery',
  mantenimientogeneral: 'general_inspection',
}
const DOCUMENT_TYPES: Record<string, DocumentType> = {
  soat: 'soat',
  tecnicomecanica: 'technical_inspection',
  tecnomecanica: 'technical_inspection',
}

/** Días recientes con los que se calcula el recorrido diario promedio. */
const AVERAGE_WINDOW = 30

/**
 * Convierte la exportación CSV de Drivvo en español a los datos de la flota.
 *
 * Drivvo no guarda contratos ni cuotas, así que los vehículos llegan sin ellos:
 * hay ingresos, pero no mora. Tampoco guarda el vencimiento de los documentos;
 * se calcula desde la fecha de pago y queda marcado como estimado.
 */
export function parseDrivvo(text: string): FleetData {
  const sections = readSections(text)
  const rows = (name: string) => sections.get(name) ?? []
  const vehicleRows = rows('Vehículo')
  if (vehicleRows.length === 0) throw new Error('El archivo no es una exportación de Drivvo')

  const ids = new Map(vehicleRows.map((row, i) => [row['Nombre del vehículo'], `drivvo-${i}`]))
  const drivers = new Map<string, Driver>()
  const driverId = (row: Row): string | null => {
    const name = row['Conductor']
    if (!name) return null
    const known = drivers.get(name)
    if (known) return known.id
    const driver: Driver = {
      id: `driver-${drivers.size}`,
      name,
      documentId: '',
      phone: '',
      licenseCategory: '',
      licenseExpiresOn: null,
    }
    drivers.set(name, driver)
    return driver.id
  }
  /** Los datos que comparten todos los movimientos. */
  const common = (row: Row, prefix: string, i: number) => {
    const vehicleId = ids.get(row['Nombre del vehículo'])
    return vehicleId ? [{ id: `${prefix}-${i}`, vehicleId }] : []
  }

  const payments = rows('Ingreso').flatMap((row, i) =>
    common(row, 'income', i).map((base): PaymentRecord => ({
      ...base,
      contractId: null,
      driverId: driverId(row),
      amount: Number(row['Valor']),
      paidOn: toISODate(row['Fecha']),
      method: null,
      reference: null,
      note: row['Notas'] || undefined,
      odometer: odometer(row),
    })),
  )

  const maintenanceLogs = rows('Servicio').flatMap((row, i) =>
    common(row, 'service', i).map((base): MaintenanceLog => ({
      ...base,
      ...serviceRef(row['Tipo de servicio']),
      performedOn: toISODate(row['Fecha']),
      odometer: odometer(row),
      cost: Number(row['Costo total']),
      workshop: row['Local del servicio'] ?? '',
      notes: row['Notas'] || null,
    })),
  )

  const documents: VehicleDocument[] = []
  const expenses: Expense[] = []
  rows('Gasto').forEach((row, i) => {
    for (const base of common(row, 'expense', i)) {
      const name = row['Tipo de gasto'] ?? ''
      const paidOn = toISODate(row['Fecha'])
      const amount = Number(row['Costo total'])
      const type = DOCUMENT_TYPES[normalize(name)]
      if (type) {
        documents.push({
          ...base,
          type,
          number: '',
          issuer: '',
          issuedOn: paidOn,
          expiresOn: addMonths(paidOn, DOCUMENTS[type].validityMonths),
          cost: amount,
          estimated: true,
        })
      } else {
        const note = [row['Motivo'], row['Notas']].filter(Boolean).join(' · ') || null
        expenses.push({
          ...base,
          spentOn: paidOn,
          items: [{ name, amount }],
          odometer: odometer(row) || null,
          place: '',
          note,
          installments: null,
          forDocument: false,
          ...emptyDetails,
        })
      }
    }
  })

  const maintenancePlans = rows('Recordatorio').flatMap((row, i) =>
    common(row, 'reminder', i).flatMap((base) => reminderPlan(row, base, maintenanceLogs)),
  )

  // Todos los nombres que usa la cuenta, aunque el recordatorio nunca se haya cumplido.
  const services = new Map(
    [
      ...rows('Servicio').map((row) => row['Tipo de servicio']),
      ...rows('Recordatorio').map((row) => row['Tipo']),
    ]
      .filter(Boolean)
      .map((name): [string, ServiceRef] => [serviceKey(serviceRef(name)), serviceRef(name)]),
  )

  // Toda fila con odómetro sirve como lectura del vehículo.
  const entries = ['Ingreso', 'Servicio', 'Gasto', 'Lectura']
    .flatMap(rows)
    .map((row) => ({
      vehicleId: ids.get(row['Nombre del vehículo']),
      on: toISODate(row['Fecha']),
      km: odometer(row),
      row,
    }))
    .sort((a, b) => b.on.localeCompare(a.on) || b.km - a.km)

  const vehicles = vehicleRows.map((row, i): Vehicle => {
    const id = `drivvo-${i}`
    const own = entries.filter((entry) => entry.vehicleId === id)
    const active = normalize(row['Activo'] ?? '') === 'si'
    const latest = own.find((entry) => entry.row['Conductor'])
    return {
      id,
      plate: formatPlate(row['Matrícula'] || (row['Nombre del vehículo'] ?? '')),
      type: VEHICLE_TYPES[normalize(row['Tipo de vehículo'] ?? '')] ?? 'other',
      brand: row['Marca'] ?? '',
      model: row['Modelo'] ?? '',
      year: Number(row['Año']),
      color: null,
      status: active ? 'active' : 'idle',
      odometer: Math.max(0, ...own.map((entry) => entry.km)),
      averageDailyKm: averageDailyKm(own),
      driverId: active && latest ? driverId(latest.row) : null,
      fuelKinds: ['liquid'],
      distanceUnit: 'km',
      unitLocked: true,
      details: null,
    }
  })

  return {
    vehicles,
    inactiveVehicles: [],
    drivers: [...drivers.values()],
    contracts: [],
    payments,
    services: [...services.values()],
    maintenancePlans,
    maintenanceLogs,
    documents,
    expenses,
    visits: [],
    incomeTypes: [],
    expenseTypes: [...new Set(expenses.flatMap((e) => e.items.map((item) => item.name)))],
    reasons: [],
    paymentMethods: [],
    people: [],
    fuels: [],
    refuels: [],
    readings: [],
    trips: [],
    attachments: [],
    source: 'Datos de Drivvo',
  }
}

function serviceRef(name = ''): { service: ServiceType; name: string } {
  return { service: SERVICE_TYPES[normalize(name)] ?? 'other', name }
}

/**
 * El recordatorio solo dice cuándo toca el próximo servicio. El intervalo es la
 * distancia entre ese punto y la última vez que se hizo.
 */
function reminderPlan(
  row: Row,
  base: { id: string; vehicleId: string },
  logs: MaintenanceLog[],
): MaintenancePlan[] {
  const ref = serviceRef(row['Tipo'])
  const last = logs
    .filter((log) => log.vehicleId === base.vehicleId && log.name === ref.name)
    .reduce<MaintenanceLog | null>(
      (latest, log) => (!latest || log.performedOn > latest.performedOn ? log : latest),
      null,
    )
  if (!last) return []
  const km = odometer(row) - last.odometer
  const days = row['Fecha'] ? daysBetween(last.performedOn, toISODate(row['Fecha'])) : 0
  if (km <= 0 && days <= 0) return []
  return [
    {
      ...base,
      ...ref,
      target: 'service',
      everyKm: km > 0 ? km : null,
      every: days > 0 ? { count: days, unit: 'day' } : null,
      dueKm: null,
      dueOn: null,
      baselineKm: last.odometer,
      baselineOn: last.performedOn,
      note: null,
    },
  ]
}

/** `entries` va de la lectura más reciente a la más antigua. */
function averageDailyKm(entries: { on: ISODate; km: number }[]): number {
  const readings = entries.filter((entry) => entry.km > 0)
  const last = readings[0]
  if (!last) return 0
  const since = addDays(last.on, -AVERAGE_WINDOW)
  const first = readings.findLast((entry) => entry.on >= since)
  const days = first ? daysBetween(first.on, last.on) : 0
  return first && days > 0 ? Math.round((last.km - first.km) / days) : 0
}

const odometer = (row: Row) => Number(row['Odómetro (km)'] ?? 0)

/** `08/10/2026 09:40` → `2026-10-08` */
function toISODate(value = ''): ISODate {
  const match = /^(\d{2})\/(\d{2})\/(\d{4})/.exec(value)
  if (!match) throw new Error(`Fecha no reconocida en el archivo: «${value}»`)
  return `${match[3]}-${match[2]}-${match[1]}`
}

/** `ABC12D` → `ABC-12D`, como se escriben las demás placas. */
const formatPlate = (plate: string) => plate.trim().replace(/^([A-Z]{3})(\d{2}[A-Z0-9])$/i, '$1-$2')

/** Cada sección empieza con `#Nombre`, seguida por los encabezados y sus filas. */
function readSections(text: string): Map<string, Row[]> {
  const sections = new Map<string, Row[]>()
  let rows: Row[] = []
  let headers: string[] | null = null
  for (const cells of readCsv(text)) {
    const [first = ''] = cells
    if (cells.length === 1 && first.startsWith('#')) {
      rows = []
      headers = null
      sections.set(first.slice(1).trim(), rows)
    } else if (!headers) {
      headers = cells
    } else {
      const names = headers
      rows.push(Object.fromEntries(cells.map((cell, i) => [names[i] ?? '', cell])))
    }
  }
  return sections
}

/** Filas del CSV sin las vacías. Una celda entre comillas puede tener comas y saltos. */
function readCsv(text: string): string[][] {
  const rows: string[][] = []
  let cells: string[] = []
  let cell = ''
  let quoted = false
  const endRow = () => {
    cells.push(cell.trim())
    if (cells.some(Boolean)) rows.push(cells)
    cells = []
    cell = ''
  }
  for (let i = 0; i < text.length; i++) {
    const char = text[i]
    if (quoted) {
      if (char !== '"') cell += char
      else if (text[i + 1] === '"') cell += text[i++]
      else quoted = false
    } else if (char === '"') quoted = true
    else if (char === ',') {
      cells.push(cell.trim())
      cell = ''
    } else if (char === '\n') endRow()
    else if (char !== '\r') cell += char
  }
  endRow()
  return rows
}
