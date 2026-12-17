import { useState } from 'react'
import { EmptyState } from '@/components/fleet/empty-state'
import { FilterChips } from '@/components/fleet/filter-chips'
import { NoResults } from '@/components/fleet/no-results'
import { SortBar, SortHead } from '@/components/fleet/sort-controls'
import { ChargeButton, UnitAction } from '@/components/fleet/unit-action'
import {
  contractLabel,
  FinanceDetail,
  FinancePill,
  PlateButton,
  UpkeepSummary,
} from '@/components/fleet/unit-cells'
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@/components/ui/table'
import { useSort } from '@/hooks/use-sort'
import {
  matchesFilter,
  UNIT_FILTERS,
  unitMatchesQuery,
  vehicleName,
  type FleetUnit,
  type UnitFilter,
} from '@/lib/fleet'
import { URGENCY, type SortColumn } from '@/lib/sort'
import { cn } from '@/lib/utils'
import { useUi } from '@/store/ui-store'

/** Días para lo primero que vence, documento o mantenimiento. */
function nextDeadline({ documents, plans }: FleetUnit) {
  const days = [...documents, ...plans].map((item) => item.daysLeft)
  return days.length > 0 ? Math.min(...days) : null
}

const COLUMNS: (SortColumn<FleetUnit> & { width: string })[] = [
  { header: 'Vehículo', width: 'w-[20%]', sort: (unit) => unit.vehicle.plate },
  { header: 'Conductor', width: 'w-[20%] @[720px]:w-[20.5%]', sort: (unit) => unit.driver?.name },
  {
    header: 'Estado financiero',
    width: 'w-[24%] @[720px]:w-[19.5%]',
    sort: (unit) => unit.finance?.overdueDays,
  },
  { header: 'Mantenimiento / Docs', width: 'w-[25%] @[720px]:w-[22.5%]', sort: nextDeadline },
]

const EMPTY: Record<UnitFilter, string> = {
  all: 'Aún no hay vehículos',
  current: 'Ningún vehículo con contrato está al día',
  overdue: 'Nadie está en mora',
  maintenance: 'Sin mantenimientos pendientes',
  documents: 'Todos los documentos están vigentes',
}

export function UnitsTable({ units }: { units: FleetUnit[] }) {
  const { query } = useUi()
  const [filter, setFilter] = useState<UnitFilter>('all')

  const found = units.filter((unit) => unitMatchesQuery(unit, query))
  const visible = found
    .filter((unit) => matchesFilter(unit, filter))
    .sort((a, b) => URGENCY[a.tone] - URGENCY[b.tone])
  const { sorted, sort, setSort } = useSort(visible, COLUMNS)

  return (
    <section
      aria-label="Unidades"
      className="min-w-0 rounded-xl border border-line bg-surface @container"
    >
      <div className="p-4 md:px-5">
        <FilterChips
          label="Filtrar unidades"
          value={filter}
          onChange={setFilter}
          options={UNIT_FILTERS.map((option) => ({
            ...option,
            count: found.filter((unit) => matchesFilter(unit, option.value)).length,
          }))}
        />
      </div>

      {found.length === 0 && units.length > 0 ? (
        <NoResults />
      ) : visible.length === 0 ? (
        <EmptyState
          title={EMPTY[filter]}
          tone={filter === 'all' || filter === 'current' ? 'neutral' : 'positive'}
        />
      ) : (
        <>
          {/* La tabla necesita 580 px propios; con menos, o en celular, van tarjetas. */}
          <div className="hidden md:@[580px]:block">
            <Table className="table-fixed [&_:is(td,th)]:px-2 [&_:is(td,th):first-child]:pl-5 [&_:is(td,th):last-child]:pr-5 @[720px]:[&_:is(td,th)]:px-3 @[720px]:[&_:is(td,th):first-child]:pl-5 @[720px]:[&_:is(td,th):last-child]:pr-5">
              <TableHeader>
                <tr>
                  {COLUMNS.map((column) => (
                    <SortHead
                      key={column.header}
                      column={column}
                      sort={sort}
                      onSort={setSort}
                      className={cn('whitespace-normal', column.width)}
                    />
                  ))}
                  <TableHead className="w-[11%] text-right @[720px]:w-[17.5%]">
                    <span className="sr-only @[720px]:not-sr-only">Acciones</span>
                  </TableHead>
                </tr>
              </TableHeader>
              <TableBody>
                {sorted.map((unit) => (
                  <UnitRow key={unit.vehicle.id} unit={unit} />
                ))}
              </TableBody>
            </Table>
          </div>
          <div className="md:@[580px]:hidden">
            <SortBar columns={COLUMNS} sort={sort} onSort={setSort} />
            <ul>
              {sorted.map((unit) => (
                <UnitCard key={unit.vehicle.id} unit={unit} />
              ))}
            </ul>
          </div>
        </>
      )}
    </section>
  )
}

function UnitRow({ unit }: { unit: FleetUnit }) {
  const { openDrawer } = useUi()
  return (
    <TableRow
      className="cursor-pointer transition-colors hover:bg-elevated"
      onClick={() => openDrawer(unit.vehicle.id)}
    >
      <TableCell>
        <PlateButton unit={unit} />
        <p className="mt-1 truncate text-xs text-ink">{vehicleName(unit.vehicle)}</p>
        <p className="truncate text-xs text-ink-secondary">{contractLabel(unit)}</p>
      </TableCell>
      <TableCell>
        {unit.driver ? (
          <>
            <p className="truncate font-medium text-ink">{unit.driver.name}</p>
            <p className="mt-0.5 whitespace-nowrap text-xs tabular-nums text-ink-secondary">
              {unit.driver.phone || 'Sin teléfono'}
            </p>
          </>
        ) : (
          <span className="text-xs text-ink-secondary">Sin asignar</span>
        )}
      </TableCell>
      <TableCell>
        <FinancePill unit={unit} />
        <p className="mt-1 whitespace-nowrap pl-2 text-xs tabular-nums text-ink-secondary">
          <FinanceDetail unit={unit} />
        </p>
      </TableCell>
      <TableCell>
        <UpkeepSummary unit={unit} />
      </TableCell>
      <TableCell className="text-right">
        <UnitAction unit={unit} compact />
      </TableCell>
    </TableRow>
  )
}

function UnitCard({ unit }: { unit: FleetUnit }) {
  const { openDrawer } = useUi()
  return (
    <li
      className="cursor-pointer space-y-3 border-t border-line p-4 transition-colors hover:bg-elevated"
      onClick={() => openDrawer(unit.vehicle.id)}
    >
      <div className="flex items-start justify-between gap-3">
        <div className="min-w-0">
          <PlateButton unit={unit} />
          <p className="mt-1.5 truncate text-sm font-medium text-ink">
            {unit.driver?.name ?? 'Sin conductor'}
          </p>
          <p className="truncate text-xs text-ink-secondary">
            {vehicleName(unit.vehicle)} · {contractLabel(unit)}
          </p>
        </div>
        <div className="flex shrink-0 flex-col items-end gap-1">
          <FinancePill unit={unit} />
          <p className="text-xs tabular-nums text-ink-secondary">
            <FinanceDetail unit={unit} />
          </p>
        </div>
      </div>
      <div className="flex items-end justify-between gap-3">
        <UpkeepSummary unit={unit} className="min-w-0" />
        {unit.finance ? <ChargeButton unit={unit} /> : <UnitAction unit={unit} />}
      </div>
    </li>
  )
}
