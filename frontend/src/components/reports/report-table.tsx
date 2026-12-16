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
import type { ReportTable as Data } from '@/types/server'

/** Las columnas cambian con cada informe: en celular se desliza de lado. */
export function ReportTable({ table }: { table: Data }) {
  const { visible, hasMore, showMore } = usePaged(table.rows, 50)
  return (
    <>
      <div className="scrollbar-slim overflow-x-auto">
        <Table>
          <TableHeader>
            <tr>
              {table.headers.map((header) => (
                <TableHead key={header.text} className={cn(header.num && 'text-right')}>
                  {header.text}
                </TableHead>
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
