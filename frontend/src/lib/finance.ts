import { addDays, addMonths, daysBetween } from '@/lib/dates'
import { chargeAmount } from '@/lib/rates'
import type { ContractTerms, ISODate, PaymentRecord } from '@/types/fleet'

/** Una cuota: cuándo vence y cuánto vale. */
export interface Charge {
  date: ISODate
  amount: number
}

export interface FinanceSummary {
  /** `overdue` solo si hay cuotas de días anteriores sin cubrir. */
  status: 'current' | 'overdue'
  /** Suma de las cuotas hasta hoy. */
  charged: number
  /** Todo lo exigible hasta hoy que no está pagado (mora + cuota de hoy). */
  balance: number
  overdueAmount: number
  overdueDays: number
  /** Parte sin cubrir de la cuota que vence hoy. */
  dueToday: number
  /** Valor de la cuota que vence hoy, esté paga o no. */
  chargedToday: number
  /** Saldo a favor del conductor por pagos adelantados. */
  credit: number
  /** Pagado a cuotas, sin el depósito. */
  totalPaid: number
  /** Depósito recibido. Solo cubre cuotas cuando el contrato se cierra. */
  deposit: number
  installmentsPaid: number
  /** Lo que falta para completar una liberación; `null` en los demás contratos. */
  remaining: number | null
  /** Primera cuota sin cubrir; `null` si ya no quedan cuotas. */
  nextDueOn: ISODate | null
}

/** Tope de periodos que se recorren, por si una tarifa queda toda en cero. */
const MAX_STEPS = 6_000

/** Cuotas en orden, sin los días en cero: un día sin cuota no es una cuota paga. */
function* charges(terms: ContractTerms): Generator<Charge> {
  const limit = terms.kind === 'rent_to_own' ? terms.totalInstallments : Infinity
  const ends = [terms.closedOn, terms.kind === 'lease' ? terms.endsOn : null]

  for (let step = 0, issued = 0; issued < limit && step < MAX_STEPS; step++) {
    const date = stepDate(terms, step)
    if (ends.some((end) => end !== null && date > end)) return
    const amount = chargeAmount(terms, date)
    if (amount <= 0) continue
    issued++
    yield { date, amount }
  }
}

function stepDate({ startsOn, frequency }: ContractTerms, step: number): ISODate {
  switch (frequency) {
    case 'daily':
      return addDays(startsOn, step)
    case 'weekly':
      return addDays(startsOn, step * 7)
    case 'biweekly':
      return addDays(startsOn, step * 14)
    case 'monthly':
      return addMonths(startsOn, step)
  }
}

const sum = (items: { amount: number }[]) => items.reduce((total, i) => total + i.amount, 0)

/** Cuotas desde el inicio del contrato hasta `until`, incluido. */
export function chargesUntil(terms: ContractTerms, until: ISODate): Charge[] {
  const list: Charge[] = []
  for (const charge of charges(terms)) {
    if (charge.date > until) break
    list.push(charge)
  }
  return list
}

/** Las primeras `count` cuotas que `paid` no alcanza a cubrir completas. */
export function uncoveredCharges(terms: ContractTerms, paid: number, count: number): Charge[] {
  const list: Charge[] = []
  let total = 0
  for (const charge of charges(terms)) {
    if (list.length === count) break
    total += charge.amount
    if (total > paid) list.push(charge)
  }
  return list
}

/** Los pagos cubren siempre la cuota más antigua primero. */
export function summarizeFinance(
  terms: ContractTerms,
  payments: PaymentRecord[],
  today: ISODate,
): FinanceSummary {
  const due = chargesUntil(terms, today)
  const totalPaid = sum(payments.filter((p) => !p.isDeposit))
  const deposit = sum(payments.filter((p) => p.isDeposit))
  const covered = totalPaid + (terms.closedOn !== null ? deposit : 0)
  const charged = sum(due)
  const balance = Math.max(0, charged - covered)
  const last = due.at(-1)
  const chargedToday = last?.date === today ? last.amount : 0
  const overdueAmount = Math.max(0, balance - chargedToday)
  const nextDueOn = uncoveredCharges(terms, covered, 1)[0]?.date ?? null

  return {
    status: overdueAmount > 0 ? 'overdue' : 'current',
    charged,
    balance,
    overdueAmount,
    overdueDays: overdueAmount > 0 && nextDueOn ? daysBetween(nextDueOn, today) : 0,
    dueToday: balance - overdueAmount,
    chargedToday,
    credit: Math.max(0, covered - charged),
    totalPaid,
    deposit,
    installmentsPaid: countCovered(terms, covered),
    remaining:
      terms.kind === 'rent_to_own' ? Math.max(0, sum([...charges(terms)]) - covered) : null,
    nextDueOn,
  }
}

function countCovered(terms: ContractTerms, paid: number): number {
  let count = 0
  let total = 0
  for (const { amount } of charges(terms)) {
    total += amount
    if (total > paid) break
    count++
  }
  return count
}

/**
 * Cuánto se esperaba cobrar entre `from` y hoy, y cuánto de eso ya está
 * cubierto. Como los pagos cubren primero lo más antiguo, lo que falta siempre
 * son las cuotas más recientes.
 */
export function collectionInPeriod(
  terms: ContractTerms,
  finance: FinanceSummary,
  from: ISODate,
  today: ISODate,
): { expected: number; covered: number } {
  const expected = sum(chargesUntil(terms, today).filter((c) => c.date >= from))
  return { expected, covered: expected - Math.min(finance.balance, expected) }
}

/** Una cuota y lo que los pagos alcanzaron a cubrirle. */
export interface CoveredCharge extends Charge {
  covered: number
}

/** Las cuotas entre dos fechas con lo cubierto de cada una, para el calendario. */
export function coverageBetween(
  terms: ContractTerms,
  finance: FinanceSummary,
  from: ISODate,
  to: ISODate,
): CoveredCharge[] {
  let available = finance.totalPaid + (terms.closedOn !== null ? finance.deposit : 0)
  return chargesUntil(terms, to)
    .map((charge) => {
      const covered = Math.min(available, charge.amount)
      available -= covered
      return { ...charge, covered }
    })
    .filter((charge) => charge.date >= from)
}
