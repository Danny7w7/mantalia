import { useState, type FormEvent } from 'react'
import { toast } from 'sonner'
import { planRemaining } from '@/components/fleet/unit-cells'
import { Field } from '@/components/forms/field'
import { FormFooter } from '@/components/forms/form-footer'
import { NumberInput } from '@/components/forms/number-input'
import { ServicePicker } from '@/components/forms/service-picker'
import { VehiclePicker } from '@/components/forms/vehicle-picker'
import { Input } from '@/components/ui/input'
import { serviceKey, serviceLabel } from '@/lib/catalog'
import { formatDate, isValidISODate } from '@/lib/dates'
import { hasMouse } from '@/lib/device'
import type { FleetUnit } from '@/lib/fleet'
import { formatDistance } from '@/lib/format'
import { newId } from '@/lib/id'
import { serviceChoices } from '@/lib/services'
import { lastService, planStatus } from '@/lib/upkeep'
import { useFleet } from '@/store/fleet-store'
import type { MaintenancePlan, ServiceRef } from '@/types/fleet'

/** El primer servicio de la lista que el vehículo no tiene programado. */
function firstFree(unit: FleetUnit | undefined, choices: Map<string, ServiceRef>): string {
  const planned = new Set(unit?.plans.map((p) => serviceKey(p.plan)))
  return [...choices.keys()].find((key) => !planned.has(key)) ?? 'oil_change'
}

interface PlanFormProps {
  vehicleId?: string
  /** Para editar uno que ya existe; el servicio no cambia. */
  planId?: string
  onDone: () => void
}

export function PlanForm({ vehicleId, planId, onDone }: PlanFormProps) {
  const { data, units, today, dispatch } = useFleet()
  const [selectedId, setSelectedId] = useState(vehicleId ?? null)
  const unit = units.find((u) => u.vehicle.id === selectedId)
  const editing = unit?.plans.find((p) => p.plan.id === planId)?.plan
  const choices = serviceChoices(data.services)
  const [service, setService] = useState(() => firstFree(unit, choices))
  const [everyKm, setEveryKm] = useState(editing?.everyKm ?? null)
  const [everyDays, setEveryDays] = useState(editing?.everyDays ?? null)
  const [lastKm, setLastKm] = useState(editing?.baselineKm ?? unit?.vehicle.odometer ?? null)
  const [lastOn, setLastOn] = useState(editing?.baselineOn ?? today)
  const [submitted, setSubmitted] = useState(false)

  const ref: ServiceRef = editing ?? choices.get(service) ?? { service: 'other' }
  const last = unit && lastService(ref, unit.logs)
  const current = unit?.vehicle.odometer ?? 0
  const repeated = unit?.plans.some(
    (p) => p.plan.id !== editing?.id && serviceKey(p.plan) === serviceKey(ref),
  )

  const errors = {
    vehicle: !unit && 'Elige el vehículo',
    service: repeated && 'Ya está programado en este vehículo; edítalo en su ficha',
    interval: !everyKm && !everyDays && 'Escribe cada cuántos km, cada cuántos días o ambos',
    lastKm:
      !last &&
      ((lastKm === null && 'Escribe el odómetro') ||
        (lastKm !== null && lastKm > current && `El vehículo marca ${formatDistance(current)}`)),
    lastOn:
      !last &&
      ((!isValidISODate(lastOn) && 'Elige una fecha') ||
        (lastOn > today && 'La fecha no puede ser futura')),
  }
  const valid = !Object.values(errors).some(Boolean)

  const plan: MaintenancePlan | null =
    valid && unit
      ? {
          id: editing?.id ?? 'draft',
          vehicleId: unit.vehicle.id,
          service: ref.service,
          ...(ref.name !== undefined && { name: ref.name }),
          everyKm: everyKm || null,
          everyDays: everyDays || null,
          baselineKm: last?.odometer ?? lastKm ?? 0,
          baselineOn: last?.performedOn ?? lastOn,
        }
      : null
  const status = plan && unit && planStatus(plan, unit.vehicle, unit.logs, today)

  const submit = (event: FormEvent) => {
    event.preventDefault()
    setSubmitted(true)
    if (!plan || !unit || !status) return
    const saved = editing ? plan : { ...plan, id: newId() }
    dispatch({ type: 'plan/saved', plan: saved })
    toast.success(`${serviceLabel(saved)}: ${editing ? 'cambios guardados' : 'programado'}`, {
      description: `${unit.vehicle.plate} · ${planRemaining(status)}`,
      action: {
        label: 'Deshacer',
        onClick: () =>
          dispatch(
            editing
              ? { type: 'plan/saved', plan: editing }
              : { type: 'plan/removed', planId: saved.id },
          ),
      },
    })
    onDone()
  }

  return (
    <form onSubmit={submit} noValidate>
      <div className="space-y-4 p-5">
        {editing ? (
          <p className="rounded-lg border border-line bg-canvas px-3 py-2.5 text-sm text-ink">
            {serviceLabel(editing)}
            <span className="block font-mono text-xs tabular-nums text-ink-secondary">
              {unit?.vehicle.plate}
            </span>
          </p>
        ) : (
          <>
            <Field label="Vehículo" error={submitted && errors.vehicle}>
              {(control) => (
                <VehiclePicker
                  {...control}
                  units={units}
                  data-autofocus={!vehicleId || undefined}
                  value={selectedId}
                  onChange={(id) => {
                    const next = units.find((u) => u.vehicle.id === id)
                    setSelectedId(id)
                    setService(firstFree(next, choices))
                    setLastKm(next?.vehicle.odometer ?? null)
                    setLastOn(today)
                  }}
                />
              )}
            </Field>
            <Field label="Servicio" error={errors.service}>
              {(control) => <ServicePicker {...control} value={service} onChange={setService} />}
            </Field>
          </>
        )}

        <div className="space-y-1.5">
          <div className="grid grid-cols-2 gap-3">
            <Field label="Cada cuántos km">
              {(control) => (
                <NumberInput
                  {...control}
                  aria-invalid={submitted && Boolean(errors.interval)}
                  unit="distance"
                  data-autofocus={(vehicleId && hasMouse()) || undefined}
                  value={everyKm}
                  onChange={setEveryKm}
                />
              )}
            </Field>
            <Field label="Cada cuántos días">
              {(control) => (
                <NumberInput
                  {...control}
                  aria-invalid={submitted && Boolean(errors.interval)}
                  unit="days"
                  maxLength={5}
                  value={everyDays}
                  onChange={setEveryDays}
                />
              )}
            </Field>
          </div>
          {submitted && errors.interval ? (
            <p role="alert" className="text-xs text-danger">
              {errors.interval}
            </p>
          ) : (
            <p className="text-xs text-ink-secondary">
              Llena uno o ambos: con los dos, avisa por lo que pase primero.
            </p>
          )}
        </div>

        {last ? (
          <p className="rounded-lg border border-line bg-canvas px-3 py-2.5 text-xs tabular-nums text-ink-secondary">
            Se cuenta desde el último registro:{' '}
            <span className="text-ink">
              {formatDate(last.performedOn)} · {formatDistance(last.odometer)}
            </span>
          </p>
        ) : (
          <div className="grid grid-cols-2 gap-3">
            <Field label="Última vez: odómetro" error={submitted && errors.lastKm}>
              {(control) => (
                <NumberInput {...control} unit="distance" value={lastKm} onChange={setLastKm} />
              )}
            </Field>
            <Field label="Última vez: fecha" error={submitted && errors.lastOn}>
              {(control) => (
                <Input
                  {...control}
                  type="date"
                  value={lastOn}
                  max={today}
                  onChange={(event) => setLastOn(event.target.value)}
                  className="tabular-nums"
                />
              )}
            </Field>
          </div>
        )}
      </div>
      <FormFooter submit={editing ? 'Guardar cambios' : 'Programar mantenimiento'}>
        {status && (
          <p className="text-xs tabular-nums text-ink-secondary" aria-live="polite">
            Próximo: <span className="text-ink">{planRemaining(status)}</span>, hacia el{' '}
            {formatDate(status.dueOn)}
          </p>
        )}
      </FormFooter>
    </form>
  )
}
