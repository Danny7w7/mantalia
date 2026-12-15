import type { ReactNode } from 'react'
import { Button } from '@/components/ui/button'
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@/components/ui/table'
import { usePaged } from '@/hooks/use-paged'
import { cn } from '@/lib/utils'

export interface Column<T> {
  header: string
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
}

/**
 * Tabla o tarjetas con los mismos datos. En celular (menos de 768 px) siempre son
 * tarjetas; en pantallas mayores depende del espacio que tenga el panel.
 */
export function DataTable<T>({ rows, rowKey, columns, card, onRowClick, wide }: DataTableProps<T>) {
  const { visible, hasMore, showMore } = usePaged(rows)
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
                <TableHead
                  key={column.header}
                  className={cn(column.align === 'right' && 'text-right')}
                >
                  {column.header}
                </TableHead>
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
      <ul className={wide ? 'md:@[740px]:hidden' : 'md:@[640px]:hidden'}>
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
