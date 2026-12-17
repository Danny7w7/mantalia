import { account } from '@/lib/account'
import { normalize } from '@/lib/format'
import type { FuelKind, Vehicle, VehicleDetails, VehicleType } from '@/types/fleet'

export const emptyDetails: VehicleDetails = {
  plate: '',
  name: '',
  chassis: '',
  vin: '',
  tankCapacity: null,
  secondTankCapacity: null,
  ownership: 'own',
  ownerName: '',
  purchasePrice: null,
  salePrice: null,
  speedLimit: null,
  customFields: [],
  notes: '',
}

/** Lo que se escribe en los formularios de vehículo. */
export interface VehicleDraft {
  type: VehicleType
  brand: string
  model: string
  year: string
  color: string | null
  distanceUnit: string
  fuelKinds: FuelKind[]
  details: VehicleDetails
}

export const vehicleDraft = (vehicle?: Vehicle): VehicleDraft => ({
  type: vehicle?.type ?? 'car',
  brand: vehicle?.brand ?? '',
  model: vehicle?.model ?? '',
  year: vehicle?.year?.toString() ?? '',
  color: vehicle?.color ?? null,
  distanceUnit: vehicle?.distanceUnit ?? account.distanceUnit,
  fuelKinds: vehicle?.fuelKinds ?? ['liquid'],
  details: vehicle?.details ?? emptyDetails,
})

/** `others` son los demás vehículos de la cuenta, también los inactivos. */
export function vehicleErrors(draft: VehicleDraft, others: Vehicle[], today: string) {
  const { details } = draft
  const year = Number(draft.year)
  const newest = Number(today.slice(0, 4)) + 1
  const plate = normalize(details.plate)
  return {
    plate:
      (!plate && !details.name.trim() && 'Escribe la placa o un apodo') ||
      (plate !== '' &&
        others.some((v) => normalize(v.plate) === plate) &&
        'Ya hay un vehículo con esta placa'),
    brand: !draft.brand.trim() && 'Escribe la marca',
    model: !draft.model.trim() && 'Escribe el modelo',
    year: draft.year !== '' && !(year >= 1900 && year <= newest) && `Entre 1900 y ${newest}`,
    color: !draft.color && 'Elige el color',
    speedLimit: (details.speedLimit ?? 0) > 1000 && 'Es demasiado alto',
    customFields:
      details.customFields.some((f) => !f.label.trim() && f.value.trim()) &&
      'Escribe el nombre de cada dato',
  }
}
export type VehicleErrors = Partial<ReturnType<typeof vehicleErrors>>

/** Los datos del vehículo que salen del formulario, sin espacios de más. */
export function readDraft(draft: VehicleDraft) {
  const { type, distanceUnit, fuelKinds, details: d } = draft
  const brand = draft.brand.trim()
  const model = draft.model.trim()
  const details: VehicleDetails = {
    ...d,
    plate: d.plate.trim(),
    name: d.name.trim(),
    chassis: d.chassis.trim(),
    vin: d.vin.trim(),
    ownerName: d.ownerName.trim(),
    secondTankCapacity: fuelKinds.length > 1 ? d.secondTankCapacity : null,
    customFields: d.customFields
      .map(({ label, value }) => ({ label: label.trim(), value: value.trim() }))
      .filter(({ label }) => label !== ''),
    notes: d.notes.trim(),
  }
  return {
    type,
    brand,
    model,
    year: draft.year === '' ? null : Number(draft.year),
    color: draft.color,
    distanceUnit,
    fuelKinds,
    // Como lo muestra el servidor: sin placa, el apodo.
    plate: details.plate || details.name,
    details,
  }
}
