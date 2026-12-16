import { describe, expect, it } from 'vitest'
import { buildSeed } from '@/data/seed'
import { historyModal } from '@/lib/history'

const data = buildSeed('2026-05-20')

describe('abrir un registro del histórico', () => {
  it('abre el detalle que tiene el panel', () => {
    const [payment] = data.payments
    const [log] = data.maintenanceLogs
    if (!payment || !log) throw new Error('la semilla no tiene registros')
    expect(historyModal({ ...payment, kind: 'income' }, data)).toEqual({
      kind: 'payment-detail',
      paymentId: payment.id,
    })
    const saved = { ...data, maintenanceLogs: [{ ...log, entryId: 'visita' }] }
    expect(
      historyModal({ id: 'visita', kind: 'service', vehicleId: log.vehicleId }, saved),
    ).toEqual({ kind: 'visit', vehicleId: log.vehicleId, visitId: log.id })
  })

  it('abre una ruta', () => {
    const trip = {
      id: 'ruta',
      vehicleId: 'veh-1',
      madeOn: '2026-05-20',
      distance: 45,
      odometer: 1045,
      note: null,
    }
    expect(historyModal({ ...trip, kind: 'route' }, { ...data, trips: [trip] })).toEqual({
      kind: 'trip',
      vehicleId: 'veh-1',
      tripId: 'ruta',
    })
  })

  it('abre un checklist si su vehículo está activo', () => {
    const item = { id: 'x', kind: 'checklist' as const }
    expect(historyModal({ ...item, vehicleId: 'veh-1' }, data)).toEqual({
      kind: 'checklist-detail',
      checklistId: 'x',
    })
    expect(historyModal({ ...item, vehicleId: 'inactivo' }, data)).toBeNull()
  })

  it('deja a su página lo que el panel no tiene', () => {
    const item = { id: 'x', vehicleId: 'y' }
    expect(historyModal({ ...item, kind: 'route' }, data)).toBeNull()
    expect(historyModal({ ...item, kind: 'expense' }, data)).toBeNull()
    expect(historyModal({ ...item, kind: 'service' }, data)).toBeNull()
  })
})
