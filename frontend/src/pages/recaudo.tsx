import { Banknote, CalendarCheck, HandCoins, Info, TrendingDown } from 'lucide-react'
import { useMemo, useState } from 'react'
import { BarSeries } from '@/components/charts/bar-series'
import { Compliance, DebtValue, NoDebt } from '@/components/dashboard/kpi-strip'
import { CurrencyText } from '@/components/fleet/currency-text'
import { DataTable } from '@/components/fleet/data-table'
import { EmptyState } from '@/components/fleet/empty-state'
import { KpiCard } from '@/components/fleet/kpi-card'
import { NoResults } from '@/components/fleet/no-results'
import { Panel } from '@/components/fleet/panel'
import { SegmentedControl } from '@/components/fleet/segmented-control'
import { AccountPill, PlateButton } from '@/components/fleet/unit-cells'
import { Button } from '@/components/ui/button'
import { paymentMethodLabel, paymentNote } from '@/lib/catalog'
import {
  addDays,
  addMonths,
  formatDate,
  formatDayMonth,
  formatMonthLong,
  formatMonthShort,
  startOfMonth,
} from '@/lib/dates'
import {
  fleetKpis,
  overdueAccounts,
  unitAccounts,
  unitMatchesQuery,
  type FleetUnit,
} from '@/lib/fleet'
import { plural } from '@/lib/format'
import { useFleet } from '@/store/fleet-store'
import { useUi } from '@/store/ui-store'
import type { PaymentRecord } from '@/types/fleet'

type Range = '14' | '30' | 'year'

function CollectionChart() {
  const { data, today } = useFleet()
  const [range, setRange] = useState<Range>('14')

  const { series, average } = useMemo(() => {
    const totals = new Map<string, number>()
    for (const { paidOn, amount } of data.payments) {
      const key = range === 'year' ? startOfMonth(paidOn) : paidOn
      totals.set(key, (totals.get(key) ?? 0) + amount)
    }
    const length = range === 'year' ? 12 : Number(range)
    const series = Array.from({ length }, (_, i) => {
      if (range === 'year') {
        const month = addMonths(startOfMonth(today), i - length + 1)
        return {
          key: month,
          label: formatMonthShort(month),
          title: formatMonthLong(month),
          value: totals.get(month) ?? 0,
        }
      }
      const date = addDays(today, i - length + 1)
      return {
        key: date,
        label: formatDayMonth(date),
        title: formatDate(date),
        value: totals.get(date) ?? 0,
      }
    })
    const total = series.reduce((sum, d) => sum + d.value, 0)
    return { series, average: total / series.length }
  }, [data.payments, range, today])
  const yearly = range === 'year'

  return (
    <Panel
      title={yearly ? 'Recaudo por mes' : 'Recaudo por día'}
      description={
        yearly
          ? 'Últimos 12 meses; el actual va hasta hoy'
          : 'Lo recibido en cada fecha, sin importar qué cuota cubre'
      }
      actions={
        <SegmentedControl
          label="Periodo de la gráfica"
          size="sm"
          value={range}
          onChange={setRange}
          options={[
            { value: '14', label: '14 días' },
            { value: '30', label: '30 días' },
            { value: 'year', label: '12 meses' },
          ]}
        />
      }
    >
      <BarSeries
        data={series}
        measure={yearly ? 'Recaudo por mes' : 'Recaudo por día'}
        reference={{ label: yearly ? 'Promedio mensual' : 'Promedio diario', value: average }}
      />
    </Panel>
  )
}

function Debtors({ units }: { units: FleetUnit[] }) {
  const { openDrawer, openModal } = useUi()
  const debtors = overdueAccounts(units)
  return (
    <Panel title="Cartera en mora" description={plural(debtors.length, 'conductor', 'conductores')}>
      {debtors.length > 0 ? (
        <ul>
          {debtors.map(({ unit, account: { contract, driver, finance } }) => (
            <li
              key={contract.id}
              onClick={() => openDrawer(unit.vehicle.id, 'finance')}
              className="cursor-pointer border-t border-line px-5 py-3 transition-colors hover:bg-elevated"
            >
              <div className="flex flex-wrap items-center justify-between gap-x-3 gap-y-2">
                <PlateButton unit={unit} />
                <AccountPill finance={finance} />
              </div>
              <div className="mt-2 flex items-end justify-between gap-3">
                <div className="min-w-0">
                  <p className="truncate text-xs text-ink-secondary">
                    {driver?.name}
                    {contract.closedOn && ' · contrato cerrado'}
                  </p>
                  <CurrencyText
                    value={finance.overdueAmount}
                    tone="danger"
                    mono
                    className="text-base font-semibold"
                  />
                </div>
                <Button
                  size="sm"
                  aria-label={`Cobrar a ${driver?.name ?? unit.vehicle.plate}`}
                  onClick={(event) => {
                    event.stopPropagation()
                    openModal({
                      kind: 'payment',
                      vehicleId: unit.vehicle.id,
                      contractId: contract.id,
                    })
                  }}
                >
                  <Banknote /> Cobrar
                </Button>
              </div>
            </li>
          ))}
        </ul>
      ) : units.some((u) => unitAccounts(u).length > 0) ? (
        <EmptyState tone="positive" title="Nadie está en mora" />
      ) : (
        <EmptyState
          icon={Info}
          title="Sin cuotas definidas"
          description="La mora se calcula comparando los pagos con la cuota de cada contrato."
        />
      )}
    </Panel>
  )
}

const methodLabel = (payment: PaymentRecord) =>
  [payment.isDeposit && 'Depósito', paymentMethodLabel(payment)].filter(Boolean).join(' · ')

interface PaymentRow {
  payment: PaymentRecord
  unit: FleetUnit
}

function PaymentHistory({ units }: { units: FleetUnit[] }) {
  const { data } = useFleet()
  const { openDrawer } = useUi()
  // Quien pagó, que no siempre es quien hoy tiene el vehículo.
  const drivers = new Map(data.drivers.map((d) => [d.id, d.name]))
  const rows = useMemo(
    () =>
      units
        .flatMap((unit) => unit.payments.map((payment): PaymentRow => ({ payment, unit })))
        .sort((a, b) => b.payment.paidOn.localeCompare(a.payment.paidOn)),
    [units],
  )
  return (
    <Panel title="Historial de pagos" description={plural(rows.length, 'registro', 'registros')}>
      {rows.length === 0 ? (
        <EmptyState title="Aún no hay pagos registrados" />
      ) : (
        <DataTable
          rows={rows}
          rowKey={(row) => row.payment.id}
          onRowClick={(row) => openDrawer(row.unit.vehicle.id, 'finance')}
          columns={[
            {
              header: 'Fecha',
              sort: ({ payment }) => payment.paidOn,
              cell: ({ payment }) => (
                <span className="whitespace-nowrap">{formatDate(payment.paidOn)}</span>
              ),
            },
            {
              header: 'Vehículo',
              sort: ({ unit }) => unit.vehicle.plate,
              cell: ({ unit }) => <PlateButton unit={unit} />,
            },
            {
              header: 'Conductor',
              sort: ({ payment }) => drivers.get(payment.driverId ?? ''),
              cell: ({ payment }) => drivers.get(payment.driverId ?? '') ?? '—',
            },
            {
              header: 'Medio',
              sort: ({ payment }) => methodLabel(payment),
              cell: ({ payment }) => methodLabel(payment) || '—',
            },
            {
              header: 'Referencia o nota',
              sort: ({ payment }) => payment.reference || paymentNote(payment),
              cell: ({ payment }) => (
                <div className="max-w-64 text-xs text-ink-secondary">
                  {payment.reference && <p className="font-mono">{payment.reference}</p>}
                  {paymentNote(payment) && <p className="text-ink">{paymentNote(payment)}</p>}
                  {!payment.reference && !paymentNote(payment) && '—'}
                </div>
              ),
            },
            {
              header: 'Valor',
              sort: ({ payment }) => payment.amount,
              align: 'right',
              cell: ({ payment }) => <CurrencyText value={payment.amount} mono />,
            },
          ]}
          card={({ payment, unit }) => (
            <div className="flex items-center justify-between gap-3">
              <div className="min-w-0">
                <PlateButton unit={unit} />
                <p className="mt-1 truncate text-xs text-ink-secondary">
                  {[formatDate(payment.paidOn), methodLabel(payment)].filter(Boolean).join(' · ')}
                </p>
                {paymentNote(payment) && (
                  <p className="mt-0.5 text-xs text-ink">{paymentNote(payment)}</p>
                )}
              </div>
              <CurrencyText value={payment.amount} mono className="text-sm font-medium" />
            </div>
          )}
        />
      )}
    </Panel>
  )
}

export default function Recaudo() {
  const { units, today } = useFleet()
  const { query } = useUi()
  const kpis = fleetKpis(units, today)
  const found = units.filter((unit) => unitMatchesQuery(unit, query))

  return (
    <div className="space-y-5">
      <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 xl:grid-cols-4">
        {(['today', 'month'] as const).map((period) => {
          return (
            <KpiCard
              key={period}
              label={period === 'today' ? 'Recaudo del día' : 'Recaudo del mes'}
              icon={HandCoins}
              value={<CurrencyText value={kpis[period].collected} />}
            >
              <Compliance collection={kpis[period]} />
            </KpiCard>
          )
        })}
        <KpiCard
          label="Por cobrar hoy"
          icon={CalendarCheck}
          value={kpis.contracts === 0 ? '—' : <CurrencyText value={kpis.dueTodayAmount} />}
        >
          {kpis.dueTodayCount > 0 ? (
            `${plural(kpis.dueTodayCount, 'cuota', 'cuotas')} de hoy sin registrar`
          ) : kpis.contracts === 0 ? (
            'Sin cuotas definidas no se puede calcular'
          ) : kpis.today.expected === 0 ? (
            'Sin cuotas programadas para hoy'
          ) : (
            <span className="text-active">Todas las cuotas de hoy están cubiertas</span>
          )}
        </KpiCard>
        <KpiCard label="Saldo en mora" icon={TrendingDown} value={<DebtValue kpis={kpis} />}>
          {kpis.overdueDrivers > 0 ? (
            plural(kpis.overdueDrivers, 'conductor en mora', 'conductores en mora')
          ) : (
            <NoDebt kpis={kpis} />
          )}
        </KpiCard>
      </div>
      <div className="grid grid-cols-1 items-start gap-5 lg:grid-cols-12">
        <div className="min-w-0 space-y-5 lg:col-span-8">
          <CollectionChart />
          {found.length === 0 ? (
            <div className="rounded-xl border border-line bg-surface">
              <NoResults />
            </div>
          ) : (
            <PaymentHistory units={found} />
          )}
        </div>
        <div className="min-w-0 lg:col-span-4">
          <Debtors units={found} />
        </div>
      </div>
    </div>
  )
}
