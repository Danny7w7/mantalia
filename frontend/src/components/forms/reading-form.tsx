import { Trash2 } from 'lucide-react'
import { useState, type FormEvent } from 'react'
import { toast } from 'sonner'
import { Field } from '@/components/forms/field'
import { FormFooter } from '@/components/forms/form-footer'
import { OdometerInput } from '@/components/forms/odometer-input'
import { VehiclePicker } from '@/components/forms/vehicle-picker'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { account } from '@/lib/account'
import { formatDate, isValidISODate } from '@/lib/dates'
import { hasMouse } from '@/lib/device'
import { formatDistance } from '@/lib/format'
import { newId } from '@/lib/id'
import { odometerError, odometerWarning } from '@/lib/odometer'
import { useFleet } from '@/store/fleet-store'

const RECENT = 5

export function ReadingForm({ vehicleId, onDone }: { vehicleId?: string; onDone: () => void }) {
  const { data, units, today, dispatch } = useFleet()
  const [selectedId, setSelectedId] = useState(vehicleId ?? null)
  const unit = units.find((u) => u.vehicle.id === selectedId)
  const [odometer, setOdometer] = useState<number | null>(null)
  const [readOn, setReadOn] = useState(today)
  const [submitted, setSubmitted] = useState(false)

  const distance = (value: number) =>
    formatDistance(value, unit?.vehicle.distanceUnit ?? account.distanceUnit)
  const recent = data.readings
    .filter((r) => r.vehicleId === selectedId)
    .toSorted((a, b) => b.readOn.localeCompare(a.readOn) || b.odometer - a.odometer)
    .slice(0, RECENT)
  const errors = {
    vehicle: !unit && 'Elige el vehículo',
    odometer:
      (odometer === null && 'Escribe el odómetro') ||
      odometerError(odometer, unit?.vehicle, readOn, today),
    readOn:
      (!isValidISODate(readOn) && 'Elige una fecha') ||
      (readOn > today && 'La fecha no puede ser futura'),
  }

  const submit = (event: FormEvent) => {
    event.preventDefault()
    setSubmitted(true)
    if (Object.values(errors).some(Boolean) || !unit || odometer === null) return
    const reading = { id: newId(), vehicleId: unit.vehicle.id, readOn, odometer }
    dispatch({ type: 'reading/added', reading })
    toast.success('Odómetro actualizado', {
      description: `${unit.vehicle.plate} · ${distance(odometer)}`,
      action: {
        label: 'Deshacer',
        onClick: () => dispatch({ type: 'reading/removed', readingId: reading.id }),
      },
    })
    onDone()
  }

  return (
    <form onSubmit={submit} noValidate>
      <div className="space-y-4 p-5">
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
        <div className="grid grid-cols-2 gap-3">
          <Field
            label="Odómetro"
            error={submitted && errors.odometer}
            warning={odometerWarning(odometer, unit?.vehicle)}
            hint={unit && `Marca ${distance(unit.vehicle.odometer)}`}
          >
            {(control) => (
              <OdometerInput
                {...control}
                distanceUnit={unit?.vehicle.distanceUnit}
                value={odometer}
                onChange={setOdometer}
                data-autofocus={(vehicleId && hasMouse()) || undefined}
              />
            )}
          </Field>
          <Field label="Fecha" error={submitted && errors.readOn}>
            {(control) => (
              <Input
                {...control}
                type="date"
                value={readOn}
                max={today}
                onChange={(event) => setReadOn(event.target.value)}
                className="tabular-nums"
              />
            )}
          </Field>
        </div>
        {recent.length > 0 && (
          <div>
            <p className="text-xs font-medium text-ink-secondary">Últimas lecturas</p>
            <ul className="mt-1.5 divide-y divide-line rounded-lg border border-line">
              {recent.map((reading) => (
                <li key={reading.id} className="flex items-center gap-3 py-1 pl-3 pr-1">
                  <span className="min-w-0 flex-1 text-sm tabular-nums text-ink">
                    {distance(reading.odometer)}
                    <span className="text-xs text-ink-secondary">
                      {' '}
                      · {formatDate(reading.readOn)}
                    </span>
                  </span>
                  <Button
                    variant="ghost"
                    size="icon"
                    aria-label={`Eliminar la lectura de ${distance(reading.odometer)}`}
                    onClick={() => {
                      dispatch({ type: 'reading/removed', readingId: reading.id })
                      toast.success('Lectura eliminada', {
                        action: {
                          label: 'Deshacer',
                          onClick: () => dispatch({ type: 'reading/added', reading }),
                        },
                      })
                    }}
                  >
                    <Trash2 />
                  </Button>
                </li>
              ))}
            </ul>
          </div>
        )}
      </div>
      <FormFooter submit="Guardar lectura" />
    </form>
  )
}
