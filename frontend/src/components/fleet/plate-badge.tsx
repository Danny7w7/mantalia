import { toneBorderLeft } from '@/components/fleet/tone'
import { cn } from '@/lib/utils'
import type { StatusTone } from '@/types/fleet'

const sizes = {
  sm: 'h-6 px-1.5 text-xs',
  md: 'h-7 px-2 text-[13px]',
  lg: 'h-9 px-3 text-lg',
}

interface PlateBadgeProps {
  plate: string
  tone: StatusTone
  size?: keyof typeof sizes
  className?: string
}

/** Placa estilo matrícula. El borde izquierdo lleva el estado del vehículo. */
export function PlateBadge({ plate, tone, size = 'md', className }: PlateBadgeProps) {
  return (
    <span
      className={cn(
        'inline-flex shrink-0 items-center whitespace-nowrap rounded-md border border-l-[3px] border-line-strong bg-canvas font-mono font-semibold tabular-nums tracking-wide text-ink',
        sizes[size],
        toneBorderLeft[tone],
        className,
      )}
    >
      {plate}
    </span>
  )
}
