import { Banknote, FileCheck, Receipt, UserPlus, Wrench, type LucideIcon } from 'lucide-react'
import { Button } from '@/components/ui/button'
import type { FleetUnit } from '@/lib/fleet'
import { fulfilModal } from '@/lib/upkeep'
import { cn } from '@/lib/utils'
import { useUi } from '@/store/ui-store'

/** En las tarjetas de celular el cobro siempre está a la mano. */
export function ChargeButton({ unit }: { unit: FleetUnit }) {
  const { openModal } = useUi()
  return (
    <Button
      size="touch"
      onClick={(event) => {
        event.stopPropagation()
        openModal({ kind: 'payment', vehicleId: unit.vehicle.id })
      }}
      aria-label={`Cobrar a ${unit.vehicle.plate}`}
    >
      <Banknote /> Cobrar
    </Button>
  )
}

interface UnitActionProps {
  unit: FleetUnit
  /** Solo el ícono cuando el contenedor (`@container`) mide menos de 720 px. */
  compact?: boolean
}

/** Un solo botón por unidad: lo más urgente que se puede resolver desde la fila. */
export function UnitAction({ unit, compact }: UnitActionProps) {
  const ui = useUi()
  const { icon: Icon, text, label, urgent, run } = nextAction(unit, ui)
  return (
    <Button
      size="sm"
      variant={urgent ? 'outline' : 'ghost'}
      className={cn(compact && 'w-9 px-0 @[720px]:w-auto @[720px]:px-3')}
      aria-label={`${label} ${unit.vehicle.plate}`}
      title={compact ? text : undefined}
      onClick={(event) => {
        event.stopPropagation()
        run()
      }}
    >
      <Icon />
      <span className={cn(compact && 'hidden @[720px]:inline')}>{text}</span>
    </Button>
  )
}

interface NextAction {
  icon: LucideIcon
  text: string
  /** Nombre accesible; se completa con la placa. */
  label: string
  urgent: boolean
  run: () => void
}

function nextAction(
  { vehicle, finance, documents, plans }: FleetUnit,
  { openModal }: Pick<ReturnType<typeof useUi>, 'openModal'>,
): NextAction {
  const { id } = vehicle
  const pay = () => openModal({ kind: 'payment', vehicleId: id })

  if (finance && finance.balance > 0) {
    return { icon: Banknote, text: 'Cobrar', label: 'Cobrar a', urgent: true, run: pay }
  }

  // Las dos listas vienen ordenadas por urgencia: basta comparar las primeras.
  const document = documents.find((d) => d.tone !== 'active')
  const plan = plans.find((p) => p.tone !== 'active')
  if (document && (!plan || document.daysLeft <= plan.daysLeft)) {
    return {
      icon: FileCheck,
      text: 'Renovar',
      label: 'Renovar documento de',
      urgent: true,
      run: () =>
        openModal({ kind: 'document', vehicleId: id, documentType: document.document.type }),
    }
  }
  if (plan) {
    const expense = plan.plan.target === 'expense'
    return {
      icon: expense ? Receipt : Wrench,
      text: expense ? 'Gasto' : 'Servicio',
      label: expense ? 'Registrar gasto de' : 'Registrar servicio de',
      urgent: true,
      run: () => openModal(fulfilModal(plan.plan)),
    }
  }
  if (finance) {
    return { icon: Banknote, text: 'Pago', label: 'Registrar pago de', urgent: false, run: pay }
  }
  return {
    icon: UserPlus,
    text: 'Asignar',
    label: 'Asignar conductor a',
    urgent: false,
    run: () => openModal({ kind: 'contract', vehicleId: id }),
  }
}
