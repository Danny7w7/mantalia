/** Fecha sin hora, en formato `AAAA-MM-DD`, en la zona horaria de la cuenta. */
export type ISODate = string

// ---------------------------------------------------------------------------
// Vehículos y conductores
// ---------------------------------------------------------------------------

export type VehicleType = 'car' | 'motorcycle' | 'truck' | 'tractor' | 'machinery' | 'other'

/** Operativa o disponible (sin conductor asignado). */
export type OperationalStatus = 'active' | 'idle'

export interface Vehicle {
  id: string
  plate: string
  type: VehicleType
  brand: string
  model: string
  year: number | null
  /** `#rrggbb`: lo identifica en el panel. `null` si no se ha elegido. */
  color: string | null
  status: OperationalStatus
  odometer: number
  /** Recorrido diario promedio: estima cuándo se cumple un servicio por distancia. */
  averageDailyKm: number
  /** Conductor actual. */
  driverId: string | null
  /** Tipo de combustible de cada tanque: uno o dos. */
  fuelKinds: FuelKind[]
  /** `km`, `mi` o, con horómetro, `h`. */
  distanceUnit: string
  /** Ya tiene registros en esa unidad: no se puede cambiar. */
  unitLocked: boolean
  /** Lo que se ve al editar; `null` si el usuario no puede hacerlo. */
  details: VehicleDetails | null
}

export type Ownership = 'own' | 'partner' | 'third_party' | 'rented' | 'leased' | 'financed'

/** La ficha completa. Los textos vacíos son datos sin llenar. */
export interface VehicleDetails {
  plate: string
  /** Apodo: identifica al que no tiene placa. */
  name: string
  chassis: string
  vin: string
  tankCapacity: number | null
  secondTankCapacity: number | null
  ownership: Ownership
  ownerName: string
  purchasePrice: number | null
  salePrice: number | null
  speedLimit: number | null
  customFields: { label: string; value: string }[]
  notes: string
}

export type FuelKind = 'liquid' | 'lpg' | 'cng' | 'electric'

export interface Driver {
  id: string
  name: string
  documentId: string
  phone: string
  licenseCategory: string
  licenseExpiresOn: ISODate | null
}

// ---------------------------------------------------------------------------
// Contratos y pagos
// ---------------------------------------------------------------------------

export type ChargeFrequency = 'daily' | 'weekly' | 'biweekly' | 'monthly'

/** 0 es domingo, como en `Date`. */
export type Weekday = 0 | 1 | 2 | 3 | 4 | 5 | 6

/** Tarifa que rige desde una fecha hasta que empieza la siguiente. */
export interface Rate {
  from: ISODate
  amount: number
  /** Días de la semana con otro valor; 0 es un día sin cuota. Solo en cuota diaria. */
  byWeekday: Partial<Record<Weekday, number>>
}

/** Otro valor para fechas concretas: manda sobre la tarifa. */
export interface RateException {
  id: string
  from: ISODate
  to: ISODate
  /** 0 es un día sin cuota. */
  amount: number
  reason: string | null
}

/** Un cobro adicional ligado al contrato (daños, patios, multas, repuestos, etc.). */
export interface ExtraCharge {
  id: string
  date: ISODate
  amount: number
  reason: string
}

interface TermsBase {
  startsOn: ISODate
  /** Último día que se cobra. `null` mientras el contrato siga abierto. */
  closedOn: ISODate | null
  frequency: ChargeFrequency
  /** De la más antigua a la más reciente; la primera rige desde el inicio. */
  rates: Rate[]
  /** Si dos coinciden en un día, manda la última que se agregó. */
  exceptions: RateException[]
  /** Cobros adicionales fuera de la tarifa (daños, patios, multas, etc.). */
  charges?: ExtraCharge[]
  /** Depósito acordado como garantía reembolsable; `null` si no se pactó un tope. */
  depositTarget?: number | null
}

/** Alquiler por día, sin fecha de terminación. */
export interface DailyRentalTerms extends TermsBase {
  kind: 'daily_rental'
  frequency: 'daily'
}

/** Liberación: al completar las cuotas, el vehículo queda a nombre del conductor. */
export interface RentToOwnTerms extends TermsBase {
  kind: 'rent_to_own'
  totalInstallments: number
}

/** Arrendamiento por periodos, con o sin fecha de terminación. */
export interface LeaseTerms extends TermsBase {
  kind: 'lease'
  endsOn: ISODate | null
}

/** Lo que se pacta, sin decir con quién ni sobre qué vehículo. */
export type ContractTerms = DailyRentalTerms | RentToOwnTerms | LeaseTerms
export type ContractKind = ContractTerms['kind']

/** Un vehículo tiene como máximo un contrato abierto a la vez. */
export type Contract = ContractTerms & { id: string; vehicleId: string; driverId: string }

export type PaymentMethod = 'cash' | 'transfer'

export interface PaymentRecord {
  id: string
  vehicleId: string
  /** Contrato que cubre; `null` si se recibió sin ninguno. */
  contractId: string | null
  /** `null` si no se registró quién pagó. */
  driverId: string | null
  amount: number
  paidOn: ISODate
  /** `null` si el registro vino de otra aplicación que no lo guardaba. */
  method: PaymentMethod | null
  reference: string | null
  note?: string
  odometer?: number
  /** Garantía: no cubre cuotas hasta que se cierra el contrato. */
  isDeposit?: boolean
  /** Nombres de las listas de la cuenta. El medio puede ser otro que los de `method`. */
  incomeType?: string
  paymentMethod?: string
  /** `HH:MM`. */
  time?: string | null
  installments?: Installments | null
  /** Es el flete de una ruta: se corrige en ella. */
  freight?: boolean
}

// ---------------------------------------------------------------------------
// Mantenimiento
// ---------------------------------------------------------------------------

export type ServiceType =
  'oil_change' | 'brakes' | 'tires' | 'drivetrain' | 'battery' | 'general_inspection' | 'other'

/** Un servicio del catálogo o, con `name`, el nombre propio que le puso la cuenta. */
export interface ServiceRef {
  service: ServiceType
  name?: string
}

export type PeriodUnit = 'day' | 'week' | 'month' | 'year'

export interface Period {
  count: number
  unit: PeriodUnit
}

/**
 * Un recordatorio. Con intervalo se repite, por distancia, por tiempo o lo que pase
 * primero; sin `everyKm` ni `every` es de una sola vez.
 *
 * Un servicio que se repite se cuenta desde la última vez que se hizo. Los demás
 * tocan en `dueKm` o `dueOn`.
 */
export interface MaintenancePlan extends ServiceRef {
  id: string
  vehicleId: string
  /** En un gasto, `name` es el tipo de gasto. */
  target: 'service' | 'expense'
  everyKm: number | null
  every: Period | null
  dueKm: number | null
  dueOn: ISODate | null
  /** Punto de partida mientras no haya un servicio registrado de este tipo. */
  baselineKm: number
  baselineOn: ISODate
  note: string | null
}

export interface MaintenanceLog extends ServiceRef {
  id: string
  /** Registro del servidor al que pertenece: de ahí cuelgan los archivos. */
  entryId?: string | null
  vehicleId: string
  performedOn: ISODate
  odometer: number
  /** Lo que se pagó, con el descuento de la visita ya repartido. */
  cost: number
  /** Lo que valía antes del descuento; si falta, es igual a `cost`. */
  price?: number
  workshop: string
  notes: string | null
}

/** Lo que se sabe de una visita al taller además de sus servicios. */
export interface VisitDetails extends CostDetails {
  installments: Installments | null
}

// ---------------------------------------------------------------------------
// Documentos
// ---------------------------------------------------------------------------

export type DocumentType = 'soat' | 'technical_inspection' | 'insurance' | 'operation_card'

export interface VehicleDocument {
  id: string
  vehicleId: string
  type: DocumentType
  number: string
  issuer: string
  issuedOn: ISODate
  expiresOn: ISODate
  cost: number
  /** El vencimiento se calculó desde la fecha de pago; nadie lo ha confirmado. */
  estimated?: boolean
}

// ---------------------------------------------------------------------------
// Otros gastos
// ---------------------------------------------------------------------------

/** Lo que comparten los gastos, los repostajes y los servicios; todo es opcional. */
export interface CostDetails {
  /** `HH:MM`. Sin ella, el servidor toma la hora actual o el mediodía de otro día. */
  time: string | null
  /** A quién se le anota: puede ser cualquier persona de la cuenta. */
  driverId: string | null
  /** Nombres de las listas de la cuenta; vacío es ninguno. */
  reason: string
  paymentMethod: string
  discount: number
}

export type InstallmentPeriod = 'monthly' | 'biweekly' | 'weekly'

/** Un gasto o ingreso por partes: cada cuota cuenta el día en que vence. */
export interface Installments {
  count: number
  firstOn: ISODate
  period: InstallmentPeriod
}

/** Un gasto que no es servicio: GPS, financiación, parqueadero. */
export interface Expense extends CostDetails {
  id: string
  vehicleId: string
  spentOn: ISODate
  items: { name: string; amount: number }[]
  odometer: number | null
  place: string
  note: string | null
  installments: Installments | null
  /** Pagó un documento: se muestra con él y no como otro gasto. */
  forDocument: boolean
}

/** Un combustible de la lista de la cuenta. */
export interface Fuel {
  id: string
  name: string
  kind: FuelKind
  /** En qué se mide: gal, L, m³, kWh. */
  unit: string
  active: boolean
}

export interface RefuelLine {
  tank: 1 | 2
  fuelId: string
  unitPrice: number
  total: number
  quantity: number
  unit: string
  fullTank: boolean
  /** Solo en una carga eléctrica: porcentaje de batería y minutos. */
  batteryStart: number | null
  batteryEnd: number | null
  durationMinutes: number | null
}

export interface Refuel extends CostDetails {
  id: string
  vehicleId: string
  filledOn: ISODate
  odometer: number
  /** Uno por tanque. */
  lines: RefuelLine[]
  station: string
  /** Faltó registrar el anterior: el consumo se vuelve a contar desde aquí. */
  missedPrevious: boolean
  note: string | null
  /** Con su unidad, calculado en el servidor: «42 km/gal». */
  consumption: string | null
}

/** Una lectura de odómetro sin otro registro. */
export interface Reading {
  id: string
  vehicleId: string
  readOn: ISODate
  odometer: number
}

/** Una ruta: lo que recorrió el vehículo, que se suma a su odómetro. */
export interface Trip {
  id: string
  vehicleId: string
  madeOn: ISODate
  distance: number
  /** Lo que marcaba al terminar. `null` hasta que el servidor lo calcula. */
  odometer: number | null
  note: string | null
}

export interface Attachment {
  id: string
  entryId: string
  name: string
  sizeBytes: number
}

// ---------------------------------------------------------------------------
// Conjunto de datos de la cuenta
// ---------------------------------------------------------------------------

export interface FleetData {
  vehicles: Vehicle[]
  /** Fuera de servicio: solo su ficha, sin lo que tienen registrado. */
  inactiveVehicles: Vehicle[]
  drivers: Driver[]
  contracts: Contract[]
  payments: PaymentRecord[]
  /** Servicios propios de la cuenta, además de los del catálogo. */
  services: ServiceRef[]
  maintenancePlans: MaintenancePlan[]
  maintenanceLogs: MaintenanceLog[]
  /** Los detalles de cada registro de servicio. */
  visits: (VisitDetails & { entryId: string })[]
  documents: VehicleDocument[]
  expenses: Expense[]
  /** Nombres de los tipos de gasto de la cuenta. */
  expenseTypes: string[]
  incomeTypes: string[]
  reasons: string[]
  paymentMethods: string[]
  /** Personas de la cuenta; vacío si el usuario solo registra lo suyo. */
  people: { id: string; name: string }[]
  fuels: Fuel[]
  refuels: Refuel[]
  readings: Reading[]
  /** Sin las rutas viejas con trayecto, carga o valor. */
  trips: Trip[]
  attachments: Attachment[]
  /** De dónde salieron los datos, si no son los de la cuenta. */
  source?: string
}

/** Tono semántico con el que se pinta un estado. */
export type StatusTone = 'active' | 'warning' | 'danger' | 'idle'
