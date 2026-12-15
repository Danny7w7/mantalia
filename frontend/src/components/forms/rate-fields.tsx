import { useState } from 'react'
import { Field } from '@/components/forms/field'
import { NumberInput } from '@/components/forms/number-input'
import { Button } from '@/components/ui/button'
import { formatWeekdayLong, formatWeekdayShort, WEEKDAYS } from '@/lib/dates'
import { formatNumber } from '@/lib/format'
import type { ChargeFrequency, Rate } from '@/types/fleet'

export interface RateDraft {
  amount: number | null
  byWeekday: Rate['byWeekday']
}

interface RateFieldsProps {
  value: RateDraft
  onChange: (value: RateDraft) => void
  frequency: ChargeFrequency
  error?: string | false
  autoFocus?: boolean
}

/** Valor de la cuota y, si es diaria, los días de la semana que valen distinto. */
export function RateFields({ value, onChange, frequency, error, autoFocus }: RateFieldsProps) {
  const { amount, byWeekday } = value
  const [open, setOpen] = useState(Object.keys(byWeekday).length > 0)
  return (
    <div className="space-y-3">
      <Field label="Valor de la cuota" error={error}>
        {(control) => (
          <NumberInput
            {...control}
            unit="money"
            data-autofocus={autoFocus || undefined}
            value={amount}
            onChange={(next) => onChange({ amount: next, byWeekday })}
          />
        )}
      </Field>
      {frequency === 'daily' && !open && (
        <Button variant="link" className="text-xs" onClick={() => setOpen(true)}>
          Cobrar distinto algunos días de la semana
        </Button>
      )}
      {frequency === 'daily' && open && (
        <fieldset>
          <legend className="text-xs font-medium text-ink-secondary">
            Valor por día de la semana
          </legend>
          <div className="mt-1.5 grid grid-cols-4 gap-2 sm:grid-cols-7">
            {WEEKDAYS.map((day) => (
              <label key={day} className="min-w-0 space-y-1 text-center">
                <span className="text-xs capitalize text-ink-secondary">
                  {formatWeekdayShort(day)}
                </span>
                <NumberInput
                  aria-label={`Valor del ${formatWeekdayLong(day)}`}
                  placeholder={amount === null ? '' : formatNumber(amount)}
                  value={byWeekday[day] ?? null}
                  onChange={(next) => {
                    const { [day]: _, ...rest } = byWeekday
                    onChange({ amount, byWeekday: next === null ? rest : { ...rest, [day]: next } })
                  }}
                  className="px-1 text-center"
                />
              </label>
            ))}
          </div>
          <p className="mt-1.5 text-xs text-ink-secondary">
            Vacío cobra el valor de la cuota. Con 0, ese día no se cobra.
          </p>
        </fieldset>
      )}
    </div>
  )
}
