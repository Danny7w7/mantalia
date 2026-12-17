import { FREQUENCY_SUFFIX } from '@/lib/catalog'
import { formatWeekdayShort, WEEKDAYS, weekdayOf } from '@/lib/dates'
import { formatMoney } from '@/lib/format'
import type {
  ChargeFrequency,
  Contract,
  ContractTerms,
  ExtraCharge,
  ISODate,
  Rate,
  RateException,
  Weekday,
} from '@/types/fleet'

/** La tarifa que rige ese día. Antes de la primera, rige la primera. */
export function rateAt(terms: ContractTerms, date: ISODate): Rate {
  const rate = terms.rates.findLast((r) => r.from <= date) ?? terms.rates[0]
  if (!rate) throw new Error('El contrato no tiene tarifa')
  return rate
}

/** Lo que cobra la tarifa un día de la semana. */
export const weekdayAmount = (rate: Rate, weekday: Weekday) =>
  rate.byWeekday[weekday] ?? rate.amount

/** Lo que diría la tarifa ese día si no hubiera excepciones. */
export function regularAmount(terms: ContractTerms, date: ISODate): number {
  const rate = rateAt(terms, date)
  // En una cuota semanal o mensual, el día en que cae no cambia el valor.
  return terms.frequency === 'daily' ? weekdayAmount(rate, weekdayOf(date)) : rate.amount
}

export const exceptionAt = (terms: ContractTerms, date: ISODate): RateException | undefined =>
  terms.exceptions.findLast((e) => e.from <= date && date <= e.to)

/** Lo que se cobra ese día, ya con excepciones. */
export const chargeAmount = (terms: ContractTerms, date: ISODate): number =>
  exceptionAt(terms, date)?.amount ?? regularAmount(terms, date)

// ---------------------------------------------------------------------------
// Cambios. Devuelven un contrato nuevo.
// ---------------------------------------------------------------------------

/** Agrega una tarifa, o reemplaza la que empezaba el mismo día. */
export function withRate(contract: Contract, rate: Rate): Contract {
  const rates = [...contract.rates.filter((r) => r.from !== rate.from), rate]
  return { ...contract, rates: rates.sort((a, b) => a.from.localeCompare(b.from)) }
}

/** La primera tarifa no se quita: sin ella el contrato no tendría valor. */
export function withoutRate(contract: Contract, from: ISODate): Contract {
  return { ...contract, rates: contract.rates.filter((r, i) => i === 0 || r.from !== from) }
}

export function withException(contract: Contract, exception: RateException): Contract {
  return { ...contract, exceptions: [...contract.exceptions, exception] }
}

export function withoutException(contract: Contract, id: string): Contract {
  return { ...contract, exceptions: contract.exceptions.filter((e) => e.id !== id) }
}

/** Agrega un cobro adicional, o reemplaza el que tiene el mismo id. */
export function withCharge(contract: Contract, charge: ExtraCharge): Contract {
  const current = contract.charges ?? []
  const known = current.some((c) => c.id === charge.id)
  return {
    ...contract,
    charges: known
      ? current.map((c) => (c.id === charge.id ? charge : c))
      : [...current, charge],
  }
}

export function withoutCharge(contract: Contract, id: string): Contract {
  return { ...contract, charges: (contract.charges ?? []).filter((c) => c.id !== id) }
}

export function withDepositTarget(contract: Contract, depositTarget: number | null): Contract {
  return { ...contract, depositTarget }
}

// ---------------------------------------------------------------------------
// Texto
// ---------------------------------------------------------------------------

const capitalize = (text: string) => text.charAt(0).toUpperCase() + text.slice(1)
const amountText = (amount: number) => (amount === 0 ? 'sin cuota' : formatMoney(amount))

/** «$ 25.000 por día» o, si cambia en la semana, «Lun a sáb $ 25.000 · Dom $ 10.000». */
export function describeRate(rate: Rate, frequency: ChargeFrequency): string {
  const groups: { days: Weekday[]; amount: number }[] = []
  if (frequency === 'daily') {
    for (const day of WEEKDAYS) {
      const amount = weekdayAmount(rate, day)
      const last = groups.at(-1)
      if (last?.amount === amount) last.days.push(day)
      else groups.push({ days: [day], amount })
    }
  }
  if (groups.length <= 1) {
    return `${formatMoney(groups[0]?.amount ?? rate.amount)} ${FREQUENCY_SUFFIX[frequency]}`
  }
  return groups
    .map(({ days, amount }) => {
      const [first, last] = [days[0], days.at(-1)]
      if (first === undefined || last === undefined) return ''
      const range =
        first === last
          ? formatWeekdayShort(first)
          : `${formatWeekdayShort(first)} ${days.length === 2 ? 'y' : 'a'} ${formatWeekdayShort(last)}`
      return `${capitalize(range)} ${amountText(amount)}`
    })
    .join(' · ')
}
