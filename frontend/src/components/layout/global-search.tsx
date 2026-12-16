import { Search, X } from 'lucide-react'
import { useEffect, useRef } from 'react'
import { useLocation } from 'react-router'
import { Input } from '@/components/ui/input'
import { unitMatchesQuery } from '@/lib/fleet'
import { cn } from '@/lib/utils'
import { useFleet } from '@/store/fleet-store'
import { useUi } from '@/store/ui-store'

interface GlobalSearchProps {
  className?: string
  autoFocus?: boolean
  /** Con `/` se enfoca desde cualquier parte. */
  shortcut?: boolean
}

/**
 * Filtra la vista actual mientras se escribe; Enter abre la primera ficha. En el
 * histórico busca en todo el registro.
 */
export function GlobalSearch({ className, autoFocus, shortcut }: GlobalSearchProps) {
  const { units } = useFleet()
  const { query, setQuery, openDrawer } = useUi()
  const { pathname } = useLocation()
  const inHistory = pathname === '/historico'
  const inUsers = pathname.startsWith('/usuarios')
  const label = inHistory
    ? 'Buscar en los registros'
    : inUsers
      ? 'Nombre o correo'
      : 'Placa o conductor'
  const input = useRef<HTMLInputElement>(null)

  useEffect(() => {
    if (!shortcut) return
    const onKeyDown = (event: KeyboardEvent) => {
      const target = event.target as HTMLElement
      if (event.key !== '/' || target.closest('input, textarea, [role="dialog"]')) return
      event.preventDefault()
      input.current?.focus()
    }
    window.addEventListener('keydown', onKeyDown)
    return () => window.removeEventListener('keydown', onKeyDown)
  }, [shortcut])

  return (
    <form
      role="search"
      className={cn('relative', className)}
      onSubmit={(event) => {
        event.preventDefault()
        if (inHistory || inUsers) return
        const match = query.trim() && units.find((unit) => unitMatchesQuery(unit, query))
        if (match) openDrawer(match.vehicle.id)
      }}
    >
      <Search
        className="pointer-events-none absolute left-3 top-1/2 size-4 -translate-y-1/2 text-ink-secondary"
        aria-hidden="true"
      />
      <Input
        ref={input}
        name="q"
        value={query}
        autoFocus={autoFocus}
        onChange={(event) => setQuery(event.target.value)}
        onKeyDown={(event) => {
          if (event.key === 'Escape') setQuery('')
        }}
        placeholder={label}
        aria-label={inHistory ? label : `Buscar por ${label.toLowerCase()}`}
        autoComplete="off"
        spellCheck={false}
        enterKeyHint="search"
        className="h-9 px-9"
      />
      {query ? (
        <button
          type="button"
          onClick={() => {
            setQuery('')
            input.current?.focus()
          }}
          aria-label="Limpiar búsqueda"
          className="absolute right-1 top-1 inline-flex size-7 items-center justify-center rounded-md text-ink-secondary hover:bg-line hover:text-ink"
        >
          <X className="size-4" />
        </button>
      ) : (
        shortcut && (
          <kbd
            className="pointer-events-none absolute right-2 top-2 hidden h-5 items-center rounded border border-line px-1.5 font-mono text-[11px] text-ink-secondary lg:inline-flex"
            aria-hidden="true"
          >
            /
          </kbd>
        )
      )}
    </form>
  )
}
