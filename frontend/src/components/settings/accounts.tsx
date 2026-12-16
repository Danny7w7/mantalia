import { Plus } from 'lucide-react'
import { Panel } from '@/components/fleet/panel'
import { StatusPill } from '@/components/fleet/status-pill'
import { Button } from '@/components/ui/button'
import { switchAccount } from '@/data/api'
import { account } from '@/lib/account'

export function Accounts() {
  return (
    <Panel
      title="Mis cuentas"
      description="Cada una tiene sus propios vehículos, usuarios y registros."
      actions={
        <Button asChild>
          {/* La misma página con la que empieza un usuario nuevo. */}
          <a href="/accounts/new">
            <Plus /> Nueva cuenta
          </a>
        </Button>
      }
    >
      <ul>
        {account.accounts.map((other) => (
          <li
            key={other.id}
            className="flex min-h-14 items-center justify-between gap-3 border-t border-line px-5 py-3"
          >
            <div className="min-w-0">
              <p className="truncate text-sm font-medium text-ink">{other.name}</p>
              <p className="text-xs text-ink-secondary">{other.isOwner ? 'Dueño' : 'Miembro'}</p>
            </div>
            {other.current ? (
              <StatusPill tone="active">Actual</StatusPill>
            ) : other.active ? (
              <Button
                size="sm"
                aria-label={`Cambiar a ${other.name}`}
                onClick={() => switchAccount(other.id)}
              >
                Cambiar
              </Button>
            ) : (
              <StatusPill tone="idle">Acceso desactivado</StatusPill>
            )}
          </li>
        ))}
      </ul>
    </Panel>
  )
}
