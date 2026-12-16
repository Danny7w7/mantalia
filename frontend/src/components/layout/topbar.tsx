import {
  Banknote,
  CalendarClock,
  CalendarCog,
  Car,
  ClipboardCheck,
  FileText,
  Fuel,
  Gauge,
  HandCoins,
  Menu,
  Plus,
  Receipt,
  Route,
  Search,
  UserPlus,
  Wrench,
} from 'lucide-react'
import { useState } from 'react'
import { GlobalSearch } from '@/components/layout/global-search'
import { Button } from '@/components/ui/button'
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import { account } from '@/lib/account'
import { plural } from '@/lib/format'
import { useFleet } from '@/store/fleet-store'
import { useUi } from '@/store/ui-store'

function QuickAction({ disabled }: { disabled: boolean }) {
  const { openModal } = useUi()
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button
          variant="primary"
          disabled={disabled}
          aria-label="Acción rápida"
          className="px-3 sm:px-4"
        >
          <Plus /> <span className="hidden sm:inline">Acción Rápida</span>
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent>
        <DropdownMenuItem onSelect={() => openModal({ kind: 'payment' })}>
          <Banknote /> Registrar pago
        </DropdownMenuItem>
        <DropdownMenuItem onSelect={() => openModal({ kind: 'income' })}>
          <HandCoins /> Registrar otro ingreso
        </DropdownMenuItem>
        <DropdownMenuItem onSelect={() => openModal({ kind: 'expense' })}>
          <Receipt /> Registrar gasto
        </DropdownMenuItem>
        <DropdownMenuItem onSelect={() => openModal({ kind: 'refuel' })}>
          <Fuel /> Registrar repostaje
        </DropdownMenuItem>
        <DropdownMenuItem onSelect={() => openModal({ kind: 'reading' })}>
          <Gauge /> Actualizar odómetro
        </DropdownMenuItem>
        <DropdownMenuItem onSelect={() => openModal({ kind: 'trip' })}>
          <Route /> Registrar ruta
        </DropdownMenuItem>
        {account.canFillChecklists && (
          <DropdownMenuItem onSelect={() => openModal({ kind: 'checklist' })}>
            <ClipboardCheck /> Llenar checklist
          </DropdownMenuItem>
        )}
        <DropdownMenuItem onSelect={() => openModal({ kind: 'maintenance' })}>
          <Wrench /> Registrar mantenimiento
        </DropdownMenuItem>
        <DropdownMenuItem onSelect={() => openModal({ kind: 'plan' })}>
          <CalendarClock /> Crear recordatorio
        </DropdownMenuItem>
        <DropdownMenuItem onSelect={() => openModal({ kind: 'document' })}>
          <FileText /> Registrar documento
        </DropdownMenuItem>
        <DropdownMenuSeparator />
        <DropdownMenuItem onSelect={() => openModal({ kind: 'day-rate' })}>
          <CalendarCog /> Cambiar cuota de unos días
        </DropdownMenuItem>
        <DropdownMenuItem onSelect={() => openModal({ kind: 'contract' })}>
          <UserPlus /> Asignar conductor
        </DropdownMenuItem>
        <DropdownMenuItem onSelect={() => openModal({ kind: 'vehicle' })}>
          <Car /> Nuevo vehículo
        </DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  )
}

export function Topbar({ title, onOpenMenu }: { title: string; onOpenMenu: () => void }) {
  const { status, units } = useFleet()
  const { query, setQuery } = useUi()
  const [searching, setSearching] = useState(false)
  const active = units.filter((u) => u.vehicle.status === 'active').length
  const ready = status === 'ready'
  // Si hay un filtro puesto, en celular el buscador queda a la vista.
  const searchOpen = searching || query !== ''

  return (
    <header className="shrink-0 border-b border-line bg-canvas">
      <div className="flex h-16 items-center gap-2 px-4 md:gap-4 md:px-6">
        <Button
          variant="ghost"
          size="icon"
          className="-ml-2 md:hidden [&_svg]:size-5"
          onClick={onOpenMenu}
          aria-label="Abrir menú"
        >
          <Menu />
        </Button>
        <div className="min-w-0 flex-1">
          <h1 className="truncate text-base font-semibold leading-tight text-ink md:text-lg">
            {title}
          </h1>
          <p className="truncate text-xs tabular-nums text-ink-secondary">
            {ready
              ? `${plural(units.length, 'unidad', 'unidades')} · ${plural(active, 'operativa', 'operativas')}`
              : 'Cargando flota…'}
          </p>
        </div>
        <GlobalSearch shortcut className="hidden w-56 md:block lg:w-72" />
        <Button
          variant="ghost"
          size="icon"
          className="md:hidden [&_svg]:size-5"
          aria-label={searchOpen ? 'Cerrar búsqueda' : 'Buscar'}
          aria-expanded={searchOpen}
          onClick={() => {
            if (searchOpen) setQuery('')
            setSearching(!searchOpen)
          }}
        >
          <Search />
        </Button>
        <QuickAction disabled={!ready} />
      </div>
      {searchOpen && (
        <div className="px-4 pb-3 md:hidden">
          <GlobalSearch autoFocus={searching} />
        </div>
      )}
    </header>
  )
}
