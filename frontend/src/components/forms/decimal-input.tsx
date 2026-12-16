import { useState, type ComponentProps } from 'react'
import { Input } from '@/components/ui/input'
import { account } from '@/lib/account'
import { formatQuantity } from '@/lib/format'
import { cn } from '@/lib/utils'

const separator = (type: 'decimal' | 'group') =>
  new Intl.NumberFormat(account.locale).formatToParts(12_345.6).find((part) => part.type === type)
    ?.value
const DECIMAL = separator('decimal') ?? '.'
const GROUP = separator('group')

interface DecimalInputProps extends Omit<ComponentProps<'input'>, 'value' | 'onChange' | 'type'> {
  value: number | null
  onChange: (value: number | null) => void
  /** En un precio, el separador de miles no es decimal; en una cantidad, los dos sirven. */
  price?: boolean
  suffix?: string
}

/** Número con decimales. Los miles se separan al salir del campo. */
export function DecimalInput({
  value,
  onChange,
  price,
  suffix,
  className,
  ...props
}: DecimalInputProps) {
  /** Lo que se está escribiendo; `null` si el campo no tiene el foco. */
  const [draft, setDraft] = useState<string | null>(null)
  return (
    <div className="relative">
      <Input
        inputMode="decimal"
        autoComplete="off"
        value={draft ?? (value === null ? '' : formatQuantity(value))}
        onFocus={(event) => {
          setDraft(value === null ? '' : String(value).replace('.', DECIMAL))
          const field = event.target
          // Después de pintar el valor sin separador de miles.
          requestAnimationFrame(() => field.select())
        }}
        onBlur={() => setDraft(null)}
        onChange={(event) => {
          const typed =
            price && GROUP ? event.target.value.replaceAll(GROUP, '') : event.target.value
          const [whole = '', ...rest] = typed.replace(/[^\d.,]/g, '').split(/[.,]/)
          const decimals = rest.join('').slice(0, 3)
          const digits = whole.slice(0, 9)
          setDraft(rest.length > 0 ? `${digits}${DECIMAL}${decimals}` : digits)
          onChange(digits || decimals ? Number(`${digits || 0}.${decimals || 0}`) : null)
        }}
        className={cn('tabular-nums', suffix && 'pr-12', className)}
        {...props}
      />
      {suffix && (
        <span className="pointer-events-none absolute right-3 top-1/2 -translate-y-1/2 text-sm text-ink-secondary">
          {suffix}
        </span>
      )}
    </div>
  )
}
