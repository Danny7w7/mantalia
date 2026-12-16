import { serviceVisits } from '@/lib/fleet'
import type { ModalState } from '@/store/ui-store'
import type { FleetData } from '@/types/fleet'
import type { HistoryItem } from '@/types/server'

/**
 * Con qué se abre un registro del histórico. Lo que no viene con la flota, como lo de
 * vehículos inactivos y las rutas viejas, abre el detalle general.
 */
export function historyModal(
  { id, kind, vehicleId }: Pick<HistoryItem, 'id' | 'kind' | 'vehicleId'>,
  data: FleetData,
): ModalState {
  const entry: ModalState = { kind: 'entry', entryId: id }
  const has = (rows: { id: string }[]) => rows.some((row) => row.id === id)
  switch (kind) {
    case 'expense':
      return has(data.expenses) ? { kind, vehicleId, expenseId: id } : entry
    case 'refuel':
      return has(data.refuels) ? { kind, vehicleId, refuelId: id } : entry
    case 'reading':
      return has(data.readings) ? { kind, vehicleId } : entry
    case 'route':
      return has(data.trips) ? { kind: 'trip', vehicleId, tripId: id } : entry
    case 'income':
      return has(data.payments) ? { kind: 'payment-detail', paymentId: id } : entry
    case 'service': {
      const logs = data.maintenanceLogs.filter((log) => log.vehicleId === vehicleId)
      const visit = serviceVisits(logs).find((v) => v.items.some((log) => log.entryId === id))
      return visit ? { kind: 'visit', vehicleId, visitId: visit.id } : entry
    }
    case 'checklist': {
      const active = data.vehicles.some((vehicle) => vehicle.id === vehicleId)
      return active ? { kind: 'checklist-detail', checklistId: id } : entry
    }
  }
}
