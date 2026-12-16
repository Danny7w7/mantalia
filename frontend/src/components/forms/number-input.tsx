import type { ComponentProps } from 'react'
import { Input } from '@/components/ui/input'
import { account } from '@/lib/account'
import { formatNumber } from '@/lib/format'
import { cn } from '@/lib/utils'

const currencySymbol =
  new Intl.NumberFormat(account.locale, { style: 'currency', currency: account.currency })
    .formatToParts(0)
    .find((part) => part.type === 'currency')?.value ?? account.currency

interface NumberInputProps extends Omit<ComponentProps<'input'>, 'value' | 'onChange' | 'type'> {
  value: number | null
  onChange: (value: number | null) => void
  unit?: 'money' | 'distance' | 'days'
  /** Otra unidad que la de la cuenta, al lado del número. */
  suffix?: string
}

const SUFFIX = { distance: account.distanceUnit, days: 'días' }

/** Enteros con separador de miles mientras se escribe. */
export function NumberInput({
  value,
  onChange,
  unit,
  suffix,
  className,
  ...props
}: NumberInputProps) {
  return (
    <div className="relative">
      {unit === 'money' && (
        <span className="pointer-events-none absolute left-3 top-1/2 -translate-y-1/2 text-sm text-ink-secondary">
          {currencySymbol}
        </span>
      )}
      <Input
        inputMode="numeric"
        autoComplete="off"
        value={value === null ? '' : formatNumber(value)}
        onChange={(event) => {
          const digits = event.target.value.replace(/\D/g, '').slice(0, 12)
          onChange(digits === '' ? null : Number(digits))
        }}
        onFocus={(event) => event.target.select()}
        className={cn(
          'tabular-nums',
          unit === 'money' && 'pl-8',
          unit === 'distance' && 'pr-10',
          unit === 'days' && 'pr-12',
          className,
        )}
        {...props}
      />
      {(unit === 'distance' || unit === 'days') && (
        <span className="pointer-events-none absolute right-3 top-1/2 -translate-y-1/2 text-sm text-ink-secondary">
          {suffix ?? SUFFIX[unit]}
        </span>
      )}
    </div>
  )
}
