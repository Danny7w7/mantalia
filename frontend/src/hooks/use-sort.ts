import { useState } from 'react'
import { sortRows, type Sort, type SortColumn } from '@/lib/sort'

/** Ordena las filas por la columna elegida; sin elegir, quedan como vienen. */
export function useSort<T>(rows: T[], columns: SortColumn<T>[]) {
  const [sort, setSort] = useState<Sort | null>(null)
  return { sorted: sortRows(rows, columns, sort), sort, setSort }
}
