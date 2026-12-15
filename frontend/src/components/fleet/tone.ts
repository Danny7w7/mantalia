import type { StatusTone } from '@/types/fleet'

/** Fondo al 12 %, borde al 25 % y texto al 100 % (SYSTEM_RULES.md, 2.2). */
export const toneBadge: Record<StatusTone, string> = {
  active: 'border-active/25 bg-active/12 text-active',
  warning: 'border-warning/25 bg-warning/12 text-warning',
  danger: 'border-danger/25 bg-danger/12 text-danger',
  idle: 'border-idle/25 bg-idle/12 text-ink-secondary',
}

export const toneFill: Record<StatusTone, string> = {
  active: 'bg-active',
  warning: 'bg-warning',
  danger: 'bg-danger',
  idle: 'bg-idle',
}

export const toneText: Record<StatusTone, string> = {
  active: 'text-active',
  warning: 'text-warning',
  danger: 'text-danger',
  idle: 'text-ink-secondary',
}

export const toneBorderLeft: Record<StatusTone, string> = {
  active: 'border-l-active',
  warning: 'border-l-warning',
  danger: 'border-l-danger',
  idle: 'border-l-idle',
}
