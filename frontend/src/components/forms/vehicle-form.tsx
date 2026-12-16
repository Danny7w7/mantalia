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
import { Input } from '@/components/ui/input'
import { Select } from '@/components/ui/select'
import { account } from '@/lib/account'
import { options, VEHICLE_TYPE_LABEL } from '@/lib/catalog'
import { normalize } from '@/lib/format'
import { newId } from '@/lib/id'
import { useFleet } from '@/store/fleet-store'
import { useUi } from '@/store/ui-store'
import type { MaintenancePlan, Vehicle, VehicleType } from '@/types/fleet'

const DEFAULT_DAILY_KM = 100
const OIL_CHANGE_KM: Partial<Record<VehicleType, number>> = { motorcycle: 3_000, truck: 10_000 }
const oilChangeKm = (type: VehicleType) => OIL_CHANGE_KM[type] ?? 5_000

export function VehicleForm({ onDone }: { onDone: () => void }) {
  const { units, today, dispatch } = useFleet()
  const { openDrawer } = useUi()
  const thisYear = Number(today.slice(0, 4))

  const [plate, setPlate] = useState('')
  const [type, setType] = useState<VehicleType>('car')
  const [brand, setBrand] = useState('')
  const [model, setModel] = useState('')
  const [year, setYear] = useState('')
  const [odometer, setOdometer] = useState<number | null>(null)
  const [oilKm, setOilKm] = useState<number | null>(oilChangeKm('car'))
  const [driverName, setDriverName] = useState('')
  const [phone, setPhone] = useState('')
  const [draft, setDraft] = useState(() => newContractDraft(today))
  const [submitted, setSubmitted] = useState(false)

  const hasDriver = driverName.trim() !== ''
  const taken = units.some((u) => normalize(u.vehicle.plate) === normalize(plate))
  const yearNumber = Number(year)
  const errors = {
    plate: (!plate.trim() && 'Escribe la placa') || (taken && 'Ya hay un vehículo con esta placa'),
    brand: !brand.trim() && 'Escribe la marca',
    model: !model.trim() && 'Escribe el modelo',
    year: !(yearNumber >= 1950 && yearNumber <= thisYear + 1) && `Entre 1950 y ${thisYear + 1}`,
    odometer: odometer === null && 'Escribe el odómetro',
  }

  const terms = hasDriver ? contractErrors(draft) : {}

  const submit = (event: FormEvent) => {
    event.preventDefault()
    setSubmitted(true)
    const pending = [...Object.values(errors), ...Object.values(terms)].some(Boolean)
    if (pending || odometer === null) return

    const driver = hasDriver ? newDriver(driverName, phone) : null
    const vehicle: Vehicle = {
      id: newId(),
      plate: plate.trim(),
      type,
      brand: brand.trim(),
      model: model.trim(),
      year: yearNumber,
      status: 'idle',
      odometer,
      averageDailyKm: DEFAULT_DAILY_KM,
      driverId: null,
      fuelKinds: ['liquid'],
      distanceUnit: account.distanceUnit,
    }
    const plans: MaintenancePlan[] = oilKm
      ? [
          {
            id: newId(),
            vehicleId: vehicle.id,
            service: 'oil_change',
            everyKm: oilKm,
            everyDays: null,
            baselineKm: odometer,
            baselineOn: today,
          },
        ]
      : []

    dispatch({ type: 'vehicle/added', vehicle, plans })
    if (driver) {
      const ids = { id: newId(), vehicleId: vehicle.id, driverId: driver.id }
      dispatch({ type: 'driver/saved', driver })
      dispatch({
        type: 'contract/started',
        contract: { ...buildTerms(draft), ...ids },
        deposit: null,
      })
    }
    toast.success(`${vehicle.plate} ya está en la flota`, {
      description: 'Falta registrar sus documentos.',
      action: { label: 'Abrir ficha', onClick: () => openDrawer(vehicle.id, 'documents') },
    })
    onDone()
  }

  return (
    <form onSubmit={submit} noValidate>
      <div className="space-y-5 p-5">
        <div className="grid grid-cols-2 gap-3">
          <Field label="Placa" error={submitted && errors.plate}>
            {(control) => (
              <Input
                {...control}
                value={plate}
                maxLength={12}
                data-autofocus
                autoComplete="off"
                onChange={(event) => setPlate(event.target.value.toUpperCase())}
                className="font-mono font-semibold tabular-nums tracking-wide"
              />
            )}
          </Field>
          <Field label="Tipo">
            {({ id }) => (
              <Select
                id={id}
                value={type}
                options={options(VEHICLE_TYPE_LABEL)}
                onValueChange={(next) => {
                  setType(next)
                  setOilKm(oilChangeKm(next))
                }}
              />
            )}
          </Field>
          <Field label="Marca" error={submitted && errors.brand}>
            {(control) => (
              <Input
                {...control}
                value={brand}
                maxLength={40}
                onChange={(event) => setBrand(event.target.value)}
              />
            )}
          </Field>
          <Field label="Modelo" error={submitted && errors.model}>
            {(control) => (
              <Input
                {...control}
                value={model}
                maxLength={40}
                onChange={(event) => setModel(event.target.value)}
              />
            )}
          </Field>
          <Field label="Año" error={submitted && errors.year}>
            {(control) => (
              <Input
                {...control}
                value={year}
                inputMode="numeric"
                maxLength={4}
                onChange={(event) => setYear(event.target.value.replace(/\D/g, ''))}
                className="tabular-nums"
              />
            )}
          </Field>
          <Field label="Odómetro" error={submitted && errors.odometer}>
            {(control) => (
              <NumberInput {...control} unit="distance" value={odometer} onChange={setOdometer} />
            )}
          </Field>
        </div>

        <Field
          label="Cambio de aceite cada"
          hint="Se cuenta desde el odómetro de hoy. Déjalo vacío si no aplica."
        >
          {(control) => (
            <NumberInput {...control} unit="distance" value={oilKm} onChange={setOilKm} />
          )}
        </Field>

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
