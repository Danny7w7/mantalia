import { normalize } from '@/lib/format'
import type {
  ChargeFrequency,
  ContractKind,
  DocumentType,
  OperationalStatus,
  PaymentMethod,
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
