import {
  Bar,
  BarChart,
  CartesianGrid,
  ReferenceLine,
  ResponsiveContainer,
  Tooltip,
  XAxis,
  YAxis,
} from 'recharts'
import { formatMoney, formatMoneyCompact } from '@/lib/format'

export interface BarDatum {
  key: string
  /** Etiqueta corta del eje. */
  label: string
  /** Nombre completo, para el detalle al pasar el cursor. */
  title: string
  value: number
}

interface BarSeriesProps {
  data: BarDatum[]
  /** Qué mide la barra; sale en el detalle y en la descripción accesible. */
  measure: string
  /** Promedio u objetivo: línea punteada con su nombre. */
  reference?: { label: string; value: number }
}

/** Cortes redondos (1, 2, 2,5 o 5 por potencia de diez) que cubren el máximo. */
function niceTicks(max: number): number[] {
  if (max <= 0) return [0]
  const rough = max / 4
  const power = 10 ** Math.floor(Math.log10(rough))
  const step = ([1, 2, 2.5, 5].find((n) => n * power >= rough) ?? 10) * power
  return Array.from({ length: Math.ceil(max / step) + 1 }, (_, i) => i * step)
}

const tick = { fill: 'var(--text-secondary)', fontSize: 11 }

/** Una sola serie de montos. El color es siempre Electric Cyan. */
export function BarSeries({ data, measure, reference }: BarSeriesProps) {
  const ticks = niceTicks(Math.max(...data.map((d) => d.value), reference?.value ?? 0))
  const summary = data.map((d) => `${d.title}: ${formatMoney(d.value)}`).join('; ')
  return (
    <figure className="px-3 pb-4">
      <div className="h-60 w-full tabular-nums" role="img" aria-label={`${measure}. ${summary}`}>
        <ResponsiveContainer width="100%" height="100%">
          <BarChart data={data} margin={{ top: 8, right: 8, bottom: 0, left: 0 }}>
            <CartesianGrid vertical={false} stroke="var(--border-subtle)" />
            <XAxis
              dataKey="label"
              tick={tick}
              tickLine={false}
              axisLine={{ stroke: 'var(--border-focus)' }}
              minTickGap={12}
            />
            <YAxis
              tick={tick}
              tickLine={false}
              axisLine={false}
              width={64}
              ticks={ticks}
              domain={[0, ticks.at(-1) ?? 0]}
              tickFormatter={formatMoneyCompact}
            />
            <Tooltip
              cursor={{ fill: 'var(--bg-elevated)' }}
              isAnimationActive={false}
              content={({ active, payload }) => {
                const datum = payload?.[0]?.payload as BarDatum | undefined
                if (!active || !datum) return null
                return (
                  <div className="rounded-lg border border-line-strong bg-elevated px-3 py-2 text-xs tabular-nums">
                    <p className="text-ink-secondary">{datum.title}</p>
                    <p className="mt-0.5 font-mono text-sm font-semibold text-ink">
                      {formatMoney(datum.value)}
                    </p>
                  </div>
                )
              }}
            />
            <Bar
              dataKey="value"
              name={measure}
              fill="var(--brand-secondary)"
              radius={[4, 4, 0, 0]}
              maxBarSize={24}
              isAnimationActive={false}
            />
            {reference && (
              <ReferenceLine
                y={reference.value}
                stroke="var(--text-secondary)"
                strokeWidth={1.5}
                strokeDasharray="6 4"
              />
            )}
          </BarChart>
        </ResponsiveContainer>
      </div>
      {reference && (
        <figcaption className="mt-2 flex items-center gap-2 px-2 text-xs tabular-nums text-ink-secondary">
          <svg width="20" height="2" aria-hidden="true">
            <line
              x1="0"
              x2="20"
              y1="1"
              y2="1"
              stroke="var(--text-secondary)"
              strokeWidth="1.5"
              strokeDasharray="6 4"
            />
          </svg>
          {reference.label}: {formatMoney(reference.value)}
        </figcaption>
      )}
    </figure>
  )
}
