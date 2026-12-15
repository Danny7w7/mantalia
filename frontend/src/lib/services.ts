import { serviceKey, serviceLabel, SERVICES } from '@/lib/catalog'
import { normalize } from '@/lib/format'
import type { ServiceRef, ServiceType } from '@/types/fleet'

// «Otro» no se ofrece: para eso se agrega el servicio con su nombre.
const CATALOG = (Object.keys(SERVICES) as ServiceType[])
  .filter((service) => service !== 'other')
  .map((service): ServiceRef => ({ service }))

/** El catálogo más los servicios propios de la cuenta, por clave. */
export function serviceChoices(own: ServiceRef[]): Map<string, ServiceRef> {
  return new Map([...CATALOG, ...own].map((ref) => [serviceKey(ref), ref]))
}

/** El servicio que ya se llama así, sin mirar tildes ni mayúsculas, o uno nuevo. */
export function namedService(name: string, choices: Map<string, ServiceRef>): ServiceRef {
  const known = [...choices.values()].find(
    (ref) => normalize(serviceLabel(ref)) === normalize(name),
  )
  return known ?? { service: 'other', name: name.trim() }
}
