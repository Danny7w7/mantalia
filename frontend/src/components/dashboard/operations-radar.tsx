import { Banknote, ChevronRight, FileText, Receipt, Wrench, type LucideIcon } from 'lucide-react'
import { useState, type ReactNode } from 'react'
import { CurrencyText } from '@/components/fleet/currency-text'
import { EmptyState } from '@/components/fleet/empty-state'
import { Panel } from '@/components/fleet/panel'
import { PlateBadge } from '@/components/fleet/plate-badge'
import { toneFill, toneText } from '@/components/fleet/tone'
import { planRemaining } from '@/components/fleet/unit-cells'
import { Button } from '@/components/ui/button'
import { account } from '@/lib/account'
import { formatDate, formatRelativeDays } from '@/lib/dates'
import type { Radar, RadarItem } from '@/lib/fleet'
import { plural } from '@/lib/format'
import { cn } from '@/lib/utils'
import { useFleet } from '@/store/fleet-store'
import { useUi, type DrawerTab } from '@/store/ui-store'
import type { StatusTone } from '@/types/fleet'

const KIND: Record<RadarItem['kind'], { icon: LucideIcon; tab: DrawerTab }> = {
  payment: { icon: Banknote, tab: 'finance' },
  document: { icon: FileText, tab: 'documents' },
  maintenance: { icon: Wrench, tab: 'maintenance' },
}

const PREVIEW = 6

function itemDetail(item: RadarItem): ReactNode {
  switch (item.kind) {
    case 'payment':
      return <CurrencyText value={item.amount} mono />
    case 'document':
      return formatDate(item.document.document.expiresOn)
    case 'maintenance':
      return planRemaining(item.plan)
  }
}

function RadarRow({ item, tone }: { item: RadarItem; tone: StatusTone }) {
  const { openDrawer } = useUi()
  const { icon, tab } = KIND[item.kind]
  const isExpense = item.kind === 'maintenance' && item.plan.plan.target === 'expense'
  const Icon = isExpense ? Receipt : icon
  const { vehicle } = item.unit
  return (
    <li className="relative">
      <button
        type="button"
        onClick={() => openDrawer(vehicle.id, tab)}
        className="group flex w-full items-center gap-3 rounded-lg py-2 pl-2 pr-1 text-left transition-colors hover:bg-elevated"
      >
        {/* El fondo tapa la línea de tiempo detrás del ícono. */}
        <span className="z-10 flex size-8 shrink-0 items-center justify-center rounded-full border border-line bg-surface">
          <Icon className={cn('size-4', toneText[tone])} aria-hidden="true" />
        </span>
        <span className="min-w-0 flex-1">
          <span className="flex items-center gap-2">
            <span className="truncate text-[13px] font-medium text-ink">{item.title}</span>
            <PlateBadge plate={vehicle.plate} color={vehicle.color} size="sm" className="ml-auto" />
          </span>
          <span className="mt-0.5 flex justify-between gap-2 text-xs tabular-nums text-ink-secondary">
            <span className="truncate">
              {itemDetail(item)}
              {item.kind === 'payment' && item.driver && ` · ${item.driver.name}`}
            </span>
            <span className={cn('shrink-0', item.days < 0 && 'text-danger')}>
              {formatRelativeDays(item.days)}
            </span>
          </span>
        </span>
        <ChevronRight
          className="size-4 shrink-0 text-ink-muted group-hover:text-ink-secondary"
          aria-hidden="true"
        />
      </button>
    </li>
  )
}

interface RadarGroupProps {
  title: string
  tone: StatusTone
  items: RadarItem[]
  empty: string
  footer?: ReactNode
}

function RadarGroup({ title, tone, items, empty, footer }: RadarGroupProps) {
  const [expanded, setExpanded] = useState(false)
  const visible = expanded ? items : items.slice(0, PREVIEW)
  return (
    <section aria-label={title} className="border-t border-line px-3 py-3">
      <h3 className="mb-1 flex items-center gap-2 px-2 text-xs font-semibold text-ink">
        <span className={cn('size-2 rounded-full', toneFill[tone])} aria-hidden="true" />
        {title}
        <span className="ml-auto tabular-nums text-ink-secondary">{items.length}</span>
      </h3>
      {items.length === 0 ? (
        <EmptyState tone="positive" title={empty} className="py-5" />
      ) : (
        <ul className="relative before:absolute before:bottom-6 before:left-6 before:top-6 before:w-px before:bg-line">
          {visible.map((item) => (
            <RadarRow key={item.id} item={item} tone={tone} />
          ))}
        </ul>
      )}
      {items.length > PREVIEW && (
        <Button variant="link" className="mx-2 mt-1 text-xs" onClick={() => setExpanded(!expanded)}>
          {expanded ? 'Ver menos' : `Ver ${items.length - PREVIEW} más`}
        </Button>
      )}
      {footer && <p className="px-2 pt-2 text-xs tabular-nums text-ink-secondary">{footer}</p>}
    </section>
  )
}

interface OperationsRadarProps {
  radar: Radar
  /** Sin vehículos con cuota, el grupo de cobros no tiene nada que decir. */
  showCharges: boolean
}

export function OperationsRadar({ radar, showCharges }: OperationsRadarProps) {
  const { today } = useFleet()
  return (
    <Panel title="Radar operativo" description={`Hoy, ${formatDate(today)}`}>
      <RadarGroup
        title="Crítico / Vencido"
        tone="danger"
        items={radar.critical}
        empty="Nada vencido ni en mora"
      />
      <RadarGroup
        title={`Próximos ${account.alertWindowDays} días`}
        tone="warning"
        items={radar.upcoming}
        empty="Sin vencimientos cercanos"
      />
      {showCharges && (
        <RadarGroup
          title="Cobros de hoy"
          tone="active"
          items={radar.chargesToday}
          empty={
            radar.chargesDone > 0
              ? 'No queda ningún cobro de hoy'
              : 'Sin cuotas programadas para hoy'
          }
          footer={
            radar.chargesDone > 0 &&
            `${plural(radar.chargesDone, 'cuota de hoy ya está cubierta', 'cuotas de hoy ya están cubiertas')}`
          }
        />
      )}
    </Panel>
  )
}
