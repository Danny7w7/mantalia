import { normalize } from '@/lib/format'
import type { Contract, Driver, FleetData, PaymentRecord, RateException } from '@/types/fleet'

type DistributiveOmit<T, K extends PropertyKey> = T extends unknown ? Omit<T, K> : never

/** Un contrato escrito a mano: placa y nombre en vez de identificadores. */
export type ContractSheet = DistributiveOmit<
  Contract,
  'id' | 'vehicleId' | 'driverId' | 'exceptions'
> & {
  plate: string
  driver: string
  exceptions: Omit<RateException, 'id'>[]
}

/**
 * Completa una exportación que no trae contratos. Cada pago va al contrato que
 * estaba en curso o, si ya había cerrado, al último que hubo: quien devuelve el
 * vehículo debiendo suele pagar unos días después.
 */
export function attachContracts(data: FleetData, sheets: ContractSheet[]): FleetData {
  const names = [...new Set(sheets.map((sheet) => sheet.driver))]
  const drivers = names.map((name, i): Driver => ({
    id: `driver-${i}`,
    name,
    documentId: '',
    phone: '',
    licenseCategory: '',
    licenseExpiresOn: null,
  }))
  const contracts = sheets.map(({ plate, driver, exceptions, ...terms }, i): Contract => {
    const vehicle = data.vehicles.find((v) => normalize(v.plate) === normalize(plate))
    if (!vehicle) throw new Error(`No hay ningún vehículo con la placa ${plate}`)
    return {
      ...terms,
      id: `contract-${i}`,
      vehicleId: vehicle.id,
      driverId: `driver-${names.indexOf(driver)}`,
      exceptions: exceptions.map((e, n) => ({ ...e, id: `exception-${i}-${n}` })),
    }
  })

  const contractFor = (payment: PaymentRecord) =>
    contracts
      .filter((c) => c.vehicleId === payment.vehicleId && c.startsOn <= payment.paidOn)
      .reduce<Contract | null>((last, c) => (!last || c.startsOn > last.startsOn ? c : last), null)

  return {
    ...data,
    drivers,
    contracts,
    payments: data.payments.map((payment) => {
      const contract = contractFor(payment)
      return {
        ...payment,
        contractId: contract?.id ?? null,
        driverId: contract?.driverId ?? null,
        isDeposit: normalize(payment.note ?? '').includes('deposito') || undefined,
      }
    }),
    vehicles: data.vehicles.map((vehicle) => {
      const open = contracts.find((c) => c.vehicleId === vehicle.id && c.closedOn === null)
      return {
        ...vehicle,
        driverId: open?.driverId ?? null,
        status: vehicle.status === 'active' && !open ? 'idle' : vehicle.status,
      }
    }),
  }
}
