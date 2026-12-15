import { cn } from '@/lib/utils'

interface SegmentedControlProps<T extends string> {
  label: string
  value: T
  onChange: (value: T) => void
  options: { value: T; label: string }[]
  size?: 'sm' | 'md'
}

/** Pocas opciones excluyentes, todas a la vista. */
export function SegmentedControl<T extends string>({
  label,
  value,
  onChange,
  options,
  size = 'md',
}: SegmentedControlProps<T>) {
  return (
    <div
      role="group"
      aria-label={label}
      className={cn(
        'shrink-0 rounded-lg border border-line bg-canvas p-0.5',
        size === 'sm' ? 'flex' : 'grid grid-cols-2 sm:flex',
      )}
    >
      {options.map((option) => (
        <button
          key={option.value}
          type="button"
          aria-pressed={option.value === value}
          onClick={() => onChange(option.value)}
          className={cn(
            'whitespace-nowrap rounded-md font-medium text-ink-secondary transition-colors hover:text-ink aria-pressed:bg-elevated aria-pressed:text-cyan',
            size === 'sm' ? 'h-6 px-2 text-[11px]' : 'h-9 flex-1 px-3 text-xs',
          )}
        >
          {option.label}
        </button>
      ))}
    </div>
  )
}
