import { useState, type FormEvent } from 'react'
import { toast } from 'sonner'
import { SegmentedControl } from '@/components/fleet/segmented-control'
import { Field } from '@/components/forms/field'
import { FormFooter } from '@/components/forms/form-footer'
import { NumberInput } from '@/components/forms/number-input'
import { VehiclePicker } from '@/components/forms/vehicle-picker'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { formatDate, formatWeekdayLong, isValidISODate } from '@/lib/dates'
import { summarizeFinance } from '@/lib/finance'
import { openAccount } from '@/lib/fleet'
import { formatMoney, plural } from '@/lib/format'
import { newId } from '@/lib/id'
import {
  exceptionAt,
  rateAt,
  regularAmount,
  weekdayAmount,
  withException,
  withoutException,
} from '@/lib/rates'
import { useFleet } from '@/store/fleet-store'
import type { Contract, ISODate } from '@/types/fleet'

type Mode = 'none' | 'sunday' | 'custom'
type Scope = 'one' | 'all'

interface DayRateFormProps {
  vehicleId?: string
  date?: ISODate
  onDone: () => void
}

/** Cambia la cuota de unas fechas, en un vehículo o en toda la flota. */
export function DayRateForm({ vehicleId, date, onDone }: DayRateFormProps) {
  const { units, today, dispatch } = useFleet()
  const rented = units.filter((u) => u.contract)
  // En una cuota semanal o mensual, «sin cuota» perdonaría el periodo completo.
  const daily = rented.flatMap((u) => (u.contract?.frequency === 'daily' ? [u.contract] : []))

  const [scope, setScope] = useState<Scope>(vehicleId || daily.length < 2 ? 'one' : 'all')
  const only = rented.length === 1 ? rented[0]?.vehicle.id : undefined
  const [selectedId, setSelectedId] = useState(vehicleId ?? only ?? null)
  const unit = rented.find((u) => u.vehicle.id === selectedId)
  const [from, setFrom] = useState(date ?? today)
  const [to, setTo] = useState(date ?? today)
  const [mode, setMode] = useState<Mode>('none')
  const [amount, setAmount] = useState<number | null>(null)
  const [reason, setReason] = useState('')
  const [submitted, setSubmitted] = useState(false)

  const account = unit && openAccount(unit)
  const existing = scope === 'one' && account ? exceptionAt(account.contract, from) : undefined
  const candidates = scope === 'all' ? daily : account ? [account.contract] : []
  const targets = candidates.filter((contract) => contract.startsOn <= to)

  const errors = {
    vehicle: scope === 'one' && !unit && 'Elige el vehículo',
    from: !isValidISODate(from) && 'Elige una fecha',
    to:
      (!isValidISODate(to) && 'Elige una fecha') ||
      (to < from && 'Va antes del inicio') ||
      (candidates.length > 0 && targets.length === 0 && 'El contrato aún no había empezado'),
    amount: mode === 'custom' && amount === null && 'Escribe el valor',
  }
  const valid = !Object.values(errors).some(Boolean)
  const shown: Partial<typeof errors> = submitted ? errors : {}

  const amountFor = (contract: Contract): number => {
    if (mode === 'none') return 0
    return mode === 'sunday' ? weekdayAmount(rateAt(contract, from), 0) : (amount ?? 0)
  }
  const changed = (contract: Contract) =>
    withException(contract, {
      id: newId(),
      from,
      to,
      amount: amountFor(contract),
      reason: reason.trim() || null,
    })

  const after =
    valid && scope === 'one' && account
      ? summarizeFinance(changed(account.contract), account.payments, today)
      : null

  // «Como domingo» no cambia nada a quien paga lo mismo todos los días.
  const unchanged =
    mode === 'sunday'
      ? targets.filter((c) => weekdayAmount(rateAt(c, from), 0) === rateAt(c, from).amount).length
      : 0

  const save = (contracts: Contract[], title: string) => {
    const previous = targets
    const who =
      scope === 'one' ? unit?.vehicle.plate : plural(contracts.length, 'contrato', 'contratos')
    const when = from === to ? formatDate(from) : `${formatDate(from)} a ${formatDate(to)}`
    dispatch({ type: 'contracts/updated', contracts })
    toast.success(title, {
      description: `${who} · ${when}`,
      action: {
        label: 'Deshacer',
        onClick: () => dispatch({ type: 'contracts/updated', contracts: previous }),
      },
    })
    onDone()
  }

  const submit = (event: FormEvent) => {
    event.preventDefault()
    setSubmitted(true)
    if (!valid) return
    save(targets.map(changed), from === to ? 'Cuota del día cambiada' : 'Cuotas cambiadas')
  }

  return (
    <form onSubmit={submit} noValidate>
      <div className="space-y-4 p-5">
        {daily.length > 1 && (
          <SegmentedControl
            label="A quién se aplica"
            value={scope}
            onChange={setScope}
            options={[
              { value: 'one', label: 'Un vehículo' },
              { value: 'all', label: 'Toda la flota' },
            ]}
          />
        )}
        {scope === 'one' && (
          <Field label="Vehículo" error={shown.vehicle}>
            {(control) => (
              <VehiclePicker
                {...control}
                units={rented}
                value={selectedId}
                onChange={setSelectedId}
              />
            )}
          </Field>
        )}
        <div className="grid grid-cols-2 gap-3">
          <Field label="Desde" error={shown.from}>
            {(control) => (
              <Input
                {...control}
                type="date"
                value={from}
                onChange={(event) => {
                  const next = event.target.value
                  // Mientras sea un solo día, las dos fechas van juntas.
                  if (to === from || to < next) setTo(next)
                  setFrom(next)
                }}
                className="tabular-nums"
              />
            )}
          </Field>
          <Field label="Hasta" error={shown.to}>
            {(control) => (
              <Input
                {...control}
                type="date"
                value={to}
                min={from}
                onChange={(event) => setTo(event.target.value)}
                className="tabular-nums"
              />
            )}
          </Field>
        </div>

        {existing && account && (
          <div className="flex items-center justify-between gap-3 rounded-lg border border-line bg-canvas px-3 py-2.5 text-xs tabular-nums text-ink-secondary">
            <p>
              Ya tiene un cambio:{' '}
              <span className="text-ink">
                {existing.amount === 0 ? 'sin cuota' : formatMoney(existing.amount)}
                {existing.reason && ` · ${existing.reason}`}
              </span>
              <br />
              Tarifa normal: {formatMoney(regularAmount(account.contract, from))}
            </p>
            <Button
              size="sm"
              onClick={() =>
                save([withoutException(account.contract, existing.id)], 'Se cobra la tarifa normal')
              }
            >
              Quitar cambio
            </Button>
          </div>
        )}

        <SegmentedControl
          label="Qué se cobra"
          value={mode}
          onChange={setMode}
          options={[
            { value: 'none', label: 'Sin cuota' },
            { value: 'sunday', label: `Como ${formatWeekdayLong(0)}` },
            { value: 'custom', label: 'Otro valor' },
          ]}
        />
        {mode === 'custom' && (
          <Field label="Valor de cada día" error={shown.amount}>
            {(control) => (
              <NumberInput {...control} unit="money" value={amount} onChange={setAmount} />
            )}
          </Field>
        )}
        <Field label="Motivo (opcional)">
          {(control) => (
            <Input
              {...control}
              value={reason}
              maxLength={60}
              autoComplete="off"
              onChange={(event) => setReason(event.target.value)}
            />
          )}
        </Field>
      </div>
      <FormFooter submit="Guardar cambio">
        <p className="text-xs tabular-nums text-ink-secondary" aria-live="polite">
          {scope === 'all' ? (
            <>
              Cambia {plural(targets.length - unchanged, 'contrato', 'contratos')} de cuota diaria.{' '}
              {unchanged > 0
                ? `${plural(unchanged, 'cobra', 'cobran')} lo mismo los domingos que los demás días.`
                : 'Los semanales y mensuales siguen igual.'}
            </>
          ) : (
            valid &&
            account && (
              <>
                Cada día cobra{' '}
                <span className="text-ink">{formatMoney(amountFor(account.contract))}</span>.
                {after && after.balance !== account.finance.balance && (
                  <>
                    {' '}
                    El saldo de hoy pasa de {formatMoney(account.finance.balance)} a{' '}
                    <span className="text-ink">{formatMoney(after.balance)}</span>.
                  </>
                )}
              </>
            )
          )}
        </p>
      </FormFooter>
    </form>
  )
}
