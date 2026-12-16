import { describe, expect, it } from 'vitest'
import { attachContracts, type ContractSheet } from '@/lib/attach-contracts'
import { chargesUntil, coverageBetween, summarizeFinance } from '@/lib/finance'
import { buildRadar, buildUnits, fleetKpis } from '@/lib/fleet'
import {
  chargeAmount,
  describeRate,
  withException,
  withoutException,
  withoutRate,
  withRate,
} from '@/lib/rates'
import { emptyFleet, fleetReducer } from '@/store/fleet-reducer'
import type { Contract, FleetData, PaymentRecord, RateException, Vehicle } from '@/types/fleet'

// 2026-12-13 es domingo.
const contract: Contract = {
  id: 'c',
  vehicleId: 'v',
  driverId: 'd',
  kind: 'daily_rental',
  frequency: 'daily',
  startsOn: '2026-12-07',
  closedOn: null,
  rates: [{ from: '2026-12-07', amount: 25_000, byWeekday: { 0: 10_000 } }],
  exceptions: [],
}
const exception = (from: string, to: string, amount: number, id = 'e'): RateException => ({
  id,
  from,
  to,
  amount,
  reason: null,
})
const pay = (amount: number, change: Partial<PaymentRecord> = {}): PaymentRecord => ({
  id: `p-${amount}`,
  vehicleId: 'v',
  contractId: 'c',
  driverId: 'd',
  amount,
  paidOn: '2026-12-10',
  method: 'cash',
  reference: null,
  ...change,
})
const total = (c: Contract, until: string) =>
  chargesUntil(c, until).reduce((sum, charge) => sum + charge.amount, 0)

describe('tarifas', () => {
  it('cobra otro valor el domingo', () => {
    expect(total(contract, '2026-12-13')).toBe(6 * 25_000 + 10_000)
  })

  it('un cambio de tarifa rige desde su fecha y no toca lo anterior', () => {
    const changed = withRate(contract, { from: '2026-12-10', amount: 30_000, byWeekday: {} })
    expect(chargeAmount(changed, '2026-12-09')).toBe(25_000)
    expect(chargeAmount(changed, '2026-12-10')).toBe(30_000)
    expect(chargeAmount(changed, '2026-12-13')).toBe(30_000)
    expect(withoutRate(changed, '2026-12-10')).toEqual(contract)
    expect(withoutRate(contract, '2026-12-07')).toEqual(contract)
  })

  it('la excepción manda sobre la tarifa solo en sus fechas, y se puede quitar', () => {
    const changed = withException(contract, exception('2026-12-08', '2026-12-09', 10_000))
    expect(total(changed, '2026-12-10')).toBe(2 * 25_000 + 2 * 10_000)
    const again = withException(changed, exception('2026-12-09', '2026-12-09', 0, 'e2'))
    expect(chargeAmount(again, '2026-12-09')).toBe(0)
    expect(withoutException(again, 'e2')).toEqual(changed)
  })

  it('un día sin cuota no cuenta como cuota paga en una liberación', () => {
    const release: Contract = { ...contract, kind: 'rent_to_own', totalInstallments: 3 }
    const free = withException(release, exception('2026-12-08', '2026-12-08', 0))
    expect(chargesUntil(free, '2026-12-31').map((c) => c.date)).toEqual([
      '2026-12-07',
      '2026-12-09',
      '2026-12-10',
    ])
    expect(summarizeFinance(free, [pay(25_000)], '2026-12-10')).toMatchObject({
      installmentsPaid: 1,
      remaining: 50_000,
      nextDueOn: '2026-12-09',
    })
  })

  it('una tarifa en cero no deja el cálculo dando vueltas', () => {
    const free = { ...contract, rates: [{ from: '2026-12-07', amount: 0, byWeekday: {} }] }
    expect(summarizeFinance(free, [], '2026-12-15')).toMatchObject({ balance: 0, nextDueOn: null })
  })

  it('la excepción y el día de la semana no alteran una cuota mensual ajena a esa fecha', () => {
    const monthly: Contract = { ...contract, kind: 'lease', frequency: 'monthly', endsOn: null }
    const changed = withException(monthly, exception('2026-12-08', '2026-12-09', 0))
    expect(total(changed, '2027-01-10')).toBe(2 * 25_000)
  })

  it('reparte los pagos sobre cada cuota para el calendario', () => {
    const finance = summarizeFinance(contract, [pay(35_000)], '2026-12-09')
    expect(coverageBetween(contract, finance, '2026-12-08', '2026-12-09')).toEqual([
      { date: '2026-12-08', amount: 25_000, covered: 10_000 },
      { date: '2026-12-09', amount: 25_000, covered: 0 },
    ])
  })

  it('describe la tarifa agrupando los días que valen igual', () => {
    const text = (rate: Contract['rates'][number]) =>
      describeRate(rate, 'daily').replace(/\u00a0/g, ' ')
    expect(text({ from: '', amount: 25_000, byWeekday: {} })).toBe('$ 25.000 por día')
    expect(text({ from: '', amount: 25_000, byWeekday: { 0: 10_000 } })).toBe(
      'Lun a sáb $ 25.000 · Dom $ 10.000',
    )
    expect(text({ from: '', amount: 25_000, byWeekday: { 6: 0, 0: 0 } })).toBe(
      'Lun a vie $ 25.000 · Sáb y dom sin cuota',
    )
  })
})

describe('contratos', () => {
  it('el depósito solo cubre la deuda cuando el contrato se cierra', () => {
    const payments = [pay(48_000), pay(50_000, { isDeposit: true })]
    const open = summarizeFinance(contract, payments, '2026-12-11')
    expect(open).toMatchObject({ balance: 77_000, deposit: 50_000 })
    const closed = { ...contract, closedOn: '2026-12-11' }
    expect(summarizeFinance(closed, payments, '2026-12-20').balance).toBe(27_000)
    const late = summarizeFinance(closed, [...payments, pay(30_000)], '2026-12-20')
    expect(late).toMatchObject({ balance: 0, credit: 3_000, status: 'current' })
  })

  it('cerrar libera el vehículo, conserva la deuda y permite otro conductor', () => {
    const vehicle: Vehicle = {
      id: 'v',
      plate: 'ABC-12D',
      type: 'motorcycle',
      brand: '',
      model: '',
      year: 2021,
      status: 'idle',
      odometer: 0,
      averageDailyKm: 0,
      driverId: null,
      fuelKinds: ['liquid'],
      distanceUnit: 'km',
      unitLocked: false,
      details: null,
    }
    const today = '2026-12-15'
    const reduce = (data: FleetData, ...actions: Parameters<typeof fleetReducer>[1][]) =>
      actions.reduce(fleetReducer, data)
    const closed = reduce(
      { ...emptyFleet, vehicles: [vehicle] },
      { type: 'contract/started', contract, deposit: null },
      { type: 'contract/closed', contractId: 'c', on: '2026-12-08' },
    )
    const [idle] = buildUnits(closed, today)
    expect(idle).toMatchObject({ contract: null, finance: null, vehicle: { status: 'idle' } })
    expect(idle?.closed[0]?.finance.balance).toBe(50_000)
    expect(fleetKpis(buildUnits(closed, today), today)).toMatchObject({
      contracts: 1,
      overdueAmount: 50_000,
      overdueDrivers: 1,
    })
    expect(buildRadar(buildUnits(closed, today)).critical).toMatchObject([{ amount: 50_000 }])

    const next: Contract = { ...contract, id: 'c2', driverId: 'd2', startsOn: today }
    const again = reduce(closed, { type: 'contract/started', contract: next, deposit: null })
    const [busy] = buildUnits(again, today)
    expect(busy).toMatchObject({ contract: { id: 'c2' }, vehicle: { driverId: 'd2' } })
    expect(busy?.closed).toHaveLength(1)
  })

  it('reparte los pagos importados entre los contratos según la fecha', () => {
    const data: FleetData = {
      ...emptyFleet,
      vehicles: [
        {
          id: 'v',
          plate: 'ABC-12D',
          type: 'motorcycle',
          brand: '',
          model: '',
          year: 2021,
          status: 'active',
          odometer: 0,
          averageDailyKm: 0,
          driverId: null,
          fuelKinds: ['liquid'],
          distanceUnit: 'km',
          unitLocked: false,
          details: null,
        },
      ],
      payments: [
        pay(1, { paidOn: '2026-11-30' }),
        pay(2, { paidOn: '2026-12-01', note: 'Depósito de Ana' }),
        pay(3, { paidOn: '2026-12-05' }),
        pay(4, { paidOn: '2026-12-10' }),
      ],
    }
    const sheet = (driver: string, startsOn: string, closedOn: string | null): ContractSheet => ({
      plate: 'abc12d',
      driver,
      kind: 'daily_rental',
      frequency: 'daily',
      startsOn,
      closedOn,
      rates: [{ from: startsOn, amount: 1, byWeekday: {} }],
      exceptions: [],
    })
    const result = attachContracts(data, [
      sheet('Ana', '2026-12-01', '2026-12-03'),
      sheet('Luis', '2026-12-08', null),
    ])
    expect(result.payments.map((p) => p.contractId)).toEqual([
      null,
      'contract-0',
      'contract-0',
      'contract-1',
    ])
    expect(result.payments[1]?.isDeposit).toBe(true)
    expect(result.vehicles[0]).toMatchObject({ driverId: 'driver-1', status: 'active' })
  })
})
