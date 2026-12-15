import { toneFill } from '@/components/fleet/tone'
import { cn } from '@/lib/utils'
import type { StatusTone } from '@/types/fleet'

interface MeterProps {
  /** De 0 a 1. */
  value: number
  label: string
  tone?: StatusTone
  className?: string
}

export function Meter({ value, label, tone, className }: MeterProps) {
  const percent = Math.round(Math.min(1, Math.max(0, value)) * 100)
  return (
    <div
      role="progressbar"
      aria-label={label}
      aria-valuenow={percent}
      aria-valuemin={0}
      aria-valuemax={100}
      className={cn('h-1.5 overflow-hidden rounded-full bg-line', className)}
    >
      <div
        className={cn(
          'h-full rounded-full transition-[width] duration-500',
          tone ? toneFill[tone] : 'bg-cyan',
        )}
        style={{ width: `${percent}%` }}
      />
    </div>
  )
}
