import { ChevronsUpDown, ClipboardList, LogOut, PanelLeftClose, PanelLeftOpen } from 'lucide-react'
import { useNavigate, NavLink } from 'react-router'
import { NAVIGATION } from '@/components/layout/navigation'
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import { Tooltip } from '@/components/ui/tooltip'
import { OFFLINE, switchAccount } from '@/data/api'
import { account } from '@/lib/account'
import { cn } from '@/lib/utils'
import { useFleet } from '@/store/fleet-store'

/** El nombre de la cuenta. Con varias, cambia de una a otra. */
function AccountMenu({ onNavigate }: { onNavigate?: () => void }) {
  const navigate = useNavigate()
  const others = account.accounts.filter((a) => a.active && !a.current)
  if (others.length === 0) {
    return <p className="truncate text-xs text-ink-secondary">{account.name}</p>
  }
  return (
    <DropdownMenu>
      <DropdownMenuTrigger
        aria-label={`Cuenta: ${account.name}. Cambiar de cuenta`}
        className="-ml-1 flex max-w-full items-center gap-1 rounded px-1 text-xs text-ink-secondary transition-colors hover:bg-elevated hover:text-ink"
      >
        <span className="truncate">{account.name}</span>
        <ChevronsUpDown className="size-3 shrink-0" aria-hidden="true" />
      </DropdownMenuTrigger>
      <DropdownMenuContent align="start">
        {others.map((other) => (
          <DropdownMenuItem key={other.id} onSelect={() => switchAccount(other.id)}>
            <span className="max-w-56 truncate">{other.name}</span>
          </DropdownMenuItem>
        ))}
        <DropdownMenuSeparator />
        <DropdownMenuItem
          onSelect={() => {
            onNavigate?.()
            void navigate('/configuracion/cuentas')
          }}
        >
          Mis cuentas
        </DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  )
}

function Brand({ collapsed, onNavigate }: { collapsed: boolean; onNavigate?: () => void }) {
  const { data } = useFleet()
  return (
    <div className="flex h-16 shrink-0 items-center gap-3 border-b border-line px-[18px]">
      <svg viewBox="0 0 32 32" className="size-8 shrink-0" aria-hidden="true">
        <rect width="32" height="32" rx="8" className="fill-elevated" />
        <path
          d="M22.2 12.4A7 7 0 1 0 23 16"
          fill="none"
          className="stroke-brand"
          strokeWidth="3"
          strokeLinecap="round"
        />
      </svg>
      {!collapsed && (
        <div className="min-w-0 flex-1 leading-tight">
          <p className="truncate text-sm font-semibold text-ink">Mantalia</p>
          {data.source ? (
            <p className="truncate text-xs text-ink-secondary">{data.source}</p>
          ) : (
            <AccountMenu onNavigate={onNavigate} />
          )}
        </div>
      )}
    </div>
  )
}

const footerItem =
  'flex h-10 w-full items-center gap-3 rounded-lg px-3 text-sm text-ink-secondary transition-colors hover:bg-elevated hover:text-ink'

function ServerLinks({ collapsed }: { collapsed: boolean }) {
  return (
    <div className="space-y-1 border-t border-line p-3">
      {/* Es una página del servidor, no una ruta de esta app. */}
      <Tooltip label="Otros registros" side="right" enabled={collapsed}>
        <a
          href="/entries/new"
          aria-label={collapsed ? 'Otros registros' : undefined}
          className={footerItem}
        >
          <ClipboardList className="size-5 shrink-0" aria-hidden="true" />
          {!collapsed && <span className="truncate">Otros registros</span>}
        </a>
      </Tooltip>
      <form method="post" action="/logout">
        <Tooltip label="Cerrar sesión" side="right" enabled={collapsed}>
          <button
            type="submit"
            aria-label={collapsed ? 'Cerrar sesión' : undefined}
            className={footerItem}
          >
            <LogOut className="size-5 shrink-0" aria-hidden="true" />
            {!collapsed && <span className="truncate">Cerrar sesión</span>}
          </button>
        </Tooltip>
      </form>
    </div>
  )
}

interface SidebarNavProps {
  collapsed?: boolean
  onNavigate?: () => void
}

/** Contenido del menú: lo comparten la barra fija y el panel de celular. */
export function SidebarNav({ collapsed = false, onNavigate }: SidebarNavProps) {
  return (
    <>
      <Brand collapsed={collapsed} onNavigate={onNavigate} />
      <nav aria-label="Principal" className="flex-1 space-y-1 overflow-y-auto p-3">
        {NAVIGATION.map(({ path, label, icon: Icon }) => (
          <Tooltip key={path} label={label} side="right" enabled={collapsed}>
            <NavLink
              to={path}
              end={path === '/'}
              onClick={onNavigate}
              aria-label={collapsed ? label : undefined}
              // Tooltip pasa sus propiedades al enlace, así que la clase activa
              // sale de aria-current y no de la función de NavLink.
              className={cn(
                'group relative flex h-10 items-center gap-3 rounded-lg px-3 text-sm font-medium text-ink-secondary transition-colors hover:bg-elevated hover:text-ink',
                'aria-[current=page]:bg-elevated aria-[current=page]:text-ink',
                'before:absolute before:-left-3 before:top-2 before:h-6 before:w-[3px] before:rounded-r-full before:bg-brand before:opacity-0 aria-[current=page]:before:opacity-100',
              )}
            >
              <Icon
                className="size-5 shrink-0 group-aria-[current=page]:text-brand"
                aria-hidden="true"
              />
              {!collapsed && <span className="truncate">{label}</span>}
            </NavLink>
          </Tooltip>
        ))}
      </nav>
      {!OFFLINE && <ServerLinks collapsed={collapsed} />}
    </>
  )
}

interface SidebarProps {
  collapsed: boolean
  onToggle: () => void
}

export function Sidebar({ collapsed, onToggle }: SidebarProps) {
  const label = collapsed ? 'Expandir menú' : 'Contraer menú'
  const Icon = collapsed ? PanelLeftOpen : PanelLeftClose
  return (
    <aside
      className={cn(
        'hidden shrink-0 flex-col border-r border-line bg-surface transition-[width] duration-200 md:flex',
        collapsed ? 'w-[68px]' : 'w-60',
      )}
    >
      <SidebarNav collapsed={collapsed} />
      <div className="border-t border-line p-3">
        <Tooltip label={label} side="right" enabled={collapsed}>
          <button
            type="button"
            onClick={onToggle}
            aria-label={label}
            aria-expanded={!collapsed}
            className={footerItem}
          >
            <Icon className="size-5 shrink-0" aria-hidden="true" />
            {!collapsed && <span className="truncate">{label}</span>}
          </button>
        </Tooltip>
      </div>
    </aside>
  )
}
