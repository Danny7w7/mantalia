import { useState, type FormEvent } from 'react'
import { toast } from 'sonner'
import { ChoicePicker } from '@/components/forms/choice-picker'
import { CostDetailsFields } from '@/components/forms/cost-details-fields'
import { DeleteButton } from '@/components/forms/delete-button'
import { Field } from '@/components/forms/field'
import { FilesField } from '@/components/forms/files-field'
import { FormFooter } from '@/components/forms/form-footer'
import { InstallmentsFields, installmentsError } from '@/components/forms/installments-fields'
import { MoneyInput } from '@/components/forms/money-input'
import { OdometerInput } from '@/components/forms/odometer-input'
import { VehiclePicker } from '@/components/forms/vehicle-picker'
import { Input } from '@/components/ui/input'
import { paymentMethodLabel } from '@/lib/catalog'
import { currentTime, isValidISODate } from '@/lib/dates'
import { unitAccounts, vehicleName } from '@/lib/fleet'
import { formatMoney, normalize } from '@/lib/format'
import { newId } from '@/lib/id'
import { odometerWarning } from '@/lib/odometer'
import { emptyDetails } from '@/lib/refuel'
import { useFleet } from '@/store/fleet-store'

interface IncomeFormProps {
  vehicleId?: string
  incomeId?: string
  onDone: () => void
}

/**
 * Un ingreso que no es la cuota de un contrato: publicidad, un reembolso. También
 * corrige cualquier pago, pero sin cambiar a qué contrato ni a quién corresponde.
 */
export function IncomeForm({ vehicleId, incomeId, onDone }: IncomeFormProps) {
  const { data, units, today, dispatch, attach } = useFleet()
  const [income] = useState(() => data.payments.find((p) => p.id === incomeId))
  const [id] = useState(() => income?.id ?? newId())
  const [selectedId, setSelectedId] = useState(income?.vehicleId ?? vehicleId ?? null)
  const unit = units.find((u) => u.vehicle.id === selectedId)
  const [amount, setAmount] = useState(income?.amount ?? null)
  const [incomeType, setIncomeType] = useState(income?.incomeType ?? '')
  const [paidOn, setPaidOn] = useState(income?.paidOn ?? today)
  const [odometer, setOdometer] = useState(income?.odometer ?? null)
  const [installments, setInstallments] = useState(income?.installments ?? null)
  const [reference, setReference] = useState(income?.reference ?? '')
  const [note, setNote] = useState(income?.note ?? '')
  const [details, setDetails] = useState(() =>
    income
      ? {
          ...emptyDetails,
          time: income.time ?? null,
          driverId: income.driverId,
          paymentMethod: paymentMethodLabel(income),
        }
      : emptyDetails,
  )
  const [files, setFiles] = useState<File[]>([])
  const [submitted, setSubmitted] = useState(false)

  const types = [...new Set([...data.incomeTypes, incomeType])].filter(Boolean)
  const contractId = income?.contractId ?? null
  const account = unit && unitAccounts(unit).find((a) => a.contract.id === contractId)
  // Al corregir una cuota se libera lo que ya cubría.
  const remaining = account && income && !income.isDeposit ? account.finance.remaining : null
  const limit = remaining === null ? Infinity : remaining + (income?.amount ?? 0)

  const errors = {
    vehicle: !unit && 'Elige el vehículo',
    amount:
      (!amount && 'Escribe cuánto se recibió') ||
      (amount !== null && amount > limit && `A este contrato solo le faltan ${formatMoney(limit)}`),
    paidOn:
      (!isValidISODate(paidOn) && 'Elige una fecha') ||
      (paidOn > today && paidOn !== income?.paidOn && 'La fecha no puede ser futura'),
    installments: installmentsError(installments),
    time:
      paidOn === today &&
      details.time !== null &&
      details.time !== income?.time &&
      details.time > currentTime() &&
      'La hora no puede ser futura',
  }

  const submit = (event: FormEvent) => {
    event.preventDefault()
    setSubmitted(true)
    if (Object.values(errors).some(Boolean) || !unit || !amount) return
    dispatch({
      type: 'income/saved',
      income: {
        id,
        vehicleId: unit.vehicle.id,
        contractId,
        driverId: details.driverId,
        amount,
        paidOn,
        method: null,
        reference: reference.trim() || null,
        note: note.trim() || undefined,
        odometer: odometer ?? undefined,
        isDeposit: income?.isDeposit,
        incomeType,
        paymentMethod: details.paymentMethod,
        time: details.time,
        installments,
      },
    })
    attach(id, files)
    toast.success(income ? 'Ingreso corregido' : 'Ingreso registrado', {
      description: `${unit.vehicle.plate} · ${formatMoney(amount)}`,
    })
    onDone()
  }

  return (
    <form onSubmit={submit} noValidate>
      <div className="space-y-4 p-5">
        {income && unit ? (
          <p className="rounded-lg border border-line bg-canvas px-3 py-2.5 text-sm text-ink">
            <span className="font-mono font-semibold tabular-nums">{unit.vehicle.plate}</span>
            <span className="text-ink-secondary">
              {' '}
              · {vehicleName(unit.vehicle)}
              {account?.driver && ` · contrato de ${account.driver.name}`}
              {income.isDeposit && ' · depósito'}
            </span>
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
        <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
          <Field label="Valor" error={submitted && errors.amount}>
            {(control) => <MoneyInput {...control} value={amount} onChange={setAmount} />}
          </Field>
          <Field label="Tipo de ingreso (opcional)">
            {(control) => (
              <ChoicePicker
                {...control}
                optional
                noun="tipo de ingreso"
                choices={types.map((name) => ({ key: name, label: name }))}
                value={incomeType}
                onChange={setIncomeType}
                onAdd={(name) => types.find((t) => normalize(t) === normalize(name)) ?? name}
              />
            )}
          </Field>
        </div>
        <div className="grid grid-cols-2 gap-3">
          <Field label="Fecha" error={submitted && errors.paidOn}>
            {(control) => (
              <Input
                {...control}
                type="date"
                value={paidOn}
                max={today}
                onChange={(event) => setPaidOn(event.target.value)}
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
        {(contractId === null || installments !== null) && (
          <InstallmentsFields
            label="Se recibe en cuotas"
            value={installments}
            onChange={setInstallments}
            startsOn={paidOn}
            error={submitted && errors.installments}
          />
        )}
        <Field label="Referencia (opcional)">
          {(control) => (
            <Input
              {...control}
              value={reference}
              maxLength={120}
              autoComplete="off"
              onChange={(event) => setReference(event.target.value)}
              className="tabular-nums"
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
          income
          fixedDriver={contractId !== null}
          value={details}
          onChange={setDetails}
          timeError={submitted && errors.time}
        />
        <FilesField
          entryIds={[id]}
          pending={files}
          onAdd={(added) => setFiles([...files, ...added])}
          onDiscard={(file) => setFiles(files.filter((f) => f !== file))}
        />
        {income && (
          <DeleteButton
            what="ingreso"
            onDelete={() => {
              dispatch({ type: 'payment/removed', paymentId: income.id })
              toast.success('Ingreso eliminado')
              onDone()
            }}
          />
        )}
      </div>
      <FormFooter submit={income ? 'Guardar cambios' : 'Guardar ingreso'} />
    </form>
  )
}
