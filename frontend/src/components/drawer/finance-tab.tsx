import { Fuel, Plus, Receipt, UserPlus } from 'lucide-react'
import { useState, type ReactNode } from 'react'
import { DetailList, SectionTitle } from '@/components/drawer/detail-list'
import { FeeCalendar } from '@/components/drawer/fee-calendar'
import { CurrencyText } from '@/components/fleet/currency-text'
import { EmptyState } from '@/components/fleet/empty-state'
import { Meter } from '@/components/fleet/meter'
import { StatusPill } from '@/components/fleet/status-pill'
import { FinancePill } from '@/components/fleet/unit-cells'
import { Button } from '@/components/ui/button'
import { CONTRACT_LABEL, paymentMethodLabel, paymentNote } from '@/lib/catalog'
import { formatDate } from '@/lib/dates'
import { extraChargeCoverage, type CoveredExtraCharge } from '@/lib/finance'
import { openAccount, type ContractAccount, type FleetUnit } from '@/lib/fleet'
import { formatDistance, formatMoney, formatNumber, formatPercent } from '@/lib/format'
import { describeRate, rateAt } from '@/lib/rates'
import { useFleet } from '@/store/fleet-store'
import { useUi } from '@/store/ui-store'
import type { ISODate, StatusTone } from '@/types/fleet'

const PAGE = 8

export function FinanceTab({ unit }: { unit: FleetUnit }) {
  const { data } = useFleet()
  const { openModal } = useUi()
  const { payments, outlays, closed, vehicle } = unit
  const account = openAccount(unit)
  const drivers = new Map(data.drivers.map((d) => [d.id, d.name]))

  return (
    <div className="space-y-5">
      {account ? (
        <ContractSummary unit={unit} account={account} />
      ) : (
        <NoContract
          unit={unit}
          onAssign={() => openModal({ kind: 'contract', vehicleId: vehicle.id })}
        />
      )}
      {(account || closed.length > 0) && <FeeCalendar unit={unit} />}
      {account && <ExtraChargesSection account={account} />}
      {account && <ContractDetails unit={unit} account={account} />}
      {closed.length > 0 && (
        <div>
          <SectionTitle>Contratos anteriores</SectionTitle>
          <ul className="mt-2 space-y-3">
            {closed.map((past) => (
              <PastContract key={past.contract.id} account={past} />
            ))}
          </ul>
        </div>
      )}
      <Result unit={unit} />
      <div>
        <SectionTitle>Pagos</SectionTitle>
        <Entries
          empty="Aún no hay pagos registrados"
          more="Ver más pagos"
          entries={payments.map((payment) => ({
            id: payment.id,
            title: formatDate(payment.paidOn),
            detail: [
              payment.isDeposit && 'Depósito',
              // Con un solo conductor en toda la historia, el nombre sobra.
              closed.length > 0 && payment.driverId && drivers.get(payment.driverId),
              paymentMethodLabel(payment),
              payment.reference,
              payment.odometer && formatDistance(payment.odometer, unit.vehicle.distanceUnit),
            ],
            note: paymentNote(payment) || undefined,
            amount: payment.amount,
            onOpen: () => openModal({ kind: 'payment-detail', paymentId: payment.id }),
          }))}
        />
      </div>
      <div>
        <SectionTitle>Documentos y otros gastos</SectionTitle>
        <div className="mt-2 grid grid-cols-2 gap-2">
          <Button onClick={() => openModal({ kind: 'expense', vehicleId: vehicle.id })}>
            <Receipt /> Gasto
          </Button>
          <Button onClick={() => openModal({ kind: 'refuel', vehicleId: vehicle.id })}>
            <Fuel /> Repostaje
          </Button>
        </div>
        <Entries
          empty="Aún no hay gastos registrados"
          more="Ver más gastos"
          entries={outlays.map(({ id, kind, name, on, detail, note, amount }) => ({
            id,
            title: name,
            detail: [formatDate(on), ...detail],
            note: note ?? undefined,
            amount,
            onOpen:
              kind === 'expense'
                ? () => openModal({ kind, vehicleId: vehicle.id, expenseId: id })
                : kind === 'refuel'
                  ? () => openModal({ kind, vehicleId: vehicle.id, refuelId: id })
                  : undefined,
          }))}
        />
      </div>
    </div>
  )
}

interface AccountProps {
  unit: FleetUnit
  account: ContractAccount
}

/** Cuánto debe, cómo va y cuánto paga. */
function ContractSummary({ unit, account: { contract, finance } }: AccountProps) {
  const { today } = useFleet()
  const { openModal } = useUi()
  const { id: vehicleId } = unit.vehicle
  const upcoming = contract.rates.find((rate) => rate.from > today)
  return (
    <>
      <div className="rounded-xl border border-line bg-canvas p-4">
        <div className="flex items-start justify-between gap-3">
          <div>
            <p className="text-xs text-ink-secondary">
              {finance.credit > 0 ? 'Saldo a favor' : 'Saldo pendiente'}
            </p>
            <CurrencyText
              mono
              value={finance.credit > 0 ? finance.credit : finance.balance}
              tone={finance.overdueAmount > 0 ? 'danger' : undefined}
              className="mt-1 block text-2xl font-semibold"
            />
          </div>
          <FinancePill unit={unit} />
        </div>
        {finance.extraBalance > 0 && finance.feesBalance > 0 ? (
          <p className="mt-2 text-xs tabular-nums text-ink-secondary">
            <CurrencyText value={finance.feesBalance} className="text-ink" /> en cuotas y{' '}
            <CurrencyText value={finance.extraBalance} className="text-ink" /> en cobros adicionales
          </p>
        ) : finance.extraBalance > 0 ? (
          <p className="mt-2 text-xs text-ink-secondary">Corresponde a cobros adicionales</p>
        ) : (
          finance.overdueAmount > 0 &&
          finance.dueToday > 0 && (
            <p className="mt-2 text-xs text-ink-secondary">
              <CurrencyText value={finance.overdueAmount} className="text-ink" /> en mora y{' '}
              <CurrencyText value={finance.dueToday} className="text-ink" /> de la cuota de hoy
            </p>
          )
        )}
        <Button
          variant="primary"
          className="mt-4 h-10 w-full"
          onClick={() => openModal({ kind: 'payment', vehicleId })}
        >
          <Plus /> Registrar pago
        </Button>
      </div>

      {contract.kind === 'rent_to_own' && (
        <div>
          <div className="mb-2 flex items-baseline justify-between text-xs tabular-nums text-ink-secondary">
            <span>
              Cuota{' '}
              <span className="font-medium text-ink">{formatNumber(finance.installmentsPaid)}</span>{' '}
              de {formatNumber(contract.totalInstallments)} para liberar el vehículo
            </span>
            <span>{formatPercent(finance.installmentsPaid / contract.totalInstallments)}</span>
          </div>
          <Meter
            value={finance.installmentsPaid / contract.totalInstallments}
            label="Avance de la liberación"
          />
        </div>
      )}

      <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-line p-4">
        <div className="min-w-0 tabular-nums">
          <p className="text-xs text-ink-secondary">Tarifa</p>
          <p className="mt-0.5 text-sm font-medium text-ink">
            {describeRate(rateAt(contract, today), contract.frequency)}
          </p>
          {upcoming && (
            <p className="mt-0.5 text-xs text-ink-secondary">
              Desde el {formatDate(upcoming.from)}: {describeRate(upcoming, contract.frequency)}
            </p>
          )}
        </div>
        <div className="flex gap-2">
          <Button size="sm" onClick={() => openModal({ kind: 'rate', vehicleId })}>
            Cambiar tarifa
          </Button>
          <Button size="sm" onClick={() => openModal({ kind: 'day-rate', vehicleId })}>
            Cambiar unos días
          </Button>
        </div>
      </div>
    </>
  )
}

function chargeStatus(charge: CoveredExtraCharge, today: ISODate): { label: string; tone: StatusTone } {
  if (charge.date > today) return { label: 'Programado', tone: 'idle' }
  if (charge.covered >= charge.amount) return { label: 'Cubierto', tone: 'active' }
  if (charge.covered > 0) return { label: `Abonado ${formatMoney(charge.covered)}`, tone: 'warning' }
  return { label: 'Pendiente', tone: 'danger' }
}

function ExtraChargeList({ account }: { account: ContractAccount }) {
  const { today } = useFleet()
  const { openModal } = useUi()
  const charges = extraChargeCoverage(account.contract, account.finance, today).toReversed()
  if (charges.length === 0) return null
  return (
    <ul className="divide-y divide-line">
      {charges.map((charge) => {
        const status = chargeStatus(charge, today)
        return (
          <li key={charge.id} className="flex items-center justify-between gap-3 py-2.5">
            <div className="min-w-0">
              <button
                type="button"
                onClick={() =>
                  openModal({
                    kind: 'extra-charge',
                    contractId: account.contract.id,
                    chargeId: charge.id,
                  })
                }
                className="rounded text-left text-sm text-ink underline-offset-4 hover:underline"
              >
                {charge.reason}
              </button>
              <div className="mt-1 flex flex-wrap items-center gap-2 text-xs tabular-nums text-ink-secondary">
                <span>{formatDate(charge.date)}</span>
                <StatusPill tone={status.tone}>{status.label}</StatusPill>
              </div>
            </div>
            <CurrencyText value={charge.amount} mono className="shrink-0 text-sm text-ink" />
          </li>
        )
      })}
    </ul>
  )
}

function ExtraChargesSection({ account }: { account: ContractAccount }) {
  const { openModal } = useUi()
  const hasCharges = (account.contract.charges?.length ?? 0) > 0
  return (
    <div>
      <SectionTitle
        action={
          <Button
            size="sm"
            onClick={() => openModal({ kind: 'extra-charge', contractId: account.contract.id })}
          >
            <Plus /> Cobro adicional
          </Button>
        }
      >
        Cobros adicionales
      </SectionTitle>
      {hasCharges ? (
        <div className="mt-1">
          <ExtraChargeList account={account} />
        </div>
      ) : (
        <p className="mt-2 text-xs text-ink-secondary">
          Sin cobros adicionales registrados (daños, patios, multas).
        </p>
      )}
    </div>
  )
}

function ContractDetails({ unit, account: { contract, driver, finance } }: AccountProps) {
  const { openModal } = useUi()
  const items: [string, ReactNode][] = [
    ['Conductor', driver?.name ?? 'Sin registrar'],
    ['Modalidad', CONTRACT_LABEL[contract.kind]],
    ['Primera cuota', formatDate(contract.startsOn)],
  ]
  if (contract.kind === 'lease') {
    items.push(['Termina', contract.endsOn ? formatDate(contract.endsOn) : 'Sin fecha'])
  }
  items.push([
    'Depósito',
    <span className="inline-flex flex-wrap items-center justify-end gap-x-2 gap-y-0.5 tabular-nums">
      <span>
        {finance.depositTarget !== null ? (
          <>
            <CurrencyText value={finance.deposit} /> de{' '}
            <CurrencyText value={finance.depositTarget} />
            {finance.depositRemaining > 0 ? (
              <span className="text-ink-secondary">
                {' '}
                (faltan <CurrencyText value={finance.depositRemaining} />)
              </span>
            ) : (
              <span className="text-active"> (completo)</span>
            )}
          </>
        ) : finance.deposit > 0 ? (
          <CurrencyText value={finance.deposit} />
        ) : (
          <span className="text-ink-secondary">Sin definir</span>
        )}
      </span>
      <button
        type="button"
        onClick={() => openModal({ kind: 'deposit-target', contractId: contract.id })}
        className="text-xs text-cyan underline-offset-4 hover:underline"
      >
        {finance.depositTarget !== null ? 'Editar' : 'Definir'}
      </button>
    </span>,
  ])
  items.push([
    finance.overdueAmount > 0 ? 'Debe desde' : 'Próxima cuota',
    finance.nextDueOn ? formatDate(finance.nextDueOn) : 'Cuotas completas',
  ])
  return (
    <div>
      <SectionTitle
        action={
          <Button
            size="sm"
            variant="ghost"
            onClick={() => openModal({ kind: 'contract-close', vehicleId: unit.vehicle.id })}
          >
            Cerrar contrato
          </Button>
        }
      >
        Contrato
      </SectionTitle>
      <div className="mt-2">
        <DetailList items={items} />
      </div>
    </div>
  )
}

function PastContract({ account: { contract, driver, finance } }: { account: ContractAccount }) {
  const { openModal } = useUi()
  // Una tarifa programada para después del cierre nunca llegó a regir.
  const last = rateAt(contract, contract.closedOn ?? contract.startsOn)
  return (
    <li className="rounded-xl border border-line p-4">
      <div className="flex items-start justify-between gap-3">
        <div className="min-w-0 tabular-nums">
          <p className="text-sm font-medium text-ink">{driver?.name ?? 'Sin registrar'}</p>
          <p className="mt-0.5 text-xs text-ink-secondary">
            {formatDate(contract.startsOn)} a {contract.closedOn && formatDate(contract.closedOn)}
          </p>
        </div>
        <StatusPill tone={finance.balance > 0 ? 'danger' : 'idle'}>
          {finance.balance > 0 ? `Debe ${formatMoney(finance.balance)}` : 'Sin deuda'}
        </StatusPill>
      </div>
      <p className="mt-2 text-xs tabular-nums text-ink-secondary">
        {describeRate(last, contract.frequency)}
        <br />
        Cuotas <CurrencyText value={finance.feesCharged} className="text-ink" />
        {finance.extraCharged > 0 && (
          <>
            {' '}
            · Cobros adicionales <CurrencyText value={finance.extraCharged} className="text-ink" />
          </>
        )}{' '}
        · Pagado <CurrencyText value={finance.totalPaid} className="text-ink" />
        {finance.deposit > 0 && (
          <>
            {' '}
            · Depósito <CurrencyText value={finance.deposit} className="text-ink" />
          </>
        )}
        {finance.credit > 0 && (
          <>
            {' '}
            · A favor <CurrencyText value={finance.credit} className="text-ink" />
          </>
        )}
      </p>
      {(contract.charges?.length ?? 0) > 0 && (
        <div className="mt-2 border-t border-line pt-1">
          <ExtraChargeList account={{ contract, driver, payments: [], finance }} />
        </div>
      )}
      <div className="mt-3 flex flex-wrap gap-2">
        {finance.balance > 0 && (
          <Button
            size="sm"
            onClick={() =>
              openModal({
                kind: 'payment',
                vehicleId: contract.vehicleId,
                contractId: contract.id,
              })
            }
          >
            Registrar pago
          </Button>
        )}
        <Button
          size="sm"
          variant="ghost"
          onClick={() => openModal({ kind: 'extra-charge', contractId: contract.id })}
        >
          <Plus /> Cobro adicional
        </Button>
      </div>
    </li>
  )
}

/** Sin contrato no hay cuota, así que tampoco saldo ni mora. */
function NoContract({ unit, onAssign }: { unit: FleetUnit; onAssign: () => void }) {
  return (
    <div className="rounded-xl border border-line bg-canvas p-4">
      <p className="text-sm font-medium text-ink">
        {unit.driver ? `${unit.driver.name} no tiene cuota definida` : 'Sin conductor asignado'}
      </p>
      <p className="mt-1 text-xs text-ink-secondary">
        Define quién lo maneja y cuánto paga para calcular el saldo y la mora.
      </p>
      <Button variant="primary" className="mt-4 h-10 w-full" onClick={onAssign}>
        <UserPlus /> Asignar conductor y tarifa
      </Button>
    </div>
  )
}

function Result({ unit: { result } }: { unit: FleetUnit }) {
  return (
    <div>
      <SectionTitle>Resultado con todo lo registrado</SectionTitle>
      <div className="mt-2">
        <DetailList
          items={[
            ['Ingresos', <CurrencyText value={result.income} />],
            ['Mantenimiento', <CurrencyText value={-result.maintenance} />],
            ['Documentos y otros gastos', <CurrencyText value={-result.outlays} />],
            [
              'Resultado',
              <CurrencyText
                value={result.net}
                mono
                tone={result.net < 0 ? 'danger' : undefined}
                className="text-base font-semibold"
              />,
            ],
          ]}
        />
      </div>
    </div>
  )
}

interface Entry {
  id: string
  title: string
  /** Se unen con un punto; los vacíos se omiten. */
  detail: (string | number | false | null | undefined)[]
  note?: string
  amount: number
  /** Para verlo completo y corregirlo. */
  onOpen?: () => void
}

function Entries({ entries, empty, more }: { entries: Entry[]; empty: string; more: string }) {
  const [limit, setLimit] = useState(PAGE)
  if (entries.length === 0) return <EmptyState title={empty} className="py-6" />
  return (
    <>
      <ul className="divide-y divide-line">
        {entries.slice(0, limit).map((entry) => (
          <li key={entry.id} className="flex items-center justify-between gap-3 py-2.5">
            <div className="min-w-0">
              {entry.onOpen ? (
                <button
                  type="button"
                  onClick={entry.onOpen}
                  className="rounded text-left text-sm tabular-nums text-ink underline-offset-4 hover:underline"
                >
                  {entry.title}
                </button>
              ) : (
                <p className="text-sm tabular-nums text-ink">{entry.title}</p>
              )}
              <p className="text-xs tabular-nums text-ink-secondary">
                {entry.detail.filter(Boolean).join(' · ')}
              </p>
              {entry.note && <p className="mt-0.5 text-xs text-ink">{entry.note}</p>}
            </div>
            <CurrencyText value={entry.amount} mono className="shrink-0 text-sm text-ink" />
          </li>
        ))}
      </ul>
      {entries.length > limit && (
        <Button variant="ghost" className="mt-2 w-full" onClick={() => setLimit(limit + 20)}>
          {more}
        </Button>
      )}
    </>
  )
}
