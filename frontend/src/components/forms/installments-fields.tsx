import { Checkbox } from '@/components/forms/checkbox'
import { Field } from '@/components/forms/field'
import { NumberInput } from '@/components/forms/number-input'
import { Input } from '@/components/ui/input'
import { Select } from '@/components/ui/select'
import type { InstallmentPeriod, Installments, ISODate } from '@/types/fleet'

const PERIODS: { value: InstallmentPeriod; label: string }[] = [
  { value: 'monthly', label: 'Mensual' },
  { value: 'biweekly', label: 'Cada 15 días' },
  { value: 'weekly', label: 'Semanal' },
]

interface InstallmentsFieldsProps {
  value: Installments | null
  onChange: (value: Installments | null) => void
  /** Fecha del gasto: la primera cuota, si no se cambia. */
  startsOn: ISODate
  error?: string | false
}

export function InstallmentsFields({ value, onChange, startsOn, error }: InstallmentsFieldsProps) {
  return (
    <div className="space-y-2">
      <Checkbox
        checked={value !== null}
        onChange={(on) => onChange(on ? { count: 2, firstOn: startsOn, period: 'monthly' } : null)}
      >
        Se paga en cuotas
      </Checkbox>
      {value && (
        <div className="grid grid-cols-2 gap-3 sm:grid-cols-3">
          <Field label="Cuotas">
            {(control) => (
              <NumberInput
                {...control}
                aria-invalid={Boolean(error)}
                value={value.count || null}
                onChange={(count) => onChange({ ...value, count: count ?? 0 })}
              />
            )}
          </Field>
          <Field label="Frecuencia">
            {({ id }) => (
              <Select
                id={id}
                value={value.period}
                options={PERIODS}
                onValueChange={(period) => onChange({ ...value, period })}
              />
            )}
          </Field>
          <Field label="Primera cuota" className="col-span-2 sm:col-span-1">
            {(control) => (
              <Input
                {...control}
                type="date"
                value={value.firstOn}
                onChange={(event) => onChange({ ...value, firstOn: event.target.value })}
                className="tabular-nums"
              />
            )}
          </Field>
          {error && (
            <p role="alert" className="col-span-full text-xs text-danger">
              {error}
            </p>
          )}
        </div>
      )}
    </div>
  )
}
