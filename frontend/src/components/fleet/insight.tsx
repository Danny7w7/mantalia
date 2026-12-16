import type { RefuelInsight } from '@/types/server'

export const TREND = {
  good: 'text-active',
  bad: 'text-warning',
  neutral: 'text-ink-secondary',
}

/** Lo que rindió el tanque desde el repostaje anterior o hasta el siguiente. */
export function Insight({ insight }: { insight: RefuelInsight }) {
  return (
    <p className="mt-1 text-xs text-ink-secondary">
      <span className="text-ink">{insight.distance}</span> en {insight.days}
      {insight.consumption && (
        <>
          {' · '}
          <span className="text-ink">{insight.consumption}</span>
        </>
      )}
      {' · '}
      <span className="text-ink">{insight.costPerDistance}</span> {insight.perLabel.toLowerCase()}
      {' · '}
      <span className={TREND[insight.trendClass]}>{insight.trendText}</span>
    </p>
  )
}
