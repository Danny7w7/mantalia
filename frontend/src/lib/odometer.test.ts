import { describe, expect, it } from 'vitest'
import { buildSeed } from '@/data/seed'
import { odometerOn, tripEnd } from '@/lib/odometer'

const today = '2026-12-16'
const [seeded] = buildSeed(today).vehicles
if (!seeded) throw new Error('la semilla no tiene vehículos')
const vehicle = { ...seeded, odometer: 1000.1 }

describe('lo que marcaba el vehículo al terminar un día', () => {
  const id = vehicle.id
  const reading = (readOn: string, odometer: number, vehicleId = id) => ({
    id: `${readOn}-${odometer}`,
    vehicleId,
    readOn,
    odometer,
  })
  const seed = buildSeed(today)
  const [payment] = seed.payments
  if (!payment) throw new Error('la semilla no tiene pagos')
  const data = {
    maintenanceLogs: [],
    expenses: [],
    refuels: [],
    trips: [],
    payments: [
      { ...payment, vehicleId: id, paidOn: '2026-12-10', odometer: 1200 },
      { ...payment, vehicleId: id, paidOn: '2026-12-12', odometer: undefined },
    ],
    readings: [
      reading('2026-12-10', 1100),
      reading('2026-12-14', 1500),
      reading('2026-12-10', 9000, 'otro'),
    ],
  }

  it('toma la más alta de ese día, sin mirar las posteriores ni otros vehículos', () => {
    expect(odometerOn(data, id, '2026-12-10')).toEqual({ odometer: 1200, on: '2026-12-10' })
  })

  it('si ese día no hay lectura, da la anterior con su fecha', () => {
    expect(odometerOn(data, id, '2026-12-12')).toEqual({ odometer: 1200, on: '2026-12-10' })
  })

  it('antes de la primera lectura no hay nada que proponer', () => {
    expect(odometerOn(data, id, '2026-12-09')).toBeNull()
  })
})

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
