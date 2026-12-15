import { cn } from '@/lib/utils'

interface FilterChipsProps<T extends string> {
  label: string
  value: T
  onChange: (value: T) => void
  options: { value: T; label: string; count?: number }[]
}

/** Filtros rápidos de una sola opción. El activo va en Electric Cyan. */
export function FilterChips<T extends string>({
  label,
  value,
  onChange,
  options,
}: FilterChipsProps<T>) {
  return (
    <div role="group" aria-label={label} className="flex flex-wrap gap-2">
      {options.map((option) => {
        const selected = option.value === value
        return (
          <button
            key={option.value}
            type="button"
            aria-pressed={selected}
            onClick={() => onChange(option.value)}
            className={cn(
              'inline-flex h-8 items-center gap-1.5 whitespace-nowrap rounded-full border px-3 text-xs font-medium transition-colors',
              selected
                ? 'border-cyan/25 bg-cyan/12 text-cyan'
                : 'border-line text-ink-secondary hover:border-line-strong hover:text-ink',
            )}
          >
            {option.label}
            {option.count !== undefined && <span className="tabular-nums">{option.count}</span>}
          </button>
        )
      })}
    </div>
  )
}
