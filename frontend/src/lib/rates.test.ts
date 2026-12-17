import { describe, expect, it } from 'vitest'
import { attachContracts, type ContractSheet } from '@/lib/attach-contracts'
import {
  chargesUntil,
  collectionInPeriod,
  coverageBetween,
  extraChargeCoverage,
  summarizeFinance,
} from '@/lib/finance'
import { buildRadar, buildUnits, fleetKpis, overdueAccounts } from '@/lib/fleet'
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
      color: null,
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
    expect(fleetKpis(buildUnits(closed, today), today, { includeClosed: false })).toMatchObject({
      contracts: 0,
      overdueAmount: 0,
      overdueDrivers: 0,
    })
    expect(buildRadar(buildUnits(closed, today)).critical).toEqual([])

    const next: Contract = { ...contract, id: 'c2', driverId: 'd2', startsOn: today }
    const again = reduce(closed, { type: 'contract/started', contract: next, deposit: null })
    const [busy] = buildUnits(again, today)
    expect(busy).toMatchObject({ contract: { id: 'c2' }, vehicle: { driverId: 'd2' } })
    expect(busy?.closed).toHaveLength(1)
    expect(fleetKpis(buildUnits(again, today), today, { includeClosed: false })).toMatchObject({
      contracts: 1,
      overdueAmount: 0,
      overdueDrivers: 0,
      dueTodayAmount: 25_000,
      dueTodayCount: 1,
    })
    expect(buildRadar(buildUnits(again, today)).critical).toEqual([])
    expect(buildRadar(buildUnits(again, today)).chargesToday).toMatchObject([{ amount: 25_000 }])
    expect(overdueAccounts(buildUnits(again, today))).toHaveLength(1)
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
          color: null,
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

describe('cobros adicionales y depósito acordado', () => {
  it('suma cobros adicionales (incluso con fecha anterior al inicio y en contrato cerrado) sin inflar cuotas ni ingresos', () => {
    const alberto: Contract = {
      id: 'c-alberto',
      vehicleId: 'v',
      driverId: 'd-alberto',
      kind: 'daily_rental',
      frequency: 'daily',
      startsOn: '2026-12-01',
      closedOn: '2026-12-11',
      rates: [{ from: '2026-12-01', amount: 22_000, byWeekday: { 0: 11_000 } }],
      exceptions: [],
      charges: [
        { id: 'ch-patios', date: '2026-04-16', amount: 127_000, reason: 'Patios' },
        { id: 'ch-dir', date: '2026-11-04', amount: 12_000, reason: 'Direccional partido' },
      ],
    }
    const feesTotal = total(alberto, '2026-12-16') // 10 días * 22.000 + 1 domingo (6 dic) * 11.000 = 231.000
    expect(feesTotal).toBe(231_000)
    // Pagó 16.000 -> debe 215.000 de cuotas + 139.000 de cobros adicionales = 354.000.
    const payments = [pay(16_000, { contractId: 'c-alberto', paidOn: '2026-12-05' })]
    const summary = summarizeFinance(alberto, payments, '2026-12-16')
    expect(summary).toMatchObject({
      status: 'overdue',
      feesCharged: 231_000,
      extraCharged: 139_000,
      charged: 370_000,
      feesBalance: 215_000,
      extraBalance: 139_000,
      balance: 354_000,
      overdueAmount: 354_000,
      dueToday: 0,
    })

    // Las cuotas esperadas del mes NO se inflan con los patios ni el direccional.
    expect(collectionInPeriod(alberto, summary, '2026-12-01', '2026-12-16')).toEqual({
      expected: 231_000,
      covered: 16_000,
    })

    // Al pagar los $354.000 queda en cero y ambos cobros adicionales aparecen cubiertos.
    const settled = summarizeFinance(
      alberto,
      [...payments, pay(354_000, { id: 'p-liq', contractId: 'c-alberto', paidOn: '2026-12-16' })],
      '2026-12-16',
    )
    expect(settled).toMatchObject({ balance: 0, extraBalance: 0, status: 'current' })
    expect(extraChargeCoverage(alberto, settled, '2026-12-16').map((c) => c.covered)).toEqual([
      127_000,
      12_000,
    ])
  })

  it('cubre primero cuotas vencidas y cobros vencidos antes de la cuota de hoy, sin dañar el calendario', () => {
    // 2026-12-07 a 2026-12-09: 3 días de $25.000 ($50.000 vencidos + $25.000 hoy).
    const withExtra: Contract = {
      ...contract,
      charges: [{ id: 'ch-1', date: '2026-12-08', amount: 12_000, reason: 'Espejo' }],
    }
    // Pagó $50.000 (las cuotas hasta ayer) -> debe $12.000 en mora (el cobro) y $25.000 de hoy.
    const before = summarizeFinance(withExtra, [pay(50_000)], '2026-12-09')
    expect(before).toMatchObject({
      status: 'overdue',
      feesBalance: 25_000,
      extraBalance: 12_000,
      overdueAmount: 12_000,
      dueToday: 25_000,
      balance: 37_000,
    })
    // En el calendario, los días ya pagados siguen cubiertos (no los vuelve rojos el cobro extra).
    expect(coverageBetween(withExtra, before, '2026-12-07', '2026-12-09')).toEqual([
      { date: '2026-12-07', amount: 25_000, covered: 25_000 },
      { date: '2026-12-08', amount: 25_000, covered: 25_000 },
      { date: '2026-12-09', amount: 25_000, covered: 0 },
    ])

    // Abona $12.000 hoy -> sale de mora inmediatamente y solo le queda la cuota de hoy.
    const after = summarizeFinance(
      withExtra,
      [pay(50_000), pay(12_000, { id: 'p-12' })],
      '2026-12-09',
    )
    expect(after).toMatchObject({
      status: 'current',
      overdueAmount: 0,
      extraBalance: 0,
      dueToday: 25_000,
      balance: 25_000,
    })
  })

  it('en liberación conserva las cuotas pagas y suma cobros adicionales a lo restante', () => {
    const release: Contract = {
      ...contract,
      kind: 'rent_to_own',
      totalInstallments: 3,
      charges: [{ id: 'ch-1', date: '2026-12-01', amount: 15_000, reason: 'Repuesto' }],
    }
    // Al 09/12 las cuotas del 07 y 08 ya vencieron ($50.000): siguen cubiertas aunque se agregue un cobro anterior.
    const f = summarizeFinance(release, [pay(50_000)], '2026-12-09')
    expect(f).toMatchObject({
      installmentsPaid: 2,
      remaining: 40_000, // 1 cuota de 25.000 + 15.000 del cobro
      extraBalance: 15_000,
    })
  })

  it('permite agregar, editar y quitar cobros con charge/saved y charge/removed en contratos cerrados', () => {
    const closed: Contract = { ...contract, closedOn: '2026-12-08' }
    const start: FleetData = { ...emptyFleet, contracts: [closed] }
    const added = fleetReducer(start, {
      type: 'charge/saved',
      contractId: 'c',
      charge: { id: 'ch-1', date: '2026-04-16', amount: 127_000, reason: 'Patios' },
    })
    expect(added.contracts[0]?.charges).toEqual([
      { id: 'ch-1', date: '2026-04-16', amount: 127_000, reason: 'Patios' },
    ])
    const edited = fleetReducer(added, {
      type: 'charge/saved',
      contractId: 'c',
      charge: { id: 'ch-1', date: '2026-04-16', amount: 130_000, reason: 'Patios y grúa' },
    })
    expect(edited.contracts[0]?.charges).toEqual([
      { id: 'ch-1', date: '2026-04-16', amount: 130_000, reason: 'Patios y grúa' },
    ])
    const removed = fleetReducer(edited, {
      type: 'charge/removed',
      contractId: 'c',
      chargeId: 'ch-1',
    })
    expect(removed.contracts[0]?.charges).toEqual([])
  })

  it('lleva el avance del depósito acordado aparte de la deuda y lo aplica al cerrar', () => {
    const ronald: Contract = {
      ...contract,
      startsOn: '2026-12-12',
      depositTarget: 50_000,
    }
    const payments = [
      pay(25_000, { id: 'p1', paidOn: '2026-12-12' }),
      pay(5_000, { id: 'd1', paidOn: '2026-12-12', isDeposit: true }),
      pay(6_000, { id: 'd2', paidOn: '2026-12-13', isDeposit: true }),
    ]
    const open = summarizeFinance(ronald, payments, '2026-12-13')
    expect(open).toMatchObject({
      deposit: 11_000,
      depositTarget: 50_000,
      depositRemaining: 39_000,
      // El 13 es domingo ($10.000) -> 12 ($25.000) + 13 ($10.000) = $35.000; pagó $25.000 -> debe $10.000 de hoy, NO está en mora.
      status: 'current',
      balance: 10_000,
      dueToday: 10_000,
    })
    // Al cerrar, el depósito de $11.000 cubre los $10.000 pendientes y deja $1.000 a favor.
    const closed = summarizeFinance({ ...ronald, closedOn: '2026-12-13' }, payments, '2026-12-14')
    expect(closed).toMatchObject({ balance: 0, credit: 1_000, status: 'current' })
  })
})
