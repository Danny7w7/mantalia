import type { ReactNode } from 'react'
import { toneBadge, toneFill } from '@/components/fleet/tone'
import { cn } from '@/lib/utils'
import type { StatusTone } from '@/types/fleet'

interface StatusPillProps {
  tone: StatusTone
  children: ReactNode
  className?: string
}

export function StatusPill({ tone, children, className }: StatusPillProps) {
  return (
    <span
      className={cn(
        'inline-flex h-6 max-w-full items-center gap-1.5 whitespace-nowrap rounded-full border px-2 text-xs font-medium tabular-nums',
        toneBadge[tone],
        className,
      )}
    >
      <span className={cn('size-1.5 shrink-0 rounded-full', toneFill[tone])} aria-hidden="true" />
      <span className="truncate">{children}</span>
    </span>
  )
}
