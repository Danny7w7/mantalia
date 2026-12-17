import { Check } from 'lucide-react'
import { colorLabel, VEHICLE_COLORS } from '@/lib/catalog'
import { cn } from '@/lib/utils'

interface ColorPickerProps {
  id: string
  value: string | null
  onChange: (hex: string) => void
  'aria-invalid'?: boolean
  'aria-describedby'?: string
}

const swatch =
  'relative flex size-9 cursor-pointer items-center justify-center rounded-lg border border-white/25 has-[:checked]:ring-2 has-[:checked]:ring-cyan has-[:checked]:ring-offset-2 has-[:checked]:ring-offset-surface has-[:focus-visible]:outline has-[:focus-visible]:outline-2 has-[:focus-visible]:outline-offset-2 has-[:focus-visible]:outline-cyan'

const Mark = () => (
  <span className="flex size-5 items-center justify-center rounded-full bg-canvas/80 text-ink">
    <Check className="size-3.5" aria-hidden="true" />
  </span>
)

/** Los colores más comunes y, para el resto, uno a la medida. */
export function ColorPicker({ id, value, onChange, ...props }: ColorPickerProps) {
  const custom = value !== null && !VEHICLE_COLORS.some(({ hex }) => hex === value)
  return (
    <div>
      <div
        id={id}
        role="radiogroup"
        aria-label="Color"
        className={cn(
          'flex flex-wrap gap-2.5 rounded-lg',
          props['aria-invalid'] && 'outline outline-1 outline-offset-4 outline-danger',
        )}
        {...props}
      >
        {VEHICLE_COLORS.map(({ hex, label }) => (
          <label key={hex} title={label} className={swatch} style={{ background: hex }}>
            <input
              type="radio"
              name={id}
              className="sr-only"
              aria-label={label}
              checked={value === hex}
              onChange={() => onChange(hex)}
            />
            {value === hex && <Mark />}
          </label>
        ))}
        <label
          title="Otro color"
          className={cn(
            swatch,
            custom && 'ring-2 ring-cyan ring-offset-2 ring-offset-surface',
            !custom &&
              'bg-[conic-gradient(#ef4444,#eab308,#22c55e,#06b6d4,#3b82f6,#a855f7,#ef4444)]',
          )}
          style={custom ? { background: value } : undefined}
        >
          <input
            type="color"
            aria-label="Otro color"
            className="absolute inset-0 size-full cursor-pointer opacity-0"
            value={value ?? '#808080'}
            onChange={(event) => onChange(event.target.value.toLowerCase())}
          />
          {custom && <Mark />}
        </label>
      </div>
      {value && <p className="mt-2 text-xs text-ink-secondary">{colorLabel(value)}</p>}
    </div>
  )
}
