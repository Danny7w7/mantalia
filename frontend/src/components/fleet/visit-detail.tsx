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
  const { data, units, attach } = useFleet()
  const { openDrawer, openModal, closeModal } = useUi()
  const unit = units.find((u) => u.vehicle.id === vehicleId)
  const visit = unit && findVisit(unit.logs, visitId)
  if (!unit || !visit) return null

  // Llegan al guardar: una visita recién registrada todavía no los tiene.
  const entryIds = [...new Set(visit.items.flatMap((log) => log.entryId ?? []))]
  const [entryId] = entryIds
  const details = data.visits.filter((v) => entryIds.includes(v.entryId))
  const discount = details.reduce((sum, d) => sum + d.discount, 0)
  const methods = [...new Set(details.map((d) => d.paymentMethod))].filter(Boolean)
  const [parts] = details.flatMap((d) => d.installments ?? [])
  const people = new Map([...data.drivers, ...data.people].map((p) => [p.id, p.name]))
  const names = [...new Set(details.map((d) => people.get(d.driverId ?? '')))].filter(Boolean)
  const reasons = [...new Set(details.map((d) => d.reason))].filter(Boolean)
  /** Solo los que se llenaron. */
  const extra = (
    [
      ['Conductor', names.join(', ')],
      ['Motivo', reasons.join(', ')],
      ['Método de pago', methods.join(', ')],
      ['Cuotas', parts ? `${parts.count}, la primera el ${formatDate(parts.firstOn)}` : ''],
    ] as [string, string][]
  ).filter(([, value]) => value)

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
            ...extra,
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
                    <CurrencyText
                      value={log.price ?? log.cost}
                      mono
                      className="shrink-0 text-sm text-ink"
                    />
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
            {discount > 0 && (
              <li className="flex items-baseline justify-between gap-4 px-4 py-3 text-sm text-ink-secondary">
                Descuento
                <CurrencyText value={-discount} mono />
              </li>
            )}
            <li className="flex items-baseline justify-between gap-4 px-4 py-3 text-sm font-semibold text-ink">
              Total
              <CurrencyText value={visit.cost} mono className="text-base" />
            </li>
          </ul>
        </div>
        {entryId && <FilesField entryIds={entryIds} onAdd={(files) => attach(entryId, files)} />}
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
