import { addDays, addMonths, daysBetween } from '@/lib/dates'
import { chargeAmount } from '@/lib/rates'
import type { ContractTerms, ExtraCharge, ISODate, PaymentRecord } from '@/types/fleet'

/** Una cuota: cuándo vence y cuánto vale. */
export interface Charge {
  date: ISODate
  amount: number
}

export interface FinanceSummary {
  /** `overdue` si hay cuotas o cobros adicionales de días anteriores sin cubrir. */
  status: 'current' | 'overdue'
  /** Suma de las cuotas de tarifa hasta hoy. */
  feesCharged: number
  /** Suma de los cobros adicionales exigibles hasta hoy. */
  extraCharged: number
  /** Total exigible hasta hoy (cuotas + cobros adicionales). */
  charged: number
  /** Parte de las cuotas hasta hoy sin cubrir. */
  feesBalance: number
  /** Parte de los cobros adicionales hasta hoy sin cubrir. */
  extraBalance: number
  /** Todo lo exigible hasta hoy que no está pagado (mora + lo de hoy). */
  balance: number
  overdueAmount: number
  overdueDays: number
  /** Parte sin cubrir de lo que vence hoy (cuota de hoy + cobros adicionales de hoy). */
  dueToday: number
  /** Valor de la cuota de tarifa que vence hoy, esté paga o no. */
  chargedToday: number
  /** Suma de los cobros adicionales con fecha hoy, estén pagos o no. */
  extraToday: number
  /** Saldo a favor del conductor por pagos adelantados. */
  credit: number
  /** Pagado a cuotas y cobros adicionales, sin el depósito. */
  totalPaid: number
  /** Dinero aplicado a cuotas (para el calendario y el avance de liberación). */
  feeCovered: number
  /** Dinero aplicado a cobros adicionales. */
  extraCovered: number
  /** Depósito recibido. Solo cubre la deuda cuando el contrato se cierra. */
  deposit: number
  /** Depósito acordado como garantía reembolsable; `null` si no se pactó un tope. */
  depositTarget: number | null
  /** Cuánto falta para completar el depósito acordado. */
  depositRemaining: number
  installmentsPaid: number
  /** Lo que falta para completar una liberación; `null` en los demás contratos. */
  remaining: number | null
  /** Primera obligación sin cubrir; `null` si ya no quedan cuotas ni cobros pendientes. */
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

function firstUncoveredDate(items: { date: ISODate; amount: number }[], paid: number): ISODate | null {
  let total = 0
  for (const item of items) {
    total += item.amount
    if (total > paid) return item.date
  }
  return null
}

function earliestDate(a: ISODate | null, b: ISODate | null): ISODate | null {
  if (!a) return b
  if (!b) return a
  return a < b ? a : b
}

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

/**
 * Resume la cuenta del contrato hasta `today`.
 *
 * Los pagos (más el depósito al cerrar) cubren en este orden:
 * 1) cuotas vencidas, 2) cobros adicionales vencidos, 3) cuota de hoy,
 * 4) cobros adicionales de hoy y 5) cuotas futuras (adelantos).
 */
export function summarizeFinance(
  terms: ContractTerms,
  payments: PaymentRecord[],
  today: ISODate,
): FinanceSummary {
  const due = chargesUntil(terms, today)
  const last = due.at(-1)
  const chargedToday = last?.date === today ? last.amount : 0
  const feesCharged = sum(due)
  const pastFeesTotal = feesCharged - chargedToday

  const allExtras = terms.charges ?? []
  const extrasDue = allExtras
    .filter((c) => c.date <= today)
    .toSorted((a, b) => a.date.localeCompare(b.date))
  const pastExtras = extrasDue.filter((c) => c.date < today)
  const todayExtras = extrasDue.filter((c) => c.date === today)
  const pastExtrasTotal = sum(pastExtras)
  const extraToday = sum(todayExtras)
  const extraCharged = pastExtrasTotal + extraToday

  const totalPaid = sum(payments.filter((p) => !p.isDeposit))
  const deposit = sum(payments.filter((p) => p.isDeposit))
  const covered = totalPaid + (terms.closedOn !== null ? deposit : 0)

  const paidPastFees = Math.min(covered, pastFeesTotal)
  const remAfterPastFees = covered - paidPastFees
  const paidPastExtras = Math.min(remAfterPastFees, pastExtrasTotal)
  const remAfterPastExtras = remAfterPastFees - paidPastExtras
  const paidTodayFee = Math.min(remAfterPastExtras, chargedToday)
  const remAfterTodayFee = remAfterPastExtras - paidTodayFee
  const paidTodayExtras = Math.min(remAfterTodayFee, extraToday)
  const credit = remAfterTodayFee - paidTodayExtras

  const unpaidPastFees = pastFeesTotal - paidPastFees
  const unpaidPastExtras = pastExtrasTotal - paidPastExtras
  const unpaidTodayFee = chargedToday - paidTodayFee
  const unpaidTodayExtras = extraToday - paidTodayExtras

  const feesBalance = unpaidPastFees + unpaidTodayFee
  const extraBalance = unpaidPastExtras + unpaidTodayExtras
  const charged = feesCharged + extraCharged
  const balance = feesBalance + extraBalance
  const overdueAmount = unpaidPastFees + unpaidPastExtras
  const dueToday = unpaidTodayFee + unpaidTodayExtras

  const feeCovered = paidPastFees + paidTodayFee + credit
  const extraCovered = paidPastExtras + paidTodayExtras

  const oldestUnpaidFee =
    unpaidPastFees > 0 ? (uncoveredCharges(terms, paidPastFees, 1)[0]?.date ?? null) : null
  const oldestUnpaidExtra =
    unpaidPastExtras > 0 ? firstUncoveredDate(pastExtras, paidPastExtras) : null
  const nextDueOn =
    overdueAmount > 0
      ? earliestDate(oldestUnpaidFee, oldestUnpaidExtra)
      : dueToday > 0
        ? today
        : (uncoveredCharges(terms, feeCovered, 1)[0]?.date ?? null)

  const depositTarget = terms.depositTarget ?? null
  const depositRemaining = depositTarget !== null ? Math.max(0, depositTarget - deposit) : 0

  return {
    status: overdueAmount > 0 ? 'overdue' : 'current',
    feesCharged,
    extraCharged,
    charged,
    feesBalance,
    extraBalance,
    balance,
    overdueAmount,
    overdueDays: overdueAmount > 0 && nextDueOn ? daysBetween(nextDueOn, today) : 0,
    dueToday,
    chargedToday,
    extraToday,
    credit,
    totalPaid,
    feeCovered,
    extraCovered,
    deposit,
    depositTarget,
    depositRemaining,
    installmentsPaid: countCovered(terms, feeCovered),
    remaining:
      terms.kind === 'rent_to_own'
        ? Math.max(0, sum([...charges(terms)]) + sum(allExtras) - covered)
        : null,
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
 * Cuánto se esperaba cobrar en cuotas de tarifa entre `from` y hoy, y cuánto
 * de eso ya está cubierto. Los cobros adicionales no inflan las cuotas esperadas.
 */
export function collectionInPeriod(
  terms: ContractTerms,
  finance: FinanceSummary,
  from: ISODate,
  today: ISODate,
): { expected: number; covered: number } {
  const expected = sum(chargesUntil(terms, today).filter((c) => c.date >= from))
  return { expected, covered: expected - Math.min(finance.feesBalance, expected) }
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
  let available = finance.feeCovered
  return chargesUntil(terms, to)
    .map((charge) => {
      const covered = Math.min(available, charge.amount)
      available -= covered
      return { ...charge, covered }
    })
    .filter((charge) => charge.date >= from)
}

/** Un cobro adicional y lo que los pagos alcanzaron a cubrirle. */
export interface CoveredExtraCharge extends ExtraCharge {
  covered: number
}

/** Los cobros adicionales con cuánto alcanzó a cubrirse, del más antiguo al más reciente. */
export function extraChargeCoverage(
  terms: ContractTerms,
  finance: FinanceSummary,
  today: ISODate,
): CoveredExtraCharge[] {
  let available = finance.extraCovered
  return (terms.charges ?? [])
    .toSorted((a, b) => a.date.localeCompare(b.date))
    .map((charge) => {
      if (charge.date > today) return { ...charge, covered: 0 }
      const covered = Math.min(available, charge.amount)
      available -= covered
      return { ...charge, covered }
    })
}
