import { toneText } from '@/components/fleet/tone'
import { formatMoney } from '@/lib/format'
import { cn } from '@/lib/utils'
import type { StatusTone } from '@/types/fleet'

interface CurrencyTextProps {
  value: number
  /** Sin tono hereda el color del texto que lo rodea. */
  tone?: StatusTone
  /** JetBrains Mono, para los montos críticos. */
  mono?: boolean
  className?: string
}

export function CurrencyText({ value, tone, mono, className }: CurrencyTextProps) {
  return (
    <span
      className={cn(
        'whitespace-nowrap tabular-nums',
        mono && 'font-mono tracking-tight',
        tone && toneText[tone],
        className,
      )}
    >
      {formatMoney(value)}
    </span>
  )
}
