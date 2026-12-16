import { useState, type FormEvent } from 'react'
import { toast } from 'sonner'
import {
  buildTerms,
  ContractFields,
  contractErrors,
  newContractDraft,
} from '@/components/forms/contract-fields'
import { newDriver } from '@/components/forms/driver-form'
import { Field } from '@/components/forms/field'
import { FormFooter } from '@/components/forms/form-footer'
import { NumberInput } from '@/components/forms/number-input'
import { OdometerInput } from '@/components/forms/odometer-input'
import { VehicleMainFields, VehicleMoreFields } from '@/components/forms/vehicle-fields'
import { Input } from '@/components/ui/input'
import { newId } from '@/lib/id'
import { readDraft, vehicleDraft, vehicleErrors, type VehicleDraft } from '@/lib/vehicle'
import { useFleet } from '@/store/fleet-store'
import { useUi } from '@/store/ui-store'
import type { MaintenancePlan, Vehicle, VehicleType } from '@/types/fleet'

const DEFAULT_DAILY_KM = 100
const OIL_CHANGE_KM: Partial<Record<VehicleType, number>> = { motorcycle: 3_000, truck: 10_000 }

function oilChange({ type, distanceUnit }: VehicleDraft): number {
  if (distanceUnit === 'h') return 250
  const km = OIL_CHANGE_KM[type] ?? 5_000
  return distanceUnit === 'mi' ? Math.round((km * 0.6) / 1_000) * 1_000 : km
}

export function VehicleForm({ onDone }: { onDone: () => void }) {
  const { data, today, dispatch } = useFleet()
  const { openDrawer } = useUi()

  const [vehicle, setVehicle] = useState(() => vehicleDraft())
  const [odometer, setOdometer] = useState<number | null>(null)
  const [oilKm, setOilKm] = useState<number | null>(() => oilChange(vehicle))
  const [driverName, setDriverName] = useState('')
  const [phone, setPhone] = useState('')
  const [draft, setDraft] = useState(() => newContractDraft(today))
  const [submitted, setSubmitted] = useState(false)

  const hasDriver = driverName.trim() !== ''
  const errors = {
    ...vehicleErrors(vehicle, [...data.vehicles, ...data.inactiveVehicles], today),
    odometer: odometer === null && 'Escribe cuánto marca hoy',
  }
  const change = (next: VehicleDraft) => {
    setVehicle(next)
    if (next.type !== vehicle.type || next.distanceUnit !== vehicle.distanceUnit) {
      setOilKm(oilChange(next))
    }
  }

  const terms = hasDriver ? contractErrors(draft) : {}

  const submit = (event: FormEvent) => {
    event.preventDefault()
    setSubmitted(true)
    const pending = [...Object.values(errors), ...Object.values(terms)].some(Boolean)
    if (pending || odometer === null) return

    const driver = hasDriver ? newDriver(driverName, phone) : null
    const added: Vehicle = {
      ...readDraft(vehicle),
      id: newId(),
      status: 'idle',
      odometer,
      averageDailyKm: DEFAULT_DAILY_KM,
      driverId: null,
      unitLocked: false,
    }
    const plans: MaintenancePlan[] = oilKm
      ? [
          {
            id: newId(),
            vehicleId: added.id,
            target: 'service',
            service: 'oil_change',
            everyKm: oilKm,
            every: null,
            dueKm: null,
            dueOn: null,
            baselineKm: odometer,
            baselineOn: today,
            note: null,
          },
        ]
      : []

    dispatch({ type: 'vehicle/added', vehicle: added, plans })
    if (driver) {
      const ids = { id: newId(), vehicleId: added.id, driverId: driver.id }
      dispatch({ type: 'driver/saved', driver })
      dispatch({
        type: 'contract/started',
        contract: { ...buildTerms(draft), ...ids },
        deposit: null,
      })
    }
    toast.success(`${added.plate} ya está en la flota`, {
      description: 'Falta registrar sus documentos.',
      action: { label: 'Abrir ficha', onClick: () => openDrawer(added.id, 'documents') },
    })
    onDone()
  }

  return (
    <form onSubmit={submit} noValidate>
      <div className="space-y-5 p-5">
        <VehicleMainFields draft={vehicle} onChange={change} errors={submitted ? errors : {}}>
          <Field
            label={vehicle.distanceUnit === 'h' ? 'Horómetro' : 'Odómetro'}
            error={submitted && errors.odometer}
          >
            {(control) => (
              <OdometerInput
                {...control}
                distanceUnit={vehicle.distanceUnit}
                value={odometer}
                onChange={setOdometer}
              />
            )}
          </Field>
        </VehicleMainFields>

        <Field
          label="Cambio de aceite cada"
          hint="Se cuenta desde el odómetro de hoy. Déjalo vacío si no aplica."
        >
          {(control) => (
            <NumberInput
              {...control}
              unit="distance"
              suffix={vehicle.distanceUnit}
              value={oilKm}
              onChange={setOilKm}
            />
          )}
        </Field>

        <VehicleMoreFields draft={vehicle} onChange={change} errors={submitted ? errors : {}} />

        <fieldset className="space-y-3 border-t border-line pt-4">
          <legend className="float-left mb-3 w-full text-sm font-semibold text-ink">
            Conductor y contrato
            <span className="block text-xs font-normal text-ink-secondary">
              Sin conductor, el vehículo queda disponible.
            </span>
          </legend>
          <div className="clear-both grid grid-cols-2 gap-3">
            <Field label="Conductor (opcional)">
              {(control) => (
                <Input
                  {...control}
                  value={driverName}
                  maxLength={80}
                  autoComplete="off"
                  onChange={(event) => setDriverName(event.target.value)}
                />
              )}
            </Field>
            <Field label="Teléfono (opcional)">
              {(control) => (
                <Input
                  {...control}
                  type="tel"
                  value={phone}
                  maxLength={30}
                  autoComplete="off"
                  onChange={(event) => setPhone(event.target.value)}
                  className="tabular-nums"
                />
              )}
            </Field>
          </div>
          {hasDriver && (
            <ContractFields draft={draft} onChange={setDraft} errors={submitted ? terms : {}} />
          )}
        </fieldset>
      </div>
      <FormFooter submit="Guardar vehículo" />
    </form>
  )
}
