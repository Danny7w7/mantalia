import { useState, type FormEvent } from 'react'
import { toast } from 'sonner'
import { DeleteButton } from '@/components/forms/delete-button'
import { FormFooter } from '@/components/forms/form-footer'
import { VehicleMainFields, VehicleMoreFields } from '@/components/forms/vehicle-fields'
import { Button } from '@/components/ui/button'
import { readDraft, vehicleDraft, vehicleErrors } from '@/lib/vehicle'
import { useFleet } from '@/store/fleet-store'
import { useUi } from '@/store/ui-store'

/** La ficha completa, sacarlo de servicio o borrarlo. */
export function VehicleEditForm({ vehicleId, onDone }: { vehicleId: string; onDone: () => void }) {
  const { data, units, today, dispatch } = useFleet()
  const { closeDrawer } = useUi()
  const all = [...data.vehicles, ...data.inactiveVehicles]
  const vehicle = all.find((v) => v.id === vehicleId)
  const [draft, setDraft] = useState(() => vehicleDraft(vehicle))
  const [submitted, setSubmitted] = useState(false)
  if (!vehicle) return null

  const active = data.vehicles.some((v) => v.id === vehicleId)
  const rented = units.some((u) => u.vehicle.id === vehicleId && u.contract !== null)
  const errors = vehicleErrors(
    draft,
    all.filter((v) => v.id !== vehicleId),
    today,
  )
  const shown = submitted ? errors : {}

  const submit = (event: FormEvent) => {
    event.preventDefault()
    setSubmitted(true)
    if (Object.values(errors).some(Boolean)) return
    const next = { ...vehicle, ...readDraft(draft) }
    dispatch({ type: 'vehicle/updated', vehicle: next })
    toast.success('Vehículo actualizado', { description: next.plate })
    onDone()
  }

  const activate = (next: boolean) => {
    dispatch({ type: 'vehicle/activated', vehicleId, active: next })
    if (!next) closeDrawer()
    toast.success(next ? 'Vehículo en servicio' : 'Vehículo fuera de servicio', {
      description: next ? vehicle.plate : `${vehicle.plate} · queda en Vehículos, en Inactivos`,
      action: {
        label: 'Deshacer',
        onClick: () => dispatch({ type: 'vehicle/activated', vehicleId, active: !next }),
      },
    })
    onDone()
  }

  return (
    <form onSubmit={submit} noValidate>
      <div className="space-y-5 p-5">
        <VehicleMainFields
          draft={draft}
          onChange={setDraft}
          errors={shown}
          unitLocked={vehicle.unitLocked}
        />
        <VehicleMoreFields draft={draft} onChange={setDraft} errors={shown} startOpen />
        <div className="space-y-3 border-t border-line pt-4">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <p className="min-w-0 flex-1 text-xs text-ink-secondary">
              {!active
                ? 'Está fuera de servicio. Al activarlo vuelve con todo lo que tenía registrado.'
                : rented
                  ? 'Para sacarlo de servicio, primero cierra su contrato.'
                  : 'Fuera de servicio sale del panel y de los avisos, pero conserva sus registros.'}
            </p>
            <Button size="sm" disabled={active && rented} onClick={() => activate(!active)}>
              {active ? 'Desactivar' : 'Activar'}
            </Button>
          </div>
          <DeleteButton
            what="vehículo"
            warning="Se borran también todos sus registros, pagos, contratos, documentos y archivos. No se puede deshacer."
            onDelete={() => {
              dispatch({ type: 'vehicle/removed', vehicleId })
              closeDrawer()
              toast.success('Vehículo eliminado', { description: vehicle.plate })
              onDone()
            }}
          />
        </div>
      </div>
      <FormFooter submit="Guardar cambios" />
    </form>
  )
}
