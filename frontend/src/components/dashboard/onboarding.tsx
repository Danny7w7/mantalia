import { CircleCheck, Circle } from 'lucide-react'
import { useState } from 'react'
import { Link } from 'react-router'
import { toast } from 'sonner'
import { Panel } from '@/components/fleet/panel'
import { Button } from '@/components/ui/button'
import { dismissOnboarding } from '@/data/api'
import { account } from '@/lib/account'
import { useFleet } from '@/store/fleet-store'

/** Los primeros pasos de una cuenta nueva, hasta que el dueño los oculta. */
export function Onboarding() {
  const { data } = useFleet()
  const [visible, setVisible] = useState(account.onboarding)
  if (!visible) return null

  const records = [
    data.payments,
    data.expenses,
    data.refuels,
    data.readings,
    data.trips,
    data.maintenanceLogs,
  ]
  const steps = [
    {
      to: '/?new=vehicle',
      label: 'Agrega tus vehículos',
      hint: 'Uno o todos los de tu flota.',
      done: data.vehicles.length + data.inactiveVehicles.length > 0,
    },
    {
      to: '/?new=reading',
      label: 'Haz tu primer registro',
      hint: 'Una lectura de odómetro, un repostaje, un gasto o un pago.',
      done: records.some((rows) => rows.length > 0),
    },
    {
      to: '/?new=plan',
      label: 'Crea un recordatorio',
      hint: 'Cambio de aceite, seguro, impuestos…',
      done: data.maintenancePlans.length > 0,
    },
    {
      to: '/conductores',
      label: 'Agrega a tus conductores',
      hint: 'Para saber quién tiene cada vehículo.',
      done: data.drivers.length > 0,
    },
  ]

  const dismiss = () => {
    setVisible(false)
    account.onboarding = false
    dismissOnboarding().catch(() => toast.error('No se pudo ocultar. Volverá a aparecer.'))
  }

  return (
    <Panel
      title="Primeros pasos"
      description="Lo básico para empezar a llevar tu flota."
      actions={
        <Button variant="ghost" size="sm" onClick={dismiss}>
          Ocultar
        </Button>
      }
    >
      <ol className="grid gap-1 px-3 pb-4 sm:grid-cols-2 xl:grid-cols-4">
        {steps.map(({ to, label, hint, done }) => {
          const Icon = done ? CircleCheck : Circle
          return (
            <li key={to}>
              <Link
                to={to}
                className="flex h-full gap-3 rounded-lg px-2 py-2.5 transition-colors hover:bg-elevated"
              >
                <Icon
                  className={
                    done ? 'size-5 shrink-0 text-active' : 'size-5 shrink-0 text-ink-muted'
                  }
                  aria-hidden="true"
                />
                <span className="min-w-0">
                  <span className="block text-sm font-medium text-ink">
                    {label}
                    {done && <span className="sr-only"> (hecho)</span>}
                  </span>
                  <span className="block text-xs text-ink-secondary">{hint}</span>
                </span>
              </Link>
            </li>
          )
        })}
      </ol>
    </Panel>
  )
}
