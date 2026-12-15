import type { ReactNode } from 'react'

/** Pares etiqueta / valor de la ficha. */
export function DetailList({ items }: { items: [label: string, value: ReactNode][] }) {
  return (
    <dl className="divide-y divide-line rounded-xl border border-line">
      {items.map(([label, value]) => (
        <div key={label} className="flex items-center justify-between gap-4 px-4 py-2.5">
          <dt className="text-xs text-ink-secondary">{label}</dt>
          <dd className="text-right text-sm tabular-nums text-ink">{value}</dd>
        </div>
      ))}
    </dl>
  )
}

export function SectionTitle({ children, action }: { children: ReactNode; action?: ReactNode }) {
  return (
    <div className="flex min-h-9 items-center justify-between gap-3">
      <h3 className="text-sm font-semibold text-ink">{children}</h3>
      {action}
    </div>
  )
}
