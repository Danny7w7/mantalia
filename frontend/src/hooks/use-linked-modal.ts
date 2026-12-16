import { useEffect } from 'react'
import { useSearchParams } from 'react-router'
import { toast } from 'sonner'
import { useFleet } from '@/store/fleet-store'
import { useUi, type ModalState } from '@/store/ui-store'
import type { FleetData } from '@/types/fleet'

/**
 * El formulario que pide la dirección: `?new=expense&vehicle=…` o
 * `?edit=expense&id=…`, o el detalle de un registro con `?open=…`. Aquí llevan las
 * direcciones de las páginas que había antes.
 */
export function linkedModal(params: URLSearchParams, data: FleetData): ModalState | null {
  const vehicleId = data.vehicles.find((v) => v.id === params.get('vehicle'))?.id
  const entryId = params.get('open')
  if (entryId) return { kind: 'entry', entryId }
  switch (params.get('new')) {
    case 'account':
      return { kind: 'account' }
    case 'expense':
      return { kind: 'expense', vehicleId }
    case 'refuel':
      return { kind: 'refuel', vehicleId }
    case 'reading':
      return { kind: 'reading', vehicleId }
    case 'route':
      return { kind: 'trip', vehicleId }
    case 'service':
      return { kind: 'maintenance', vehicleId }
    case 'income':
      return { kind: 'income', vehicleId }
    case 'plan':
      return { kind: 'plan', vehicleId }
    case 'vehicle':
      return { kind: 'vehicle' }
    case 'checklist':
      return { kind: 'checklist', vehicleId }
    case 'checklist-form':
      return { kind: 'checklist-form' }
    case 'person':
      return { kind: 'person', access: true }
    case 'profile':
      return { kind: 'profile' }
  }
  const id = params.get('id')
  const find = <T extends { id: string }>(rows: T[]) => rows.find((r) => r.id === id)
  switch (params.get('edit')) {
    // Estos los busca su propio formulario: no vienen con la flota.
    case 'person':
      return id ? { kind: 'person', personId: id, access: true } : null
    case 'profile':
      return id ? { kind: 'profile', profileId: id } : null
    case 'checklist':
      return id ? { kind: 'checklist', checklistId: id } : null
    case 'checklist-form':
      return id ? { kind: 'checklist-form', formId: id } : null
    case 'expense': {
      const found = find(data.expenses)
      return found ? { kind: 'expense', vehicleId: found.vehicleId, expenseId: found.id } : null
    }
    case 'refuel': {
      const found = find(data.refuels)
      return found ? { kind: 'refuel', vehicleId: found.vehicleId, refuelId: found.id } : null
    }
    case 'reading': {
      const found = find(data.readings)
      return found ? { kind: 'reading', vehicleId: found.vehicleId } : null
    }
    case 'route': {
      const found = find(data.trips)
      return found ? { kind: 'trip', vehicleId: found.vehicleId, tripId: found.id } : null
    }
    case 'service': {
      const found = data.maintenanceLogs.find((log) => log.entryId === id)
      return found ? { kind: 'visit-edit', vehicleId: found.vehicleId, visitId: found.id } : null
    }
    case 'income': {
      const found = find(data.payments)
      return found ? { kind: 'income', vehicleId: found.vehicleId, incomeId: found.id } : null
    }
    case 'plan': {
      const found = find(data.maintenancePlans)
      return found ? { kind: 'plan', vehicleId: found.vehicleId, planId: found.id } : null
    }
    case 'vehicle': {
      const found = find([...data.vehicles, ...data.inactiveVehicles])
      return found?.details ? { kind: 'vehicle', vehicleId: found.id } : null
    }
  }
  return null
}

export function useLinkedModal() {
  const { status, data } = useFleet()
  const { openModal } = useUi()
  const [params, setParams] = useSearchParams()
  useEffect(() => {
    if (status !== 'ready' || !['new', 'edit', 'open'].some((name) => params.has(name))) return
    const modal = linkedModal(params, data)
    if (modal) openModal(modal)
    else toast.error('No se encontró el registro')
    // Sin los parámetros, recargar no vuelve a abrirlo.
    setParams({}, { replace: true })
  }, [status, data, params, setParams, openModal])
}
