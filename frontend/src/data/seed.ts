import { VEHICLE_COLORS } from '@/lib/catalog'
import { addDays, addMonths } from '@/lib/dates'
import { chargesUntil } from '@/lib/finance'
import { emptyDetails } from '@/lib/vehicle'
import type {
  Contract,
  ContractTerms,
  DocumentType,
  Driver,
  FleetData,
  ISODate,
  MaintenanceLog,
  MaintenancePlan,
  PaymentMethod,
  PaymentRecord,
  Rate,
  ServiceType,
  Vehicle,
  VehicleDocument,
} from '@/types/fleet'

/**
 * Datos de prueba. Todo se calcula a partir de `today`, así que siempre hay
 * vehículos al día, en mora, con servicios cercanos y con documentos por vencer.
 */

interface VehicleSeed {
  plate: string
  type: Vehicle['type']
  brand: string
  model: string
  year: number
  status?: Vehicle['status']
  odometer: number
  dailyKm: number
  driver?: Omit<Driver, 'id' | 'licenseExpiresOn'> & { licenseInDays: number }
  contract?: ContractTerms
  /** Cuotas sin pagar al final (la de hoy cuenta). Negativo = pagó por adelantado. */
  unpaid?: number
  plans: PlanSeed[]
  documents: [type: DocumentType, expiresInDays: number, issuer: string][]
}

/** `usedKm` y `daysAgo`: cuánto hace que se hizo el servicio por última vez. */
interface PlanSeed {
  service: ServiceType
  everyKm: number | null
  everyDays: number | null
  usedKm: number
  daysAgo: number
  cost: number
  workshop: string
}

const oil = (usedKm: number, daysAgo: number, everyKm = 5000, cost = 165_000): PlanSeed => ({
  service: 'oil_change',
  everyKm,
  everyDays: 180,
  usedKm,
  daysAgo,
  cost,
  workshop: 'Lubricentro La 80',
})
const brakes = (usedKm: number, daysAgo: number, cost = 240_000): PlanSeed => ({
  service: 'brakes',
  everyKm: 20_000,
  everyDays: null,
  usedKm,
  daysAgo,
  cost,
  workshop: 'Frenos y Suspensión El Punto',
})
const drivetrain = (usedKm: number, daysAgo: number): PlanSeed => ({
  service: 'drivetrain',
  everyKm: 15_000,
  everyDays: null,
  usedKm,
  daysAgo,
  cost: 185_000,
  workshop: 'MotoServicio Norte',
})

function vehicleSeeds(today: ISODate): VehicleSeed[] {
  const ago = (days: number) => addDays(today, -days)
  /** Una tarifa igual todos los días; `byWeekday` para los que valen distinto. */
  const flat = (amount: number, startsOn: ISODate, byWeekday: Rate['byWeekday'] = {}) => ({
    startsOn,
    closedOn: null,
    rates: [{ from: startsOn, amount, byWeekday }],
    exceptions: [],
  })
  const daily = (
    amount: number,
    startedDaysAgo: number,
    byWeekday?: Rate['byWeekday'],
  ): ContractTerms => ({
    kind: 'daily_rental',
    frequency: 'daily',
    ...flat(amount, ago(startedDaysAgo), byWeekday),
  })

  return [
    {
      plate: 'KLM-482',
      type: 'car',
      brand: 'Renault',
      model: 'Logan',
      year: 2021,
      odometer: 87_420,
      dailyKm: 165,
      driver: {
        name: 'Carlos Restrepo',
        documentId: '71.334.902',
        phone: '300 555 0142',
        licenseCategory: 'C1',
        licenseInDays: 640,
      },
      contract: daily(85_000, 96),
      unpaid: 0,
      plans: [oil(1_900, 12), brakes(8_200, 58)],
      documents: [
        ['soat', 212, 'Seguros Andina'],
        ['technical_inspection', 148, 'CDA Occidente'],
        ['insurance', 97, 'Seguros Andina'],
      ],
    },
    {
      plate: 'TRQ-915',
      type: 'car',
      brand: 'Kia',
      model: 'Picanto',
      year: 2020,
      odometer: 112_860,
      dailyKm: 150,
      driver: {
        name: 'Yesid Moreno',
        documentId: '1.017.228.415',
        phone: '301 555 0177',
        licenseCategory: 'C1',
        licenseInDays: 410,
      },
      contract: daily(75_000, 74),
      unpaid: 4,
      plans: [oil(2_600, 18), brakes(11_300, 83)],
      documents: [
        ['soat', 88, 'Aseguradora del Valle'],
        ['technical_inspection', 203, 'CDA Occidente'],
      ],
    },
    {
      plate: 'HJP-30F',
      type: 'motorcycle',
      brand: 'Bajaj',
      model: 'Boxer CT 100',
      year: 2022,
      odometer: 41_730,
      dailyKm: 95,
      driver: {
        name: 'Luz Dary Ospina',
        documentId: '43.918.556',
        phone: '302 555 0119',
        licenseCategory: 'A2',
        licenseInDays: 12,
      },
      contract: {
        kind: 'rent_to_own',
        frequency: 'daily',
        ...flat(28_000, ago(142)),
        totalInstallments: 540,
      },
      unpaid: 0,
      plans: [oil(2_620, 29, 3_000, 48_000), drivetrain(6_100, 66)],
      documents: [
        ['soat', 131, 'Seguros Andina'],
        ['technical_inspection', 264, 'CDA MotoExpress'],
      ],
    },
    {
      plate: 'WMS-227',
      type: 'car',
      brand: 'Chevrolet',
      model: 'Spark GT',
      year: 2019,
      odometer: 134_205,
      dailyKm: 140,
      driver: {
        name: 'Jhon Fredy Cano',
        documentId: '98.642.117',
        phone: '304 555 0163',
        licenseCategory: 'C1',
        licenseInDays: 835,
      },
      contract: daily(70_000, 61),
      unpaid: 1,
      plans: [oil(1_250, 9), brakes(4_900, 35)],
      documents: [
        ['soat', 6, 'Seguros Andina'],
        ['technical_inspection', 171, 'CDA Occidente'],
      ],
    },
    {
      plate: 'NVD-641',
      type: 'car',
      brand: 'Renault',
      model: 'Sandero',
      year: 2022,
      odometer: 68_940,
      dailyKm: 160,
      driver: {
        name: 'Marta Cecilia Gil',
        documentId: '32.551.708',
        phone: '305 555 0138',
        licenseCategory: 'C1',
        licenseInDays: 522,
      },
      contract: {
        kind: 'rent_to_own',
        frequency: 'weekly',
        ...flat(520_000, ago(61 * 7 + 3)),
        totalInstallments: 156,
      },
      unpaid: 0,
      plans: [oil(2_100, 13), brakes(13_800, 87)],
      documents: [
        ['soat', 59, 'Aseguradora del Valle'],
        ['insurance', 59, 'Aseguradora del Valle'],
      ],
    },
    {
      plate: 'FGT-58E',
      type: 'motorcycle',
      brand: 'Yamaha',
      model: 'FZ 150',
      year: 2021,
      odometer: 52_310,
      dailyKm: 110,
      driver: {
        name: 'Brayan Quintero',
        documentId: '1.036.884.209',
        phone: '310 555 0155',
        licenseCategory: 'A2',
        licenseInDays: 302,
      },
      contract: {
        kind: 'rent_to_own',
        frequency: 'daily',
        ...flat(32_000, ago(118)),
        totalInstallments: 600,
      },
      unpaid: 7,
      plans: [oil(1_100, 10, 3_000, 52_000), drivetrain(9_400, 88)],
      documents: [
        ['soat', -4, 'Seguros Andina'],
        ['technical_inspection', 95, 'CDA MotoExpress'],
      ],
    },
    {
      plate: 'JXR-308',
      type: 'car',
      brand: 'Hyundai',
      model: 'i10',
      year: 2020,
      odometer: 98_115,
      dailyKm: 145,
      driver: {
        name: 'Óscar Iván Ríos',
        documentId: '70.129.483',
        phone: '311 555 0184',
        licenseCategory: 'C1',
        licenseInDays: 218,
      },
      contract: daily(80_000, 83),
      unpaid: 0,
      plans: [oil(2_400, 17), brakes(19_100, 132)],
      documents: [
        ['soat', 184, 'Seguros Andina'],
        ['technical_inspection', 76, 'CDA Occidente'],
      ],
    },
    {
      plate: 'LPC-774',
      type: 'car',
      brand: 'Nissan',
      model: 'Versa',
      year: 2021,
      odometer: 74_680,
      dailyKm: 120,
      driver: {
        name: 'Patricia Londoño',
        documentId: '42.775.031',
        phone: '312 555 0126',
        licenseCategory: 'B1',
        licenseInDays: 1_105,
      },
      contract: {
        kind: 'lease',
        frequency: 'monthly',
        ...flat(2_150_000, addDays(addMonths(today, -7), 9)),
        endsOn: addMonths(today, 17),
      },
      unpaid: 0,
      plans: [oil(2_150, 18), brakes(6_700, 56)],
      documents: [
        ['soat', 143, 'Aseguradora del Valle'],
        ['technical_inspection', 11, 'CDA Occidente'],
        ['insurance', 143, 'Aseguradora del Valle'],
      ],
    },
    {
      plate: 'BQZ-156',
      type: 'car',
      brand: 'Kia',
      model: 'Rio',
      year: 2019,
      status: 'idle',
      odometer: 121_440,
      dailyKm: 20,
      plans: [oil(850, 24), brakes(3_300, 41)],
      documents: [
        ['soat', 238, 'Seguros Andina'],
        ['technical_inspection', 190, 'CDA Occidente'],
      ],
    },
    {
      plate: 'SVA-09G',
      type: 'motorcycle',
      brand: 'Honda',
      model: 'CB 125F',
      year: 2023,
      odometer: 29_870,
      dailyKm: 105,
      driver: {
        name: 'Andrés Felipe Soto',
        documentId: '1.152.440.876',
        phone: '313 555 0191',
        licenseCategory: 'A2',
        licenseInDays: 466,
      },
      contract: daily(30_000, 52, { 0: 15_000 }),
      unpaid: 0,
      plans: [oil(3_180, 34, 3_000, 55_000), drivetrain(4_200, 41)],
      documents: [['soat', 67, 'Seguros Andina']],
    },
    {
      plate: 'MTD-533',
      type: 'car',
      brand: 'Chevrolet',
      model: 'Sail',
      year: 2020,
      odometer: 103_590,
      dailyKm: 155,
      driver: {
        name: 'Diana Marcela Roa',
        documentId: '1.020.415.663',
        phone: '314 555 0107',
        licenseCategory: 'C1',
        licenseInDays: 377,
      },
      contract: daily(78_000, 45),
      unpaid: 1,
      plans: [oil(2_300, 15), brakes(7_950, 52)],
      documents: [
        ['soat', 119, 'Aseguradora del Valle'],
        ['technical_inspection', 226, 'CDA Occidente'],
      ],
    },
    {
      plate: 'RNE-862',
      type: 'truck',
      brand: 'Toyota',
      model: 'Hilux',
      year: 2020,
      odometer: 146_020,
      dailyKm: 180,
      driver: {
        name: 'Hernán Darío Mesa',
        documentId: '71.805.344',
        phone: '315 555 0173',
        licenseCategory: 'C2',
        licenseInDays: 149,
      },
      contract: {
        kind: 'lease',
        frequency: 'weekly',
        ...flat(980_000, ago(19 * 7 + 4)),
        endsOn: null,
      },
      unpaid: 1,
      plans: [oil(5_600, 31, 7_000, 290_000), brakes(12_100, 67, 410_000)],
      documents: [
        ['soat', 33, 'Seguros Andina'],
        ['technical_inspection', 101, 'CDA Occidente'],
        ['operation_card', 402, 'Ministerio de Transporte'],
      ],
    },
    {
      plate: 'DCK-419',
      type: 'car',
      brand: 'Suzuki',
      model: 'Swift',
      year: 2022,
      odometer: 59_305,
      dailyKm: 135,
      driver: {
        name: 'Wilson Arango',
        documentId: '98.501.227',
        phone: '316 555 0148',
        licenseCategory: 'C1',
        licenseInDays: 698,
      },
      contract: daily(82_000, 67),
      unpaid: -2,
      plans: [oil(3_400, 25), brakes(9_900, 73)],
      documents: [
        ['soat', 156, 'Aseguradora del Valle'],
        ['insurance', 13, 'Aseguradora del Valle'],
      ],
    },
    {
      plate: 'ZHB-27D',
      type: 'motorcycle',
      brand: 'AKT',
      model: 'NKD 125',
      year: 2021,
      status: 'idle',
      odometer: 46_250,
      dailyKm: 15,
      driver: {
        name: 'Camilo Vélez',
        documentId: '1.040.733.918',
        phone: '317 555 0132',
        licenseCategory: 'A2',
        licenseInDays: 255,
      },
      // Devolvió la moto hace doce días, sin deber nada.
      contract: { ...daily(27_000, 80, { 0: 12_000 }), closedOn: ago(12) },
      unpaid: 0,
      plans: [oil(600, 14, 3_000, 46_000), drivetrain(2_800, 38)],
      documents: [
        ['soat', 74, 'Seguros Andina'],
        ['technical_inspection', 121, 'CDA MotoExpress'],
      ],
    },
  ]
}

const METHODS: PaymentMethod[] = ['transfer', 'cash', 'transfer']

const DOCUMENT_SEED: Record<
  DocumentType,
  { car: number; motorcycle: number; prefix: string; months: number }
> = {
  soat: { car: 610_000, motorcycle: 343_000, prefix: 'AT', months: 12 },
  technical_inspection: { car: 305_000, motorcycle: 211_000, prefix: 'RTM', months: 12 },
  insurance: { car: 1_980_000, motorcycle: 640_000, prefix: 'PTR', months: 12 },
  operation_card: { car: 95_000, motorcycle: 95_000, prefix: 'TO', months: 24 },
}

function seedPayments(
  contract: Contract,
  unpaid: number,
  index: number,
  today: ISODate,
): PaymentRecord[] {
  const { id: contractId, vehicleId, driverId } = contract
  const due = chargesUntil(contract, today)
  const payment = (n: number, paidOn: ISODate, amount: number): PaymentRecord => {
    const method = METHODS[(n + index) % METHODS.length] ?? 'cash'
    return {
      id: `pay-${vehicleId}-${n}`,
      vehicleId,
      contractId,
      driverId,
      amount,
      paidOn,
      method,
      reference: method === 'cash' ? null : String(480_000 + index * 7_919 + n * 137),
    }
  }

  const records = due.slice(0, due.length - Math.max(0, unpaid)).map(({ date, amount }, n) => {
    // Cada tanto alguien paga al día siguiente; así la gráfica no sale plana.
    const late = (n * 5 + index * 3) % 11 === 0 && date < today
    return payment(n, late ? addDays(date, 1) : date, amount)
  })
  const ahead = (due.at(-1)?.amount ?? 0) * -unpaid
  if (unpaid < 0) records.push(payment(due.length, today, ahead))
  return records
}

function seedLogs(seed: VehicleSeed, vehicleId: string, today: ISODate): MaintenanceLog[] {
  return seed.plans.flatMap((plan) => {
    const gap = plan.service === 'oil_change' ? 34 : 190
    // El último servicio y los anteriores, hasta completar unos seis meses.
    const times = Math.max(1, Math.ceil((175 - plan.daysAgo) / gap))
    return Array.from({ length: times }, (_, n): MaintenanceLog => ({
      id: `log-${vehicleId}-${plan.service}-${n}`,
      vehicleId,
      service: plan.service,
      performedOn: addDays(today, -(plan.daysAgo + n * gap)),
      odometer: Math.max(0, seed.odometer - plan.usedKm - n * gap * seed.dailyKm),
      cost: plan.cost,
      workshop: plan.workshop,
      notes: null,
    }))
  })
}

export function buildSeed(today: ISODate): FleetData {
  const data: FleetData = {
    vehicles: [],
    inactiveVehicles: [],
    drivers: [],
    contracts: [],
    payments: [],
    services: [],
    maintenancePlans: [],
    maintenanceLogs: [],
    documents: [],
    expenses: [],
    visits: [],
    incomeTypes: ['Alquiler', 'Publicidad'],
    expenseTypes: ['Lavado', 'Multa', 'Parqueadero', 'Peaje'],
    reasons: ['Personal', 'Trabajo'],
    paymentMethods: ['Efectivo', 'Transferencia'],
    people: [],
    fuels: [
      { id: 'fuel-1', name: 'Gasolina', kind: 'liquid', unit: 'gal', active: true },
      { id: 'fuel-2', name: 'Diésel', kind: 'liquid', unit: 'gal', active: true },
    ],
    refuels: [],
    readings: [],
    trips: [],
    attachments: [],
  }

  vehicleSeeds(today).forEach((seed, index) => {
    const vehicleId = `veh-${index + 1}`
    const driverId = seed.driver ? `drv-${index + 1}` : null

    data.vehicles.push({
      id: vehicleId,
      plate: seed.plate,
      type: seed.type,
      brand: seed.brand,
      model: seed.model,
      year: seed.year,
      color: VEHICLE_COLORS[index % VEHICLE_COLORS.length]?.hex ?? null,
      status: seed.status ?? 'active',
      odometer: seed.odometer,
      averageDailyKm: seed.dailyKm,
      driverId: seed.contract?.closedOn ? null : driverId,
      fuelKinds: ['liquid'],
      distanceUnit: 'km',
      unitLocked: true,
      details: { ...emptyDetails, plate: seed.plate },
    })

    if (seed.driver && driverId) {
      const { licenseInDays, ...driver } = seed.driver
      data.drivers.push({
        ...driver,
        id: driverId,
        licenseExpiresOn: addDays(today, licenseInDays),
      })
      if (seed.contract) {
        const contract = { ...seed.contract, id: `con-${index + 1}`, vehicleId, driverId }
        data.contracts.push(contract)
        data.payments.push(...seedPayments(contract, seed.unpaid ?? 0, index, today))
      }
    }

    data.maintenancePlans.push(
      ...seed.plans.map((plan): MaintenancePlan => ({
        id: `plan-${vehicleId}-${plan.service}`,
        vehicleId,
        service: plan.service,
        target: 'service',
        everyKm: plan.everyKm,
        every: plan.everyDays === null ? null : { count: plan.everyDays, unit: 'day' },
        dueKm: null,
        dueOn: null,
        note: null,
        baselineKm: seed.odometer - plan.usedKm,
        baselineOn: addDays(today, -plan.daysAgo),
      })),
    )
    data.maintenanceLogs.push(...seedLogs(seed, vehicleId, today))

    data.documents.push(
      ...seed.documents.map(([type, expiresInDays, issuer], n): VehicleDocument => {
        const info = DOCUMENT_SEED[type]
        const expiresOn = addDays(today, expiresInDays)
        return {
          id: `doc-${vehicleId}-${type}`,
          vehicleId,
          type,
          number: `${info.prefix}-${72_410_000 + index * 10_473 + n * 811}`,
          issuer,
          issuedOn: addMonths(expiresOn, -info.months),
          expiresOn,
          cost: seed.type === 'motorcycle' ? info.motorcycle : info.car,
        }
      }),
    )
  })

  return data
}
