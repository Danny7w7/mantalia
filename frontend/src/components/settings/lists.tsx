import { ChevronRight, ListPlus, Plus } from 'lucide-react'
import { Navigate, useNavigate } from 'react-router'
import { EmptyState } from '@/components/fleet/empty-state'
import { FilterChips } from '@/components/fleet/filter-chips'
import { LoadError } from '@/components/fleet/load-error'
import { NoResults } from '@/components/fleet/no-results'
import { Panel } from '@/components/fleet/panel'
import { StatusPill } from '@/components/fleet/status-pill'
import { Button } from '@/components/ui/button'
import { Skeleton } from '@/components/ui/skeleton'
import { useServerData } from '@/hooks/use-server-data'
import { account } from '@/lib/account'
import { matchesQuery } from '@/lib/fleet'
import { useUi } from '@/store/ui-store'
import type { ListItem, ListPage } from '@/types/server'

/** Las opciones que salen en los formularios: combustibles, tipos de gasto, lugares… */
export function Lists({ list }: { list?: string }) {
  const navigate = useNavigate()
  const current = account.lists.find((l) => l.value === list)
  if (!current) {
    return <Navigate to={`/configuracion/listas/${account.lists[0]?.value}`} replace />
  }
  return (
    <div className="space-y-5">
      <FilterChips
        label="Lista"
        value={current.value}
        options={account.lists}
        onChange={(value) => void navigate(`/configuracion/listas/${value}`)}
      />
      {/* Con `key`, al cambiar de lista no queda la anterior mientras llega la nueva. */}
      <Items key={current.value} list={current.value} />
    </div>
  )
}

function Items({ list }: { list: string }) {
  const { query, openModal } = useUi()
  const { data, error, retry } = useServerData<ListPage>(`lists/${list}`)
  if (error) return <LoadError message={error} onRetry={retry} />
  if (!data) return <Skeleton className="h-96 rounded-xl" />

  const rows = data.items.filter((item) => matchesQuery(query, undefined, item.name))
  const add = () => openModal({ kind: 'list-item', list })
  const detail = (item: ListItem) =>
    data.hasAddress
      ? item.address
      : [
          data.fuelKinds.find((k) => k.value === item.fuelKind)?.label,
          item.separateAverage && 'consumo aparte',
        ]
          .filter(Boolean)
          .join(' · ')

  return (
    <Panel
      title={data.title}
      description={data.description}
      actions={
        data.canCreate && (
          <Button onClick={add}>
            <Plus /> Agregar
          </Button>
        )
      }
    >
      {data.items.length === 0 ? (
        <EmptyState
          icon={ListPlus}
          title="Esta lista está vacía"
          description="También se llena sola con lo que escribas en los formularios."
          className="border-t border-line"
        />
      ) : rows.length === 0 ? (
        <NoResults description="Se busca por nombre." />
      ) : (
        <ul>
          {rows.map((item) => {
            const text = (
              <>
                <span className="min-w-0 flex-1">
                  <span className="block text-sm font-medium text-ink">{item.name}</span>
                  {detail(item) && (
                    <span className="mt-0.5 block text-xs text-ink-secondary">{detail(item)}</span>
                  )}
                </span>
                {!item.active && <StatusPill tone="idle">Inactivo</StatusPill>}
              </>
            )
            return (
              <li key={item.id} className="border-t border-line">
                {data.canEdit || data.canDelete ? (
                  <button
                    type="button"
                    onClick={() => openModal({ kind: 'list-item', list, itemId: item.id })}
                    className="flex w-full items-center gap-3 px-5 py-3 text-left transition-colors hover:bg-elevated"
                  >
                    {text}
                    <ChevronRight
                      className="size-4 shrink-0 text-ink-secondary"
                      aria-hidden="true"
                    />
                  </button>
                ) : (
                  <div className="flex items-center gap-3 px-5 py-3">{text}</div>
                )}
              </li>
            )
          })}
        </ul>
      )}
    </Panel>
  )
}
