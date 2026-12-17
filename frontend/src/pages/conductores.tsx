import { Pencil, UserPlus } from 'lucide-react'
import { CurrencyText } from '@/components/fleet/currency-text'
import { DataTable } from '@/components/fleet/data-table'
import { EmptyState } from '@/components/fleet/empty-state'
import { NoResults } from '@/components/fleet/no-results'
import { Panel } from '@/components/fleet/panel'
import { Identity, License } from '@/components/fleet/person-cells'
import { StatusPill } from '@/components/fleet/status-pill'
import { FinancePill, PlateButton } from '@/components/fleet/unit-cells'
import { Button } from '@/components/ui/button'
import { account as permissions } from '@/lib/account'
import { formatDate } from '@/lib/dates'
import { matchesQuery, type ContractAccount, type FleetUnit } from '@/lib/fleet'
import { formatNumber, plural } from '@/lib/format'
import { useFleet } from '@/store/fleet-store'
import { useUi } from '@/store/ui-store'
import type { Driver } from '@/types/fleet'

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

const closedDebtOf = ({ past }: Row) =>
  past.reduce((sum, { account }) => sum + account.finance.balance, 0)

/** Lo que debe hoy, sumando los contratos que cerró con deuda. */
const debtOf = (row: Row) => (row.unit?.finance?.balance ?? 0) + closedDebtOf(row)

function Debt(row: Row) {
  const { unit, past } = row
  const closedDebt = closedDebtOf(row)
  const debt = debtOf(row)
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
    else if (permissions.canEditMembers) openModal({ kind: 'person', personId: driver.id })
  }
  const edit = ({ driver }: Row) =>
    permissions.canEditMembers && (
      <Button
        size="sm"
        variant="ghost"
        aria-label={`Editar a ${driver.name}`}
        onClick={(event) => {
          event.stopPropagation()
          openModal({ kind: 'person', personId: driver.id })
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
        permissions.canAddMembers && (
          <Button onClick={() => openModal({ kind: 'person' })}>
            <UserPlus /> Nuevo conductor
          </Button>
        )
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
            {
              header: 'Conductor',
              sort: ({ driver }) => driver.name,
              cell: ({ driver }) => (
                <Identity name={driver.name} detail={driver.documentId || 'Sin documento'} />
              ),
            },
            {
              header: 'Teléfono',
              sort: ({ driver }) => driver.phone,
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
            {
              header: 'Vehículo',
              sort: ({ unit, past }) => (unit ?? past[0]?.unit)?.vehicle.plate,
              cell: (row) => <VehicleCell {...row} />,
            },
            {
              header: 'Licencia',
              sort: ({ driver }) => driver.licenseExpiresOn,
              cell: ({ driver }) => <License person={driver} today={today} />,
            },
            {
              header: 'Estado financiero',
              sort: (row) => (row.unit?.finance || row.past.length > 0 ? debtOf(row) : null),
              cell: (row) => <Debt {...row} />,
            },
            { header: 'Acciones', align: 'right', cell: edit },
          ]}
          card={(row) => (
            <>
              <div className="flex items-center justify-between gap-3">
                <Identity
                  name={row.driver.name}
                  detail={row.driver.documentId || 'Sin documento'}
                />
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
