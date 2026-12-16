import { describe, expect, it } from 'vitest'
import { account } from '@/lib/account'
import { formatDate, formatDayMonth } from '@/lib/dates'
import { formatMoneyCompact, moneyFormatter, numberFormatter } from '@/lib/format'

/** Los espacios de los montos no se parten de línea; aquí se comparan como normales. */
const plain = (text: string) => text.replace(/[  ]/g, ' ')

describe('formatos de la cuenta', () => {
  it('separa los miles como eligió la cuenta, no como su país', () => {
    const options = { maximumFractionDigits: 2 }
    const as = (numberFormat: typeof account.numberFormat) =>
      plain(numberFormatter(options, { locale: 'es-ES', numberFormat })(1234.56))
    expect(as('dot_comma')).toBe('1.234,56')
    expect(as('comma_dot')).toBe('1,234.56')
    expect(as('space_comma')).toBe('1 234,56')
  })

  it('pone la moneda donde eligió la cuenta', () => {
    const money = (change: Partial<typeof account>, value = 55_000) =>
      plain(moneyFormatter({ ...account, ...change })(value))
    expect(money({})).toBe('$ 55.000')
    expect(money({}, -55_000)).toBe('-$ 55.000')
    expect(money({}, -0.2)).toBe('$ 0')
    expect(money({ currencyDisplay: 'code_after' })).toBe('55.000 COP')
    expect(money({ currencyDisplay: 'code_before' })).toBe('COP 55.000')
    expect(money({ moneyDecimals: 2 }, 1.5)).toBe('$ 1,50')
    expect(plain(formatMoneyCompact(-1_200_000))).toBe('-$ 1,2 M')
  })

  it('escribe las fechas en el orden de la cuenta', () => {
    expect(formatDate('2026-12-05')).toBe('05/12/2026')
    expect(formatDate('2026-12-05', 'mm/dd/yyyy')).toBe('12/05/2026')
    expect(formatDate('2026-12-05', 'yyyy-mm-dd')).toBe('2026-12-05')
    expect(formatDayMonth('2026-12-05')).toBe('5 dic')
  })
})
