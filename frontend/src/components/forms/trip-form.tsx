import { useState, type FormEvent } from 'react'
import { toast } from 'sonner'
import { DecimalInput } from '@/components/forms/decimal-input'
import { DeleteButton } from '@/components/forms/delete-button'
import { Field } from '@/components/forms/field'
import { FormFooter } from '@/components/forms/form-footer'
import { VehiclePicker } from '@/components/forms/vehicle-picker'
import { Input } from '@/components/ui/input'
import { account } from '@/lib/account'
import { isValidISODate } from '@/lib/dates'
import { hasMouse } from '@/lib/device'
import { vehicleName } from '@/lib/fleet'
import { formatDistance, formatTyped } from '@/lib/format'
import { newId } from '@/lib/id'
import { tripEnd, tripWarning } from '@/lib/odometer'
import { useFleet } from '@/store/fleet-store'
import type { Trip } from '@/types/fleet'

interface TripFormProps {
  vehicleId?: string
  tripId?: string
  onDone: () => void
}

/** Lo que recorrió un vehículo, que se suma a su odómetro. */
export function TripForm({ vehicleId, tripId, onDone }: TripFormProps) {
  const { data, units, today, dispatch } = useFleet()
  const [trip] = useState(() => data.trips.find((t) => t.id === tripId))
  const [selectedId, setSelectedId] = useState(trip?.vehicleId ?? vehicleId ?? null)
  const vehicle = units.find((u) => u.vehicle.id === selectedId)?.vehicle
  const [distance, setDistance] = useState(trip?.distance ?? null)
  const [madeOn, setMadeOn] = useState(trip?.madeOn ?? today)
  const [note, setNote] = useState(trip?.note ?? '')
  const [submitted, setSubmitted] = useState(false)

  const distanceUnit = vehicle?.distanceUnit ?? account.distanceUnit
  const end = vehicle ? tripEnd({ distance: distance ?? 0, madeOn }, trip, vehicle, today) : null
  const errors = {
    vehicle: !vehicle && 'Elige el vehículo',
    distance: !distance && 'Escribe cuánto recorrió',
    madeOn:
      (!isValidISODate(madeOn) && 'Elige una fecha') ||
      (madeOn > today && madeOn !== trip?.madeOn && 'La fecha no puede ser futura'),
  }

  const submit = (event: FormEvent) => {
    event.preventDefault()
    setSubmitted(true)
    if (Object.values(errors).some(Boolean) || !vehicle || !distance) return
    const saved: Trip = {
      id: trip?.id ?? newId(),
      vehicleId: vehicle.id,
      madeOn,
      distance,
      odometer: end,
      note: note.trim() || null,
    }
    dispatch({ type: 'trip/saved', trip: saved })
    toast.success(trip ? 'Ruta corregida' : 'Ruta registrada', {
      description: `${vehicle.plate} · ${formatTyped(distance)} ${distanceUnit}`,
      action: trip
        ? undefined
        : {
            label: 'Deshacer',
            onClick: () => dispatch({ type: 'trip/removed', tripId: saved.id }),
          },
    })
    onDone()
  }

  return (
    <form onSubmit={submit} noValidate>
      <div className="space-y-4 p-5">
        {trip && vehicle ? (
          <p className="rounded-lg border border-line bg-canvas px-3 py-2.5 text-sm text-ink">
            <span className="font-mono font-semibold tabular-nums">{vehicle.plate}</span>
            <span className="text-ink-secondary"> · {vehicleName(vehicle)}</span>
          </p>
        ) : (
          <Field label="Vehículo" error={submitted && errors.vehicle}>
            {(control) => (
              <VehiclePicker
                {...control}
                units={units}
                data-autofocus={!vehicleId || undefined}
                value={selectedId}
                onChange={setSelectedId}
              />
            )}
          </Field>
        )}
        <div className="grid grid-cols-2 gap-3">
          <Field
            label="Recorrido"
            error={submitted && errors.distance}
            warning={tripWarning(distance, vehicle)}
            hint={
              vehicle &&
              (end === null
                ? 'Se suma a lo que marcaba ese día'
                : distance
                  ? `Quedará en ${formatDistance(end, distanceUnit)}`
                  : `Marca ${formatDistance(end, distanceUnit)}`)
            }
          >
            {(control) => (
              <DecimalInput
                {...control}
                price
                suffix={vehicle?.distanceUnit}
                value={distance}
                onChange={setDistance}
                data-autofocus={((trip || vehicleId) && hasMouse()) || undefined}
              />
            )}
          </Field>
          <Field label="Fecha" error={submitted && errors.madeOn}>
            {(control) => (
              <Input
                {...control}
                type="date"
                value={madeOn}
                max={today}
                onChange={(event) => setMadeOn(event.target.value)}
                className="tabular-nums"
              />
            )}
          </Field>
        </div>
        <Field label="Notas (opcional)">
          {(control) => (
            <Input
              {...control}
              value={note}
              maxLength={2000}
              onChange={(event) => setNote(event.target.value)}
            />
          )}
        </Field>
        {trip && (
          <DeleteButton
            what="ruta"
            onDelete={() => {
              dispatch({ type: 'trip/removed', tripId: trip.id })
              toast.success('Ruta eliminada')
              onDone()
            }}
          />
        )}
      </div>
      <FormFooter submit={trip ? 'Guardar cambios' : 'Guardar ruta'} />
    </form>
  )
}
