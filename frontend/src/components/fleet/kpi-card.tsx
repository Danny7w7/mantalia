import type { LucideIcon } from 'lucide-react'
import type { ReactNode } from 'react'
import { cn } from '@/lib/utils'

interface KpiCardProps {
  label: string
  icon: LucideIcon
  value: ReactNode
  /** Control pequeño junto al título, como el cambio Día / Mes. */
  control?: ReactNode
  /** Detalle bajo la cifra. */
  children?: ReactNode
  className?: string
}

export function KpiCard({ label, icon: Icon, value, control, children, className }: KpiCardProps) {
  return (
    <section
      aria-label={label}
      className={cn(
        'flex min-w-0 flex-col rounded-xl border border-line bg-surface p-5',
        className,
      )}
    >
      <div className="flex h-7 items-center gap-2 text-ink-secondary">
        <Icon className="size-5 shrink-0" aria-hidden="true" />
        <h2 className="min-w-0 flex-1 truncate text-[13px] font-medium">{label}</h2>
        {control}
      </div>
      <p className="mt-3 truncate font-mono text-[26px] font-semibold leading-8 tracking-tight tabular-nums text-ink">
        {value}
      </p>
      {children && <div className="mt-3 text-xs tabular-nums text-ink-secondary">{children}</div>}
    </section>
  )
}
