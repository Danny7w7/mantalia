import { CurrencyText } from '@/components/fleet/currency-text'
import { PlateBadge } from '@/components/fleet/plate-badge'
import { StatusPill } from '@/components/fleet/status-pill'
import { CONTRACT_LABEL, DOCUMENTS, serviceLabel } from '@/lib/catalog'
import { formatDayMonth, formatRelativeDays } from '@/lib/dates'
import type { FinanceSummary } from '@/lib/finance'
import type { FleetUnit } from '@/lib/fleet'
import { formatDistance, plural } from '@/lib/format'
import type { PlanStatus } from '@/lib/upkeep'
import { cn } from '@/lib/utils'
import { useUi, type DrawerTab } from '@/store/ui-store'
import type { StatusTone } from '@/types/fleet'

/** Placa que abre la ficha: es el punto de entrada con teclado de cada fila. */
export function PlateButton({ unit, tab }: { unit: FleetUnit; tab?: DrawerTab }) {
  const { openDrawer } = useUi()
  return (
    <button
      type="button"
      className="rounded-md"
      aria-label={`Abrir ficha de ${unit.vehicle.plate}`}
      onClick={(event) => {
        event.stopPropagation()
        openDrawer(unit.vehicle.id, tab)
      }}
    >
      <PlateBadge plate={unit.vehicle.plate} color={unit.vehicle.color} />
    </button>
  )
}

export const contractLabel = ({ contract }: FleetUnit): string =>
  contract ? CONTRACT_LABEL[contract.kind] : 'Sin contrato'

export const FinancePill = ({ unit }: { unit: FleetUnit }) => <AccountPill finance={unit.finance} />

export function AccountPill({ finance }: { finance: FinanceSummary | null }) {
  if (!finance) return <StatusPill tone="idle">Sin contrato</StatusPill>
  if (finance.status === 'overdue') {
    return (
      <StatusPill tone="danger">En mora · {plural(finance.overdueDays, 'día', 'días')}</StatusPill>
    )
  }
  return <StatusPill tone="active">Al día</StatusPill>
}

/** Lo que sigue en dinero: cuánto tiene en mora, qué se cobra hoy o hasta cuándo pagó. */
export function FinanceDetail({ unit }: { unit: FleetUnit }) {
  const { finance } = unit
  if (!finance) {
    const last = unit.payments[0]
    return last ? `Último pago ${formatDayMonth(last.paidOn)}` : null
  }
  if (finance.status === 'overdue') {
    return <CurrencyText value={finance.overdueAmount} tone="danger" mono className="font-medium" />
  }
  if (finance.dueToday > 0) {
    return (
      <>
        Hoy <CurrencyText value={finance.dueToday} className="text-ink" />
      </>
    )
  }
  if (!finance.nextDueOn) return 'Cuotas completas'
  return `Próxima ${formatDayMonth(finance.nextDueOn)}`
}

/** «faltan 380 km», «pasado por 180 km» o, si va por fecha, «en 6 días». */
export function planRemaining(status: PlanStatus): string {
  const { kmLeft, daysLeft, distanceUnit } = status
  if (kmLeft === null) return formatRelativeDays(daysLeft)
  if (kmLeft < 0) return `pasado por ${formatDistance(-kmLeft, distanceUnit)}`
  if (daysLeft < 0) return `venció ${formatRelativeDays(daysLeft)}`
  return `faltan ${formatDistance(kmLeft, distanceUnit)}`
}

export interface Alert {
  key: string
  tone: StatusTone
  label: string
  detail: string
  daysLeft: number
}

export function unitAlerts(unit: FleetUnit): Alert[] {
  const documents = unit.documents
    .filter((d) => d.tone !== 'active')
    .map((d): Alert => ({
      key: d.document.id,
      tone: d.tone,
      label: DOCUMENTS[d.document.type].label,
      detail: `${d.daysLeft < 0 ? 'venció' : 'vence'} ${formatRelativeDays(d.daysLeft)}`,
      daysLeft: d.daysLeft,
    }))
  const plans = unit.plans
    .filter((p) => p.tone !== 'active')
    .map((p): Alert => ({
      key: p.plan.id,
      tone: p.tone,
      label: serviceLabel(p.plan),
      detail: planRemaining(p),
      daysLeft: p.daysLeft,
    }))
  return [...documents, ...plans].sort((a, b) => a.daysLeft - b.daysLeft)
}

export function UpkeepSummary({ unit, className }: { unit: FleetUnit; className?: string }) {
  const alerts = unitAlerts(unit)

  if (alerts.length === 0) {
    const empty = unit.documents.length === 0
    return (
      <div className={className}>
        <StatusPill tone={empty ? 'idle' : 'active'}>
          {empty ? 'Sin documentos' : 'Vigente'}
        </StatusPill>
      </div>
    )
  }
  return (
    <ul className={cn('flex flex-col items-start gap-1.5', className)}>
      {alerts.map((alert) => (
        <li key={alert.key} className="max-w-full">
          <StatusPill tone={alert.tone}>{alert.label}</StatusPill>
          <span className="mt-0.5 block truncate pl-2 text-xs tabular-nums text-ink-secondary">
            {alert.detail}
          </span>
        </li>
      ))}
    </ul>
  )
}
