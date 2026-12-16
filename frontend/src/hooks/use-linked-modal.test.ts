import { describe, expect, it } from 'vitest'
import { buildSeed } from '@/data/seed'
import { linkedModal } from '@/hooks/use-linked-modal'

const data = buildSeed('2026-12-16')
const open = (query: string) => linkedModal(new URLSearchParams(query), data)

describe('enlaces que abren un formulario', () => {
  it('abre uno nuevo con su vehículo', () => {
    expect(open('new=refuel&vehicle=veh-1')).toEqual({ kind: 'refuel', vehicleId: 'veh-1' })
  })

  it('ignora un vehículo que no está en el panel', () => {
    expect(open('new=expense&vehicle=otro')).toEqual({ kind: 'expense', vehicleId: undefined })
  })

  it('abre la ficha de un vehículo y un recordatorio', () => {
    expect(open('edit=vehicle&id=veh-1')).toEqual({ kind: 'vehicle', vehicleId: 'veh-1' })
    const [plan] = data.maintenancePlans
    expect(open(`edit=plan&id=${plan?.id}`)).toMatchObject({ kind: 'plan', planId: plan?.id })
  })

  it('abre un mantenimiento y un ingreso', () => {
    expect(open('new=service&vehicle=veh-1')).toEqual({ kind: 'maintenance', vehicleId: 'veh-1' })
    const [log] = data.maintenanceLogs
    const [payment] = data.payments
    if (!log || !payment) throw new Error('la semilla no tiene registros')
    const saved = { ...data, maintenanceLogs: [{ ...log, entryId: 'visita' }] }
    expect(linkedModal(new URLSearchParams('edit=service&id=visita'), saved)).toEqual({
      kind: 'visit-edit',
      vehicleId: log.vehicleId,
      visitId: log.id,
    })
    expect(open(`edit=income&id=${payment.id}`)).toMatchObject({ incomeId: payment.id })
  })

  it('abre una ruta nueva', () => {
    expect(open('new=route&vehicle=veh-1')).toEqual({ kind: 'trip', vehicleId: 'veh-1' })
  })

  it('abre un checklist y su formulario', () => {
    expect(open('new=checklist&vehicle=veh-1')).toEqual({ kind: 'checklist', vehicleId: 'veh-1' })
    expect(open('edit=checklist&id=x')).toEqual({ kind: 'checklist', checklistId: 'x' })
    expect(open('edit=checklist-form&id=x')).toEqual({ kind: 'checklist-form', formId: 'x' })
  })

  it('abre el detalle de un registro y una cuenta nueva', () => {
    expect(open('open=x')).toEqual({ kind: 'entry', entryId: 'x' })
    expect(open('new=account')).toEqual({ kind: 'account' })
  })

  it('no abre un registro que no existe ni un tipo desconocido', () => {
    expect(open('edit=expense&id=otro')).toBeNull()
    expect(open('new=otro')).toBeNull()
  })
})
