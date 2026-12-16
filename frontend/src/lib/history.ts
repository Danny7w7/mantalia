import { serviceVisits } from '@/lib/fleet'
import type { ModalState } from '@/store/ui-store'
import type { FleetData } from '@/types/fleet'
import type { HistoryItem } from '@/types/server'

/**
 * Con qué se abre un registro del histórico. `null` si el panel no lo tiene: las
 * rutas con trayecto, carga o valor y lo de vehículos inactivos se ven en su página.
 */
export function historyModal(
  { id, kind, vehicleId }: Pick<HistoryItem, 'id' | 'kind' | 'vehicleId'>,
  data: FleetData,
): ModalState | null {
  const has = (rows: { id: string }[]) => rows.some((row) => row.id === id)
  switch (kind) {
    case 'expense':
      return has(data.expenses) ? { kind, vehicleId, expenseId: id } : null
    case 'refuel':
      return has(data.refuels) ? { kind, vehicleId, refuelId: id } : null
    case 'reading':
      return has(data.readings) ? { kind, vehicleId } : null
    case 'route':
      return has(data.trips) ? { kind: 'trip', vehicleId, tripId: id } : null
    case 'income':
      return has(data.payments) ? { kind: 'payment-detail', paymentId: id } : null
    case 'service': {
      const logs = data.maintenanceLogs.filter((log) => log.vehicleId === vehicleId)
      const visit = serviceVisits(logs).find((v) => v.items.some((log) => log.entryId === id))
      return visit ? { kind: 'visit', vehicleId, visitId: visit.id } : null
    }
    case 'checklist': {
      const active = data.vehicles.some((vehicle) => vehicle.id === vehicleId)
      return active ? { kind: 'checklist-detail', checklistId: id } : null
    }
    default:
      return null
  }
}
