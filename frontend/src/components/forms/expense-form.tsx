import { Plus, Trash2 } from 'lucide-react'
import { useState, type FormEvent } from 'react'
import { toast } from 'sonner'
import { ChoicePicker } from '@/components/forms/choice-picker'
import { CostDetailsFields } from '@/components/forms/cost-details-fields'
import { DeleteButton } from '@/components/forms/delete-button'
import { Field } from '@/components/forms/field'
import { FilesField } from '@/components/forms/files-field'
import { FormFooter } from '@/components/forms/form-footer'
import { InstallmentsFields } from '@/components/forms/installments-fields'
import { MoneyInput } from '@/components/forms/money-input'
import { OdometerInput } from '@/components/forms/odometer-input'
import { VehiclePicker } from '@/components/forms/vehicle-picker'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { currentTime, isValidISODate } from '@/lib/dates'
import { vehicleName } from '@/lib/fleet'
import { formatMoney, normalize } from '@/lib/format'
import { newId } from '@/lib/id'
import { odometerWarning } from '@/lib/odometer'
import { emptyDetails, expenseTotal, pickDetails } from '@/lib/refuel'
import { useFleet } from '@/store/fleet-store'

/** Un concepto del gasto; sin nombre mientras no se elige. */
interface Line {
  id: string
  name: string
  amount: number | null
}

const lineError = ({ name, amount }: Line) =>
  (!name && 'Elige el tipo de gasto') || (amount === null && 'Escribe cuánto costó')

interface ExpenseFormProps {
  vehicleId?: string
  expenseId?: string
  /** El tipo con el que empieza uno nuevo. */
  expenseType?: string
  onDone: () => void
}

export function ExpenseForm({ vehicleId, expenseId, expenseType, onDone }: ExpenseFormProps) {
  const { data, units, today, dispatch, attach } = useFleet()
  const [expense] = useState(() => data.expenses.find((e) => e.id === expenseId))
  const [id] = useState(() => expense?.id ?? newId())
  const [selectedId, setSelectedId] = useState(expense?.vehicleId ?? vehicleId ?? null)
  const unit = units.find((u) => u.vehicle.id === selectedId)
  const [lines, setLines] = useState(
    (): Line[] =>
      expense?.items.map((item) => ({ id: newId(), ...item })) ?? [
        { id: newId(), name: expenseType ?? '', amount: null },
      ],
  )
  const [spentOn, setSpentOn] = useState(expense?.spentOn ?? today)
  const [odometer, setOdometer] = useState(expense?.odometer ?? null)
  const [place, setPlace] = useState(expense?.place ?? '')
  const [installments, setInstallments] = useState(expense?.installments ?? null)
  const [note, setNote] = useState(expense?.note ?? '')
  const [details, setDetails] = useState(() => pickDetails(expense ?? emptyDetails))
  const [files, setFiles] = useState<File[]>([])
  const [submitted, setSubmitted] = useState(false)

  const names = [...new Set([...data.expenseTypes, ...lines.map((l) => l.name)])].filter(Boolean)
  const choices = names.map((name) => ({ key: name, label: name }))
  const changeLine = (lineId: string, change: Partial<Line>) =>
    setLines(lines.map((line) => (line.id === lineId ? { ...line, ...change } : line)))
  const items = lines.map(({ name, amount }) => ({ name, amount: amount ?? 0 }))
  const total = expenseTotal({ items, discount: details.discount })

  const errors = {
    vehicle: !unit && 'Elige el vehículo',
    spentOn:
      (!isValidISODate(spentOn) && 'Elige una fecha') ||
      (spentOn > today && spentOn !== expense?.spentOn && 'La fecha no puede ser futura'),
    installments:
      installments !== null &&
      (((installments.count < 2 || installments.count > 99) && 'Escribe entre 2 y 99 cuotas') ||
        (!isValidISODate(installments.firstOn) && 'Elige la fecha de la primera cuota')),
    lines: lines.some((line) => lineError(line)) && 'Faltan datos de un concepto',
    time:
      spentOn === today &&
      details.time !== null &&
      details.time !== expense?.time &&
      details.time > currentTime() &&
      'La hora no puede ser futura',
    discount: total < 0 && 'Es mayor que el total',
  }

  const submit = (event: FormEvent) => {
    event.preventDefault()
    setSubmitted(true)
    if (Object.values(errors).some(Boolean) || !unit) return
    dispatch({
      type: 'expense/saved',
      expense: {
        id,
        vehicleId: unit.vehicle.id,
        spentOn,
        items,
        odometer,
        place: place.trim(),
        note: note.trim() || null,
        installments,
        forDocument: expense?.forDocument ?? false,
        ...details,
      },
    })
    attach(id, files)
    toast.success(expense ? 'Gasto corregido' : 'Gasto registrado', {
      description: `${unit.vehicle.plate} · ${formatMoney(total)}`,
    })
    onDone()
  }

  return (
    <form onSubmit={submit} noValidate>
      <div className="space-y-4 p-5">
        {expense && unit ? (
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
            En qué se gastó y cuánto
          </legend>
          {lines.map((line, i) => {
            const error = submitted && lineError(line)
            return (
              <div key={line.id}>
                <div className="flex items-center gap-2">
                  <div className="min-w-0 flex-1">
                    <ChoicePicker
                      noun="tipo de gasto"
                      aria-label={`Tipo de gasto ${i + 1}`}
                      aria-invalid={Boolean(error) && !line.name}
                      choices={choices}
                      value={line.name}
                      onChange={(name) => changeLine(line.id, { name })}
                      onAdd={(name) => names.find((n) => normalize(n) === normalize(name)) ?? name}
                    />
                  </div>
                  <div className="w-32 shrink-0">
                    <MoneyInput
                      aria-label={`Valor del gasto ${i + 1}`}
                      aria-invalid={Boolean(error) && line.amount === null}
                      placeholder="Valor"
                      value={line.amount}
                      onChange={(amount) => changeLine(line.id, { amount })}
                    />
                  </div>
                  {lines.length > 1 && (
                    <Button
                      variant="ghost"
                      size="icon"
                      aria-label={`Quitar el gasto ${i + 1}`}
                      onClick={() => setLines(lines.filter((other) => other.id !== line.id))}
                    >
                      <Trash2 />
                    </Button>
                  )}
                </div>
                {error && (
                  <p role="alert" className="mt-1.5 text-xs text-danger">
                    {error}
                  </p>
                )}
              </div>
            )
          })}
          <Button
            variant="ghost"
            size="sm"
            className="-ml-3 text-cyan hover:text-cyan"
            onClick={() => setLines([...lines, { id: newId(), name: '', amount: null }])}
          >
            <Plus /> Agregar otro concepto
          </Button>
        </fieldset>
        <div className="grid grid-cols-2 gap-3">
          <Field label="Fecha" error={submitted && errors.spentOn}>
            {(control) => (
              <Input
                {...control}
                type="date"
                value={spentOn}
                max={today}
                onChange={(event) => setSpentOn(event.target.value)}
                className="tabular-nums"
              />
            )}
          </Field>
          <Field label="Odómetro (opcional)" warning={odometerWarning(odometer, unit?.vehicle)}>
            {(control) => (
              <OdometerInput
                {...control}
                distanceUnit={unit?.vehicle.distanceUnit}
                value={odometer}
                onChange={setOdometer}
              />
            )}
          </Field>
        </div>
        <InstallmentsFields
          value={installments}
          onChange={setInstallments}
          startsOn={spentOn}
          error={submitted && errors.installments}
        />
        <Field label="Lugar (opcional)">
          {(control) => (
            <Input
              {...control}
              value={place}
              maxLength={80}
              onChange={(event) => setPlace(event.target.value)}
            />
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
        {expense && (
          <DeleteButton
            what="gasto"
            onDelete={() => {
              dispatch({ type: 'expense/removed', expenseId: expense.id })
              toast.success('Gasto eliminado')
              onDone()
            }}
          />
        )}
      </div>
      <FormFooter submit={expense ? 'Guardar cambios' : 'Guardar gasto'}>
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
