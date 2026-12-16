import { useState, type FormEvent } from 'react'
import { toast } from 'sonner'
import { SegmentedControl } from '@/components/fleet/segmented-control'
import { planRemaining } from '@/components/fleet/unit-cells'
import { ChoicePicker } from '@/components/forms/choice-picker'
import { Field } from '@/components/forms/field'
import { FormFooter } from '@/components/forms/form-footer'
import { NumberInput } from '@/components/forms/number-input'
import { OdometerInput } from '@/components/forms/odometer-input'
import { ServicePicker } from '@/components/forms/service-picker'
import { VehiclePicker } from '@/components/forms/vehicle-picker'
import { Input } from '@/components/ui/input'
import { Select } from '@/components/ui/select'
import { account } from '@/lib/account'
import { PERIOD_UNITS, planKey, serviceKey, serviceLabel } from '@/lib/catalog'
import { formatDate, isValidISODate } from '@/lib/dates'
import { hasMouse } from '@/lib/device'
import type { FleetUnit } from '@/lib/fleet'
import { formatDistance, normalize } from '@/lib/format'
import { newId } from '@/lib/id'
import { serviceChoices } from '@/lib/services'
import { lastService, planRepeats, planStatus } from '@/lib/upkeep'
import { useFleet } from '@/store/fleet-store'
import type { MaintenancePlan, PeriodUnit, ServiceRef } from '@/types/fleet'

/** El primer servicio de la lista que el vehículo no tiene programado. */
function firstFree(unit: FleetUnit | undefined, choices: Map<string, ServiceRef>): string {
  const planned = new Set(unit?.plans.map((p) => planKey(p.plan)))
  return [...choices.keys()].find((key) => !planned.has(key)) ?? 'oil_change'
}

interface PlanFormProps {
  vehicleId?: string
  /** Para editar uno que ya existe; lo que se recuerda no cambia. */
  planId?: string
  onDone: () => void
}

export function PlanForm({ vehicleId, planId, onDone }: PlanFormProps) {
  const { data, units, today, dispatch } = useFleet()
  const [selectedId, setSelectedId] = useState(vehicleId ?? null)
  const unit = units.find((u) => u.vehicle.id === selectedId)
  const editing = unit?.plans.find((p) => p.plan.id === planId)?.plan
  const choices = serviceChoices(data.services)
  const [target, setTarget] = useState(editing?.target ?? 'service')
  const [service, setService] = useState(() => firstFree(unit, choices))
  const [expenseType, setExpenseType] = useState('')
  const [repeats, setRepeats] = useState(!editing || planRepeats(editing))
  const [everyKm, setEveryKm] = useState(editing?.everyKm ?? null)
  const [count, setCount] = useState(editing?.every?.count ?? null)
  const [period, setPeriod] = useState<PeriodUnit>(editing?.every?.unit ?? 'month')
  const [lastKm, setLastKm] = useState(editing?.baselineKm ?? unit?.vehicle.odometer ?? null)
  const [lastOn, setLastOn] = useState(editing?.baselineOn ?? today)
  const [dueKm, setDueKm] = useState(editing?.dueKm ?? null)
  const [dueOn, setDueOn] = useState(editing?.dueOn ?? '')
  const [note, setNote] = useState(editing?.note ?? '')
  const [submitted, setSubmitted] = useState(false)

  const distanceUnit = unit?.vehicle.distanceUnit ?? account.distanceUnit
  const ref: ServiceRef =
    editing ??
    (target === 'expense'
      ? { service: 'other', name: expenseType }
      : (choices.get(service) ?? { service: 'other' }))
  /** Se cuenta desde la última vez; los demás, hasta una fecha u odómetro fijo. */
  const counted = target === 'service' && repeats
  const last = counted && unit ? lastService(ref, unit.logs) : null
  const current = unit?.vehicle.odometer ?? 0
  const names = data.expenseTypes.includes(expenseType)
    ? data.expenseTypes
    : [...data.expenseTypes, expenseType].filter(Boolean)
  const repeated =
    counted &&
    unit?.plans.some(
      ({ plan }) =>
        plan.id !== editing?.id && planRepeats(plan) && planKey(plan) === serviceKey(ref),
    )

  const errors = {
    vehicle: !unit && 'Elige el vehículo',
    service: repeated && 'Ya está programado en este vehículo; edítalo en su ficha',
    expenseType: target === 'expense' && !ref.name && 'Elige el tipo de gasto',
    interval: repeats && !everyKm && !count && 'Escribe cada cuánto se repite',
    count: repeats && (count ?? 0) > 10_000 && 'Es demasiado tiempo',
    lastKm:
      counted &&
      !last &&
      ((lastKm === null && 'Escribe el odómetro') ||
        (lastKm !== null &&
          lastKm > current &&
          `El vehículo marca ${formatDistance(current, distanceUnit)}`)),
    lastOn:
      counted &&
      !last &&
      ((!isValidISODate(lastOn) && 'Elige una fecha') ||
        (lastOn > today && 'La fecha no puede ser futura')),
    dueKm:
      !counted &&
      dueKm === null &&
      ((repeats && Boolean(everyKm) && 'Escribe en qué odómetro toca') ||
        (!repeats && !dueOn && 'Escribe el odómetro, la fecha o ambos')),
    dueOn:
      !counted &&
      ((repeats && Boolean(count) && !dueOn && 'Elige la fecha') ||
        (dueOn !== '' && !isValidISODate(dueOn) && 'La fecha no es válida')),
  }
  const valid = !Object.values(errors).some(Boolean)

  const plan: MaintenancePlan | null =
    valid && unit
      ? {
          id: editing?.id ?? 'draft',
          vehicleId: unit.vehicle.id,
          target,
          service: ref.service,
          ...(ref.name !== undefined && { name: ref.name }),
          everyKm: (repeats && everyKm) || null,
          every: repeats && count ? { count, unit: period } : null,
          dueKm: counted ? null : dueKm,
          dueOn: counted ? null : dueOn || null,
          baselineKm: last?.odometer ?? (counted ? lastKm : editing?.baselineKm) ?? current,
          baselineOn: last?.performedOn ?? (counted ? lastOn : editing?.baselineOn) ?? today,
          note: note.trim() || null,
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
            <SegmentedControl
              label="Qué se recuerda"
              value={target}
              onChange={setTarget}
              options={[
                { value: 'service', label: 'Mantenimiento' },
                { value: 'expense', label: 'Gasto' },
              ]}
            />
            {target === 'service' ? (
              <Field label="Servicio" error={errors.service}>
                {(control) => <ServicePicker {...control} value={service} onChange={setService} />}
              </Field>
            ) : (
              <Field label="Tipo de gasto" error={submitted && errors.expenseType}>
                {(control) => (
                  <ChoicePicker
                    {...control}
                    noun="tipo de gasto"
                    choices={names.map((name) => ({ key: name, label: name }))}
                    value={expenseType}
                    onChange={setExpenseType}
                    onAdd={(name) => names.find((n) => normalize(n) === normalize(name)) ?? name}
                  />
                )}
              </Field>
            )}
          </>
        )}

        <SegmentedControl
          label="Frecuencia"
          value={repeats ? 'repeat' : 'once'}
          onChange={(value) => setRepeats(value === 'repeat')}
          options={[
            { value: 'repeat', label: 'Se repite' },
            { value: 'once', label: 'Una sola vez' },
          ]}
        />

        {repeats && (
          <div className="space-y-1.5">
            <div className="grid grid-cols-2 gap-3">
              <Field label={`Cada cuánto (${distanceUnit})`}>
                {(control) => (
                  <NumberInput
                    {...control}
                    aria-invalid={submitted && Boolean(errors.interval)}
                    unit="distance"
                    suffix={distanceUnit}
                    data-autofocus={(vehicleId && hasMouse()) || undefined}
                    value={everyKm}
                    onChange={setEveryKm}
                  />
                )}
              </Field>
              <Field label="Cada cuánto tiempo" error={submitted && errors.count}>
                {(control) => (
                  <div className="flex gap-2">
                    <div className="w-16 shrink-0">
                      <NumberInput
                        {...control}
                        aria-invalid={submitted && Boolean(errors.interval || errors.count)}
                        maxLength={6}
                        value={count}
                        onChange={setCount}
                      />
                    </div>
                    <div className="min-w-0 flex-1">
                      <Select
                        aria-label="Periodo"
                        value={period}
                        options={PERIOD_UNITS}
                        onValueChange={setPeriod}
                      />
                    </div>
                  </div>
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
        )}

        {last ? (
          <p className="rounded-lg border border-line bg-canvas px-3 py-2.5 text-xs tabular-nums text-ink-secondary">
            Se cuenta desde el último registro:{' '}
            <span className="text-ink">
              {formatDate(last.performedOn)} · {formatDistance(last.odometer, distanceUnit)}
            </span>
          </p>
        ) : (
          <div className="grid grid-cols-2 gap-3">
            <Field
              label={counted ? 'Última vez: odómetro' : 'Toca en el odómetro'}
              error={submitted && (counted ? errors.lastKm : errors.dueKm)}
              hint={!counted && unit && `Marca ${formatDistance(current, distanceUnit)}`}
            >
              {(control) => (
                <OdometerInput
                  {...control}
                  distanceUnit={distanceUnit}
                  value={counted ? lastKm : dueKm}
                  onChange={counted ? setLastKm : setDueKm}
                />
              )}
            </Field>
            <Field
              label={counted ? 'Última vez: fecha' : 'Toca en la fecha'}
              error={submitted && (counted ? errors.lastOn : errors.dueOn)}
            >
              {(control) => (
                <Input
                  {...control}
                  type="date"
                  value={counted ? lastOn : dueOn}
                  max={counted ? today : undefined}
                  onChange={(event) => (counted ? setLastOn : setDueOn)(event.target.value)}
                  className="tabular-nums"
                />
              )}
            </Field>
          </div>
        )}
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
      </div>
      <FormFooter submit={editing ? 'Guardar cambios' : 'Crear recordatorio'}>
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
