import { Pencil } from 'lucide-react'
import { DetailList, SectionTitle } from '@/components/drawer/detail-list'
import { CurrencyText } from '@/components/fleet/currency-text'
import { planRemaining } from '@/components/fleet/unit-cells'
import { FilesField } from '@/components/forms/files-field'
import { Button } from '@/components/ui/button'
import { planKey, serviceKey, serviceLabel } from '@/lib/catalog'
import { formatDate } from '@/lib/dates'
import { findVisit, vehicleName } from '@/lib/fleet'
import { formatDistance } from '@/lib/format'
import { useFleet } from '@/store/fleet-store'
import { useUi } from '@/store/ui-store'
import type { MaintenanceLog } from '@/types/fleet'

/** Todo lo que se hizo en una visita, con lo que costó cada servicio. */
export function VisitDetail({ vehicleId, visitId }: { vehicleId: string; visitId: string }) {
  const { units, attach } = useFleet()
  const { openDrawer, openModal, closeModal } = useUi()
  const unit = units.find((u) => u.vehicle.id === vehicleId)
  const visit = unit && findVisit(unit.logs, visitId)
  if (!unit || !visit) return null

  // Llegan al guardar: una visita recién registrada todavía no los tiene.
  const entryIds = [...new Set(visit.items.flatMap((log) => log.entryId ?? []))]
  const [entryId] = entryIds

  /** Cuándo toca de nuevo; solo si nadie lo ha vuelto a hacer desde esta visita. */
  const next = (log: MaintenanceLog) => {
    const plan = unit.plans.find((p) => planKey(p.plan) === serviceKey(log))
    const isLatest = plan?.last?.on === visit.performedOn && plan.last.km === visit.odometer
    return plan && isLatest && planRemaining(plan)
  }

  return (
    <>
      <div className="space-y-5 p-5">
        <DetailList
          items={[
            ['Vehículo', `${unit.vehicle.plate} · ${vehicleName(unit.vehicle)}`],
            ['Fecha', formatDate(visit.performedOn)],
            ['Odómetro', formatDistance(visit.odometer, unit.vehicle.distanceUnit)],
            ['Taller', visit.workshop || 'Sin registrar'],
          ]}
        />
        <div>
          <SectionTitle>Servicios</SectionTitle>
          <ul className="mt-1 divide-y divide-line rounded-xl border border-line">
            {visit.items.map((log) => {
              const remaining = next(log)
              return (
                <li key={log.id} className="px-4 py-3">
                  <div className="flex items-baseline justify-between gap-4">
                    <span className="min-w-0 text-sm text-ink">{serviceLabel(log)}</span>
                    <CurrencyText value={log.cost} mono className="shrink-0 text-sm text-ink" />
                  </div>
                  {log.notes && <p className="mt-0.5 text-xs text-ink-secondary">{log.notes}</p>}
                  {remaining && (
                    <p className="mt-0.5 text-xs tabular-nums text-ink-secondary">
                      Próximo: {remaining}
                    </p>
                  )}
                </li>
              )
            })}
            <li className="flex items-baseline justify-between gap-4 px-4 py-3 text-sm font-semibold text-ink">
              Total
              <CurrencyText value={visit.cost} mono className="text-base" />
            </li>
          </ul>
        </div>
        {entryId && <FilesField entryIds={entryIds} onAdd={(files) => attach(entryId, files)} />}
        {/* Ahí están las cuotas, el descuento y el método de pago. */}
        {entryIds.length === 1 && (
          <a
            href={`/entries/${entryId}`}
            className="inline-flex min-h-8 items-center text-xs text-cyan underline-offset-4 hover:underline"
          >
            Ver el registro completo
          </a>
        )}
      </div>
      <div className="sticky bottom-0 flex gap-3 border-t border-line bg-surface px-5 py-4">
        <Button
          className="h-11 sm:h-10"
          onClick={() => {
            closeModal()
            openDrawer(vehicleId, 'maintenance')
          }}
        >
          Ver ficha
        </Button>
        <Button
          variant="primary"
          className="h-11 flex-1 sm:h-10"
          onClick={() => openModal({ kind: 'visit-edit', vehicleId, visitId })}
        >
          <Pencil /> Editar
        </Button>
      </div>
    </>
  )
}
