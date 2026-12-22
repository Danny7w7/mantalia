import { useState, type FormEvent } from 'react'
import { toast } from 'sonner'
import { SegmentedControl } from '@/components/fleet/segmented-control'
import { AccountPill } from '@/components/fleet/unit-cells'
import { Field } from '@/components/forms/field'
import { FilesField } from '@/components/forms/files-field'
import { FormFooter } from '@/components/forms/form-footer'
import { NumberInput } from '@/components/forms/number-input'
import { OdometerInput } from '@/components/forms/odometer-input'
import { VehiclePicker } from '@/components/forms/vehicle-picker'
import { Input } from '@/components/ui/input'
import { options, PAYMENT_METHOD_LABEL } from '@/lib/catalog'
import { formatDate, isValidISODate } from '@/lib/dates'
import { hasMouse } from '@/lib/device'
import { summarizeFinance, uncoveredCharges, type Charge, type FinanceSummary } from '@/lib/finance'
import { openAccount, unitAccounts, type ContractAccount, type FleetUnit } from '@/lib/fleet'
import { formatDistance, formatMoney, plural } from '@/lib/format'
import { newId } from '@/lib/id'
import { odometerError, odometerWarning } from '@/lib/odometer'
import { describeRate, rateAt } from '@/lib/rates'
import { cn } from '@/lib/utils'
import { useFleet } from '@/store/fleet-store'
import type { PaymentMethod, PaymentRecord } from '@/types/fleet'

const sum = (charges: Charge[]) => charges.reduce((total, c) => total + c.amount, 0)

/** Las próximas `count` cuotas que faltan, con el valor que tenga cada una. */
const nextCharges = ({ contract, finance }: ContractAccount, count: number) =>
  uncoveredCharges(contract, finance.feeCovered, count)

/** Lo pendiente o, si está al día, la próxima cuota; en un depósito, lo que le falta. */
function suggestedAmount(account: ContractAccount | undefined, isDeposit: boolean): number | null {
  if (!account) return null
  if (isDeposit) return account.finance.depositRemaining || null
  return account.finance.balance || sum(nextCharges(account, 1)) || null
}

function quickAmounts(account: ContractAccount, isDeposit: boolean) {
  const { contract, finance } = account
  if (isDeposit) {
    return finance.depositRemaining > 0
      ? [{ label: 'Completar depósito', amount: finance.depositRemaining }]
      : []
  }
  const all = [
    { label: 'Todo lo pendiente', amount: finance.balance },
    { label: 'Solo la mora', amount: finance.overdueAmount },
    ...(finance.extraBalance > 0
      ? [{ label: 'Cobros adicionales', amount: finance.extraBalance }]
      : []),
  ]
  // Un contrato cerrado ya no genera cuotas que se puedan adelantar.
  if (contract.closedOn === null) {
    for (const count of [1, contract.frequency === 'daily' ? 7 : 2]) {
      const charges = nextCharges(account, count)
      if (charges.length === count) {
        all.push({ label: plural(count, 'cuota', 'cuotas'), amount: sum(charges) })
      }
    }
  }
  return all.filter(
    ({ amount }, i) => amount > 0 && all.findIndex((other) => other.amount === amount) === i,
  )
}

function resultText(after: FinanceSummary | null, isDeposit = false): string {
  if (!after) return 'sin cuota definida'
  if (isDeposit) {
    if (after.depositTarget !== null) {
      return after.depositRemaining > 0
        ? `depósito en ${formatMoney(after.deposit)} de ${formatMoney(after.depositTarget)} (faltan ${formatMoney(after.depositRemaining)})`
        : `depósito completo (${formatMoney(after.deposit)})`
    }
    return `depósito acumulado de ${formatMoney(after.deposit)}`
  }
  if (after.overdueAmount > 0) return `quedan ${formatMoney(after.balance)} pendientes`
  if (after.dueToday > 0) return `al día; faltan ${formatMoney(after.dueToday)} de hoy`
  if (!after.nextDueOn) return 'sin cuotas pendientes'
  return `al día; próxima cuota el ${formatDate(after.nextDueOn)}`
}

interface PaymentFormProps {
  vehicleId?: string
  /** Para abonar a un contrato cerrado; si falta, va al que esté abierto. */
  contractId?: string
  onDone: () => void
}

export function PaymentForm({ vehicleId, contractId, onDone }: PaymentFormProps) {
  const { units, today, dispatch, attach } = useFleet()
  const payable = units.filter((u) => u.vehicle.driverId || u.vehicle.id === vehicleId)
  const accountOf = (unit: FleetUnit | undefined) =>
    unit && (unitAccounts(unit).find((a) => a.contract.id === contractId) ?? openAccount(unit))
  const [selectedId, setSelectedId] = useState(vehicleId ?? null)
  const unit = payable.find((u) => u.vehicle.id === selectedId)
  const account = accountOf(unit)
  // Lo escrito se conserva al cambiar de vehículo; un valor rápido es de ese contrato.
  const [entered, setEntered] = useState<{ amount: number | null; quick: boolean }>()
  const forgetQuick = () => setEntered((last) => (last?.quick ? undefined : last))
  const [target, setTarget] = useState<'regular' | 'deposit'>('regular')
  const [paidOn, setPaidOn] = useState(today)
  const [method, setMethod] = useState<PaymentMethod>('cash')
  const [odometer, setOdometer] = useState<number | null>(null)
  const [reference, setReference] = useState('')
  const [files, setFiles] = useState<File[]>([])
  const [submitted, setSubmitted] = useState(false)

  const contract = account?.contract
  const canDeposit = contract !== undefined && contract.closedOn === null
  const isDeposit = canDeposit && target === 'deposit'
  const amount = entered ? entered.amount : suggestedAmount(account, isDeposit)
  const remaining = isDeposit ? Infinity : (account?.finance.remaining ?? Infinity)
  const driverId = contract?.driverId ?? unit?.vehicle.driverId ?? null

  const errors = {
    vehicle: !unit && 'Elige el vehículo que paga',
    amount:
      (!amount && 'Escribe cuánto pagó') ||
      (amount !== null &&
        amount > remaining &&
        `A este contrato solo le faltan ${formatMoney(remaining)}`),
    paidOn:
      (!isValidISODate(paidOn) && 'Elige una fecha') ||
      (paidOn > today && 'La fecha no puede ser futura'),
    odometer: odometerError(odometer, unit?.vehicle, paidOn, today),
  }

  const payment: PaymentRecord | null =
    unit && driverId && amount
      ? {
          id: 'draft',
          vehicleId: unit.vehicle.id,
          contractId: contract?.id ?? null,
          driverId,
          amount,
          paidOn,
          method,
          reference: reference.trim() || null,
          ...(isDeposit && { isDeposit: true }),
          ...(odometer !== null && { odometer }),
        }
      : null
  const after =
    payment && account
      ? summarizeFinance(account.contract, [...account.payments, payment], today)
      : null

  const submit = (event: FormEvent) => {
    event.preventDefault()
    setSubmitted(true)
    if (Object.values(errors).some(Boolean) || !payment || !unit) return
    const saved = { ...payment, id: newId() }
    dispatch({ type: 'payment/added', payment: saved })
    attach(saved.id, files)
    toast.success(
      isDeposit
        ? `Abono al depósito de ${formatMoney(saved.amount)} registrado`
        : `Pago de ${formatMoney(saved.amount)} registrado`,
      {
        description: `${unit.vehicle.plate} · ${resultText(after, isDeposit)}`,
      action: {
        label: 'Deshacer',
        onClick: () =>
          dispatch({
            type: 'payment/removed',
            paymentId: saved.id,
            previousOdometer: unit.vehicle.odometer,
          }),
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
              units={payable}
              data-autofocus={!vehicleId || undefined}
              value={selectedId}
              onChange={(id) => {
                setSelectedId(id)
                forgetQuick()
              }}
            />
          )}
        </Field>

        {unit && !contract && (
          <p className="rounded-lg border border-line bg-canvas px-3 py-2.5 text-xs text-ink-secondary">
            No tiene cuota definida: el pago se guarda sin calcular saldo ni mora.
          </p>
        )}
        {account && (
          <div className="flex items-center justify-between gap-3 rounded-lg border border-line bg-canvas px-3 py-2.5 text-xs tabular-nums text-ink-secondary">
            <p className="min-w-0">
              <span className="text-ink">{account.driver?.name}</span>
              {account.contract.closedOn && ' · contrato cerrado'}
              <br />
              {describeRate(rateAt(account.contract, today), account.contract.frequency)}
            </p>
            <AccountPill finance={account.finance} />
          </div>
        )}

        {canDeposit && account && (
          <div className="space-y-1.5">
            <p className="text-xs font-medium text-ink-secondary">Aplicar a</p>
            <SegmentedControl
              label="Aplicar a"
              value={target}
              onChange={(next) => {
                setTarget(next)
                forgetQuick()
              }}
              options={[
                { value: 'regular', label: 'Cuotas y cobros' },
                { value: 'deposit', label: 'Depósito' },
              ]}
            />
          </div>
        )}

        <Field label="Valor" error={submitted && errors.amount}>
          {(control) => (
            <NumberInput
              {...control}
              unit="money"
              data-autofocus={(vehicleId && hasMouse()) || undefined}
              value={amount}
              onChange={(value) => setEntered({ amount: value, quick: false })}
              className="h-12 font-mono text-lg font-semibold"
            />
          )}
        </Field>
        {account && quickAmounts(account, isDeposit).length > 0 && (
          <div className="flex flex-wrap gap-2">
            {quickAmounts(account, isDeposit).map((quick) => (
              <button
                key={quick.label}
                type="button"
                aria-pressed={quick.amount === amount}
                onClick={() => setEntered({ amount: quick.amount, quick: true })}
                className={cn(
                  'h-8 rounded-full border px-3 text-xs font-medium tabular-nums transition-colors',
                  quick.amount === amount
                    ? 'border-cyan/25 bg-cyan/12 text-cyan'
                    : 'border-line text-ink-secondary hover:border-line-strong hover:text-ink',
                )}
              >
                {quick.label} · {formatMoney(quick.amount)}
              </button>
            ))}
          </div>
        )}

        <div className="space-y-1.5">
          <p className="text-xs font-medium text-ink-secondary">Medio de pago</p>
          <SegmentedControl
            label="Medio de pago"
            value={method}
            onChange={setMethod}
            options={options(PAYMENT_METHOD_LABEL)}
          />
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
          <Field
            label="Odómetro (opcional)"
            error={submitted && errors.odometer}
            warning={odometerWarning(odometer, unit?.vehicle)}
            hint={
              unit &&
              `Última lectura: ${formatDistance(unit.vehicle.odometer, unit.vehicle.distanceUnit)}`
            }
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
          <Field label="Referencia (opcional)" className="col-span-2">
            {(control) => (
              <Input
                {...control}
                value={reference}
                maxLength={40}
                autoComplete="off"
                onChange={(event) => setReference(event.target.value)}
                className="tabular-nums"
              />
            )}
          </Field>
        </div>
        <FilesField
          entryIds={[]}
          pending={files}
          onAdd={(added) => setFiles([...files, ...added])}
          onDiscard={(file) => setFiles(files.filter((f) => f !== file))}
        />
      </div>
      <FormFooter submit={isDeposit ? 'Registrar abono al depósito' : 'Registrar pago'}>
        {after && (
          <p className="text-xs tabular-nums text-ink-secondary" aria-live="polite">
            Después del pago: <span className="text-ink">{resultText(after, isDeposit)}</span>
          </p>
        )}
      </FormFooter>
    </form>
  )
}
