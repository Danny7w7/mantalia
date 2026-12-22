import { describe, expect, it } from 'vitest'
import { buildSeed } from '@/data/seed'
import { addDays } from '@/lib/dates'
import { serviceKey } from '@/lib/catalog'
import { addMonths, todayISO } from '@/lib/dates'
import { chargesUntil, summarizeFinance } from '@/lib/finance'
import {
  buildRadar,
  buildUnits,
  findVisit,
  fleetKpis,
  matchesFilter,
  serviceVisits,
  unitMatchesQuery,
} from '@/lib/fleet'
import { namedService, serviceChoices } from '@/lib/services'
import { lastCost } from '@/lib/upkeep'
import { fleetReducer } from '@/store/fleet-reducer'
import type {
  Contract,
  FleetData,
  MaintenanceLog,
  MaintenancePlan,
  PaymentRecord,
} from '@/types/fleet'

const TODAY = '2026-12-15'

const daily = (startsOn: string, amount = 50_000): Contract => ({
  id: 'c',
  vehicleId: 'v',
  driverId: 'd',
  kind: 'daily_rental',
  frequency: 'daily',
  startsOn,
  closedOn: null,
  rates: [{ from: startsOn, amount, byWeekday: {} }],
  exceptions: [],
})
const dates = (contract: Contract) => chargesUntil(contract, TODAY).map((c) => c.date)

const paid = (amount: number, contract?: Contract): PaymentRecord => ({
  id: `p-${amount}`,
  vehicleId: contract?.vehicleId ?? 'v',
  contractId: contract?.id ?? null,
  driverId: 'd',
  amount,
  paidOn: TODAY,
  method: 'cash',
  reference: null,
})

const service = (change: Partial<MaintenanceLog>): MaintenanceLog => ({
  id: 'log',
  vehicleId: 'v',
  service: 'oil_change',
  performedOn: TODAY,
  odometer: 0,
  cost: 0,
  workshop: '',
  notes: null,
  ...change,
})

function unit(data: FleetData, plate: string, today = TODAY) {
  const found = buildUnits(data, today).find((u) => u.vehicle.plate === plate)
  if (!found) throw new Error(`Falta ${plate}`)
  return found
}

describe('fechas', () => {
  it('corta el día en la zona horaria de la cuenta', () => {
    expect(todayISO(new Date('2026-12-16T03:00:00Z'))).toBe('2026-12-15')
    expect(todayISO(new Date('2026-12-16T06:00:00Z'))).toBe('2026-12-16')
  })

  it('suma meses sin desbordar el fin de mes', () => {
    expect(addMonths('2027-01-31', 1)).toBe('2027-02-28')
    expect(addMonths('2026-12-15', -12)).toBe('2025-12-15')
  })
})

describe('finanzas', () => {
  it('la cuota de hoy sin pagar no es mora', () => {
    const f = summarizeFinance(daily('2026-12-13'), [paid(100_000)], TODAY)
    expect(f).toMatchObject({
      status: 'current',
      balance: 50_000,
      dueToday: 50_000,
      overdueAmount: 0,
      nextDueOn: TODAY,
    })
  })

  it('separa la mora de la cuota de hoy y cuenta los días', () => {
    const f = summarizeFinance(daily('2026-12-10'), [paid(100_000)], TODAY)
    expect(f).toMatchObject({
      status: 'overdue',
      balance: 200_000,
      overdueAmount: 150_000,
      dueToday: 50_000,
      overdueDays: 3,
    })
  })

  it('un abono parcial deja pendiente el resto de la cuota más antigua', () => {
    const f = summarizeFinance(daily('2026-12-14'), [paid(20_000)], TODAY)
    expect(f).toMatchObject({ overdueAmount: 30_000, dueToday: 50_000, overdueDays: 1 })
  })

  it('el pago adelantado queda como saldo a favor', () => {
    const f = summarizeFinance(daily(TODAY), [paid(150_000)], TODAY)
    expect(f).toMatchObject({
      status: 'current',
      balance: 0,
      credit: 100_000,
      nextDueOn: '2026-12-18',
    })
  })

  it('la liberación no cobra más cuotas de las pactadas', () => {
    const contract: Contract = {
      ...daily('2026-12-01'),
      kind: 'rent_to_own',
      totalInstallments: 3,
    }
    expect(dates(contract)).toHaveLength(3)
    expect(summarizeFinance(contract, [paid(150_000)], TODAY)).toMatchObject({
      balance: 0,
      nextDueOn: null,
    })
  })
})

describe('registros', () => {
  it('pagar la mora la baja del indicador y suma al recaudo de hoy', () => {
    const before = buildSeed(TODAY)
    const debtor = unit(before, 'TRQ-915')
    expect(debtor.finance).toMatchObject({ status: 'overdue', overdueDays: 3, balance: 300_000 })

    const payment = paid(300_000, debtor.contract ?? undefined)
    const after = fleetReducer(before, { type: 'payment/added', payment })
    const a = fleetKpis(buildUnits(before, TODAY), TODAY)
    const b = fleetKpis(buildUnits(after, TODAY), TODAY)
    expect(b.overdueAmount).toBe(a.overdueAmount - 225_000)
    expect(b.overdueDrivers).toBe(a.overdueDrivers - 1)
    expect(b.today.collected).toBe(a.today.collected + 300_000)
    expect(b.today.compliance).toBeGreaterThan(a.today.compliance)

    expect(fleetReducer(after, { type: 'payment/removed', paymentId: payment.id })).toEqual(before)
  })

  it('el odómetro del pago actualiza el vehículo y se deshace con él', () => {
    const before = buildSeed(TODAY)
    const { vehicle, contract } = unit(before, 'KLM-482')
    const previousOdometer = vehicle.odometer
    const pay = (odometer?: number): PaymentRecord => ({
      ...paid(50_000, contract ?? undefined),
      vehicleId: vehicle.id,
      odometer,
    })
    const add = (data: FleetData, payment: PaymentRecord) =>
      fleetReducer(data, { type: 'payment/added', payment })
    const marks = (data: FleetData) => unit(data, 'KLM-482').vehicle.odometer

    const payment = pay(previousOdometer + 120)
    const after = add(before, payment)
    expect(marks(after)).toBe(previousOdometer + 120)
    expect(marks(add(before, pay()))).toBe(previousOdometer)
    expect(marks(add(before, pay(previousOdometer - 500)))).toBe(previousOdometer)

    const undo = { type: 'payment/removed', paymentId: payment.id, previousOdometer } as const
    expect(fleetReducer(after, undo)).toEqual(before)

    const log = service({ vehicleId: vehicle.id, odometer: previousOdometer + 300 })
    const later = fleetReducer(after, { type: 'maintenance/added', log })
    expect(marks(fleetReducer(later, undo))).toBe(previousOdometer + 300)
  })

  it('el servicio reinicia el plan y actualiza el odómetro', () => {
    const before = buildSeed(TODAY)
    const moto = unit(before, 'SVA-09G')
    expect(moto.plans[0]).toMatchObject({ tone: 'danger', kmLeft: -180 })

    const log = service({ vehicleId: moto.vehicle.id, odometer: 29_900 })
    const after = unit(fleetReducer(before, { type: 'maintenance/added', log }), 'SVA-09G')
    expect(after.vehicle.odometer).toBe(29_900)
    expect(after.plans.find((p) => p.plan.service === 'oil_change')).toMatchObject({
      tone: 'active',
      kmLeft: 3_000,
    })
    expect(after.tone).toBe('active')
  })

  it('un recordatorio se programa, se edita, se renueva y se elimina', () => {
    const before = buildSeed(TODAY)
    const { vehicle, plans } = unit(before, 'KLM-482')
    const plan: MaintenancePlan = {
      id: 'plan',
      vehicleId: vehicle.id,
      service: 'other',
      name: 'Sincronización',
      target: 'service',
      everyKm: 1_000,
      every: { count: 90, unit: 'day' },
      dueKm: null,
      dueOn: null,
      note: null,
      baselineKm: vehicle.odometer - 1_200,
      baselineOn: TODAY,
    }
    const find = (data: FleetData) => unit(data, 'KLM-482').plans.find((p) => p.plan.id === 'plan')

    const added = fleetReducer(before, { type: 'plan/saved', plan })
    expect(find(added)).toMatchObject({ tone: 'danger', kmLeft: -200 })

    const edited = fleetReducer(added, { type: 'plan/saved', plan: { ...plan, everyKm: 9_000 } })
    expect(unit(edited, 'KLM-482').plans).toHaveLength(plans.length + 1)
    expect(find(edited)).toMatchObject({ kmLeft: 7_800 })

    const log = service({
      vehicleId: vehicle.id,
      service: 'other',
      name: 'Sincronización',
      odometer: vehicle.odometer,
    })
    const renewed = fleetReducer(added, { type: 'maintenance/added', log })
    expect(find(renewed)).toMatchObject({ kmLeft: 1_000, last: { on: TODAY } })

    expect(fleetReducer(added, { type: 'plan/removed', planId: 'plan' })).toEqual(before)
  })

  it('uno de una sola vez o de gasto toca en la fecha escrita, sin mirar el historial', () => {
    const before = buildSeed(TODAY)
    const { vehicle } = unit(before, 'KLM-482')
    const plan: MaintenancePlan = {
      id: 'plan',
      vehicleId: vehicle.id,
      target: 'expense',
      service: 'other',
      name: 'Frenos',
      everyKm: null,
      every: { count: 1, unit: 'year' },
      dueKm: null,
      dueOn: addDays(TODAY, -2),
      baselineKm: 0,
      baselineOn: TODAY,
      note: null,
    }
    const status = (saved: MaintenancePlan) => {
      const log = service({ vehicleId: vehicle.id, service: 'brakes', odometer: vehicle.odometer })
      const data = fleetReducer(before, { type: 'maintenance/added', log })
      const plans = unit(fleetReducer(data, { type: 'plan/saved', plan: saved }), 'KLM-482').plans
      return plans.find((p) => p.plan.id === 'plan')
    }
    expect(status(plan)).toMatchObject({ tone: 'danger', daysLeft: -2, last: null, progress: 1 })
    const once: MaintenancePlan = {
      ...plan,
      target: 'service',
      service: 'brakes',
      every: null,
      dueOn: null,
      dueKm: vehicle.odometer + 400,
      baselineKm: vehicle.odometer,
    }
    expect(status(once)).toMatchObject({ kmLeft: 400, last: null, progress: 0 })
  })

  it('un vehículo se edita, sale de servicio, vuelve y se borra', () => {
    const before = buildSeed(TODAY)
    const { vehicle } = unit(before, 'KLM-482')
    const off = fleetReducer(before, {
      type: 'vehicle/activated',
      vehicleId: vehicle.id,
      active: false,
    })
    expect(off.vehicles).toHaveLength(before.vehicles.length - 1)
    expect(off.inactiveVehicles).toEqual([vehicle])

    const edited = fleetReducer(off, {
      type: 'vehicle/updated',
      vehicle: { ...vehicle, model: 'Otro' },
    })
    const on = fleetReducer(edited, {
      type: 'vehicle/activated',
      vehicleId: vehicle.id,
      active: true,
    })
    expect(on.inactiveVehicles).toEqual([])
    expect(unit(on, 'KLM-482').vehicle.model).toBe('Otro')

    const gone = fleetReducer(on, { type: 'vehicle/removed', vehicleId: vehicle.id })
    expect(buildUnits(gone, TODAY)).toHaveLength(before.vehicles.length - 1)
  })

  it('reconoce un servicio por su nombre aunque se escriba distinto', () => {
    const own = { service: 'other', name: 'Sincronización' } as const
    const choices = serviceChoices([own])
    expect(namedService('sincronizacion ', choices)).toEqual(own)
    expect(namedService('FRENOS', choices)).toEqual({ service: 'brakes' })
    expect(namedService(' Bujías ', choices)).toEqual({
      service: 'other',
      name: 'Bujías',
    })
  })

  it('cada nombre propio es un servicio aparte; el del catálogo es el mismo', () => {
    const front = { service: 'tires', name: 'Llanta Delantera' } as const
    const rear = { service: 'tires', name: 'Llanta Trasera' } as const
    expect(serviceKey(front)).not.toBe(serviceKey(rear))
    expect(serviceKey({ service: 'oil_change', name: 'Cambio de Aceite' })).toBe('oil_change')

    const data = fleetReducer(buildSeed(TODAY), { type: 'service/added', service: front })
    expect(serviceChoices(data.services).get(serviceKey(front))).toEqual(front)
  })

  it('un registro con varios servicios es una sola visita, cada uno con su valor', () => {
    const before = buildSeed(TODAY)
    const { vehicle } = unit(before, 'KLM-482')
    const same = { vehicleId: vehicle.id, odometer: vehicle.odometer + 10, workshop: 'Visita' }
    const after = [
      service({ ...same, id: 'a', cost: 42_000 }),
      service({ ...same, id: 'b', service: 'other', name: 'Mano de Obra', cost: 30_000 }),
    ].reduce((data, log) => fleetReducer(data, { type: 'maintenance/added', log }), before)
    const visit = serviceVisits(unit(after, 'KLM-482').logs).find((v) => v.workshop === 'Visita')
    expect(visit?.cost).toBe(72_000)
    expect(visit?.items.map((l) => l.cost)).toEqual([42_000, 30_000])
  })

  it('corregir una visita cambia sus servicios y también baja un odómetro mal escrito', () => {
    const before = buildSeed(TODAY)
    const { vehicle } = unit(before, 'KLM-482')
    const real = vehicle.odometer + 50
    const wrong = [
      service({ id: 'a', vehicleId: vehicle.id, odometer: real * 10, cost: 42_000 }),
      service({ id: 'b', vehicleId: vehicle.id, odometer: real * 10, service: 'brakes' }),
    ]
    const saved = wrong.reduce(
      (data, log) => fleetReducer(data, { type: 'maintenance/added', log }),
      before,
    )
    const logs = wrong.slice(0, 1).map((log) => ({ ...log, odometer: real, cost: 45_000 }))
    const fixed = fleetReducer(saved, { type: 'visit/updated', replaced: wrong, logs })
    expect(unit(fixed, 'KLM-482').vehicle.odometer).toBe(real)
    expect(findVisit(unit(fixed, 'KLM-482').logs, 'a')).toMatchObject({ cost: 45_000 })
    expect(findVisit(unit(fixed, 'KLM-482').logs, 'b')).toBeUndefined()

    const undone = fleetReducer(fixed, {
      type: 'visit/updated',
      replaced: logs,
      logs: wrong,
      previousOdometer: real * 10,
    })
    expect(undone).toEqual(saved)
  })

  it('renovar un documento reemplaza al vencido', () => {
    const before = buildSeed(TODAY)
    const moto = unit(before, 'FGT-58E')
    expect(moto.documents[0]).toMatchObject({ tone: 'danger', daysLeft: -4 })

    const after = fleetReducer(before, {
      type: 'document/added',
      document: {
        id: 'new',
        vehicleId: moto.vehicle.id,
        type: 'soat',
        number: '1',
        issuer: 'X',
        issuedOn: TODAY,
        expiresOn: addMonths(TODAY, 12),
        cost: 0,
      },
    })
    const { documents } = unit(after, 'FGT-58E')
    expect(documents.filter((d) => d.document.type === 'soat')).toHaveLength(1)
    expect(documents.every((d) => d.tone === 'active')).toBe(true)
  })
})

describe('tablero', () => {
  it.each(['2026-12-15', '2027-01-01', '2027-03-31', '2028-02-29'])(
    'los datos de prueba cubren todos los estados el %s',
    (today) => {
      const units = buildUnits(buildSeed(today), today)
      const kpis = fleetKpis(units, today)
      expect(kpis.status).toEqual({ active: 12, idle: 2 })
      expect(kpis.overdueDrivers).toBe(3)
      expect(kpis.upcomingDocuments).toBe(3)
      expect(kpis.upcomingMaintenance).toBeGreaterThan(0)
      expect(kpis.expired).toBe(2)
      expect(units.filter((u) => matchesFilter(u, 'current'))).toHaveLength(9)

      const radar = buildRadar(units)
      expect(radar.critical).toHaveLength(5)
      expect(radar.chargesToday).toHaveLength(4)
      expect(radar.chargesDone).toBeGreaterThan(0)
      expect(kpis.dueTodayCount).toBe(4)
      expect(kpis.dueTodayAmount).toBe(255_000)
    },
  )

  it('cuenta la cuota de hoy en por cobrar y en el radar aunque el conductor esté en mora', () => {
    const base = buildSeed(TODAY)
    const debtor = unit(base, 'TRQ-915')
    const single: FleetData = {
      ...base,
      vehicles: [debtor.vehicle],
      drivers: debtor.driver ? [debtor.driver] : [],
      contracts: debtor.contract ? [debtor.contract] : [],
      payments: debtor.payments,
      maintenanceLogs: [],
      maintenancePlans: [],
      documents: [],
    }
    const units = buildUnits(single, TODAY)
    const kpis = fleetKpis(units, TODAY)
    expect(kpis.overdueAmount).toBe(225_000)
    expect(kpis.dueTodayAmount).toBe(75_000)
    expect(kpis.dueTodayCount).toBe(1)

    const radar = buildRadar(units)
    expect(radar.critical).toMatchObject([{ kind: 'payment', amount: 225_000 }])
    expect(radar.chargesToday).toMatchObject([{ kind: 'payment', amount: 75_000 }])
    expect(radar.chargesDone).toBe(0)
  })

  it('busca por placa sin guion y por nombre sin tildes', () => {
    const units = buildUnits(buildSeed(TODAY), TODAY)
    const plates = (query: string) =>
      units.filter((u) => unitMatchesQuery(u, query)).map((u) => u.vehicle.plate)
    expect(plates('klm48')).toEqual(['KLM-482'])
    expect(plates('oscar')).toEqual(['JXR-308'])
    expect(plates(' ')).toHaveLength(14)
  })
})

describe('costo sugerido de un servicio', () => {
  it('es el de la última vez, antes del descuento', () => {
    const logs = [
      service({ id: 'nuevo', performedOn: '2026-12-01', cost: 45_000, price: 50_000 }),
      service({ id: 'viejo', performedOn: '2026-10-01', cost: 40_000 }),
      service({ id: 'otro', service: 'brakes', cost: 90_000 }),
    ]
    expect(lastCost({ service: 'oil_change' }, logs)).toBe(50_000)
  })

  it('queda vacío si el vehículo nunca lo ha tenido', () => {
    expect(lastCost({ service: 'battery' }, [service({ cost: 40_000 })])).toBeNull()
  })
})
