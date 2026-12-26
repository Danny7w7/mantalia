import type { ComponentProps } from 'react'
import {
  Bar,
  CartesianGrid,
  ComposedChart,
  Line,
  Rectangle,
  ResponsiveContainer,
  Tooltip,
  XAxis,
  YAxis,
} from 'recharts'
import { dateTicks, dayNumber } from '@/lib/date-ticks'
import { addDays, formatDayMonth, formatMonthShort } from '@/lib/dates'
import { formatMoney, formatMoneyCompact, formatQuantity } from '@/lib/format'
import { cn } from '@/lib/utils'
import type { ReportChart as Chart } from '@/types/server'

const tick = { fill: 'var(--text-secondary)', fontSize: 11 }
const color = (slot: number) => `var(--chart-${slot})`

interface Datum {
  index: number
  label: string
  day: number | null
  [series: `s${number}`]: number | null
}

/** Cuadrito de las barras o raya de las líneas. */
function Key({ slot, line }: { slot: number; line: boolean }) {
  return (
    <span
      className={cn('shrink-0', line ? 'h-0.5 w-4 rounded-full' : 'size-2.5 rounded-sm')}
      style={{ background: color(slot) }}
      aria-hidden="true"
    />
  )
}

/** Barras, barras acostadas o líneas, con los datos que manda un informe. */
export function ReportChart({ chart }: { chart: Chart }) {
  const { kind, stacked, money, unit, labels, dates, series } = chart.data
  const horizontal = kind === 'hbar'
  const dated = kind === 'line' && dates.length === labels.length
  const rows = labels.map((label, index) => {
    const datum: Datum = { index, label, day: dated ? dayNumber(dates[index] ?? '') : null }
    series.forEach((s, i) => (datum[`s${i}`] = s.data[index] ?? null))
    return datum
  })
  const bars = series.flatMap((s, i) => (s.line ? [] : [i]))
  const lines = series.flatMap((s, i) => (s.line ? [i] : []))
  /** En la de costos e ingresos solo se nombra lo que tuvo movimiento. */
  const legend = stacked ? series.filter((s) => s.data.some(Boolean)) : series
  const short = money ? formatMoneyCompact : formatQuantity

  /** Solo la punta de cada barra va redondeada, y entre segmentos queda un espacio. */
  const bar = (series: number) =>
    function Segment(props: ComponentProps<typeof Rectangle> & { payload?: Datum }) {
      const { payload, height = 0, y = 0, ...rest } = props
      const end =
        !stacked || bars.filter((i) => i > series).every((i) => !(payload?.[`s${i}`] ?? 0))
      const gap = end ? 0 : Math.min(2, Number(height))
      return (
        <Rectangle
          {...rest}
          y={Number(y) + gap}
          height={Number(height) - gap}
          radius={!end ? 0 : horizontal ? [0, 4, 4, 0] : [4, 4, 0, 0]}
        />
      )
    }

  const values = { tick, tickLine: false, axisLine: false, tickFormatter: short, tickCount: 5 }
  const days = rows.flatMap((r) => r.day ?? [])
  const ticks = dated ? dateTicks(Math.min(...days), Math.max(...days)) : undefined

  return (
    <figure className="px-3 pb-3">
      {series.length > 1 && legend.length > 0 && (
        <ul className="mb-2 flex flex-wrap gap-x-4 gap-y-1 px-2 text-xs text-ink-secondary">
          {legend.map((s) => (
            <li key={s.name} className="flex items-center gap-1.5">
              <Key slot={s.slot} line={s.line} /> {s.name}
            </li>
          ))}
        </ul>
      )}
      <div
        className="w-full tabular-nums"
        style={{ height: horizontal ? Math.max(120, labels.length * 34 + 40) : 260 }}
        role="img"
        aria-label={`${chart.title}. Los valores están en la tabla de abajo.`}
      >
        <ResponsiveContainer width="100%" height="100%">
          <ComposedChart
            data={rows}
            layout={horizontal ? 'vertical' : 'horizontal'}
            margin={{ top: 8, right: horizontal ? 28 : 12, bottom: 0, left: 0 }}
          >
            <CartesianGrid
              vertical={horizontal}
              horizontal={!horizontal}
              stroke="var(--border-subtle)"
            />
            {horizontal ? (
              <>
                <XAxis type="number" {...values} />
                <YAxis
                  type="category"
                  dataKey="label"
                  tick={tick}
                  tickLine={false}
                  axisLine={{ stroke: 'var(--border-focus)' }}
                  width={132}
                  interval={0}
                  tickFormatter={(label: string) =>
                    label.length > 20 ? `${label.slice(0, 19)}…` : label
                  }
                />
              </>
            ) : (
              <>
                {dated ? (
                  <XAxis
                    type="number"
                    dataKey="day"
                    domain={['dataMin', 'dataMax']}
                    ticks={ticks?.days}
                    tickFormatter={(day: number) => {
                      const date = addDays('1970-01-01', day)
                      return ticks?.monthly ? formatMonthShort(date) : formatDayMonth(date)
                    }}
                    tick={tick}
                    tickLine={false}
                    axisLine={{ stroke: 'var(--border-focus)' }}
                    padding={{ left: 12, right: 12 }}
                  />
                ) : (
                  <XAxis
                    dataKey="label"
                    tick={tick}
                    tickLine={false}
                    axisLine={{ stroke: 'var(--border-focus)' }}
                    minTickGap={12}
                  />
                )}
                <YAxis
                  {...values}
                  width={64}
                  domain={kind === 'line' ? ['auto', 'auto'] : [0, 'auto']}
                />
              </>
            )}
            <Tooltip
              cursor={{ stroke: 'var(--border-focus)' }}
              isAnimationActive={false}
              content={({ active, payload }) => {
                const datum = payload?.[0]?.payload as Datum | undefined
                if (!active || !datum) return null
                const sum = (slots: number[]) =>
                  slots.reduce((total, i) => total + (datum[`s${i}`] ?? 0), 0)
                const costs = sum(bars)
                const balance = sum(lines) - costs
                const empty = stacked && series.every((_, i) => !datum[`s${i}`])
                return (
                  <div className="rounded-lg border border-line-strong bg-elevated px-3 py-2 text-xs tabular-nums">
                    <p className="text-ink-secondary">{datum.label}</p>
                    {empty && <p className="mt-1 text-ink">Sin movimientos</p>}
                    {series.map((s, i) =>
                      stacked && !datum[`s${i}`] ? null : (
                        <p key={s.name} className="mt-1 flex items-center gap-2">
                          {series.length > 1 && <Key slot={s.slot} line={s.line} />}
                          {/* El servidor ya le puso el formato y la unidad. */}
                          <span className="font-mono font-semibold text-ink">
                            {chart.table.rows[datum.index]?.[i + 1]?.text}
                          </span>
                          {series.length > 1 && (
                            <span className="text-ink-secondary">{s.name}</span>
                          )}
                        </p>
                      ),
                    )}
                    {stacked && money && !empty && (
                      <div className="mt-1.5 space-y-1 border-t border-line pt-1.5 text-ink-secondary">
                        {costs !== 0 && (
                          <p>
                            Total de costos:{' '}
                            <span className="font-mono text-ink">{formatMoney(costs)}</span>
                          </p>
                        )}
                        <p>
                          Balance:{' '}
                          <span
                            className={cn(
                              'font-mono font-semibold',
                              balance > 0
                                ? 'text-active'
                                : balance < 0
                                  ? 'text-danger'
                                  : 'text-ink',
                            )}
                          >
                            {balance > 0 && '+'}
                            {formatMoney(balance)}
                          </span>
                        </p>
                      </div>
                    )}
                  </div>
                )
              }}
            />
            {series.map((s, i) =>
              s.line ? (
                <Line
                  key={s.name}
                  dataKey={`s${i}`}
                  name={s.name}
                  stroke={color(s.slot)}
                  strokeWidth={2}
                  connectNulls
                  dot={
                    rows.length > 40
                      ? false
                      : { r: 4, fill: color(s.slot), stroke: 'var(--bg-surface)', strokeWidth: 2 }
                  }
                  activeDot={{ r: 5, stroke: 'var(--bg-surface)', strokeWidth: 2 }}
                  isAnimationActive={false}
                />
              ) : (
                <Bar
                  key={s.name}
                  dataKey={`s${i}`}
                  name={s.name}
                  stackId={stacked ? 'total' : undefined}
                  fill={color(s.slot)}
                  shape={bar(i)}
                  maxBarSize={24}
                  isAnimationActive={false}
                />
              ),
            )}
          </ComposedChart>
        </ResponsiveContainer>
      </div>
      {unit && <figcaption className="px-2 text-xs text-ink-secondary">En {unit}</figcaption>}
    </figure>
  )
}
