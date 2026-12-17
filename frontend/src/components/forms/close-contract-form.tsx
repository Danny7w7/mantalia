import { useState, type FormEvent, type ReactNode } from 'react'
import { toast } from 'sonner'
import { DetailList } from '@/components/drawer/detail-list'
import { CurrencyText } from '@/components/fleet/currency-text'
import { Field } from '@/components/forms/field'
import { FormFooter } from '@/components/forms/form-footer'
import { Input } from '@/components/ui/input'
import { addDays, formatDate, isValidISODate } from '@/lib/dates'
import { summarizeFinance } from '@/lib/finance'
import { openAccount } from '@/lib/fleet'
import { formatMoney } from '@/lib/format'
import { useFleet } from '@/store/fleet-store'

interface CloseContractFormProps {
  vehicleId: string
  onDone: () => void
}

/** Liquida el contrato abierto: hasta qué día se cobra y cuánto queda debiendo. */
export function CloseContractForm({ vehicleId, onDone }: CloseContractFormProps) {
  const { units, today, dispatch } = useFleet()
  const unit = units.find((u) => u.vehicle.id === vehicleId)
  const account = unit && openAccount(unit)
  const [on, setOn] = useState(today)
  if (!unit || !account) return null

  const { contract, driver, payments } = account
  // El día anterior al inicio deja el contrato sin ninguna cuota.
  const earliest = addDays(contract.startsOn, -1)
  const error =
    (!isValidISODate(on) && 'Elige una fecha') ||
    (on > today && 'La fecha no puede ser futura') ||
    (on < earliest && `El contrato empezó el ${formatDate(contract.startsOn)}`)
  const result = summarizeFinance({ ...contract, closedOn: error ? today : on }, payments, today)

  const submit = (event: FormEvent) => {
    event.preventDefault()
    if (error) return
    dispatch({ type: 'contract/closed', contractId: contract.id, on })
    toast.success(`Contrato de ${driver?.name ?? unit.vehicle.plate} cerrado`, {
      description:
        result.balance > 0
          ? `Quedó debiendo ${formatMoney(result.balance)}`
          : `${unit.vehicle.plate} quedó disponible, sin deuda.`,
    })
    onDone()
  }

  const items: [string, ReactNode][] = [
    ['Cuotas hasta ese día', <CurrencyText value={result.feesCharged} />],
  ]
  if (result.extraCharged > 0) {
    items.push(['Cobros adicionales', <CurrencyText value={result.extraCharged} />])
  }
  items.push(['Pagado', <CurrencyText value={result.totalPaid} />])
  if (result.deposit > 0) {
    items.push(['Depósito que se aplica', <CurrencyText value={result.deposit} />])
  }
  items.push([
    result.credit > 0 ? 'A favor del conductor' : 'Queda debiendo',
    <CurrencyText
      value={result.credit > 0 ? result.credit : result.balance}
      mono
      tone={result.balance > 0 ? 'danger' : undefined}
      className="text-base font-semibold"
    />,
  ])

  return (
    <form onSubmit={submit} noValidate>
      <div className="space-y-4 p-5">
        <Field label="Último día que se cobra" error={error}>
          {(control) => (
            <Input
              {...control}
              type="date"
              data-autofocus
              value={on}
              min={earliest}
              max={today}
              onChange={(event) => setOn(event.target.value)}
              className="tabular-nums"
            />
          )}
        </Field>
        <DetailList items={items} />
        <p className="text-xs text-ink-secondary">
          El vehículo queda disponible para otro conductor. Si hay deuda, sigue en la cartera y se
          le pueden registrar pagos.
        </p>
      </div>
      <FormFooter submit="Cerrar contrato" />
    </form>
  )
}
