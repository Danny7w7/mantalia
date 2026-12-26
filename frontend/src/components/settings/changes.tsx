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

/** El valor anterior y el nuevo de cada dato. */
const Fields = ({ change }: { change: AccountChange }) =>
  change.fields.length > 0 && (
    <ul className="mt-1 max-w-md space-y-0.5 text-xs text-ink-secondary tabular-nums wrap-anywhere">
      {change.fields.map(({ field, before, after }) => (
        <li key={field}>
          {field}:{' '}
          {before === null || after === null ? (
            'se modificó'
          ) : (
            <>
              {before} → <span className="text-ink">{after}</span>
            </>
          )}
        </li>
      ))}
    </ul>
  )

/** Quién creó, cambió o borró cada dato. */
export function Changes() {
  const { query } = useUi()
  const { data, error, retry } = useServerData<AccountChange[]>('changes')
  if (error) return <LoadError message={error} onRetry={retry} />
  if (!data) return <PageSkeleton />
  const rows = data.filter(
    (c) =>
      matchesQuery(query, c.detail, c.who) ||
      c.fields.some((f) => matchesQuery(query, f.field, `${f.before ?? ''} ${f.after ?? ''}`)),
  )
  return (
    <Panel
      title="Historial de cambios"
      description="Quién creó, cambió o borró cada dato, con el valor anterior y el nuevo. Se ven los últimos 300."
    >
      {data.length === 0 ? (
        <EmptyState icon={History} title="Aún no hay cambios" className="border-t border-line" />
      ) : rows.length === 0 ? (
        <NoResults description="Se busca por la persona, el detalle o los valores del cambio." />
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
            {
              header: 'Detalle',
              sort: (c) => c.detail,
              cell: (c) => (
                <>
                  {c.detail || (c.fields.length === 0 && '—')}
                  <Fields change={c} />
                </>
              ),
            },
          ]}
          card={(c) => (
            <>
              <p className="text-sm text-ink">
                <Action change={c} /> {c.what.toLowerCase()}
                {c.detail && `: ${c.detail}`}
              </p>
              <Fields change={c} />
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
