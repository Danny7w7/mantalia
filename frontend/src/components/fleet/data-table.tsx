import type { ReactNode } from 'react'
import { SortBar, SortHead } from '@/components/fleet/sort-controls'
import { Button } from '@/components/ui/button'
import { Table, TableBody, TableCell, TableHeader, TableRow } from '@/components/ui/table'
import { usePaged } from '@/hooks/use-paged'
import { useSort } from '@/hooks/use-sort'
import type { SortColumn } from '@/lib/sort'
import { cn } from '@/lib/utils'

export interface Column<T> extends SortColumn<T> {
  cell: (row: T) => ReactNode
  align?: 'right'
}

interface DataTableProps<T> {
  rows: T[]
  rowKey: (row: T) => string
  columns: Column<T>[]
  /** Versión compacta de la fila, para celular. */
  card: (row: T) => ReactNode
  onRowClick?: (row: T) => void
  /** La tabla necesita 740 px propios en vez de 640 para no desplazarse de lado. */
  wide?: boolean
  /** El filtro aplicado: al cambiarlo se vuelve a las primeras filas, con el mismo orden. */
  filter?: string
}

/**
 * Tabla o tarjetas con los mismos datos. En celular (menos de 768 px) siempre son
 * tarjetas; en pantallas mayores depende del espacio que tenga el panel.
 */
export function DataTable<T>({
  rows,
  rowKey,
  columns,
  card,
  onRowClick,
  wide,
  filter,
}: DataTableProps<T>) {
  const { sorted, sort, setSort } = useSort(rows, columns)
  const { visible, hasMore, showMore } = usePaged(sorted, 25, filter)
  const interactive = onRowClick && 'cursor-pointer transition-colors hover:bg-elevated'
  return (
    <div className="@container">
      <div
        className={cn(
          'scrollbar-slim hidden overflow-x-auto',
          wide ? 'md:@[740px]:block' : 'md:@[640px]:block',
        )}
      >
        {/* Con menos de 740 px propios, las columnas van más juntas. */}
        <Table className="[&_:is(td,th):not(:first-child)]:pl-2 [&_:is(td,th):not(:last-child)]:pr-2 @[740px]:[&_:is(td,th):not(:first-child)]:pl-3 @[740px]:[&_:is(td,th):not(:last-child)]:pr-3">
          <TableHeader>
            <tr>
              {columns.map((column) => (
                <SortHead
                  key={column.header}
                  column={column}
                  sort={sort}
                  onSort={setSort}
                  align={column.align}
                />
              ))}
            </tr>
          </TableHeader>
          <TableBody>
            {visible.map((row) => (
              <TableRow
                key={rowKey(row)}
                className={cn(interactive)}
                onClick={() => onRowClick?.(row)}
              >
                {columns.map((column) => (
                  <TableCell
                    key={column.header}
                    className={cn('tabular-nums', column.align === 'right' && 'text-right')}
                  >
                    {column.cell(row)}
                  </TableCell>
                ))}
              </TableRow>
            ))}
          </TableBody>
        </Table>
      </div>
      <div className={wide ? 'md:@[740px]:hidden' : 'md:@[640px]:hidden'}>
        <SortBar columns={columns} sort={sort} onSort={setSort} />
        <ul>
          {visible.map((row) => (
            <li
              key={rowKey(row)}
              className={cn('border-t border-line p-4 tabular-nums', interactive)}
              onClick={() => onRowClick?.(row)}
            >
              {card(row)}
            </li>
          ))}
        </ul>
      </div>
      {hasMore && (
        <div className="border-t border-line p-3 text-center">
          <Button variant="ghost" onClick={showMore}>
            Ver más
          </Button>
        </div>
      )}
    </div>
  )
}
