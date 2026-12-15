import type { ReactNode } from 'react'
import { cn } from '@/lib/utils'

interface PanelProps {
  title: string
  description?: string
  /** Controles a la derecha del título. */
  actions?: ReactNode
  className?: string
  children: ReactNode
}

/** Superficie con título: la unidad con la que se arma cada vista. */
export function Panel({ title, description, actions, className, children }: PanelProps) {
  return (
    <section className={cn('min-w-0 rounded-xl border border-line bg-surface', className)}>
      <header className="flex flex-wrap items-center justify-between gap-x-4 gap-y-3 px-5 py-4">
        <div className="min-w-0">
          <h2 className="text-sm font-semibold text-ink">{title}</h2>
          {description && (
            <p className="mt-0.5 text-xs tabular-nums text-ink-secondary">{description}</p>
          )}
        </div>
        {actions}
      </header>
      {children}
    </section>
  )
}
