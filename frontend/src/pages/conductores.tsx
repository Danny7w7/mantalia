import { Pencil, UserPlus } from 'lucide-react'
import { CurrencyText } from '@/components/fleet/currency-text'
import { DataTable } from '@/components/fleet/data-table'
import { DocumentPill } from '@/components/fleet/document-pill'
import { EmptyState } from '@/components/fleet/empty-state'
import { NoResults } from '@/components/fleet/no-results'
import { Panel } from '@/components/fleet/panel'
import { StatusPill } from '@/components/fleet/status-pill'
import { FinancePill, PlateButton } from '@/components/fleet/unit-cells'
import { Button } from '@/components/ui/button'
import { daysBetween, formatDate } from '@/lib/dates'
import { matchesQuery, type ContractAccount, type FleetUnit } from '@/lib/fleet'
import { formatNumber, initials, plural } from '@/lib/format'
import { toneForDays } from '@/lib/upkeep'
import { useFleet } from '@/store/fleet-store'
import { useUi } from '@/store/ui-store'
import type { Driver, ISODate } from '@/types/fleet'

interface Row {
  driver: Driver
  /** El vehículo que tiene hoy. */
  unit: FleetUnit | null
  /** Sus contratos cerrados, del más reciente al más antiguo. */
  past: { unit: FleetUnit; account: ContractAccount }[]
}

function buildRows(drivers: Driver[], units: FleetUnit[]): Row[] {
  const past = units
    .flatMap((unit) => unit.closed.map((account) => ({ unit, account })))
    .sort((a, b) => b.account.contract.startsOn.localeCompare(a.account.contract.startsOn))
  return drivers
    .map((driver) => ({
      driver,
      unit: units.find((u) => u.vehicle.driverId === driver.id) ?? null,
      past: past.filter(({ account }) => account.contract.driverId === driver.id),
    }))
    .sort(
      (a, b) =>
        Number(b.unit !== null) - Number(a.unit !== null) ||
        a.driver.name.localeCompare(b.driver.name),
    )
}

function License({ driver, today }: { driver: Driver; today: ISODate }) {
  if (!driver.licenseExpiresOn) return <StatusPill tone="idle">Sin registrar</StatusPill>
  const daysLeft = daysBetween(today, driver.licenseExpiresOn)
  return (
    <div>
      <DocumentPill tone={toneForDays(daysLeft)} daysLeft={daysLeft} />
      <p className="mt-1 whitespace-nowrap pl-2 text-xs text-ink-secondary">
        {driver.licenseCategory} · {formatDate(driver.licenseExpiresOn)}
      </p>
    </div>
  )
}

function Identity({ driver }: { driver: Driver }) {
  return (
    <div className="flex min-w-0 items-center gap-3">
      <span
        className="flex size-9 shrink-0 items-center justify-center rounded-full border border-line bg-elevated text-xs font-semibold text-ink-secondary"
        aria-hidden="true"
      >
        {initials(driver.name)}
      </span>
      <div className="min-w-0">
        <p className="truncate font-medium text-ink">{driver.name}</p>
        <p className="truncate text-xs text-ink-secondary">
          {driver.documentId || 'Sin documento'}
        </p>
      </div>
    </div>
  )
}

function VehicleCell({ unit, past }: Row) {
  if (unit) return <PlateButton unit={unit} />
  const [last] = past
  if (!last) return <span className="text-xs text-ink-secondary">Sin vehículo</span>
  const { closedOn } = last.account.contract
  return (
    <p className="text-xs text-ink-secondary">
      Tuvo <span className="font-mono text-ink">{last.unit.vehicle.plate}</span>
      {closedOn && <span className="block whitespace-nowrap">hasta el {formatDate(closedOn)}</span>}
    </p>
  )
}

/** Lo que debe hoy, sumando los contratos que cerró con deuda. */
function Debt({ unit, past }: Row) {
  const closedDebt = past.reduce((sum, { account }) => sum + account.finance.balance, 0)
  const debt = (unit?.finance?.balance ?? 0) + closedDebt
  return (
    <>
      {unit ? (
        <FinancePill unit={unit} />
      ) : (
        <StatusPill tone={closedDebt > 0 ? 'danger' : 'idle'}>
          {closedDebt > 0 ? 'Con deuda' : past.length > 0 ? 'Sin deuda' : 'Sin contrato'}
        </StatusPill>
      )}
      {debt > 0 && (
        <p className="mt-1 whitespace-nowrap pl-2 text-xs text-ink-secondary">
          Pendiente <CurrencyText value={debt} className="text-ink" />
        </p>
      )}
    </>
  )
}

export function Conductores() {
  const { data, units, today } = useFleet()
  const { query, openDrawer, openModal } = useUi()
  const all = buildRows(data.drivers, units)
  const rows = all.filter(({ driver, unit, past }) =>
    matchesQuery(query, (unit ?? past[0]?.unit)?.vehicle.plate, driver.name),
  )

  const open = ({ driver, unit, past }: Row) => {
    const shown = unit ?? past[0]?.unit
    if (shown) openDrawer(shown.vehicle.id, 'finance')
    else openModal({ kind: 'driver', driverId: driver.id })
  }
  const edit = ({ driver }: Row) => (
    <Button
      size="sm"
      variant="ghost"
      aria-label={`Editar a ${driver.name}`}
      onClick={(event) => {
        event.stopPropagation()
        openModal({ kind: 'driver', driverId: driver.id })
      }}
    >
      <Pencil /> Editar
    </Button>
  )

  return (
    <Panel
      title="Conductores"
      description={`${plural(all.length, 'registrado', 'registrados')} · ${formatNumber(all.filter((r) => r.unit).length)} con vehículo`}
      actions={
        <Button onClick={() => openModal({ kind: 'driver' })}>
          <UserPlus /> Nuevo conductor
        </Button>
      }
    >
      {all.length === 0 ? (
        <EmptyState
          title="Aún no hay conductores"
          description="Agrega uno y asígnale un vehículo con su tarifa."
        />
      ) : rows.length === 0 ? (
        <NoResults />
      ) : (
        <DataTable
          wide
          rows={rows}
          rowKey={(row) => row.driver.id}
          onRowClick={open}
          columns={[
            { header: 'Conductor', cell: ({ driver }) => <Identity driver={driver} /> },
            {
              header: 'Teléfono',
              cell: ({ driver }) =>
                driver.phone ? (
                  <a
                    href={`tel:${driver.phone.replace(/\s/g, '')}`}
                    onClick={(event) => event.stopPropagation()}
                    className="whitespace-nowrap text-cyan underline-offset-4 hover:underline"
                  >
                    {driver.phone}
                  </a>
                ) : (
                  '—'
                ),
            },
            { header: 'Vehículo', cell: (row) => <VehicleCell {...row} /> },
            {
              header: 'Licencia',
              cell: ({ driver }) => <License driver={driver} today={today} />,
            },
            { header: 'Estado financiero', cell: (row) => <Debt {...row} /> },
            { header: 'Acciones', align: 'right', cell: edit },
          ]}
          card={(row) => (
            <>
              <div className="flex items-center justify-between gap-3">
                <Identity driver={row.driver} />
                <VehicleCell {...row} />
              </div>
              <div className="mt-3 flex items-end justify-between gap-3">
                <div>
                  <Debt {...row} />
                </div>
                {edit(row)}
              </div>
            </>
          )}
        />
      )}
    </Panel>
  )
}
