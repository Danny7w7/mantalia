import { useState, type FormEvent } from 'react'
import { toast } from 'sonner'
import { Checkbox } from '@/components/forms/checkbox'
import { CostDetailsFields } from '@/components/forms/cost-details-fields'
import { DecimalInput } from '@/components/forms/decimal-input'
import { DeleteButton } from '@/components/forms/delete-button'
import { Field } from '@/components/forms/field'
import { FilesField } from '@/components/forms/files-field'
import { FormFooter } from '@/components/forms/form-footer'
import { MoneyInput } from '@/components/forms/money-input'
import { OdometerInput } from '@/components/forms/odometer-input'
import { VehiclePicker } from '@/components/forms/vehicle-picker'
import { Input } from '@/components/ui/input'
import { Select } from '@/components/ui/select'
import { currentTime, isValidISODate } from '@/lib/dates'
import { vehicleName, type FleetUnit } from '@/lib/fleet'
import { formatMoney } from '@/lib/format'
import { newId } from '@/lib/id'
import { odometerError, odometerWarning } from '@/lib/odometer'
import {
  emptyDetails,
  pickDetails,
  refuelTotal,
  suggestPrice,
  typeAmount,
  type FuelAmounts,
  type FuelField,
} from '@/lib/refuel'
import { useFleet } from '@/store/fleet-store'
import type { FleetData, Refuel, RefuelLine } from '@/types/fleet'

type Battery = Pick<RefuelLine, 'batteryStart' | 'batteryEnd' | 'durationMinutes'>

const noBattery: Battery = { batteryStart: null, batteryEnd: null, durationMinutes: null }

const BATTERY_FIELDS: { key: keyof Battery; label: string; suffix: string }[] = [
  { key: 'batteryStart', label: 'Batería al empezar', suffix: '%' },
  { key: 'batteryEnd', label: 'Batería al terminar', suffix: '%' },
  { key: 'durationMinutes', label: 'Duración de la carga', suffix: 'min' },
]

/** Lo que se puso en un tanque. */
interface Tank extends FuelAmounts {
  tank: 1 | 2
  /** Con dos tanques se puede llenar solo uno. */
  used: boolean
  fuelId: string
  full: boolean
  battery: Battery
  /** Si el combustible o el precio los puso la persona y no la última vez. */
  ownFuel?: boolean
  ownPrice?: boolean
  /** Unidad con la que se guardó, mientras no cambie el combustible. */
  saved?: RefuelLine
}

/** El último repostaje del vehículo que cumple la condición. */
const latest = (refuels: Refuel[], vehicleId: string, matches: (line: RefuelLine) => boolean) =>
  refuels
    .filter((r) => r.vehicleId === vehicleId)
    .toSorted((a, b) => b.filledOn.localeCompare(a.filledOn) || b.odometer - a.odometer)
    .flatMap((r) => r.lines)
    .find(matches)

/** Combustible y precio de la última vez, para escribir solo el total. */
function emptyTanks({ fuels, refuels }: FleetData, unit: FleetUnit | undefined): Tank[] {
  const kinds = unit?.vehicle.fuelKinds ?? ['liquid']
  return kinds.map((kind, i): Tank => {
    const tank = i === 0 ? 1 : 2
    const last = unit && latest(refuels, unit.vehicle.id, (line) => line.tank === tank)
    const fuel = fuels.find((f) => f.active && f.kind === kind) ?? fuels.find((f) => f.active)
    return {
      tank,
      used: tank === 1,
      fuelId: last?.fuelId ?? fuel?.id ?? '',
      price: last?.unitPrice ?? null,
      total: null,
      quantity: null,
      typed: ['price'],
      full: true,
      battery: noBattery,
    }
  })
}

/** Los tanques de otro vehículo, con lo que ya se había escrito. */
const moveTanks = (tanks: Tank[], data: FleetData, unit: FleetUnit | undefined): Tank[] =>
  emptyTanks(data, unit).map((next) => {
    const old = tanks.find((t) => t.tank === next.tank)
    if (!old) return next
    const fuelId = old.ownFuel ? old.fuelId : next.fuelId
    const last = unit && latest(data.refuels, unit.vehicle.id, (l) => l.fuelId === fuelId)
    return {
      ...old,
      ...(!old.ownPrice && suggestPrice(old, last?.unitPrice ?? null)),
      fuelId,
    }
  })

const savedTank = (line: RefuelLine): Tank => ({
  tank: line.tank,
  used: true,
  fuelId: line.fuelId,
  price: line.unitPrice,
  total: line.total,
  quantity: line.quantity,
  typed: ['price', 'total'],
  full: line.fullTank,
  battery: {
    batteryStart: line.batteryStart,
    batteryEnd: line.batteryEnd,
    durationMinutes: line.durationMinutes,
  },
  saved: line,
})

const tankError = ({ used, fuelId, price, total, quantity, battery }: Tank) =>
  used &&
  ((!fuelId && 'Elige el combustible') ||
    ((price === null || total === null || !quantity) &&
      'Escribe dos de estos: precio, total y cantidad') ||
    (Math.max(battery.batteryStart ?? 0, battery.batteryEnd ?? 0) > 100 &&
      'La batería va de 0 a 100'))

interface RefuelFormProps {
  vehicleId?: string
  refuelId?: string
  onDone: () => void
}

export function RefuelForm({ vehicleId, refuelId, onDone }: RefuelFormProps) {
  const { data, units, today, dispatch, attach } = useFleet()
  const [refuel] = useState(() => data.refuels.find((r) => r.id === refuelId))
  const [id] = useState(() => refuel?.id ?? newId())
  const [selectedId, setSelectedId] = useState(refuel?.vehicleId ?? vehicleId ?? null)
  const unit = units.find((u) => u.vehicle.id === selectedId)
  const [tanks, setTanks] = useState((): Tank[] => {
    if (!refuel) return emptyTanks(data, unit)
    const lines = refuel.lines.map(savedTank)
    const others = emptyTanks(data, unit).filter((t) => !lines.some((l) => l.tank === t.tank))
    return [...lines, ...others.map((t) => ({ ...t, used: false }))].sort((a, b) => a.tank - b.tank)
  })
  const [odometer, setOdometer] = useState(refuel?.odometer ?? null)
  const [filledOn, setFilledOn] = useState(refuel?.filledOn ?? today)
  const [station, setStation] = useState(refuel?.station ?? '')
  const [missedPrevious, setMissedPrevious] = useState(refuel?.missedPrevious ?? false)
  const [note, setNote] = useState(refuel?.note ?? '')
  const [details, setDetails] = useState(() => pickDetails(refuel ?? emptyDetails))
  const [files, setFiles] = useState<File[]>([])
  const [submitted, setSubmitted] = useState(false)

  const stations = [...new Set(data.refuels.map((r) => r.station))].filter(Boolean)
  const changeTank = (tank: number, change: Partial<Tank>) =>
    setTanks(tanks.map((t) => (t.tank === tank ? { ...t, ...change } : t)))
  const type = (tank: Tank, field: FuelField) => (value: number | null) =>
    changeTank(tank.tank, {
      ...typeAmount(tank, field, value),
      ...(field === 'price' && { ownPrice: value !== null }),
    })

  const unitOf = ({ saved, fuelId }: Tank) =>
    saved?.fuelId === fuelId ? saved.unit : (data.fuels.find((f) => f.id === fuelId)?.unit ?? '')
  const isElectric = (tank: Tank) =>
    data.fuels.find((f) => f.id === tank.fuelId)?.kind === 'electric'
  const lines = tanks
    .filter((t) => t.used)
    .map((t): RefuelLine => ({
      tank: t.tank,
      fuelId: t.fuelId,
      unitPrice: t.price ?? 0,
      total: t.total ?? 0,
      quantity: t.quantity ?? 0,
      unit: unitOf(t),
      fullTank: t.full,
      ...(isElectric(t) ? t.battery : noBattery),
    }))
  const total = refuelTotal({ lines, discount: details.discount })

  const errors = {
    vehicle: !unit && 'Elige el vehículo',
    tanks: tanks.some((t) => tankError(t)) && 'Faltan datos del combustible',
    empty: lines.length === 0 && 'Marca al menos un tanque',
    odometer:
      (odometer === null && 'Escribe el odómetro') ||
      (!refuel && odometerError(odometer, unit?.vehicle, filledOn, today)),
    filledOn:
      (!isValidISODate(filledOn) && 'Elige una fecha') ||
      (filledOn > today && filledOn !== refuel?.filledOn && 'La fecha no puede ser futura'),
    time:
      filledOn === today &&
      details.time !== null &&
      details.time !== refuel?.time &&
      details.time > currentTime() &&
      'La hora no puede ser futura',
    discount: total < 0 && 'Es mayor que el total',
  }

  /** Un dígito de más en el precio se nota contra la última vez. */
  const priceWarning = ({ fuelId, price }: Tank) => {
    const last =
      unit && !refuel && latest(data.refuels, unit.vehicle.id, (l) => l.fuelId === fuelId)
    return (
      last &&
      price !== null &&
      last.unitPrice > 0 &&
      price > last.unitPrice * 2 &&
      `La última vez fue ${formatMoney(last.unitPrice)}. ¿Está bien?`
    )
  }

  const submit = (event: FormEvent) => {
    event.preventDefault()
    setSubmitted(true)
    if (Object.values(errors).some(Boolean) || !unit || odometer === null) return
    dispatch({
      type: 'refuel/saved',
      refuel: {
        id,
        vehicleId: unit.vehicle.id,
        filledOn,
        odometer,
        lines,
        station: station.trim(),
        missedPrevious,
        note: note.trim() || null,
        consumption: null,
        ...details,
      },
    })
    attach(id, files)
    toast.success(refuel ? 'Repostaje corregido' : 'Repostaje registrado', {
      description: `${unit.vehicle.plate} · ${formatMoney(total)}`,
    })
    onDone()
  }

  return (
    <form onSubmit={submit} noValidate>
      <div className="space-y-4 p-5">
        {refuel && unit ? (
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
                onChange={(next) => {
                  setSelectedId(next)
                  setTanks(
                    moveTanks(
                      tanks,
                      data,
                      units.find((u) => u.vehicle.id === next),
                    ),
                  )
                }}
              />
            )}
          </Field>
        )}
        <div className="grid grid-cols-2 gap-3">
          <Field
            label="Odómetro"
            error={submitted && errors.odometer}
            warning={odometerWarning(odometer, unit?.vehicle)}
          >
            {(control) => (
              <OdometerInput
                {...control}
                distanceUnit={unit?.vehicle.distanceUnit}
                value={odometer}
                onChange={setOdometer}
              />
            )}
          </Field>
          <Field label="Fecha" error={submitted && errors.filledOn}>
            {(control) => (
              <Input
                {...control}
                type="date"
                value={filledOn}
                max={today}
                onChange={(event) => setFilledOn(event.target.value)}
                className="tabular-nums"
              />
            )}
          </Field>
        </div>
        {tanks.map((tank) => {
          const error = submitted && tankError(tank)
          const warning = priceWarning(tank)
          const measure = unitOf(tank)
          const options = data.fuels
            .filter((f) => f.active || f.id === tank.fuelId)
            .map((f) => ({ value: f.id, label: f.name }))
          return (
            <fieldset key={tank.tank} className="space-y-3 rounded-xl border border-line p-4">
              {tanks.length > 1 && (
                <Checkbox checked={tank.used} onChange={(used) => changeTank(tank.tank, { used })}>
                  {tank.tank === 1 ? 'Primer tanque' : 'Segundo tanque'}
                </Checkbox>
              )}
              {tank.used && (
                <>
                  <Field label="Combustible">
                    {({ id: fieldId }) => (
                      <Select
                        id={fieldId}
                        value={tank.fuelId}
                        options={options}
                        onValueChange={(fuelId) => {
                          const last =
                            unit &&
                            latest(data.refuels, unit.vehicle.id, (l) => l.fuelId === fuelId)
                          changeTank(tank.tank, {
                            ...(last &&
                              !tank.saved &&
                              !tank.ownPrice &&
                              suggestPrice(tank, last.unitPrice)),
                            fuelId,
                            ownFuel: true,
                          })
                        }}
                      />
                    )}
                  </Field>
                  <div className="grid grid-cols-2 gap-3">
                    <Field label="Total pagado">
                      {(control) => (
                        <MoneyInput
                          {...control}
                          value={tank.total}
                          onChange={type(tank, 'total')}
                        />
                      )}
                    </Field>
                    <Field label={measure ? `Precio por ${measure}` : 'Precio'} warning={warning}>
                      {(control) => (
                        <MoneyInput
                          {...control}
                          value={tank.price}
                          onChange={type(tank, 'price')}
                        />
                      )}
                    </Field>
                  </div>
                  <Field
                    label="Cantidad"
                    error={error}
                    hint="Con dos de los tres datos se calcula el otro."
                  >
                    {(control) => (
                      <DecimalInput
                        {...control}
                        suffix={measure}
                        value={tank.quantity}
                        onChange={type(tank, 'quantity')}
                      />
                    )}
                  </Field>
                  <Checkbox
                    checked={tank.full}
                    onChange={(full) => changeTank(tank.tank, { full })}
                  >
                    Quedó lleno
                  </Checkbox>
                  {isElectric(tank) && (
                    <div className="grid grid-cols-2 gap-3">
                      {BATTERY_FIELDS.map(({ key, label, suffix }) => (
                        <Field
                          key={key}
                          label={label}
                          className={key === 'durationMinutes' ? 'col-span-2' : undefined}
                        >
                          {(control) => (
                            <DecimalInput
                              {...control}
                              suffix={suffix}
                              value={tank.battery[key]}
                              onChange={(value) =>
                                changeTank(tank.tank, {
                                  battery: {
                                    ...tank.battery,
                                    [key]:
                                      value !== null && key === 'durationMinutes'
                                        ? Math.round(value)
                                        : value,
                                  },
                                })
                              }
                            />
                          )}
                        </Field>
                      ))}
                    </div>
                  )}
                </>
              )}
            </fieldset>
          )
        })}
        <Checkbox checked={missedPrevious} onChange={setMissedPrevious}>
          Olvidé registrar el repostaje anterior
        </Checkbox>
        <Field label="Estación (opcional)">
          {(control) => (
            <>
              <Input
                {...control}
                list={`${control.id}-list`}
                value={station}
                maxLength={80}
                onChange={(event) => setStation(event.target.value)}
              />
              <datalist id={`${control.id}-list`}>
                {stations.map((name) => (
                  <option key={name} value={name} />
                ))}
              </datalist>
            </>
          )}
        </Field>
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
        <CostDetailsFields
          value={details}
          onChange={setDetails}
          timeError={submitted && errors.time}
          discountError={submitted && errors.discount}
        />
        <FilesField
          entryIds={[id]}
          pending={files}
          onAdd={(added) => setFiles([...files, ...added])}
          onDiscard={(file) => setFiles(files.filter((f) => f !== file))}
        />
        {refuel && (
          <DeleteButton
            what="repostaje"
            onDelete={() => {
              dispatch({ type: 'refuel/removed', refuelId: refuel.id })
              toast.success('Repostaje eliminado')
              onDone()
            }}
          />
        )}
      </div>
      <FormFooter submit={refuel ? 'Guardar cambios' : 'Guardar repostaje'}>
        {submitted && errors.empty && (
          <p role="alert" className="text-xs text-danger">
            {errors.empty}
          </p>
        )}
        <p
          className="flex items-baseline justify-between text-xs text-ink-secondary"
          aria-live="polite"
        >
          {details.discount > 0 ? 'Total con descuento' : 'Total'}
          <span className="font-mono text-base font-semibold tabular-nums text-ink">
            {formatMoney(total)}
          </span>
        </p>
      </FormFooter>
    </form>
  )
}
