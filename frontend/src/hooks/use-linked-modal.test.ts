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

  it('no abre un registro que no existe ni un tipo desconocido', () => {
    expect(open('edit=expense&id=otro')).toBeNull()
    expect(open('new=otro')).toBeNull()
  })
})
