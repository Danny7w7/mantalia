import { useMemo } from 'react'
import { SortHead } from '@/components/fleet/sort-controls'
import { Button } from '@/components/ui/button'
import { Table, TableBody, TableCell, TableHeader, TableRow } from '@/components/ui/table'
import { usePaged } from '@/hooks/use-paged'
import { useSort } from '@/hooks/use-sort'
import { reportColumns } from '@/lib/sort'
import { cn } from '@/lib/utils'
import type { ReportTable as Data } from '@/types/server'

/** Las columnas cambian con cada informe: en celular se desliza de lado. */
export function ReportTable({ table }: { table: Data }) {
  const columns = useMemo(() => reportColumns(table), [table])
  const { sorted, sort, setSort } = useSort(table.rows, columns)
  const { visible, hasMore, showMore } = usePaged(sorted, 50)
  return (
    <>
      <div className="scrollbar-slim overflow-x-auto">
        <Table>
          <TableHeader>
            <tr>
              {columns.map((column, i) => (
                <SortHead
                  key={column.header}
                  column={column}
                  sort={sort}
                  onSort={setSort}
                  align={table.headers[i]?.num ? 'right' : undefined}
                />
              ))}
            </tr>
          </TableHeader>
          <TableBody>
            {visible.map((row, i) => (
              <TableRow key={i}>
                {row.map((cell, column) => (
                  <TableCell
                    key={column}
                    className={cn(
                      'py-2.5 tabular-nums',
                      cell.num ? 'whitespace-nowrap text-right font-mono text-xs' : 'min-w-24',
                    )}
                  >
                    {cell.text}
                  </TableCell>
                ))}
              </TableRow>
            ))}
          </TableBody>
        </Table>
      </div>
      {hasMore && (
        <div className="border-t border-line p-3 text-center">
          <Button variant="ghost" onClick={showMore}>
            Ver más
          </Button>
        </div>
      )}
    </>
  )
}
