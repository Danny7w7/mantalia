import { describe, expect, it } from 'vitest'
import { buildSeed } from '@/data/seed'
import { tripEnd } from '@/lib/odometer'

const today = '2026-12-16'
const [seeded] = buildSeed(today).vehicles
if (!seeded) throw new Error('la semilla no tiene vehículos')
const vehicle = { ...seeded, odometer: 1000.1 }

describe('lo que marca el vehículo después de una ruta', () => {
  it('suma lo recorrido hoy a lo que marca', () => {
    expect(tripEnd({ distance: 45.2, madeOn: today }, undefined, vehicle, today)).toBe(1045.3)
  })

  it('en otro día lo calcula el servidor', () => {
    expect(tripEnd({ distance: 45, madeOn: '2026-12-10' }, undefined, vehicle, today)).toBeNull()
  })

  it('al corregirla cuenta desde donde empezó', () => {
    const old = {
      id: 't',
      vehicleId: vehicle.id,
      madeOn: '2026-12-10',
      distance: 100,
      odometer: 900,
      note: null,
    }
    expect(tripEnd({ distance: 60, madeOn: old.madeOn }, old, vehicle, today)).toBe(860)
    expect(tripEnd({ distance: 60, madeOn: today }, old, vehicle, today)).toBeNull()
  })
})
