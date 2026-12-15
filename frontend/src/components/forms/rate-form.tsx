import { Trash2 } from 'lucide-react'
import { useState, type FormEvent } from 'react'
import { toast } from 'sonner'
import { Field } from '@/components/forms/field'
import { FormFooter } from '@/components/forms/form-footer'
import { RateFields, type RateDraft } from '@/components/forms/rate-fields'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { formatDate, isValidISODate } from '@/lib/dates'
import { hasMouse } from '@/lib/device'
import { summarizeFinance } from '@/lib/finance'
import { openAccount } from '@/lib/fleet'
import { formatMoney } from '@/lib/format'
import { describeRate, rateAt, withoutRate, withRate } from '@/lib/rates'
import { useFleet } from '@/store/fleet-store'

/** Cambia la tarifa desde una fecha. Lo anterior conserva el valor que tenía. */
export function RateForm({ vehicleId, onDone }: { vehicleId: string; onDone: () => void }) {
  const { units, today, dispatch } = useFleet()
  const unit = units.find((u) => u.vehicle.id === vehicleId)
  const account = unit && openAccount(unit)
  const [from, setFrom] = useState(today)
  const [draft, setDraft] = useState<RateDraft>(() =>
    account ? rateAt(account.contract, today) : { amount: null, byWeekday: {} },
  )
  const [submitted, setSubmitted] = useState(false)
  if (!unit || !account) return null

  const { contract, payments, finance } = account
  const errors = {
    from:
      (!isValidISODate(from) && 'Elige una fecha') ||
      (from < contract.startsOn && `El contrato empezó el ${formatDate(contract.startsOn)}`),
    amount: draft.amount === null && 'Escribe el valor de la cuota',
  }
  const valid = !Object.values(errors).some(Boolean)
  const rate = {
    from,
    amount: draft.amount ?? 0,
    byWeekday: contract.frequency === 'daily' ? draft.byWeekday : {},
  }
  const next = valid ? withRate(contract, rate) : contract
  const after = summarizeFinance(next, payments, today)

  const submit = (event: FormEvent) => {
    event.preventDefault()
    setSubmitted(true)
    if (!valid) return
    dispatch({ type: 'contracts/updated', contracts: [next] })
    toast.success(`Tarifa de ${unit.vehicle.plate} actualizada`, {
      description: `${describeRate(rate, contract.frequency)}, desde el ${formatDate(from)}`,
      action: {
        label: 'Deshacer',
        onClick: () => dispatch({ type: 'contracts/updated', contracts: [contract] }),
      },
    })
    onDone()
  }

  return (
    <form onSubmit={submit} noValidate>
      <div className="space-y-4 p-5">
        <Field label="Rige desde" error={submitted && errors.from}>
          {(control) => (
            <Input
              {...control}
              type="date"
              value={from}
              min={contract.startsOn}
              onChange={(event) => setFrom(event.target.value)}
              className="tabular-nums"
            />
          )}
        </Field>
        <RateFields
          value={draft}
          onChange={setDraft}
          frequency={contract.frequency}
          error={submitted && errors.amount}
          autoFocus={hasMouse()}
        />
        {contract.rates.length > 1 && (
          <div>
            <h3 className="text-xs font-medium text-ink-secondary">Tarifas de este contrato</h3>
            <ul className="mt-1.5 divide-y divide-line rounded-lg border border-line">
              {contract.rates.map((existing, i) => (
                <li
                  key={existing.from}
                  className="flex min-h-11 items-center gap-3 py-1.5 pl-3 pr-1.5"
                >
                  <p className="min-w-0 flex-1 text-xs tabular-nums text-ink-secondary">
                    Desde el {formatDate(existing.from)}
                    <span className="block text-ink">
                      {describeRate(existing, contract.frequency)}
                    </span>
                  </p>
                  {i > 0 && (
                    <Button
                      variant="ghost"
                      size="icon"
                      aria-label={`Quitar la tarifa del ${formatDate(existing.from)}`}
                      onClick={() =>
                        dispatch({
                          type: 'contracts/updated',
                          contracts: [withoutRate(contract, existing.from)],
                        })
                      }
                    >
                      <Trash2 />
                    </Button>
                  )}
                </li>
              ))}
            </ul>
          </div>
        )}
      </div>
      <FormFooter submit="Guardar tarifa">
        {valid && after.balance !== finance.balance && (
          <p className="text-xs tabular-nums text-ink-secondary" aria-live="polite">
            El saldo de hoy pasa de {formatMoney(finance.balance)} a{' '}
            <span className="text-ink">{formatMoney(after.balance)}</span>.
          </p>
        )}
      </FormFooter>
    </form>
  )
}
