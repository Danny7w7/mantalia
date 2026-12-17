import { Field } from '@/components/forms/field'
import { NumberInput } from '@/components/forms/number-input'
import { RateFields, type RateDraft } from '@/components/forms/rate-fields'
import { Input } from '@/components/ui/input'
import { Select } from '@/components/ui/select'
import { CONTRACT_LABEL, FREQUENCY_LABEL, options } from '@/lib/catalog'
import { isValidISODate } from '@/lib/dates'
import type { ChargeFrequency, ContractKind, ContractTerms, ISODate } from '@/types/fleet'

export interface ContractDraft extends RateDraft {
  kind: ContractKind
  frequency: ChargeFrequency
  installments: number | null
  startsOn: ISODate
}

export const newContractDraft = (startsOn: ISODate): ContractDraft => ({
  kind: 'daily_rental',
  frequency: 'daily',
  amount: null,
  byWeekday: {},
  installments: null,
  startsOn,
})

export function contractErrors({ amount, kind, installments, startsOn }: ContractDraft) {
  return {
    amount: !amount && 'Escribe el valor de la cuota',
    installments: kind === 'rent_to_own' && !installments && 'Escribe cuántas cuotas son',
    startsOn: !isValidISODate(startsOn) && 'Elige una fecha',
  }
}

/** Llamar solo cuando `contractErrors` no encuentra nada. */
export function buildTerms(draft: ContractDraft): ContractTerms {
  const { kind, frequency, amount, installments, startsOn } = draft
  const byWeekday = frequency === 'daily' ? draft.byWeekday : {}
  const base = {
    startsOn,
    closedOn: null,
    rates: [{ from: startsOn, amount: amount ?? 0, byWeekday }],
    exceptions: [],
    charges: [],
    depositTarget: null,
  }
  switch (kind) {
    case 'daily_rental':
      return { ...base, kind, frequency: 'daily' }
    case 'rent_to_own':
      return { ...base, kind, frequency, totalInstallments: installments ?? 0 }
    case 'lease':
      return { ...base, kind, frequency, endsOn: null }
  }
}

interface ContractFieldsProps {
  draft: ContractDraft
  onChange: (draft: ContractDraft) => void
  errors: Partial<Record<keyof ReturnType<typeof contractErrors>, string | false>>
}

/** Modalidad, inicio y tarifa. Lo comparten el vehículo nuevo y la asignación. */
export function ContractFields({ draft, onChange, errors }: ContractFieldsProps) {
  const set = (change: Partial<ContractDraft>) => onChange({ ...draft, ...change })
  return (
    <div className="space-y-3">
      <div className="grid grid-cols-2 gap-3">
        <Field label="Modalidad">
          {({ id }) => (
            <Select
              id={id}
              value={draft.kind}
              options={options(CONTRACT_LABEL)}
              onValueChange={(kind) =>
                set({ kind, frequency: kind === 'daily_rental' ? 'daily' : draft.frequency })
              }
            />
          )}
        </Field>
        <Field label="Primera cuota" error={errors.startsOn}>
          {(control) => (
            <Input
              {...control}
              type="date"
              value={draft.startsOn}
              onChange={(event) => set({ startsOn: event.target.value })}
              className="tabular-nums"
            />
          )}
        </Field>
        {draft.kind !== 'daily_rental' && (
          <Field label="Frecuencia">
            {({ id }) => (
              <Select
                id={id}
                value={draft.frequency}
                options={options(FREQUENCY_LABEL)}
                onValueChange={(frequency) => set({ frequency })}
              />
            )}
          </Field>
        )}
        {draft.kind === 'rent_to_own' && (
          <Field label="Número de cuotas" error={errors.installments}>
            {(control) => (
              <NumberInput
                {...control}
                value={draft.installments}
                onChange={(installments) => set({ installments })}
              />
            )}
          </Field>
        )}
      </div>
      <RateFields value={draft} onChange={set} frequency={draft.frequency} error={errors.amount} />
    </div>
  )
}
