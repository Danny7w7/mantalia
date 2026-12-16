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

async function request(path: string, init?: RequestInit): Promise<Response> {
  const response = await fetch(`/api/${path}`, { cache: 'no-store', ...init }).catch(() => {
    throw new ApiError('No hay conexión con el servidor.')
  })
  if (response.ok) return response
  const { error, goto } = await response.json().catch(() => ({}))
  throw new ApiError(error ?? 'El servidor no respondió. Inténtalo de nuevo.', goto)
}

/** Lo que calcula el servidor: el histórico y los informes. */
export async function loadJson<T>(path: string): Promise<T> {
  if (OFFLINE) throw new ApiError('Sin servidor no hay histórico ni informes.')
  return (await (await request(path)).json()) as T
}

export async function dismissOnboarding(): Promise<void> {
  await request('onboarding/dismiss', { method: 'POST' })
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
  if (OFFLINE) return
  await request('fleet/actions', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(actions),
  })
}

export async function uploadFiles(entryId: string, files: File[]): Promise<void> {
  const body = new FormData()
  for (const file of files) body.append('files', file)
  await request(`entries/${entryId}/attachments`, { method: 'POST', body })
}

export async function deleteFile(id: string): Promise<void> {
  await request(`attachments/${id}`, { method: 'DELETE' })
}
