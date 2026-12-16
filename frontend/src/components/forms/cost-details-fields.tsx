import { ChevronDown } from 'lucide-react'
import { useState } from 'react'
import { ChoicePicker } from '@/components/forms/choice-picker'
import { Field } from '@/components/forms/field'
import { MoneyInput } from '@/components/forms/money-input'
import { Input } from '@/components/ui/input'
import { Select } from '@/components/ui/select'
import { normalize } from '@/lib/format'
import { cn } from '@/lib/utils'
import { useFleet } from '@/store/fleet-store'
import type { CostDetails } from '@/types/fleet'

/** `Select` no admite una opción vacía. */
const NOBODY = 'nobody'

interface CostDetailsFieldsProps {
  value: CostDetails
  onChange: (value: CostDetails) => void
  timeError?: string | false
  discountError?: string | false
  /** En un ingreso no hay motivo ni descuento. */
  income?: boolean
  /** El pago de un contrato es de su conductor: no se elige. */
  fixedDriver?: boolean
}

/** Lo que casi nunca hace falta: queda plegado si no hay nada escrito. */
export function CostDetailsFields({
  value,
  onChange,
  timeError,
  discountError,
  income,
  fixedDriver,
}: CostDetailsFieldsProps) {
  const { data } = useFleet()
  const { driverId, reason, paymentMethod, discount } = value
  const [toggled, setToggled] = useState(Boolean(driverId || reason || paymentMethod || discount))
  const open = toggled || Boolean(timeError || discountError)

  const people = [
    { value: NOBODY, label: 'Sin indicar' },
    ...data.people.map(({ id, name }) => ({ value: id, label: name })),
  ]
  if (driverId && !data.people.some((p) => p.id === driverId)) {
    const name = data.drivers.find((d) => d.id === driverId)?.name
    people.push({ value: driverId, label: name ?? 'Persona inactiva' })
  }

  /** Un elemento de una lista de la cuenta, por su nombre. */
  const named = (key: 'reason' | 'paymentMethod', label: string, list: string[]) => {
    const names = [...new Set([...list, value[key]])].filter(Boolean)
    return (
      <Field label={label}>
        {(control) => (
          <ChoicePicker
            {...control}
            optional
            noun={label.toLowerCase()}
            choices={names.map((name) => ({ key: name, label: name }))}
            value={value[key]}
            onChange={(name) => onChange({ ...value, [key]: name })}
            onAdd={(name) => names.find((n) => normalize(n) === normalize(name)) ?? name}
          />
        )}
      </Field>
    )
  }

  return (
    <div className="rounded-xl border border-line">
      <button
        type="button"
        aria-expanded={open}
        onClick={() => setToggled(!open)}
        className="flex min-h-11 w-full items-center justify-between rounded-xl px-4 text-sm font-medium text-ink"
      >
        Más detalles
        <ChevronDown
          aria-hidden="true"
          className={cn('size-4 text-ink-secondary transition-transform', open && 'rotate-180')}
        />
      </button>
      {open && (
        <div className="grid grid-cols-2 gap-3 px-4 pb-4 pt-1">
          <Field label="Hora" error={timeError}>
            {(control) => (
              <Input
                {...control}
                type="time"
                value={value.time ?? ''}
                onChange={(event) => onChange({ ...value, time: event.target.value || null })}
                className="tabular-nums"
              />
            )}
          </Field>
          {!income && (
            <>
              <Field label="Descuento" error={discountError}>
                {(control) => (
                  <MoneyInput
                    {...control}
                    value={discount || null}
                    onChange={(next) => onChange({ ...value, discount: next ?? 0 })}
                  />
                )}
              </Field>
              {named('reason', 'Motivo', data.reasons)}
            </>
          )}
          {named('paymentMethod', 'Método de pago', data.paymentMethods)}
          {data.people.length > 0 && !fixedDriver && (
            <Field label="Conductor" className="col-span-2">
              {({ id }) => (
                <Select
                  id={id}
                  value={driverId ?? NOBODY}
                  options={people}
                  onValueChange={(next) =>
                    onChange({ ...value, driverId: next === NOBODY ? null : next })
                  }
                />
              )}
            </Field>
          )}
        </div>
      )}
    </div>
  )
}
