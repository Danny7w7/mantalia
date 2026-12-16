import { Gauge, Pencil, Plus, Trash2 } from 'lucide-react'
import { useState } from 'react'
import { toast } from 'sonner'
import { SectionTitle } from '@/components/drawer/detail-list'
import { CurrencyText } from '@/components/fleet/currency-text'
import { EmptyState } from '@/components/fleet/empty-state'
import { Meter } from '@/components/fleet/meter'
import { StatusPill } from '@/components/fleet/status-pill'
import { planRemaining } from '@/components/fleet/unit-cells'
import { Button } from '@/components/ui/button'
import { serviceLabel } from '@/lib/catalog'
import { formatDate } from '@/lib/dates'
import { serviceVisits, type FleetUnit } from '@/lib/fleet'
import { formatDistance } from '@/lib/format'
import { planInterval, type PlanStatus } from '@/lib/upkeep'
import { useFleet } from '@/store/fleet-store'
import { useUi } from '@/store/ui-store'

const PAGE = 8

const PLAN_LABEL = { active: 'Al día', warning: 'Cercano', danger: 'Vencido', idle: '' }

/** Cuándo se hizo por última vez o, si el vencimiento es fijo, cuál es. */
function moment({ plan, last, distanceUnit }: PlanStatus): string {
  if (last) return `Último: ${formatDate(last.on)} · ${formatDistance(last.km, distanceUnit)}`
  const due = [
    plan.dueOn !== null && formatDate(plan.dueOn),
    plan.dueKm !== null && formatDistance(plan.dueKm, distanceUnit),
  ].filter(Boolean)
  return `Toca: ${due.join(' · ')}`
}

export function MaintenanceTab({ unit }: { unit: FleetUnit }) {
  const { dispatch } = useFleet()
  const { openModal } = useUi()
  const { vehicle, plans, logs } = unit
  const visits = serviceVisits(logs)
  const [limit, setLimit] = useState(PAGE)

  const remove = ({ plan }: PlanStatus) => {
    dispatch({ type: 'plan/removed', planId: plan.id })
    toast.success(`${serviceLabel(plan)}: recordatorio eliminado`, {
      description: `${vehicle.plate} · el historial no cambia`,
      action: { label: 'Deshacer', onClick: () => dispatch({ type: 'plan/saved', plan }) },
    })
  }

  return (
    <div className="space-y-5">
      <Button
        variant="primary"
        className="h-10 w-full"
        onClick={() => openModal({ kind: 'maintenance', vehicleId: vehicle.id })}
      >
        <Plus /> Registrar mantenimiento
      </Button>

      <div>
        <SectionTitle
          action={
            <Button
              variant="ghost"
              size="sm"
              onClick={() => openModal({ kind: 'plan', vehicleId: vehicle.id })}
            >
              <Plus /> Programar
            </Button>
          }
        >
          Recordatorios
        </SectionTitle>
        {plans.length === 0 ? (
          <EmptyState icon={Gauge} title="Sin recordatorios" className="py-6" />
        ) : (
          <ul className="mt-2 space-y-3">
            {plans.map((status) => (
              <li key={status.plan.id} className="rounded-xl border border-line p-4">
                <div className="flex items-start justify-between gap-3">
                  <div className="min-w-0">
                    <p className="text-sm font-medium text-ink">{serviceLabel(status.plan)}</p>
                    <p className="mt-0.5 text-xs tabular-nums text-ink-secondary">
                      {status.plan.target === 'expense' && 'Gasto · '}
                      {planInterval(status)}
                    </p>
                    {status.plan.note && (
                      <p className="mt-0.5 text-xs text-ink-secondary">{status.plan.note}</p>
                    )}
                  </div>
                  <div className="-mr-2 -mt-2 flex shrink-0 items-center">
                    <StatusPill tone={status.tone}>{PLAN_LABEL[status.tone]}</StatusPill>
                    <Button
                      variant="ghost"
                      size="icon"
                      className="ml-1"
                      aria-label={`Editar el recordatorio de ${serviceLabel(status.plan)}`}
                      onClick={() =>
                        openModal({
                          kind: 'plan',
                          vehicleId: vehicle.id,
                          planId: status.plan.id,
                        })
                      }
                    >
                      <Pencil />
                    </Button>
                    <Button
                      variant="ghost"
                      size="icon"
                      aria-label={`Eliminar el recordatorio de ${serviceLabel(status.plan)}`}
                      onClick={() => remove(status)}
                    >
                      <Trash2 />
                    </Button>
                  </div>
                </div>
                <Meter
                  value={status.progress}
                  tone={status.tone}
                  label={`Uso del intervalo de ${serviceLabel(status.plan)}`}
                  className="my-3"
                />
                <div className="flex justify-between gap-3 text-xs tabular-nums text-ink-secondary">
                  <span>{moment(status)}</span>
                  <span className="shrink-0 text-ink">{planRemaining(status)}</span>
                </div>
              </li>
            ))}
          </ul>
        )}
      </div>

      <div>
        <SectionTitle>Historial</SectionTitle>
        {visits.length === 0 ? (
          <EmptyState title="Aún no hay servicios registrados" className="py-6" />
        ) : (
          <ul className="divide-y divide-line">
            {visits.slice(0, limit).map((visit) => (
              <li
                key={visit.id}
                className="-mx-3 cursor-pointer rounded-lg px-3 py-3 transition-colors hover:bg-elevated"
                onClick={() =>
                  openModal({ kind: 'visit', vehicleId: vehicle.id, visitId: visit.id })
                }
              >
                <div className="flex items-baseline justify-between gap-3 text-xs tabular-nums text-ink-secondary">
                  {/* Sin acción propia: el clic llega a la fila. Está para el teclado. */}
                  <button type="button" className="min-w-0 truncate rounded text-left">
                    {formatDate(visit.performedOn)} ·{' '}
                    {formatDistance(visit.odometer, vehicle.distanceUnit)}
                    {visit.workshop && ` · ${visit.workshop}`}
                  </button>
                  {visit.items.length > 1 && (
                    <p className="shrink-0">
                      Total <CurrencyText value={visit.cost} className="font-medium text-ink" />
                    </p>
                  )}
                </div>
                <ul className="mt-1 space-y-1">
                  {visit.items.map((log) => (
                    <li key={log.id}>
                      <div className="flex items-baseline justify-between gap-3">
                        <span className="min-w-0 text-sm text-ink">{serviceLabel(log)}</span>
                        <CurrencyText value={log.cost} mono className="shrink-0 text-sm text-ink" />
                      </div>
                      {log.notes && <p className="text-xs text-ink-secondary">{log.notes}</p>}
                    </li>
                  ))}
                </ul>
              </li>
            ))}
          </ul>
        )}
        {visits.length > limit && (
          <Button variant="ghost" className="mt-2 w-full" onClick={() => setLimit(limit + 20)}>
            Ver más servicios
          </Button>
        )}
      </div>
    </div>
  )
}
