import { useState, type FormEvent } from 'react'
import { toast } from 'sonner'
import { Field } from '@/components/forms/field'
import { FormFooter } from '@/components/forms/form-footer'
import { NumberInput } from '@/components/forms/number-input'
import { Button } from '@/components/ui/button'
import { hasMouse } from '@/lib/device'
import { unitAccounts } from '@/lib/fleet'
import { formatMoney } from '@/lib/format'
import { withDepositTarget } from '@/lib/rates'
import { useFleet } from '@/store/fleet-store'

interface DepositTargetFormProps {
  contractId: string
  onDone: () => void
}

/** Define o ajusta el depósito acordado como garantía reembolsable en un contrato. */
export function DepositTargetForm({ contractId, onDone }: DepositTargetFormProps) {
  const { units, dispatch } = useFleet()
  const match = units
    .flatMap((unit) => unitAccounts(unit).map((account) => ({ unit, account })))
    .find(({ account }) => account.contract.id === contractId)

  const [target, setTarget] = useState<number | null>(match?.account.contract.depositTarget ?? null)

  if (!match) return null
  const { unit, account } = match
  const { contract, driver, finance } = account

  const save = (next: number | null) => {
    const previous = contract
    const updated = withDepositTarget(contract, next)
    dispatch({ type: 'contracts/updated', contracts: [updated] })
    toast.success(next ? 'Depósito acordado actualizado' : 'Depósito acordado quitado', {
      description: `${unit.vehicle.plate} · ${driver?.name ?? 'Sin registrar'}`,
      action: {
        label: 'Deshacer',
        onClick: () => dispatch({ type: 'contracts/updated', contracts: [previous] }),
      },
    })
    onDone()
  }

  const submit = (event: FormEvent) => {
    event.preventDefault()
    save(target && target > 0 ? target : null)
  }

  const remaining = target && target > 0 ? Math.max(0, target - finance.deposit) : 0

  return (
    <form onSubmit={submit} noValidate>
      <div className="space-y-4 p-5">
        <div className="rounded-lg border border-line bg-canvas px-3 py-2.5 text-xs tabular-nums text-ink-secondary">
          <span className="font-mono text-ink">{unit.vehicle.plate}</span> ·{' '}
          <span className="text-ink">{driver?.name ?? 'Sin registrar'}</span>
          <br />
          Depósito abonado hasta hoy:{' '}
          <span className="text-ink">{formatMoney(finance.deposit)}</span>
        </div>

        <Field
          label="Depósito acordado"
          hint="Queda como garantía reembolsable y se descuenta de la deuda al cerrar el contrato."
        >
          {(control) => (
            <NumberInput
              {...control}
              unit="money"
              data-autofocus={hasMouse() || undefined}
              value={target}
              onChange={setTarget}
              className="font-mono"
            />
          )}
        </Field>

        {contract.depositTarget !== null && contract.depositTarget !== undefined && (
          <Button
            type="button"
            variant="ghost"
            size="sm"
            className="-ml-3 text-ink-secondary"
            onClick={() => save(null)}
          >
            Quitar tope acordado
          </Button>
        )}
      </div>

      <FormFooter submit="Guardar depósito">
        <p className="text-xs tabular-nums text-ink-secondary" aria-live="polite">
          {target && target > 0 ? (
            remaining > 0 ? (
              <>
                Faltan <span className="text-ink">{formatMoney(remaining)}</span> por abonar al
                depósito.
              </>
            ) : (
              <>El depósito acordado ya está cubierto.</>
            )
          ) : (
            <>Sin tope definido: solo se muestra lo abonado al depósito.</>
          )}
        </p>
      </FormFooter>
    </form>
  )
}
