import { useState, type FormEvent } from 'react'
import { toast } from 'sonner'
import { AccountPill } from '@/components/fleet/unit-cells'
import { DeleteButton } from '@/components/forms/delete-button'
import { Field } from '@/components/forms/field'
import { FormFooter } from '@/components/forms/form-footer'
import { NumberInput } from '@/components/forms/number-input'
import { Input } from '@/components/ui/input'
import { formatDate, isValidISODate } from '@/lib/dates'
import { hasMouse } from '@/lib/device'
import { summarizeFinance } from '@/lib/finance'
import { unitAccounts } from '@/lib/fleet'
import { formatMoney } from '@/lib/format'
import { newId } from '@/lib/id'
import { withCharge } from '@/lib/rates'
import { useFleet } from '@/store/fleet-store'
import type { ExtraCharge } from '@/types/fleet'

interface ExtraChargeFormProps {
  contractId: string
  chargeId?: string
  onDone: () => void
}

/** Agrega o corrige un cobro adicional (daños, patios, multas) en un contrato abierto o cerrado. */
export function ExtraChargeForm({ contractId, chargeId, onDone }: ExtraChargeFormProps) {
  const { units, today, dispatch } = useFleet()
  const match = units
    .flatMap((unit) => unitAccounts(unit).map((account) => ({ unit, account })))
    .find(({ account }) => account.contract.id === contractId)

  const existing = match?.account.contract.charges?.find((c) => c.id === chargeId)
  const [date, setDate] = useState(existing?.date ?? today)
  const [amount, setAmount] = useState<number | null>(existing?.amount ?? null)
  const [reason, setReason] = useState(existing?.reason ?? '')
  const [submitted, setSubmitted] = useState(false)

  if (!match) return null
  const { unit, account } = match
  const { contract, driver, payments, finance } = account

  const errors = {
    date: !isValidISODate(date) && 'Elige una fecha',
    amount: (!amount || amount <= 0) && 'Escribe el valor del cobro',
    reason: !reason.trim() && 'Escribe el motivo del cobro',
  }
  const valid = !Object.values(errors).some(Boolean)
  const shown: Partial<typeof errors> = submitted ? errors : {}

  const draft: ExtraCharge | null =
    valid && amount
      ? { id: existing?.id ?? 'draft', date, amount, reason: reason.trim() }
      : null
  const after = draft
    ? summarizeFinance(withCharge(contract, draft), payments, today)
    : null

  const submit = (event: FormEvent) => {
    event.preventDefault()
    setSubmitted(true)
    if (!valid || !amount) return
    const saved: ExtraCharge = {
      id: existing?.id ?? newId(),
      date,
      amount,
      reason: reason.trim(),
    }
    dispatch({ type: 'charge/saved', contractId: contract.id, charge: saved })
    toast.success(existing ? 'Cobro adicional actualizado' : 'Cobro adicional agregado', {
      description: `${unit.vehicle.plate} · ${saved.reason} (${formatMoney(saved.amount)})`,
      action: {
        label: 'Deshacer',
        onClick: () =>
          existing
            ? dispatch({ type: 'charge/saved', contractId: contract.id, charge: existing })
            : dispatch({ type: 'charge/removed', contractId: contract.id, chargeId: saved.id }),
      },
    })
    onDone()
  }

  const remove = () => {
    if (!existing) return
    dispatch({ type: 'charge/removed', contractId: contract.id, chargeId: existing.id })
    toast.success('Cobro adicional eliminado', {
      description: `${unit.vehicle.plate} · ${existing.reason}`,
      action: {
        label: 'Deshacer',
        onClick: () =>
          dispatch({ type: 'charge/saved', contractId: contract.id, charge: existing }),
      },
    })
    onDone()
  }

  return (
    <form onSubmit={submit} noValidate>
      <div className="space-y-4 p-5">
        <div className="flex items-center justify-between gap-3 rounded-lg border border-line bg-canvas px-3 py-2.5 text-xs tabular-nums text-ink-secondary">
          <p className="min-w-0">
            <span className="font-mono text-ink">{unit.vehicle.plate}</span> ·{' '}
            <span className="text-ink">{driver?.name ?? 'Sin registrar'}</span>
            {contract.closedOn && ' · contrato cerrado'}
            <br />
            Saldo actual: <span className="text-ink">{formatMoney(finance.balance)}</span>
          </p>
          <AccountPill finance={finance} />
        </div>

        <div className="grid grid-cols-2 gap-3">
          <Field
            label="Fecha"
            error={shown.date}
            hint="Puede ser anterior al inicio del contrato."
          >
            {(control) => (
              <Input
                {...control}
                type="date"
                value={date}
                onChange={(event) => setDate(event.target.value)}
                className="tabular-nums"
              />
            )}
          </Field>
          <Field label="Valor" error={shown.amount}>
            {(control) => (
              <NumberInput
                {...control}
                unit="money"
                data-autofocus={hasMouse() || undefined}
                value={amount}
                onChange={setAmount}
                className="font-mono"
              />
            )}
          </Field>
        </div>

        <Field label="Motivo" error={shown.reason}>
          {(control) => (
            <Input
              {...control}
              value={reason}
              maxLength={200}
              placeholder="Ej. Direccionales partidos, patios, multa…"
              autoComplete="off"
              onChange={(event) => setReason(event.target.value)}
            />
          )}
        </Field>

        {existing && (
          <DeleteButton
            what="cobro"
            warning="Se quita de la deuda del conductor y se recalcula el saldo."
            onDelete={remove}
          />
        )}
      </div>

      <FormFooter submit={existing ? 'Guardar cambios' : 'Agregar cobro'}>
        {after && draft && (
          <p className="text-xs tabular-nums text-ink-secondary" aria-live="polite">
            {draft.date > today ? (
              <>
                Se sumará a la deuda el <span className="text-ink">{formatDate(draft.date)}</span>.
              </>
            ) : after.balance !== finance.balance ? (
              <>
                El saldo pendiente pasa de {formatMoney(finance.balance)} a{' '}
                <span className="text-ink">{formatMoney(after.balance)}</span>.
              </>
            ) : (
              <>
                Queda cubierto con el saldo a favor; el saldo sigue en{' '}
                <span className="text-ink">{formatMoney(after.balance)}</span>.
              </>
            )}
          </p>
        )}
      </FormFooter>
    </form>
  )
}
