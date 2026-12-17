import { normalize } from '@/lib/format'
import type {
  ChargeFrequency,
  ContractKind,
  DocumentType,
  FuelKind,
  MaintenancePlan,
  OperationalStatus,
  Ownership,
  PaymentMethod,
  PaymentRecord,
  Period,
  PeriodUnit,
  ServiceRef,
  ServiceType,
  StatusTone,
  VehicleType,
} from '@/types/fleet'

export const VEHICLE_TYPE_LABEL: Record<VehicleType, string> = {
  car: 'Carro',
  motorcycle: 'Moto',
  truck: 'Camión',
  tractor: 'Tractor',
  machinery: 'Maquinaria',
  other: 'Otro',
}

export const DISTANCE_UNIT_LABEL: Record<string, string> = {
  km: 'Kilómetros',
  mi: 'Millas',
  h: 'Horas de uso',
}

export const FUEL_KIND_LABEL: Record<FuelKind, string> = {
  liquid: 'Líquido (gasolina, diésel…)',
  lpg: 'GLP',
  cng: 'Gas natural (GNV)',
  electric: 'Eléctrico',
}

export const OWNERSHIP_LABEL: Record<Ownership, string> = {
  own: 'Propio',
  partner: 'De un socio',
  third_party: 'De un tercero',
  rented: 'Alquilado',
  leased: 'Leasing',
  financed: 'Financiado',
}

/** Colores comunes de motos y carros. Se guarda el valor, no el nombre. */
export const VEHICLE_COLORS = [
  { hex: '#111111', label: 'Negro' },
  { hex: '#ffffff', label: 'Blanco' },
  { hex: '#6b7280', label: 'Gris' },
  { hex: '#c0c5cc', label: 'Plateado' },
  { hex: '#dc2626', label: 'Rojo' },
  { hex: '#7f1d1d', label: 'Vinotinto' },
  { hex: '#f97316', label: 'Naranja' },
  { hex: '#facc15', label: 'Amarillo' },
  { hex: '#16a34a', label: 'Verde' },
  { hex: '#2563eb', label: 'Azul' },
  { hex: '#1e3a8a', label: 'Azul oscuro' },
  { hex: '#38bdf8', label: 'Celeste' },
  { hex: '#9333ea', label: 'Morado' },
  { hex: '#ec4899', label: 'Rosado' },
  { hex: '#78350f', label: 'Café' },
  { hex: '#d6c6a5', label: 'Beige' },
]

export const colorLabel = (hex: string): string =>
  VEHICLE_COLORS.find((color) => color.hex === hex)?.label ?? 'Otro color'

/** Marcas comunes para sugerir mientras se escribe. */
export const BRANDS =
  'Audi,Bajaj,BMW,BYD,Chery,Chevrolet,Citroën,Dacia,DFSK,Dodge,Ducati,Fiat,Ford,Foton,Freightliner,Great Wall,Haval,Hero,Hino,Honda,Hyundai,International,Isuzu,Iveco,JAC,Jeep,John Deere,Kawasaki,Kenworth,Kia,KTM,Land Rover,Lexus,Mahindra,MAN,Mazda,Mercedes-Benz,MG,Mini,Mitsubishi,Nissan,Opel,Peugeot,Porsche,RAM,Renault,Royal Enfield,Scania,SEAT,Škoda,Subaru,Suzuki,Tesla,Toyota,TVS,Volkswagen,Volvo,Yamaha'.split(
    ',',
  )

const PERIOD_LABEL: Record<PeriodUnit, [one: string, many: string]> = {
  day: ['día', 'días'],
  week: ['semana', 'semanas'],
  month: ['mes', 'meses'],
  year: ['año', 'años'],
}
export const PERIOD_UNITS = (Object.keys(PERIOD_LABEL) as PeriodUnit[]).map((value) => ({
  value,
  label: PERIOD_LABEL[value][1],
}))

/** «6 meses» */
export const formatPeriod = ({ count, unit }: Period) =>
  `${count} ${PERIOD_LABEL[unit][count === 1 ? 0 : 1]}`

export const OPERATIONAL_STATUS: Record<OperationalStatus, { label: string; tone: StatusTone }> = {
  active: { label: 'Operativa', tone: 'active' },
  idle: { label: 'Disponible', tone: 'idle' },
}

export const CONTRACT_LABEL: Record<ContractKind, string> = {
  daily_rental: 'Alquiler diario',
  rent_to_own: 'Liberación',
  lease: 'Arrendamiento',
}

export const FREQUENCY_LABEL: Record<ChargeFrequency, string> = {
  daily: 'Diaria',
  weekly: 'Semanal',
  biweekly: 'Quincenal',
  monthly: 'Mensual',
}

/** Para leer la tarifa de corrido: «$ 85.000 por día». */
export const FREQUENCY_SUFFIX: Record<ChargeFrequency, string> = {
  daily: 'por día',
  weekly: 'por semana',
  biweekly: 'por quincena',
  monthly: 'por mes',
}

/** El medio de un pago, con el nombre que tiene en la cuenta. */
export const paymentMethodLabel = ({ method, paymentMethod }: PaymentRecord): string =>
  paymentMethod || (method ? PAYMENT_METHOD_LABEL[method] : '')

/** Qué ingreso es; vacío si es el alquiler de siempre. */
export const incomeTypeLabel = ({ incomeType }: PaymentRecord): string =>
  incomeType && normalize(incomeType) !== 'alquiler' ? incomeType : ''

/** El tipo y la nota, para las listas. */
export const paymentNote = (payment: PaymentRecord): string =>
  [incomeTypeLabel(payment), payment.note].filter(Boolean).join(' · ')

export const PAYMENT_METHOD_LABEL: Record<PaymentMethod, string> = {
  cash: 'Efectivo',
  transfer: 'Transferencia',
}

interface ServiceInfo {
  label: string
  /** Costo con el que se llena el formulario si el vehículo no tiene historial. */
  standardCost: number
}

export const SERVICES: Record<ServiceType, ServiceInfo> = {
  oil_change: { label: 'Cambio de aceite', standardCost: 165_000 },
  brakes: { label: 'Frenos', standardCost: 240_000 },
  tires: { label: 'Llantas', standardCost: 720_000 },
  drivetrain: { label: 'Kit de arrastre', standardCost: 185_000 },
  battery: { label: 'Batería', standardCost: 390_000 },
  general_inspection: { label: 'Revisión general', standardCost: 120_000 },
  other: { label: 'Otro servicio', standardCost: 0 },
}

export const serviceLabel = ({ service, name }: ServiceRef) => name ?? SERVICES[service].label

/**
 * Dos registros con la misma clave son el mismo servicio: uno reinicia el plan del
 * otro. Un nombre propio es otro servicio: la llanta delantera no es la trasera.
 */
export const serviceKey = ({ service, name }: ServiceRef) =>
  name && normalize(name) !== normalize(SERVICES[service].label)
    ? `${service}:${normalize(name)}`
    : service

/** Como `serviceKey`, sin confundir un gasto con un servicio que se llame igual. */
export const planKey = (plan: MaintenancePlan) =>
  plan.target === 'expense' ? `expense:${normalize(serviceLabel(plan))}` : serviceKey(plan)

interface DocumentInfo {
  label: string
  standardCost: number
  validityMonths: number
}

export const DOCUMENTS: Record<DocumentType, DocumentInfo> = {
  soat: { label: 'SOAT', standardCost: 610_000, validityMonths: 12 },
  technical_inspection: { label: 'Tecnomecánica', standardCost: 305_000, validityMonths: 12 },
  insurance: { label: 'Póliza todo riesgo', standardCost: 1_980_000, validityMonths: 12 },
  operation_card: { label: 'Tarjeta de operación', standardCost: 95_000, validityMonths: 24 },
}

/** Los pares `[código, etiqueta]` de un catálogo, listos para un selector. */
export function options<K extends string>(labels: Record<K, string | { label: string }>) {
  return (Object.entries(labels) as [K, string | { label: string }][]).map(([value, entry]) => ({
    value,
    label: typeof entry === 'string' ? entry : entry.label,
  }))
}
