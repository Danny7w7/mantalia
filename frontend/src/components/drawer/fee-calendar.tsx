import { Check, ChevronLeft, ChevronRight } from 'lucide-react'
import { useState } from 'react'
import { CurrencyText } from '@/components/fleet/currency-text'
import { Button } from '@/components/ui/button'
import {
  addDays,
  addMonths,
  endOfMonth,
  formatDate,
  formatMonthLong,
  formatWeekdayShort,
  startOfMonth,
  WEEKDAYS,
  weekdayOf,
} from '@/lib/dates'
import { coverageBetween, type CoveredCharge } from '@/lib/finance'
import { unitAccounts, type ContractAccount, type FleetUnit } from '@/lib/fleet'
import { formatMoney, formatMoneyCompact } from '@/lib/format'
import { exceptionAt } from '@/lib/rates'
import { cn } from '@/lib/utils'
import { useFleet } from '@/store/fleet-store'
import { useUi } from '@/store/ui-store'
import type { ISODate } from '@/types/fleet'

/** Hasta cuántos meses adelante se pueden preparar cambios. */
const MONTHS_AHEAD = 12

type DayState = 'covered' | 'partial' | 'owed' | 'upcoming'

const STATE: Record<DayState, { label: string; className: string }> = {
  covered: { label: 'Cubierta', className: 'border-active/25 bg-active/12' },
  partial: { label: 'Abono parcial', className: 'border-warning/25 bg-warning/12' },
  owed: { label: 'Sin pagar', className: 'border-danger/25 bg-danger/12' },
  upcoming: { label: 'Por vencer', className: 'border-line' },
}

function dayState({ date, amount, covered }: CoveredCharge, today: ISODate): DayState {
  if (covered >= amount) return 'covered'
  if (covered > 0) return 'partial'
  return date < today ? 'owed' : 'upcoming'
}

/** Cuánto vale cada día y si ya está pago. Tocar un día permite cambiarlo. */
export function FeeCalendar({ unit }: { unit: FleetUnit }) {
  const { today } = useFleet()
  const [month, setMonth] = useState(startOfMonth(today))
  const last = endOfMonth(month)
  const accounts = unitAccounts(unit)

  const starts = accounts.map((a) => a.contract.startsOn)
  const earliest = startOfMonth(starts.reduce((min, d) => (d < min ? d : min), today))
  const latest = addMonths(startOfMonth(today), MONTHS_AHEAD)

  const charges = new Map(
    accounts
      .flatMap(({ contract, finance }) => coverageBetween(contract, finance, month, last))
      .map((charge) => [charge.date, charge]),
  )
  const charged = [...charges.values()]
    .filter((c) => c.date <= today)
    .reduce((sum, c) => sum + c.amount, 0)
  const received = unit.payments
    .filter((p) => p.paidOn >= month && p.paidOn <= last)
    .reduce((sum, p) => sum + p.amount, 0)

  const blanks = WEEKDAYS.indexOf(weekdayOf(month))
  const dates = Array.from({ length: Number(last.slice(8)) }, (_, i) => addDays(month, i))

  return (
    <section aria-label="Calendario de cuotas" className="rounded-xl border border-line p-4">
      <div className="flex items-center justify-between gap-3">
        <h3 className="text-sm font-semibold text-ink first-letter:uppercase">
          {formatMonthLong(month)}
        </h3>
        <div className="flex gap-1">
          <Button
            variant="ghost"
            size="icon"
            aria-label="Mes anterior"
            disabled={month <= earliest}
            onClick={() => setMonth(addMonths(month, -1))}
          >
            <ChevronLeft />
          </Button>
          <Button
            variant="ghost"
            size="icon"
            aria-label="Mes siguiente"
            disabled={month >= latest}
            onClick={() => setMonth(addMonths(month, 1))}
          >
            <ChevronRight />
          </Button>
        </div>
      </div>
      <p className="mt-0.5 text-xs tabular-nums text-ink-secondary">
        {last > today ? 'Cuotas hasta hoy' : 'Cuotas'}{' '}
        <CurrencyText value={charged} className="text-ink" /> · Recibido{' '}
        <CurrencyText value={received} className="text-ink" />
      </p>

      <div className="mt-3 grid grid-cols-7 gap-1 text-center text-xs text-ink-secondary">
        {WEEKDAYS.map((day) => (
          <span key={day} className="pb-1 capitalize">
            {formatWeekdayShort(day)}
          </span>
        ))}
        {Array.from({ length: blanks }, (_, i) => (
          <span key={i} />
        ))}
        {dates.map((date) => (
          <Day
            key={date}
            date={date}
            unit={unit}
            charge={charges.get(date)}
            account={accounts.find(
              ({ contract: c }) =>
                c.startsOn <= date && (c.closedOn === null || date <= c.closedOn),
            )}
          />
        ))}
      </div>

      <ul className="mt-3 flex flex-wrap gap-x-4 gap-y-1.5 text-xs text-ink-secondary">
        {(['covered', 'partial', 'owed'] as const).map((state) => (
          <li key={state} className="flex items-center gap-1.5">
            <span
              className={cn('size-3 rounded border', STATE[state].className)}
              aria-hidden="true"
            />
            {STATE[state].label}
          </li>
        ))}
        <li className="flex items-center gap-1.5">
          <span className="size-1.5 rounded-full bg-cyan" aria-hidden="true" /> Valor cambiado
        </li>
      </ul>
    </section>
  )
}

interface DayProps {
  date: ISODate
  unit: FleetUnit
  charge: CoveredCharge | undefined
  /** El contrato que regía ese día. */
  account: ContractAccount | undefined
}

function Day({ date, unit, charge, account }: DayProps) {
  const { today } = useFleet()
  const { openModal } = useUi()
  const number = Number(date.slice(8))

  if (!account) {
    return <span className="flex h-14 justify-center pt-1.5 text-ink-muted">{number}</span>
  }

  const { contract, driver } = account
  const exception = exceptionAt(contract, date)
  const isDaily = contract.frequency === 'daily'
  const state = charge && dayState(charge, today)
  // Lo ya liquidado no se toca, y entre cuotas mensuales no hay nada que cambiar.
  const editable = contract.closedOn === null && (isDaily || charge !== undefined)
  const description = [
    formatDate(date),
    charge ? `cuota de ${formatMoney(charge.amount)}` : 'sin cuota',
    state && STATE[state].label.toLowerCase(),
    exception?.reason,
    driver?.name,
  ]
    .filter(Boolean)
    .join(', ')

  return (
    <button
      type="button"
      disabled={!editable}
      title={description}
      aria-label={editable ? `${description}. Cambiar` : description}
      aria-current={date === today ? 'date' : undefined}
      onClick={() => openModal({ kind: 'day-rate', vehicleId: unit.vehicle.id, date })}
      className={cn(
        'relative flex h-14 min-w-0 flex-col items-center justify-between rounded-lg border px-0.5 py-1.5 tabular-nums transition-colors',
        state ? STATE[state].className : 'border-transparent',
        editable && 'hover:border-line-strong',
        date === today && 'ring-1 ring-cyan',
      )}
    >
      <span className="flex items-center gap-0.5 text-xs leading-none text-ink">
        {state === 'covered' && <Check className="size-3 text-active" aria-hidden="true" />}
        {number}
      </span>
      <span className="whitespace-nowrap text-[11px] leading-none text-ink-secondary">
        {charge ? formatMoneyCompact(charge.amount).replace(/\s/g, '') : isDaily ? '—' : ''}
      </span>
      {exception && (
        <span
          className="absolute right-0.5 top-0.5 size-1.5 rounded-full bg-cyan"
          aria-hidden="true"
        />
      )}
    </button>
  )
}
