import { describe, expect, it } from 'vitest'
import { expenseTotal, typeAmount, type FuelAmounts } from '@/lib/refuel'

const empty: FuelAmounts = { price: 16_000, total: null, quantity: null, typed: ['price'] }

describe('repostajes y gastos', () => {
  it('con el último precio y el total, calcula la cantidad', () => {
    expect(typeAmount(empty, 'total', 40_000).quantity).toBe(2.5)
  })

  it('recalcula el dato que lleva más tiempo sin tocarse', () => {
    const line = typeAmount(typeAmount(empty, 'total', 40_000), 'quantity', 2)
    expect(line).toMatchObject({ total: 40_000, quantity: 2, price: 20_000 })
    expect(typeAmount(line, 'price', 15_000)).toMatchObject({ total: 30_000, quantity: 2 })
  })

  it('no divide por cero', () => {
    expect(typeAmount({ ...empty, price: 0 }, 'total', 40_000).quantity).toBeNull()
  })

  it('resta el descuento del gasto', () => {
    const items = [
      { name: 'Peaje', amount: 12_000 },
      { name: 'Lavado', amount: 20_000 },
    ]
    expect(expenseTotal({ items, discount: 2_000 })).toBe(30_000)
  })
})
