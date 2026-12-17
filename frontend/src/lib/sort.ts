import { account } from '@/lib/account'
import { DECIMAL, GROUP } from '@/lib/format'
import type { StatusTone } from '@/types/fleet'
import type { ReportTable } from '@/types/server'

/** Con qué se compara una fila. Lo vacío va siempre al final, en los dos sentidos. */
export type SortValue = string | number | null | undefined

export interface Sort {
  /** Encabezado de la columna. */
  by: string
  desc: boolean
}

export interface SortColumn<T> {
  header: string
  /** Sin esto, la columna no se puede ordenar. */
  sort?: (row: T) => SortValue
}

/** Lo más urgente primero. */
export const URGENCY: Record<StatusTone, number> = { danger: 0, warning: 1, active: 2, idle: 3 }

// Sin distinguir tildes ni mayúsculas, y «Moto 2» antes de «Moto 10».
const collator = new Intl.Collator(account.locale, { numeric: true, sensitivity: 'base' })

const isEmpty = (value: SortValue) => value === null || value === undefined || value === ''

function compare(a: SortValue, b: SortValue): number {
  if (typeof a === 'number' && typeof b === 'number') return a - b
  return collator.compare(String(a), String(b))
}

/** Las filas que empatan conservan el orden en que venían. */
export function sortRows<T>(rows: T[], columns: SortColumn<T>[], sort: Sort | null): T[] {
  const value = sort && columns.find((column) => column.header === sort.by)?.sort
  if (!value) return rows
  const direction = sort.desc ? -1 : 1
  return rows
    .map((row) => ({ row, key: value(row) }))
    .sort((a, b) => {
      const empty = Number(isEmpty(a.key)) - Number(isEmpty(b.key))
      if (empty !== 0 || isEmpty(a.key)) return empty
      return direction * compare(a.key, b.key)
    })
    .map(({ row }) => row)
}

/** Cada clic en un encabezado: ascendente, descendente y el orden original. */
export function nextSort(current: Sort | null, by: string): Sort | null {
  if (current?.by !== by) return { by, desc: false }
  return current.desc ? null : { by, desc: true }
}

// ---------------------------------------------------------------------------
// Textos que el servidor ya manda con los formatos de la cuenta
// ---------------------------------------------------------------------------

/** «15/12/2026 08:30» → «2026-12-15 08:30». `null` si el texto no es una fecha. */
export function dateSortValue(text: string | null, format = account.dateFormat): string | null {
  const match = text?.match(/^(\d+)[/-](\d+)[/-](\d+)( \d{2}:\d{2})?$/)
  if (!match) return null
  const [, a, b, c, time = ''] = match
  switch (format) {
    case 'dd/mm/yyyy':
      return `${c}-${b}-${a}${time}`
    case 'mm/dd/yyyy':
      return `${c}-${a}-${b}${time}`
    case 'yyyy-mm-dd':
      return `${a}-${b}-${c}${time}`
  }
}

/** «-$ 1.234,5 / km» → -1234.5. `null` si no hay un número. */
export function numberSortValue(text: string, group = GROUP, decimal = DECIMAL): number | null {
  // El símbolo de la moneda puede llevar punto («Bs.»): se lee desde el primer dígito.
  const digits = text.match(/\d[\d.,\u202f]*/)?.[0]
  if (!digits) return null
  const value = Number(digits.replaceAll(group, '').replace(decimal, '.'))
  return text.startsWith('-') ? -value : value
}

/** Cómo se ordena cada columna de un informe, según lo que trae. */
export function reportColumns(table: ReportTable): SortColumn<ReportTable['rows'][number]>[] {
  return table.headers.map((header, i) => {
    const isDate = table.rows.every(({ [i]: cell }) => !cell?.text || dateSortValue(cell.text))
    return {
      header: header.text,
      sort: ({ [i]: cell }) => {
        if (!cell) return null
        if (cell.sort !== undefined) return cell.sort
        if (header.num) return numberSortValue(cell.text)
        if (isDate) return dateSortValue(cell.text)
        return cell.text === '—' ? null : cell.text
      },
    }
  })
}
