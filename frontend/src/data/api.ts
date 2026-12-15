import { configureAccount, type Account } from '@/lib/account'
import { todayISO } from '@/lib/dates'
import type { FleetAction } from '@/store/fleet-reducer'
import type { FleetData } from '@/types/fleet'

/** Con `npm run dev:local` no hay servidor: datos locales o de prueba, sin guardar. */
export const OFFLINE = import.meta.env.MODE === 'local'

/** El servidor respondió con un error. `goto` es la página donde se resuelve. */
export class ApiError extends Error {
  constructor(
    message: string,
    readonly goto?: string,
  ) {
    super(message)
  }
}

async function request(path: string, body?: unknown): Promise<Response> {
  const response = await fetch(`/api/${path}`, {
    cache: 'no-store',
    ...(body !== undefined && {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(body),
    }),
  }).catch(() => {
    throw new ApiError('No hay conexión con el servidor.')
  })
  if (response.ok) return response
  const { error, goto } = await response.json().catch(() => ({}))
  throw new ApiError(error ?? 'El servidor no respondió. Inténtalo de nuevo.', goto)
}

let accountLoaded = OFFLINE

export async function loadAccount(): Promise<void> {
  if (OFFLINE) return
  const response = await request('account')
  configureAccount((await response.json()) as Partial<Account>)
  accountLoaded = true
}

export async function loadFleet(): Promise<FleetData> {
  if (OFFLINE) {
    const { loadLocalFleet } = await import('@/data/local')
    const { buildSeed } = await import('@/data/seed')
    return (await loadLocalFleet()) ?? buildSeed(todayISO())
  }
  // Sin la cuenta, los montos saldrían con otra moneda.
  if (!accountLoaded) throw new ApiError('No se pudo cargar la cuenta.')
  const response = await request('fleet')
  return (await response.json()) as FleetData
}

/** El servidor guarda todas las acciones o ninguna. */
export async function saveActions(actions: FleetAction[]): Promise<void> {
  if (!OFFLINE) await request('fleet/actions', actions)
}
