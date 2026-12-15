import { StatusPill } from '@/components/fleet/status-pill'
import { formatRelativeDays } from '@/lib/dates'
import type { StatusTone } from '@/types/fleet'

export function DocumentPill({ tone, daysLeft }: { tone: StatusTone; daysLeft: number }) {
  return (
    <StatusPill tone={tone}>
      {tone === 'active'
        ? 'Vigente'
        : `${daysLeft < 0 ? 'Venció' : 'Vence'} ${formatRelativeDays(daysLeft)}`}
    </StatusPill>
  )
}
