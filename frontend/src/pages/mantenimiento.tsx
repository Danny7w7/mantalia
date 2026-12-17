import { useMemo, useState } from 'react'
import { BarSeries } from '@/components/charts/bar-series'
import { CurrencyText } from '@/components/fleet/currency-text'
import { DataTable } from '@/components/fleet/data-table'
import { EmptyState } from '@/components/fleet/empty-state'
import { FilterChips } from '@/components/fleet/filter-chips'
import { Meter } from '@/components/fleet/meter'
import { NoResults } from '@/components/fleet/no-results'
import { Panel } from '@/components/fleet/panel'
import { StatusPill } from '@/components/fleet/status-pill'
import { planRemaining, PlateButton } from '@/components/fleet/unit-cells'
import { Button } from '@/components/ui/button'
import { serviceLabel } from '@/lib/catalog'
import {
  addMonths,
  formatDate,
  formatMonthLong,
  formatMonthShort,
  formatRelativeDays,
  startOfMonth,
} from '@/lib/dates'
import { serviceVisits, unitMatchesQuery, type FleetUnit, type ServiceVisit } from '@/lib/fleet'
import { formatDistance, plural } from '@/lib/format'
import { URGENCY } from '@/lib/sort'
import { fulfilModal, type PlanStatus } from '@/lib/upkeep'
import { useFleet } from '@/store/fleet-store'
import { useUi } from '@/store/ui-store'

type Filter = 'pending' | 'all'

interface PlanRow {
  unit: FleetUnit
  status: PlanStatus
}

const PLAN_LABEL = { danger: 'Vencido', warning: 'Cercano', active: 'Al día', idle: '' }

function PlanPill({ status }: { status: PlanStatus }) {
  return <StatusPill tone={status.tone}>{PLAN_LABEL[status.tone]}</StatusPill>
}

function Schedule({ units }: { units: FleetUnit[] }) {
  const { openDrawer, openModal } = useUi()
  const [filter, setFilter] = useState<Filter>('pending')
  const all = units
    .flatMap((unit) => unit.plans.map((status): PlanRow => ({ unit, status })))
    .sort((a, b) => a.status.daysLeft - b.status.daysLeft)
  const pending = all.filter(({ status }) => status.tone !== 'active')
  const rows = filter === 'pending' ? pending : all

  const register = ({ unit, status }: PlanRow) => (
    <Button
      size="sm"
      aria-label={`Registrar ${serviceLabel(status.plan)} de ${unit.vehicle.plate}`}
      onClick={(event) => {
        event.stopPropagation()
        openModal(fulfilModal(status.plan))
      }}
    >
      Registrar
    </Button>
  )

  return (
    <Panel
      title="Recordatorios"
      description="La fecha se estima con el recorrido diario de cada vehículo"
      actions={
        <FilterChips
          label="Filtrar recordatorios"
          value={filter}
          onChange={setFilter}
          options={[
            { value: 'pending', label: 'Pendientes', count: pending.length },
            { value: 'all', label: 'Todos', count: all.length },
          ]}
        />
      }
    >
      {rows.length === 0 ? (
        <EmptyState tone="positive" title="Ningún recordatorio vencido ni cercano" />
      ) : (
        <DataTable
          filter={filter}
          rows={rows}
          rowKey={(row) => row.status.plan.id}
          onRowClick={(row) => openDrawer(row.unit.vehicle.id, 'maintenance')}
          columns={[
            {
              header: 'Vehículo',
              sort: ({ unit }) => unit.vehicle.plate,
              cell: ({ unit }) => <PlateButton unit={unit} tab="maintenance" />,
            },
            {
              header: 'Qué toca',
              sort: ({ status }) => serviceLabel(status.plan),
              cell: ({ status }) => serviceLabel(status.plan),
            },
            {
              header: 'Estado',
              sort: ({ status }) => URGENCY[status.tone],
              cell: ({ status }) => <PlanPill status={status} />,
            },
            {
              header: 'Uso del intervalo',
              sort: ({ status }) => status.progress,
              cell: ({ status }) => (
                <div className="w-32">
                  <p className="mb-1.5 whitespace-nowrap text-xs text-ink-secondary">
                    {planRemaining(status)}
                  </p>
                  <Meter value={status.progress} tone={status.tone} label="Uso del intervalo" />
                </div>
              ),
            },
            {
              header: 'Fecha estimada',
              sort: ({ status }) => status.dueOn,
              cell: ({ status }) => (
                <>
                  <p className="whitespace-nowrap">{formatDate(status.dueOn)}</p>
                  <p className="text-xs text-ink-secondary">
                    {formatRelativeDays(status.daysLeft)}
                  </p>
                </>
              ),
            },
            { header: 'Acciones', align: 'right', cell: register },
          ]}
          card={(row) => (
            <>
              <div className="flex items-center justify-between gap-3">
                <PlateButton unit={row.unit} tab="maintenance" />
                <PlanPill status={row.status} />
              </div>
              <div className="mt-2 flex items-end justify-between gap-3">
                <div>
                  <p className="text-sm font-medium">{serviceLabel(row.status.plan)}</p>
                  <p className="text-xs text-ink-secondary">
                    {planRemaining(row.status)} · {formatDate(row.status.dueOn)}
                  </p>
                </div>
                {register(row)}
              </div>
            </>
          )}
        />
      )}
    </Panel>
  )
}

function CostChart() {
  const { data, today } = useFleet()
  const series = useMemo(() => {
    const byMonth = new Map<string, number>()
    for (const log of data.maintenanceLogs) {
      const month = startOfMonth(log.performedOn)
      byMonth.set(month, (byMonth.get(month) ?? 0) + log.cost)
    }
    return Array.from({ length: 6 }, (_, i) => {
      const month = addMonths(startOfMonth(today), i - 5)
      return {
        key: month,
        label: formatMonthShort(month),
        title: formatMonthLong(month),
        value: byMonth.get(month) ?? 0,
      }
    })
  }, [data.maintenanceLogs, today])
  return (
    <Panel title="Costo por mes" description="Últimos 6 meses; el actual va hasta hoy">
      <BarSeries data={series} measure="Costo de mantenimiento por mes" />
    </Panel>
  )
}

interface VisitRow {
  unit: FleetUnit
  visit: ServiceVisit
}

const visitLabel = ({ items }: ServiceVisit) => items.map(serviceLabel).join(', ')

function History({ units }: { units: FleetUnit[] }) {
  const { openModal } = useUi()
  const rows = units
    .flatMap((unit) =>
      serviceVisits(unit.logs).map((visit): VisitRow => ({
        unit,
        visit,
      })),
    )
    .sort((a, b) => b.visit.performedOn.localeCompare(a.visit.performedOn))
  return (
    <Panel title="Servicios realizados" description={plural(rows.length, 'registro', 'registros')}>
      {rows.length === 0 ? (
        <EmptyState title="Aún no hay servicios registrados" />
      ) : (
        <DataTable
          rows={rows}
          rowKey={(row) => row.visit.id}
          onRowClick={({ unit, visit }) =>
            openModal({ kind: 'visit', vehicleId: unit.vehicle.id, visitId: visit.id })
          }
          columns={[
            {
              header: 'Fecha',
              sort: ({ visit }) => visit.performedOn,
              cell: ({ visit }) => (
                <span className="whitespace-nowrap">{formatDate(visit.performedOn)}</span>
              ),
            },
            {
              header: 'Vehículo',
              sort: ({ unit }) => unit.vehicle.plate,
              cell: ({ unit }) => <PlateButton unit={unit} tab="maintenance" />,
            },
            {
              header: 'Servicio',
              sort: ({ visit }) => visitLabel(visit),
              cell: ({ visit }) => (
                <>
                  {/* Sin acción propia: el clic llega a la fila. Está para el teclado. */}
                  <button type="button" className="rounded text-left">
                    {visitLabel(visit)}
                  </button>
                  {visit.workshop && <p className="text-xs text-ink-secondary">{visit.workshop}</p>}
                </>
              ),
            },
            {
              header: 'Odómetro',
              sort: ({ visit }) => visit.odometer,
              align: 'right',
              cell: ({ unit, visit }) => (
                <span className="whitespace-nowrap">
                  {formatDistance(visit.odometer, unit.vehicle.distanceUnit)}
                </span>
              ),
            },
            {
              header: 'Costo',
              sort: ({ visit }) => visit.cost,
              align: 'right',
              cell: ({ visit }) => <CurrencyText value={visit.cost} mono />,
            },
          ]}
          card={({ unit, visit }) => (
            <div className="flex items-center justify-between gap-3">
              <div className="min-w-0">
                <PlateButton unit={unit} tab="maintenance" />
                <button type="button" className="mt-1.5 line-clamp-2 rounded text-left text-sm">
                  {visitLabel(visit)}
                </button>
                <p className="text-xs text-ink-secondary">{formatDate(visit.performedOn)}</p>
              </div>
              <CurrencyText value={visit.cost} mono className="text-sm font-medium" />
            </div>
          )}
        />
      )}
    </Panel>
  )
}

export default function Mantenimiento() {
  const { units } = useFleet()
  const { query } = useUi()
  const found = units.filter((unit) => unitMatchesQuery(unit, query))
  if (found.length === 0 && units.length > 0) {
    return (
      <div className="rounded-xl border border-line bg-surface">
        <NoResults />
      </div>
    )
  }
  return (
    <div className="grid grid-cols-1 items-start gap-5 lg:grid-cols-12">
      <div className="min-w-0 space-y-5 lg:col-span-8">
        <Schedule units={found} />
        <History units={found} />
      </div>
      <div className="min-w-0 space-y-5 lg:col-span-4">
        <CostChart />
      </div>
    </div>
  )
}
