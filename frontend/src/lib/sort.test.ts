import { describe, expect, it } from 'vitest'
import { dateSortValue, nextSort, numberSortValue, reportColumns, sortRows } from '@/lib/sort'

describe('ordenar tablas', () => {
  const columns = [{ header: 'Valor', sort: (row: { v: string | number | null }) => row.v }]
  const order = (values: (string | number | null)[], desc = false) =>
    sortRows(
      values.map((v) => ({ v })),
      columns,
      { by: 'Valor', desc },
    ).map((row) => row.v)

  it('compara números como números y textos sin tildes ni mayúsculas', () => {
    expect(order([10, 9, -2])).toEqual([-2, 9, 10])
    expect(order(['Zoe', 'Óscar', 'ana'])).toEqual(['ana', 'Óscar', 'Zoe'])
    expect(order(['Moto 10', 'Moto 2'])).toEqual(['Moto 2', 'Moto 10'])
  })

  it('deja lo vacío al final en los dos sentidos', () => {
    expect(order([null, 2, 1])).toEqual([1, 2, null])
    expect(order([null, 1, 2], true)).toEqual([2, 1, null])
  })

  it('sin columna elegida respeta el orden original', () => {
    const rows = [{ v: 2 }, { v: 1 }]
    expect(sortRows(rows, columns, null)).toBe(rows)
  })

  it('cada clic pasa a ascendente, descendente y al orden original', () => {
    const asc = nextSort(null, 'Valor')
    const desc = nextSort(asc, 'Valor')
    expect(asc).toEqual({ by: 'Valor', desc: false })
    expect(desc).toEqual({ by: 'Valor', desc: true })
    expect(nextSort(desc, 'Valor')).toBeNull()
    expect(nextSort(desc, 'Fecha')).toEqual({ by: 'Fecha', desc: false })
  })
})

describe('textos del servidor', () => {
  it('lee las fechas con el formato de la cuenta', () => {
    expect(dateSortValue('05/12/2026 08:30', 'dd/mm/yyyy')).toBe('2026-12-05 08:30')
    expect(dateSortValue('12/05/2026', 'mm/dd/yyyy')).toBe('2026-12-05')
    expect(dateSortValue('2026-12-05', 'yyyy-mm-dd')).toBe('2026-12-05')
    expect(dateSortValue('Cambio de aceite')).toBeNull()
  })

  it('lee los números con moneda, unidad y signo', () => {
    expect(numberSortValue('-$\u00a01.234.567', '.', ',')).toBe(-1234567)
    expect(numberSortValue('Bs.\u00a01.234,5 / km', '.', ',')).toBe(1234.5)
    expect(numberSortValue('1,234.5 COP', ',', '.')).toBe(1234.5)
    expect(numberSortValue('1\u202f234,5 km', '\u202f', ',')).toBe(1234.5)
    expect(numberSortValue('6,5 L/100 km', '.', ',')).toBe(6.5)
    expect(numberSortValue('—')).toBeNull()
  })

  it('ordena cada columna de un informe según lo que trae', () => {
    const month = (value: string, sort: number) => ({ text: value, num: false, sort })
    const text = (value: string) => ({ text: value, num: false })
    const num = (value: string) => ({ text: value, num: true })
    const table = {
      title: 'Gastos',
      headers: [text('Mes'), text('Fecha'), num('Valor')],
      rows: [
        [month('ene 2026', 1), text('02/01/2026'), num('$\u00a0900')],
        [month('dic 2025', 0), text('31/12/2025'), num('$\u00a01.000')],
      ],
    }
    const first = (by: string) =>
      sortRows(table.rows, reportColumns(table), { by, desc: false })[0]?.[0]?.text
    expect(first('Mes')).toBe('dic 2025')
    expect(first('Fecha')).toBe('dic 2025')
    expect(first('Valor')).toBe('ene 2026')
  })
})
