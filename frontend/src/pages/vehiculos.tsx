import { useState } from 'react'
import { DataTable } from '@/components/fleet/data-table'
import { EmptyState } from '@/components/fleet/empty-state'
import { FilterChips } from '@/components/fleet/filter-chips'
import { NoResults } from '@/components/fleet/no-results'
import { StatusPill } from '@/components/fleet/status-pill'
import { PlateBadge } from '@/components/fleet/plate-badge'
import { UnitAction } from '@/components/fleet/unit-action'
import { PlateButton } from '@/components/fleet/unit-cells'
import { Button } from '@/components/ui/button'
import { CONTRACT_LABEL, OPERATIONAL_STATUS, VEHICLE_TYPE_LABEL } from '@/lib/catalog'
import { matchesQuery, unitMatchesQuery, vehicleName, type FleetUnit } from '@/lib/fleet'
import { formatDistance } from '@/lib/format'
import { describeRate, rateAt } from '@/lib/rates'
import { useFleet } from '@/store/fleet-store'
import { useUi } from '@/store/ui-store'
import type { OperationalStatus, Vehicle } from '@/types/fleet'

type Filter = 'all' | OperationalStatus | 'inactive'

const FILTERS: { value: Filter; label: string }[] = [
  { value: 'all', label: 'Todos' },
  { value: 'active', label: 'Operativas' },
  { value: 'idle', label: 'Disponibles' },
  { value: 'inactive', label: 'Inactivos' },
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

/** Fuera de servicio: se pueden editar, volver a activar o borrar. */
function Inactive({ vehicles }: { vehicles: Vehicle[] }) {
  const { openModal } = useUi()
  if (vehicles.length === 0) {
    return <EmptyState title="No hay vehículos fuera de servicio" />
  }
  return (
    <ul className="divide-y divide-line border-t border-line">
      {vehicles.map((vehicle) => (
        <li key={vehicle.id} className="flex items-center justify-between gap-3 p-4 md:px-5">
          <div className="min-w-0">
            <PlateBadge plate={vehicle.plate} color={vehicle.color} />
            <p className="mt-1 truncate text-xs tabular-nums text-ink-secondary">
              {vehicleName(vehicle)} {vehicle.year} ·{' '}
              {formatDistance(vehicle.odometer, vehicle.distanceUnit)}
            </p>
          </div>
          {vehicle.details && (
            <Button
              size="sm"
              aria-label={`Editar o activar ${vehicle.plate}`}
              onClick={() => openModal({ kind: 'vehicle', vehicleId: vehicle.id })}
            >
              Editar o activar
            </Button>
          )}
        </li>
      ))}
    </ul>
  )
}

export function Vehiculos() {
  const { units, data } = useFleet()
  const { query, openDrawer } = useUi()
  const [filter, setFilter] = useState<Filter>('all')
  const found = units.filter((unit) => unitMatchesQuery(unit, query))
  const rows = found.filter((unit) => matches(unit, filter))
  const inactive = data.inactiveVehicles.filter((v) => matchesQuery(query, v.plate, undefined))

  return (
    <section aria-label="Vehículos" className="rounded-xl border border-line bg-surface">
      <div className="p-4 md:px-5">
        <FilterChips
          label="Filtrar vehículos"
          value={filter}
          onChange={setFilter}
          options={FILTERS.map((option) => ({
            ...option,
            count:
              option.value === 'inactive'
                ? inactive.length
                : found.filter((unit) => matches(unit, option.value)).length,
          }))}
        />
      </div>
      {filter === 'inactive' ? (
        <Inactive vehicles={inactive} />
      ) : found.length === 0 && units.length > 0 ? (
        <NoResults />
      ) : rows.length === 0 ? (
        <EmptyState title="No hay vehículos en este estado" />
      ) : (
        <DataTable
          wide
          filter={filter}
          rows={rows}
          rowKey={(unit) => unit.vehicle.id}
          onRowClick={(unit) => openDrawer(unit.vehicle.id)}
          columns={[
            {
              header: 'Vehículo',
              sort: (unit) => unit.vehicle.plate,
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
            {
              header: 'Estado',
              sort: (unit) => OPERATIONAL_STATUS[unit.vehicle.status].label,
              cell: (unit) => <OperationalPill unit={unit} />,
            },
            {
              header: 'Conductor',
              sort: (unit) => unit.driver?.name,
              cell: (unit) =>
                unit.driver?.name ?? (
                  <span className="text-xs text-ink-secondary">Sin asignar</span>
                ),
            },
            {
              header: 'Contrato',
              sort: ({ contract }) => contract && CONTRACT_LABEL[contract.kind],
              cell: (unit) => <ContractSummary unit={unit} />,
            },
            {
              header: 'Odómetro',
              sort: (unit) => unit.vehicle.odometer,
              align: 'right',
              cell: (unit) => (
                <span className="whitespace-nowrap">
                  {formatDistance(unit.vehicle.odometer, unit.vehicle.distanceUnit)}
                </span>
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
                {formatDistance(unit.vehicle.odometer, unit.vehicle.distanceUnit)}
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
