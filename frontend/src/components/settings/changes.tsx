import { History } from 'lucide-react'
import { DataTable } from '@/components/fleet/data-table'
import { EmptyState } from '@/components/fleet/empty-state'
import { LoadError } from '@/components/fleet/load-error'
import { NoResults } from '@/components/fleet/no-results'
import { Panel } from '@/components/fleet/panel'
import { PageSkeleton } from '@/components/layout/page-skeleton'
import { useServerData } from '@/hooks/use-server-data'
import { matchesQuery } from '@/lib/fleet'
import { cn } from '@/lib/utils'
import { useUi } from '@/store/ui-store'
import type { AccountChange } from '@/types/server'

const ACTION = {
  INSERT: { label: 'Creó', tone: 'text-active' },
  UPDATE: { label: 'Cambió', tone: 'text-ink' },
  DELETE: { label: 'Borró', tone: 'text-danger' },
}

const Action = ({ change }: { change: AccountChange }) => (
  <span className={cn('font-medium', ACTION[change.action].tone)}>
    {ACTION[change.action].label}
  </span>
)

/** Quién creó, cambió o borró cada dato. */
export function Changes() {
  const { query } = useUi()
  const { data, error, retry } = useServerData<AccountChange[]>('changes')
  if (error) return <LoadError message={error} onRetry={retry} />
  if (!data) return <PageSkeleton />
  const rows = data.filter((c) => matchesQuery(query, c.detail, c.who))
  return (
    <Panel
      title="Historial de cambios"
      description="Quién creó, cambió o borró cada dato. Se ven los últimos 300."
    >
      {data.length === 0 ? (
        <EmptyState icon={History} title="Aún no hay cambios" className="border-t border-line" />
      ) : rows.length === 0 ? (
        <NoResults description="Se busca por la persona o por el detalle del cambio." />
      ) : (
        <DataTable
          rows={rows}
          rowKey={(c) => String(c.id)}
          columns={[
            { header: 'Fecha', sort: (c) => c.id, cell: (c) => c.when },
            { header: 'Quién', sort: (c) => c.who, cell: (c) => c.who },
            {
              header: 'Acción',
              sort: (c) => ACTION[c.action].label,
              cell: (c) => <Action change={c} />,
            },
            { header: 'Qué', sort: (c) => c.what, cell: (c) => c.what },
            { header: 'Detalle', sort: (c) => c.detail, cell: (c) => c.detail || '—' },
          ]}
          card={(c) => (
            <>
              <p className="text-sm text-ink">
                <Action change={c} /> {c.what.toLowerCase()}
                {c.detail && `: ${c.detail}`}
              </p>
              <p className="mt-1 text-xs text-ink-secondary">
                {c.who} · {c.when}
              </p>
            </>
          )}
        />
      )}
    </Panel>
  )
}
