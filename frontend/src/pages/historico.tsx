import {
  Banknote,
  ClipboardCheck,
  Download,
  Fuel,
  Gauge,
  Paperclip,
  Receipt,
  Route,
  Wrench,
  type LucideIcon,
} from 'lucide-react'
import { useEffect, useState } from 'react'
import { useSearchParams } from 'react-router'
import { toast } from 'sonner'
import { EmptyState } from '@/components/fleet/empty-state'
import { FilterChips } from '@/components/fleet/filter-chips'
import { LoadError } from '@/components/fleet/load-error'
import { Panel } from '@/components/fleet/panel'
import { PageSkeleton } from '@/components/layout/page-skeleton'
import { Button } from '@/components/ui/button'
import { Select } from '@/components/ui/select'
import { useDebounced } from '@/hooks/use-debounced'
import { useServerData } from '@/hooks/use-server-data'
import { historyModal } from '@/lib/history'
import { cn } from '@/lib/utils'
import { useFleet } from '@/store/fleet-store'
import { useUi } from '@/store/ui-store'
import type {
  EntryKind,
  HistoryItem,
  HistoryMonth,
  HistoryPage,
  RefuelInsight,
} from '@/types/server'

const PAGE = 150

const KIND_ICON: Record<EntryKind, LucideIcon> = {
  refuel: Fuel,
  expense: Receipt,
  service: Wrench,
  income: Banknote,
  route: Route,
  checklist: ClipboardCheck,
  reading: Gauge,
}

const TREND = { good: 'text-active', bad: 'text-warning', neutral: 'text-ink-secondary' }

/** Lo que avisan las páginas del servidor al volver de guardar o borrar. */
const DONE: Record<string, string> = {
  saved: 'Registro guardado',
  deleted: 'Registro borrado',
}

const join = (...parts: string[]) => parts.filter(Boolean).join(' · ')

function Insight({ insight }: { insight: RefuelInsight }) {
  return (
    <p className="mt-1 text-xs text-ink-secondary">
      <span className="text-ink">{insight.distance}</span> en {insight.days}
      {insight.consumption && (
        <>
          {' · '}
          <span className="text-ink">{insight.consumption}</span>
        </>
      )}
      {' · '}
      <span className="text-ink">{insight.costPerDistance}</span> {insight.perLabel.toLowerCase()}
      {' · '}
      <span className={TREND[insight.trendClass]}>{insight.trendText}</span>
    </p>
  )
}

function Row({ item }: { item: HistoryItem }) {
  const { data } = useFleet()
  const { openModal } = useUi()
  const Icon = KIND_ICON[item.kind]
  const modal = historyModal(item, data)
  const className =
    'flex w-full items-start gap-3 border-t border-line px-4 py-3 text-left tabular-nums transition-colors hover:bg-elevated md:px-5'
  const content = (
    <>
      <span className="mt-0.5 inline-flex size-8 shrink-0 items-center justify-center rounded-full border border-line text-ink-secondary">
        <Icon className="size-4" aria-hidden="true" />
      </span>
      <span className="min-w-0 flex-1">
        <span className="flex flex-wrap items-center gap-x-2 gap-y-1 text-sm font-medium text-ink">
          {item.title}
          {item.badge && (
            <span className="rounded-full border border-line px-2 py-0.5 text-[11px] font-medium text-ink-secondary">
              {item.badge}
            </span>
          )}
          {item.attachments > 0 && (
            <span className="inline-flex items-center gap-0.5 text-xs font-normal text-ink-secondary">
              <Paperclip className="size-3.5" aria-hidden="true" />
              {item.attachments}
              <span className="sr-only"> archivos</span>
            </span>
          )}
        </span>
        <span className="mt-0.5 block text-xs text-ink-secondary">
          {join(item.date, item.kindLabel, item.vehicle, item.odometer, item.detail, item.subtitle)}
        </span>
        {item.note && <span className="mt-0.5 block text-xs text-ink">{item.note}</span>}
        {item.insight && <Insight insight={item.insight} />}
      </span>
      {item.amount && (
        <span
          className={cn(
            'shrink-0 font-mono text-sm font-medium',
            item.amountClass === 'pos' && 'text-active',
            item.amountClass === 'neg' && 'text-ink',
            item.amountClass === 'muted' && 'text-ink-secondary',
          )}
        >
          {item.amount}
        </span>
      )}
    </>
  )
  return (
    <li>
      {modal ? (
        <button type="button" className={className} onClick={() => openModal(modal)}>
          {content}
        </button>
      ) : (
        <a href={`/entries/${item.id}`} className={className}>
          {content}
        </a>
      )}
    </li>
  )
}

/** `totals`: con un filtro puesto, los totales del mes no serían los de la lista. */
function Month({ month, totals }: { month: HistoryMonth; totals: boolean }) {
  const stats: [label: string, value: string, className?: string][] = [
    ['Costos', month.cost],
    ['Distancia', month.distance],
    ['Balance', month.balance, month.balanceClass === 'neg' ? 'text-danger' : 'text-active'],
    ['Ganancia', month.profit],
  ]
  return (
    <section className="rounded-xl border border-line bg-surface">
      <header className="px-4 py-4 md:px-5">
        <h2 className="text-sm font-semibold text-ink first-letter:uppercase">{month.title}</h2>
        {totals && (
          <>
            <dl className="mt-2 flex flex-wrap gap-x-6 gap-y-2 tabular-nums">
              {stats.map(
                ([label, value, className]) =>
                  value && (
                    <div key={label}>
                      <dt className="text-xs text-ink-secondary">{label}</dt>
                      <dd className={cn('font-mono text-sm font-semibold text-ink', className)}>
                        {value}
                      </dd>
                    </div>
                  ),
              )}
            </dl>
            {month.comparison && (
              <p className={cn('mt-2 text-xs tabular-nums', TREND[month.comparisonClass])}>
                {month.comparison}
              </p>
            )}
          </>
        )}
      </header>
      <ol>
        {month.items.map((item) => (
          <Row key={item.id} item={item} />
        ))}
      </ol>
    </section>
  )
}

export function Historico() {
  const { data: fleet } = useFleet()
  const { query, setQuery } = useUi()
  const [params, setParams] = useSearchParams()
  const search = useDebounced(query.trim())
  const kind = params.get('kind') ?? ''
  const vehicle = params.get('vehicle') ?? ''

  // `?q=` viene de los enlaces viejos y `?done=`, de guardar en una página del servidor.
  useEffect(() => {
    const q = params.get('q')
    const done = params.get('done')
    if (q === null && done === null) return
    if (q) setQuery(q)
    const message = done && DONE[done]
    if (message) toast.success(message, { id: 'done' })
    setParams(
      (current) => {
        current.delete('q')
        current.delete('done')
        return current
      },
      { replace: true },
    )
  }, [params, setParams, setQuery])

  const filters = new URLSearchParams()
  if (search) filters.set('q', search)
  if (kind) filters.set('kind', kind)
  if (vehicle) filters.set('vehicle', vehicle)
  const key = filters.toString()
  const [more, setMore] = useState({ key, limit: PAGE })
  const limit = more.key === key ? more.limit : PAGE
  const { data, loading, error, retry } = useServerData<HistoryPage>(
    `history?${key}&limit=${limit}`,
  )

  const filter = (name: string, value: string) =>
    setParams(
      (current) => {
        if (value) current.set(name, value)
        else current.delete(name)
        return current
      },
      { replace: true },
    )

  if (error) return <LoadError message={error} onRetry={retry} />
  if (!data) return <PageSkeleton />

  return (
    <div
      className={cn('space-y-5 transition-opacity', loading && 'opacity-60')}
      aria-busy={loading}
    >
      <div className="flex flex-wrap items-center justify-between gap-3">
        <FilterChips
          label="Tipo de registro"
          value={kind}
          onChange={(value) => filter('kind', value)}
          options={[{ value: '', label: 'Todos' }, ...data.kinds]}
        />
        <div className="flex w-full gap-2 sm:w-auto">
          <div className="min-w-0 flex-1 sm:w-56">
            <Select
              aria-label="Vehículo"
              value={vehicle || 'all'}
              onValueChange={(value) => filter('vehicle', value === 'all' ? '' : value)}
              options={[
                { value: 'all', label: 'Todos los vehículos' },
                ...fleet.vehicles.map((v) => ({ value: v.id, label: v.plate })),
                ...fleet.inactiveVehicles.map((v) => ({
                  value: v.id,
                  label: `${v.plate} (inactivo)`,
                })),
              ]}
            />
          </div>
          <Button asChild className="h-10">
            <a href={`/api/history?${key}&format=csv`} download>
              <Download /> CSV
            </a>
          </Button>
        </div>
      </div>

      {data.groups.length === 0 ? (
        <Panel title="Sin registros">
          <EmptyState
            title={
              key ? 'No hay registros con esos filtros' : 'Aún no hay registros en esta cuenta'
            }
            description={
              key
                ? 'Se busca en la descripción, las notas, los lugares, las placas y las personas.'
                : 'Lo que se registre desde «Acción Rápida» aparece aquí, mes por mes.'
            }
            action={
              key && (
                <Button
                  size="sm"
                  onClick={() => {
                    setQuery('')
                    setParams({}, { replace: true })
                  }}
                >
                  Quitar filtros
                </Button>
              )
            }
          />
        </Panel>
      ) : (
        data.groups.map((month) => (
          <Month key={month.title} month={month} totals={!search && !kind} />
        ))
      )}
      {data.hasMore && (
        <div className="text-center">
          <Button disabled={loading} onClick={() => setMore({ key, limit: limit * 2 })}>
            Ver registros anteriores
          </Button>
        </div>
      )}
    </div>
  )
}
