import { colorLabel } from '@/lib/catalog'
import { cn } from '@/lib/utils'

/** Sin la franja, el texto necesita su margen izquierdo. */
const plain = { sm: 'pl-1.5', md: 'pl-2', lg: 'pl-3' }

const sizes = {
  sm: 'h-6 gap-1.5 pr-1.5 text-xs',
  md: 'h-7 gap-2 pr-2 text-[13px]',
  lg: 'h-9 gap-3 pr-3 text-lg',
}

interface PlateBadgeProps {
  plate: string
  /** `#rrggbb` del vehículo; `null` si no se ha elegido. */
  color: string | null
  size?: keyof typeof sizes
  className?: string
}

/** Placa estilo matrícula. La franja izquierda lleva el color del vehículo. */
export function PlateBadge({ plate, color, size = 'md', className }: PlateBadgeProps) {
  return (
    <span
      title={color ? colorLabel(color) : undefined}
      className={cn(
        'inline-flex shrink-0 items-center overflow-hidden whitespace-nowrap rounded-md border border-line-strong bg-canvas font-mono font-semibold tabular-nums tracking-wide text-ink',
        sizes[size],
        !color && plain[size],
        className,
      )}
    >
      {color && (
        // El filo claro deja ver los colores oscuros sobre el fondo.
        <span
          aria-hidden="true"
          className="w-2 shrink-0 self-stretch border-r border-white/25"
          style={{ background: color }}
        />
      )}
      {plate}
    </span>
  )
}
