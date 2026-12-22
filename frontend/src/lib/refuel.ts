import { account } from '@/lib/account'
import type { CostDetails, Expense, Refuel } from '@/types/fleet'

const sum = (values: number[]) => values.reduce((total, value) => total + value, 0)

/** Lo que se pagó, ya con el descuento. */
export const expenseTotal = ({ items, discount }: Pick<Expense, 'items' | 'discount'>) =>
  sum(items.map((item) => item.amount)) - discount

export const refuelTotal = ({ lines, discount }: Pick<Refuel, 'lines' | 'discount'>) =>
  sum(lines.map((line) => line.total)) - discount

export const emptyDetails: CostDetails = {
  time: null,
  driverId: null,
  reason: '',
  paymentMethod: '',
  discount: 0,
}

/** Solo los detalles de un gasto o repostaje. */
export const pickDetails = (cost: CostDetails): CostDetails => ({
  time: cost.time,
  driverId: cost.driverId,
  reason: cost.reason,
  paymentMethod: cost.paymentMethod,
  discount: cost.discount,
})

export type FuelField = 'price' | 'total' | 'quantity'

/** Precio, total y cantidad: con dos se sabe el tercero. */
export interface FuelAmounts {
  price: number | null
  total: number | null
  quantity: number | null
  /** Los dos últimos que se escribieron; el otro se calcula. */
  typed: FuelField[]
}

const round = (value: number, decimals: number) => Number(value.toFixed(decimals))

export function typeAmount(line: FuelAmounts, field: FuelField, value: number | null): FuelAmounts {
  const typed = [...line.typed.filter((f) => f !== field), field].slice(-2)
  const next = { ...line, [field]: value, typed }
  const { price, total, quantity } = next
  if (!typed.includes('quantity')) {
    next.quantity = total && price ? round(total / price, 3) : null
  } else if (!typed.includes('total')) {
    next.total = price !== null && quantity ? round(price * quantity, account.moneyDecimals) : null
  } else {
    next.price = total !== null && quantity ? round(total / quantity, 3) : null
  }
  return next
}

/** Cambia el precio sugerido sin que cuente como escrito ni pise el total o la cantidad. */
export const suggestPrice = (line: FuelAmounts, price: number | null): FuelAmounts =>
  line.typed.includes('price') ? { ...typeAmount(line, 'price', price), typed: line.typed } : line
