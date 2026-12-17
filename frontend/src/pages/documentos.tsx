import { useState } from 'react'
import { DataTable } from '@/components/fleet/data-table'
import { DocumentPill } from '@/components/fleet/document-pill'
import { EmptyState } from '@/components/fleet/empty-state'
import { FilterChips } from '@/components/fleet/filter-chips'
import { NoResults } from '@/components/fleet/no-results'
import { PlateButton } from '@/components/fleet/unit-cells'
import { Button } from '@/components/ui/button'
import { account } from '@/lib/account'
import { DOCUMENTS } from '@/lib/catalog'
import { formatDate, formatRelativeDays } from '@/lib/dates'
import { unitMatchesQuery, type FleetUnit } from '@/lib/fleet'
import { URGENCY } from '@/lib/sort'
import type { DocumentStatus } from '@/lib/upkeep'
import { useFleet } from '@/store/fleet-store'
import { useUi } from '@/store/ui-store'

type Filter = 'all' | 'danger' | 'warning' | 'active'

const FILTERS: { value: Filter; label: string; empty: string }[] = [
  { value: 'all', label: 'Todos', empty: 'Aún no hay documentos registrados' },
  { value: 'danger', label: 'Vencidos', empty: 'Ningún documento vencido' },
  {
    value: 'warning',
    label: `Próximos ${account.alertWindowDays} días`,
    empty: 'Sin vencimientos cercanos',
  },
  { value: 'active', label: 'Vigentes', empty: 'Ningún documento vigente' },
]

interface Row {
  unit: FleetUnit
  status: DocumentStatus
}

export function Documentos() {
  const { units } = useFleet()
  const { query, openDrawer, openModal } = useUi()
  const [filter, setFilter] = useState<Filter>('all')

  const found = units.filter((unit) => unitMatchesQuery(unit, query))
  const all = found
    .flatMap((unit) => unit.documents.map((status): Row => ({ unit, status })))
    .sort((a, b) => a.status.daysLeft - b.status.daysLeft)
  const matches = (row: Row, value: Filter) => value === 'all' || row.status.tone === value
  const rows = all.filter((row) => matches(row, filter))

  const renew = ({ unit, status }: Row) => (
    <Button
      size="sm"
      variant={status.tone === 'active' ? 'ghost' : 'outline'}
      aria-label={`Renovar ${DOCUMENTS[status.document.type].label} de ${unit.vehicle.plate}`}
      onClick={(event) => {
        event.stopPropagation()
        openModal({
          kind: 'document',
          vehicleId: unit.vehicle.id,
          documentType: status.document.type,
        })
      }}
    >
      Renovar
    </Button>
  )

  return (
    <section aria-label="Documentos" className="rounded-xl border border-line bg-surface">
      <div className="p-4 md:px-5">
        <FilterChips
          label="Filtrar documentos"
          value={filter}
          onChange={setFilter}
          options={FILTERS.map(({ value, label }) => ({
            value,
            label,
            count: all.filter((row) => matches(row, value)).length,
          }))}
        />
      </div>
      {found.length === 0 && units.length > 0 ? (
        <NoResults />
      ) : rows.length === 0 ? (
        <EmptyState
          tone={filter === 'danger' || filter === 'warning' ? 'positive' : 'neutral'}
          title={FILTERS.find((f) => f.value === filter)?.empty ?? ''}
        />
      ) : (
        <DataTable
          wide
          filter={filter}
          rows={rows}
          rowKey={(row) => row.status.document.id}
          onRowClick={(row) => openDrawer(row.unit.vehicle.id, 'documents')}
          columns={[
            {
              header: 'Vehículo',
              sort: ({ unit }) => unit.vehicle.plate,
              cell: ({ unit }) => (
                <>
                  <PlateButton unit={unit} tab="documents" />
                  <p className="mt-1 text-xs text-ink-secondary">
                    {unit.driver?.name ?? 'Sin conductor'}
                  </p>
                </>
              ),
            },
            {
              header: 'Documento',
              sort: ({ status }) => DOCUMENTS[status.document.type].label,
              cell: ({ status }) => (
                <>
                  <p>{DOCUMENTS[status.document.type].label}</p>
                  {status.document.issuer && (
                    <p className="mt-0.5 text-xs text-ink-secondary">{status.document.issuer}</p>
                  )}
                </>
              ),
            },
            {
              header: 'Vence',
              sort: ({ status }) => status.document.expiresOn,
              cell: ({ status }) => (
                <>
                  <p className="whitespace-nowrap">{formatDate(status.document.expiresOn)}</p>
                  {status.document.estimated && (
                    <p className="text-xs text-ink-secondary">Fecha estimada</p>
                  )}
                  {/* Si vence pronto, la etiqueta de estado ya dice en cuánto. */}
                  {status.tone === 'active' && (
                    <p className="text-xs text-ink-secondary">
                      {formatRelativeDays(status.daysLeft)}
                    </p>
                  )}
                </>
              ),
            },
            {
              header: 'Estado',
              sort: ({ status }) => URGENCY[status.tone],
              cell: ({ status }) => <DocumentPill tone={status.tone} daysLeft={status.daysLeft} />,
            },
            { header: 'Acciones', align: 'right', cell: renew },
          ]}
          card={(row) => (
            <>
              <div className="flex items-center justify-between gap-3">
                <PlateButton unit={row.unit} tab="documents" />
                <DocumentPill tone={row.status.tone} daysLeft={row.status.daysLeft} />
              </div>
              <div className="mt-2 flex items-end justify-between gap-3">
                <div>
                  <p className="text-sm font-medium">{DOCUMENTS[row.status.document.type].label}</p>
                  <p className="text-xs text-ink-secondary">
                    Hasta el {formatDate(row.status.document.expiresOn)}
                    {row.status.document.estimated && ' (estimado)'}
                  </p>
                </div>
                {renew(row)}
              </div>
            </>
          )}
        />
      )}
    </section>
  )
}
