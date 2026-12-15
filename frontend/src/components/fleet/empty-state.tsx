import { CircleCheck, type LucideIcon } from 'lucide-react'
import type { ReactNode } from 'react'
import { cn } from '@/lib/utils'

interface EmptyStateProps {
  title: string
  description?: string
  /** `positive`: no hay nada pendiente, y eso es buena noticia. */
  tone?: 'positive' | 'neutral'
  icon?: LucideIcon
  action?: ReactNode
  className?: string
}

export function EmptyState({
  title,
  description,
  tone = 'neutral',
  icon: Icon = CircleCheck,
  action,
  className,
}: EmptyStateProps) {
  return (
    <div className={cn('flex flex-col items-center gap-2 px-6 py-10 text-center', className)}>
      <Icon
        className={cn('size-6', tone === 'positive' ? 'text-active' : 'text-ink-secondary')}
        aria-hidden="true"
      />
      <p className={cn('text-sm font-medium', tone === 'positive' ? 'text-active' : 'text-ink')}>
        {title}
      </p>
      {description && <p className="max-w-sm text-xs text-ink-secondary">{description}</p>}
      {action && <div className="mt-2">{action}</div>}
    </div>
  )
}
