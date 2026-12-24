import { Plus, Trash2 } from 'lucide-react'
import { useState, type FormEvent } from 'react'
import { toast } from 'sonner'
import { planRemaining } from '@/components/fleet/unit-cells'
import { CostDetailsFields } from '@/components/forms/cost-details-fields'
import { DeleteButton } from '@/components/forms/delete-button'
import { Field } from '@/components/forms/field'
import { FilesField } from '@/components/forms/files-field'
import { FormFooter } from '@/components/forms/form-footer'
import { InstallmentsFields, installmentsError } from '@/components/forms/installments-fields'
import { NumberInput } from '@/components/forms/number-input'
import { OdometerInput } from '@/components/forms/odometer-input'
import { ServicePicker } from '@/components/forms/service-picker'
import { VehiclePicker } from '@/components/forms/vehicle-picker'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { planKey, serviceKey, serviceLabel } from '@/lib/catalog'
import { currentTime, formatDate, isValidISODate } from '@/lib/dates'
import { hasMouse } from '@/lib/device'
import { findVisit, vehicleName } from '@/lib/fleet'
import { formatDistance, formatMoney } from '@/lib/format'
import { newId } from '@/lib/id'
import { odometerError, odometerOn, odometerWarning } from '@/lib/odometer'
import { emptyDetails, pickDetails } from '@/lib/refuel'
import { serviceChoices } from '@/lib/services'
import { lastCost } from '@/lib/upkeep'
import { useFleet } from '@/store/fleet-store'
import { useUi } from '@/store/ui-store'
import type { MaintenanceLog, ServiceRef, VisitDetails } from '@/types/fleet'

/** Un servicio del registro, con lo que valió esta vez antes del descuento. */
interface Line {
  id: string
  /** Clave del servicio; vacía mientras no se elige. */
  service: string
  /** Lo que se escribió; sin definir mientras se use el de la última vez. */
  cost?: number | null
  /** El registro que se está editando. */
  log?: MaintenanceLog
  /** Nota propia del servicio, si ya traía una. */
  note?: string
}

const lineError = ({ service, cost }: Line) =>
  (!service && 'Elige el servicio') || (cost === null && 'Escribe cuánto costó, o 0 si no tuvo')

interface MaintenanceFormProps {
  vehicleId?: string
  /** Clave del servicio, como la da `serviceKey`. */
  service?: string
  /** Para corregir una visita que ya está registrada. */
  visitId?: string
  onDone: () => void
}

export function MaintenanceForm({
  vehicleId,
  service: initial,
  visitId,
  onDone,
}: MaintenanceFormProps) {
  const { data, units, today, dispatch, attach } = useFleet()
  const [selectedId, setSelectedId] = useState(vehicleId ?? null)
  const unit = units.find((u) => u.vehicle.id === selectedId)
  const { openModal } = useUi()
  const visit = unit && visitId ? findVisit(unit.logs, visitId) : undefined
  // Una visita importada puede reunir varios registros; cada uno tiene sus detalles.
  const [entryIds] = useState(() =>
    visit ? [...new Set(visit.items.flatMap((log) => log.entryId ?? []))] : [newId()],
  )
  const [entryId] = entryIds
  const [before] = useState(() => data.visits.filter((v) => entryIds.includes(v.entryId)))
  const editsDetails = entryIds.length === 1
  const [own] = editsDetails ? before : []
  const [details, setDetails] = useState(() => pickDetails(own ?? emptyDetails))
  const [installments, setInstallments] = useState(own?.installments ?? null)
  const [files, setFiles] = useState<File[]>([])
  const choices = serviceChoices(data.services)
  const [entered, setEntered] = useState((): Line[] => {
    if (visit) {
      return visit.items.map((log) => ({
        id: log.id,
        service: serviceKey(log),
        cost: log.price ?? log.cost,
        log,
        note: log.notes ?? undefined,
      }))
    }
    const next = unit?.plans.find((p) => p.plan.target === 'service')
    const service = initial ?? (next ? serviceKey(next.plan) : 'oil_change')
    return [{ id: newId(), service }]
  })
  // Lo sugerido se calcula aparte: cambiar de vehículo o de servicio no borra lo escrito.
  const lines = entered.map((line) => {
    if (line.cost !== undefined) return { ...line, cost: line.cost }
    const ref = choices.get(line.service)
    return { ...line, cost: unit && ref ? lastCost(ref, unit.logs) : null }
  })
  const [performedOn, setPerformedOn] = useState(visit?.performedOn ?? today)
  const [typedOdometer, setOdometer] = useState<number | null | undefined>(visit?.odometer)
  // En un día anterior se propone lo que marcaba al terminar ese día, no lo que marca hoy.
  const isPast = !visit && isValidISODate(performedOn) && performedOn < today
  const past = isPast && unit ? odometerOn(data, unit.vehicle.id, performedOn) : null
  const suggested = isPast ? past?.odometer : unit?.vehicle.odometer
  const odometer = typedOdometer === undefined ? (suggested ?? null) : typedOdometer
  const [typedWorkshop, setWorkshop] = useState(visit?.workshop)
  const workshop = typedWorkshop ?? unit?.logs[0]?.workshop ?? ''
  const [notes, setNotes] = useState('')
  const [submitted, setSubmitted] = useState(false)

  const changeLine = (id: string, change: Partial<Line>) =>
    setEntered(entered.map((line) => (line.id === id ? { ...line, ...change } : line)))
  /** Las notas que ya existían se editan junto a su servicio. */
  const hasOwnNotes = lines.some((line) => line.note !== undefined)
  const refOf = ({ service, log }: Line): ServiceRef | undefined =>
    log && serviceKey(log) === service ? log : choices.get(service)
  const gross = lines.reduce((sum, line) => sum + (line.cost ?? 0), 0)
  const discount = editsDetails
    ? details.discount
    : before.reduce((sum, { discount }) => sum + discount, 0)
  const total = gross - discount

  const current = unit?.vehicle.odometer ?? 0
  const errors = {
    vehicle: !unit && 'Elige el vehículo',
    performedOn:
      (!isValidISODate(performedOn) && 'Elige una fecha') ||
      (performedOn > today && 'La fecha no puede ser futura'),
    odometer:
      (odometer === null && 'Escribe el odómetro') ||
      // Al corregir, la lectura equivocada puede ser justo la que marca el vehículo.
      (!visit && odometerError(odometer, unit?.vehicle, performedOn, today)),
    lines: lines.some((line) => lineError(line)) && 'Faltan datos de un servicio',
    installments: installmentsError(installments),
    time:
      performedOn === today &&
      details.time !== null &&
      details.time !== own?.time &&
      details.time > currentTime() &&
      'La hora no puede ser futura',
    discount: total < 0 && 'Es mayor que el total',
  }

  const submit = (event: FormEvent) => {
    event.preventDefault()
    setSubmitted(true)
    if (Object.values(errors).some(Boolean) || !unit || odometer === null) return
    // Con la misma fecha, odómetro y taller, el historial los muestra como una visita.
    const logs = lines.flatMap((line, i): MaintenanceLog[] => {
      const ref = refOf(line)
      if (!ref || line.cost === null) return []
      // La nota es de la visita: basta con guardarla una vez.
      const note = hasOwnNotes ? line.note : i === 0 ? notes : ''
      return [
        {
          id: line.log?.id ?? newId(),
          entryId: line.log?.entryId ?? entryId,
          vehicleId: unit.vehicle.id,
          service: ref.service,
          ...(ref.name !== undefined && { name: ref.name }),
          performedOn,
          odometer,
          cost: gross > 0 ? (line.cost * total) / gross : line.cost,
          price: line.cost,
          workshop: workshop.trim(),
          notes: note?.trim() || null,
        },
      ]
    })
    const description = `${unit.vehicle.plate} · ${formatMoney(total)}`
    const [first] = logs
    if (!first) return
    const visitDetails: VisitDetails | undefined = editsDetails
      ? { ...details, installments }
      : undefined

    if (visit) {
      const ids = new Set(visit.items.map((log) => log.id))
      const replaced = data.maintenanceLogs.filter((log) => ids.has(log.id))
      dispatch({ type: 'visit/updated', replaced, logs, details: visitDetails })
      if (entryId) attach(entryId, files)
      toast.success('Mantenimiento corregido', {
        description,
        action: {
          label: 'Deshacer',
          onClick: () =>
            dispatch({
              type: 'visit/updated',
              replaced: logs,
              logs: replaced,
              details: own && { ...pickDetails(own), installments: own.installments },
              previousOdometer: current,
            }),
        },
      })
      // Se vuelve al detalle, ya con los cambios.
      openModal({ kind: 'visit', vehicleId: unit.vehicle.id, visitId: first.id })
      return
    }

    for (const log of logs) {
      dispatch({ type: 'maintenance/added', log, details: visitDetails })
    }
    if (entryId) attach(entryId, files)
    toast.success(
      logs.length === 1
        ? `${serviceLabel(first)}: servicio registrado`
        : `${logs.length} servicios registrados`,
      { description },
    )
    onDone()
  }

  return (
    <form onSubmit={submit} noValidate>
      <div className="space-y-4 p-5">
        {visit && unit ? (
          <p className="rounded-lg border border-line bg-canvas px-3 py-2.5 text-sm text-ink">
            <span className="font-mono font-semibold tabular-nums">{unit.vehicle.plate}</span>
            <span className="text-ink-secondary"> · {vehicleName(unit.vehicle)}</span>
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
        <fieldset className="space-y-2">
          <legend className="mb-1.5 text-xs font-medium text-ink-secondary">
            Servicios y cuánto costó cada uno
          </legend>
          {lines.map((line, i) => {
            const error = submitted && lineError(line)
            // Al corregir una visita, el próximo se cuenta desde ella misma: no dice nada.
            const plan = !visit && unit?.plans.find((p) => planKey(p.plan) === line.service)
            return (
              <div key={line.id}>
                <div className="flex items-center gap-2">
                  <div className="min-w-0 flex-1">
                    <ServicePicker
                      aria-label={`Servicio ${i + 1}`}
                      aria-invalid={Boolean(error) && !line.service}
                      value={line.service}
                      onChange={(service) => changeLine(line.id, { service })}
                    />
                  </div>
                  <div className="w-32 shrink-0">
                    <NumberInput
                      unit="money"
                      aria-label={`Costo del servicio ${i + 1}`}
                      aria-invalid={Boolean(error) && line.cost === null}
                      placeholder="Costo"
                      value={line.cost}
                      onChange={(cost) => changeLine(line.id, { cost })}
                    />
                  </div>
                  {lines.length > 1 && (
                    <Button
                      variant="ghost"
                      size="icon"
                      aria-label={`Quitar el servicio ${i + 1}`}
                      onClick={() => setEntered(entered.filter((other) => other.id !== line.id))}
                    >
                      <Trash2 />
                    </Button>
                  )}
                </div>
                {line.note !== undefined && (
                  <Input
                    aria-label={`Nota del servicio ${i + 1}`}
                    placeholder="Nota"
                    value={line.note}
                    maxLength={200}
                    onChange={(event) => changeLine(line.id, { note: event.target.value })}
                    className="mt-2"
                  />
                )}
                {error ? (
                  <p role="alert" className="mt-1.5 text-xs text-danger">
                    {error}
                  </p>
                ) : (
                  plan && (
                    <p className="mt-1.5 text-xs tabular-nums text-ink-secondary">
                      Próximo: {planRemaining(plan)}
                    </p>
                  )
                )}
              </div>
            )
          })}
          <Button
            variant="ghost"
            size="sm"
            className="-ml-3 text-cyan hover:text-cyan"
            onClick={() => setEntered([...entered, { id: newId(), service: '' }])}
          >
            <Plus /> Agregar otro servicio
          </Button>
        </fieldset>
        <div className="grid grid-cols-2 gap-3">
          <Field
            label="Odómetro"
            error={submitted && errors.odometer}
            warning={odometerWarning(odometer, unit?.vehicle)}
            hint={
              past &&
              `${past.on === performedOn ? 'Al cierre del' : 'Sin lectura ese día. La anterior, del'} ${formatDate(past.on)}: ${formatDistance(past.odometer, unit?.vehicle.distanceUnit ?? 'km')}`
            }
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
          <Field label="Fecha" error={submitted && errors.performedOn}>
            {(control) => (
              <Input
                {...control}
                type="date"
                value={performedOn}
                max={today}
                onChange={(event) => setPerformedOn(event.target.value)}
                className="tabular-nums"
              />
            )}
          </Field>
        </div>
        {editsDetails && (
          <InstallmentsFields
            value={installments}
            onChange={setInstallments}
            startsOn={performedOn}
            error={submitted && errors.installments}
          />
        )}
        <Field label="Taller (opcional)">
          {(control) => (
            <Input
              {...control}
              value={workshop}
              maxLength={80}
              onChange={(event) => setWorkshop(event.target.value)}
            />
          )}
        </Field>
        {!hasOwnNotes && (
          <Field label="Notas (opcional)">
            {(control) => (
              <Input
                {...control}
                value={notes}
                maxLength={200}
                onChange={(event) => setNotes(event.target.value)}
              />
            )}
          </Field>
        )}
        {editsDetails ? (
          <CostDetailsFields
            value={details}
            onChange={setDetails}
            timeError={submitted && errors.time}
            discountError={submitted && errors.discount}
          />
        ) : (
          submitted &&
          errors.discount && (
            <p role="alert" className="text-xs text-danger">
              El descuento que ya tenía es mayor que el total.
            </p>
          )
        )}
        <FilesField
          entryIds={visit ? entryIds : []}
          pending={files}
          onAdd={(added) => setFiles([...files, ...added])}
          onDiscard={(file) => setFiles(files.filter((f) => f !== file))}
        />
        {visit && (
          <DeleteButton
            what="mantenimiento"
            onDelete={() => {
              dispatch({ type: 'visit/removed', entryIds })
              toast.success('Mantenimiento eliminado')
              onDone()
            }}
          />
        )}
      </div>
      <FormFooter submit={visit ? 'Guardar cambios' : 'Guardar mantenimiento'}>
        <p
          className="flex items-baseline justify-between text-xs text-ink-secondary"
          aria-live="polite"
        >
          {discount > 0 ? 'Total con descuento' : 'Total'}
          <span className="font-mono text-base font-semibold tabular-nums text-ink">
            {formatMoney(total)}
          </span>
        </p>
      </FormFooter>
    </form>
  )
}
