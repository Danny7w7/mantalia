import { useState } from 'react'
import { DataTable } from '@/components/fleet/data-table'
import { EmptyState } from '@/components/fleet/empty-state'
import { FilterChips } from '@/components/fleet/filter-chips'
import { NoResults } from '@/components/fleet/no-results'
import { StatusPill } from '@/components/fleet/status-pill'
import { UnitAction } from '@/components/fleet/unit-action'
import { PlateButton } from '@/components/fleet/unit-cells'
import { CONTRACT_LABEL, OPERATIONAL_STATUS, VEHICLE_TYPE_LABEL } from '@/lib/catalog'
import { unitMatchesQuery, vehicleName, type FleetUnit } from '@/lib/fleet'
import { formatDistance } from '@/lib/format'
import { describeRate, rateAt } from '@/lib/rates'
import { useFleet } from '@/store/fleet-store'
import { useUi } from '@/store/ui-store'
import type { OperationalStatus } from '@/types/fleet'

type Filter = 'all' | OperationalStatus

const FILTERS: { value: Filter; label: string }[] = [
  { value: 'all', label: 'Todos' },
  { value: 'active', label: 'Operativas' },
  { value: 'idle', label: 'Disponibles' },
]

const matches = (unit: FleetUnit, filter: Filter) =>
  filter === 'all' || unit.vehicle.status === filter

function OperationalPill({ unit }: { unit: FleetUnit }) {
  const { label, tone } = OPERATIONAL_STATUS[unit.vehicle.status]
  return <StatusPill tone={tone}>{label}</StatusPill>
}

function ContractSummary({ unit }: { unit: FleetUnit }) {
  const { today } = useFleet()
  const { contract } = unit
  if (!contract) return <span className="text-xs text-ink-secondary">Sin contrato</span>
  return (
    <>
      <p className="text-sm text-ink">{CONTRACT_LABEL[contract.kind]}</p>
      <p className="mt-0.5 text-xs text-ink-secondary">
        {describeRate(rateAt(contract, today), contract.frequency)}
      </p>
    </>
  )
}

export function Vehiculos() {
  const { units } = useFleet()
  const { query, openDrawer } = useUi()
  const [filter, setFilter] = useState<Filter>('all')
  const found = units.filter((unit) => unitMatchesQuery(unit, query))
  const rows = found.filter((unit) => matches(unit, filter))

  return (
    <section aria-label="Vehículos" className="rounded-xl border border-line bg-surface">
      <div className="p-4 md:px-5">
        <FilterChips
          label="Filtrar vehículos"
          value={filter}
          onChange={setFilter}
          options={FILTERS.map((option) => ({
            ...option,
            count: found.filter((unit) => matches(unit, option.value)).length,
          }))}
        />
      </div>
      {found.length === 0 && units.length > 0 ? (
        <NoResults />
      ) : rows.length === 0 ? (
        <EmptyState title="No hay vehículos en este estado" />
      ) : (
        <DataTable
          wide
          key={filter}
          rows={rows}
          rowKey={(unit) => unit.vehicle.id}
          onRowClick={(unit) => openDrawer(unit.vehicle.id)}
          columns={[
            {
              header: 'Vehículo',
              cell: (unit) => (
                <>
                  <PlateButton unit={unit} />
                  <p className="mt-1 text-xs text-ink-secondary">
                    {vehicleName(unit.vehicle)} {unit.vehicle.year} ·{' '}
                    {VEHICLE_TYPE_LABEL[unit.vehicle.type]}
                  </p>
                </>
              ),
            },
            { header: 'Estado', cell: (unit) => <OperationalPill unit={unit} /> },
            {
              header: 'Conductor',
              cell: (unit) =>
                unit.driver?.name ?? (
                  <span className="text-xs text-ink-secondary">Sin asignar</span>
                ),
            },
            { header: 'Contrato', cell: (unit) => <ContractSummary unit={unit} /> },
            {
              header: 'Odómetro',
              align: 'right',
              cell: (unit) => (
                <span className="whitespace-nowrap">{formatDistance(unit.vehicle.odometer)}</span>
              ),
            },
            { header: 'Acciones', align: 'right', cell: (unit) => <UnitAction unit={unit} /> },
          ]}
          card={(unit) => (
            <>
              <div className="flex items-center justify-between gap-3">
                <PlateButton unit={unit} />
                <OperationalPill unit={unit} />
              </div>
              <p className="mt-2 text-sm font-medium text-ink">
                {unit.driver?.name ?? 'Sin conductor'}
              </p>
              <p className="text-xs text-ink-secondary">
                {vehicleName(unit.vehicle)} {unit.vehicle.year} ·{' '}
                {formatDistance(unit.vehicle.odometer)}
              </p>
              <div className="mt-3 flex items-end justify-between gap-3">
                <div>
                  <ContractSummary unit={unit} />
                </div>
                <UnitAction unit={unit} />
              </div>
            </>
          )}
        />
      )}
    </section>
  )
}
