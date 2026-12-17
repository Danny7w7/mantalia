import { Download, Info } from 'lucide-react'
import { useNavigate, useParams, useSearchParams } from 'react-router'
import { ReportChart } from '@/components/charts/report-chart'
import { EmptyState } from '@/components/fleet/empty-state'
import { FilterChips } from '@/components/fleet/filter-chips'
import { LoadError } from '@/components/fleet/load-error'
import { Panel } from '@/components/fleet/panel'
import { PageSkeleton } from '@/components/layout/page-skeleton'
import { ReportFilters } from '@/components/reports/report-filters'
import { ReportTable } from '@/components/reports/report-table'
import { Button } from '@/components/ui/button'
import { useServerData } from '@/hooks/use-server-data'
import { cn } from '@/lib/utils'
import type { Report } from '@/types/server'

function Cards({ cards }: Pick<Report, 'cards'>) {
  return (
    <dl className="grid grid-cols-2 gap-3 md:grid-cols-3 xl:grid-cols-4">
      {cards.map((card) => (
        <div
          key={card.label}
          className="min-w-0 rounded-xl border border-line bg-surface p-4 tabular-nums"
        >
          <dt className="text-xs text-ink-secondary">{card.label}</dt>
          <dd className="mt-1.5 break-words font-mono text-base font-semibold text-ink md:text-lg">
            {card.value}
          </dd>
          {card.hint && <dd className="mt-1 text-xs text-ink-secondary">{card.hint}</dd>}
        </div>
      ))}
    </dl>
  )
}

function CostSplit({ split }: Pick<Report, 'split'>) {
  return (
    <Panel title="Reparto de los costos">
      <div className="px-5 pb-5">
        <div className="flex h-5 gap-0.5 overflow-hidden rounded" aria-hidden="true">
          {split.map((part) => (
            <span
              key={part.label}
              className="min-w-1"
              style={{ flexGrow: part.pct, background: `var(--chart-${part.slot})` }}
            />
          ))}
        </div>
        <ul className="mt-3 flex flex-wrap gap-x-6 gap-y-2 text-sm tabular-nums">
          {split.map((part) => (
            <li key={part.label} className="flex items-center gap-2">
              <span
                className="size-2.5 shrink-0 rounded-sm"
                style={{ background: `var(--chart-${part.slot})` }}
                aria-hidden="true"
              />
              <span className="text-ink-secondary">{part.label}</span>
              <span className="font-mono font-medium text-ink">{part.value}</span>
              <span className="text-xs text-ink-secondary">{part.pctText}</span>
            </li>
          ))}
        </ul>
      </div>
    </Panel>
  )
}

export default function Informes() {
  const { tab = 'general' } = useParams()
  const [params, setParams] = useSearchParams()
  const navigate = useNavigate()
  const path = `reports/${encodeURIComponent(tab)}?${params}`
  const { data: report, loading, error, retry } = useServerData<Report>(path)

  if (error) return <LoadError message={error} onRetry={retry} />
  if (!report) return <PageSkeleton />

  const { cards, split, charts, tables, note } = report
  const empty = charts.length === 0 && tables.every((t) => t.rows.length === 0)
  return (
    <div
      className={cn('space-y-5 transition-opacity', loading && 'opacity-60')}
      aria-busy={loading}
    >
      <div className="flex flex-wrap items-start justify-between gap-3">
        <FilterChips
          label="Tipo de informe"
          value={tab}
          onChange={(next) => void navigate(`/informes/${next}?${params}`)}
          options={report.tabs}
        />
        <Button asChild size="sm">
          <a href={`/api/${path}&format=csv`} download>
            <Download /> CSV
          </a>
        </Button>
      </div>

      <ReportFilters
        report={report}
        params={params}
        onChange={(change) =>
          setParams(
            (current) => {
              change(current)
              return current
            },
            { replace: true },
          )
        }
      />
      <p className="text-xs tabular-nums text-ink-secondary">{report.periodLabel}</p>

      {note && (
        <p className="flex items-center gap-2 rounded-lg border border-line bg-surface px-4 py-3 text-xs text-ink-secondary">
          <Info className="size-4 shrink-0" aria-hidden="true" /> {note}
        </p>
      )}
      {cards.length > 0 && <Cards cards={cards} />}
      {split.length > 0 && <CostSplit split={split} />}
      {charts.length > 0 && (
        <div className="grid grid-cols-1 items-start gap-5 lg:grid-cols-2">
          {charts.map((chart) => (
            <Panel key={chart.id} title={chart.title} description={chart.subtitle || undefined}>
              <ReportChart chart={chart} />
              <details className="group border-t border-line">
                <summary className="cursor-pointer px-5 py-3 text-xs font-medium text-cyan">
                  Ver como tabla
                </summary>
                <ReportTable table={chart.table} />
              </details>
            </Panel>
          ))}
        </div>
      )}
      {tables.map(
        (table) =>
          table.rows.length > 0 && (
            <Panel key={`${tab}-${table.title}`} title={table.title}>
              <ReportTable table={table} />
            </Panel>
          ),
      )}
      {empty && (
        <div className="rounded-xl border border-line bg-surface">
          <EmptyState
            icon={Info}
            title="No hay datos para este periodo y estos vehículos"
            description="Prueba con un periodo más largo o con todos los vehículos."
          />
        </div>
      )}
    </div>
  )
}
