import { ArrowDown, ArrowUp, ArrowUpDown } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { Select } from '@/components/ui/select'
import { TableHead } from '@/components/ui/table'
import { nextSort, type Sort, type SortColumn } from '@/lib/sort'
import { cn } from '@/lib/utils'

interface SortProps {
  sort: Sort | null
  onSort: (sort: Sort | null) => void
}

interface SortHeadProps<T> extends SortProps {
  column: SortColumn<T>
  align?: 'right'
  className?: string
}

/** Encabezado de una columna; si se puede ordenar, es un botón. */
export function SortHead<T>({ column, sort, onSort, align, className }: SortHeadProps<T>) {
  const { header } = column
  const right = align === 'right'
  if (!column.sort) {
    return <TableHead className={cn(right && 'text-right', className)}>{header}</TableHead>
  }
  const active = sort?.by === header
  const Icon = !active ? ArrowUpDown : sort.desc ? ArrowDown : ArrowUp
  return (
    <TableHead
      aria-sort={!active ? undefined : sort.desc ? 'descending' : 'ascending'}
      className={cn(right && 'text-right', className)}
    >
      <button
        type="button"
        title={`Ordenar por ${header.toLowerCase()}`}
        onClick={() => onSort(nextSort(sort, header))}
        className={cn(
          'group inline-flex min-h-8 items-center gap-1 rounded transition-colors hover:text-ink',
          // Con la flecha a la izquierda, el título queda alineado con las cifras.
          right ? 'flex-row-reverse text-right' : 'text-left',
          active && 'text-cyan hover:text-cyan',
        )}
      >
        {header}
        <Icon
          className={cn('size-3 shrink-0', !active && 'text-ink-muted group-hover:text-ink')}
          aria-hidden="true"
        />
      </button>
    </TableHead>
  )
}

const DEFAULT = 'default'

interface SortBarProps<T> extends SortProps {
  columns: SortColumn<T>[]
}

/** Lo mismo para las tarjetas de celular, que no tienen encabezados. */
export function SortBar<T>({ columns, sort, onSort }: SortBarProps<T>) {
  const options = columns
    .filter((column) => column.sort)
    .map(({ header }) => ({ value: header, label: header }))
  const direction = sort?.desc ? 'Descendente' : 'Ascendente'
  return (
    <div className="flex items-center gap-2 border-t border-line px-4 py-3">
      <span className="shrink-0 text-xs text-ink-secondary" aria-hidden="true">
        Ordenar por
      </span>
      <div className="min-w-0 flex-1">
        <Select
          aria-label="Ordenar por"
          value={sort?.by ?? DEFAULT}
          onValueChange={(by) => onSort(by === DEFAULT ? null : { by, desc: sort?.desc ?? false })}
          options={[{ value: DEFAULT, label: 'Orden inicial' }, ...options]}
        />
      </div>
      <Button
        size="icon"
        disabled={!sort}
        aria-label={`Orden ${direction.toLowerCase()}. Invertir`}
        title={direction}
        onClick={() => sort && onSort({ ...sort, desc: !sort.desc })}
      >
        {sort?.desc ? <ArrowDown /> : <ArrowUp />}
      </Button>
    </div>
  )
}
